// SPDX-License-Identifier: Unlicense
//! Public TLS front for per-network indexer HTTP unix sockets.
//!
//! Strips the network prefix and `/api` for Esplora REST so the backend sees
//! `/block`. Keeps `/api/v1/ws`. Never connects to `*.electrum.sock`.
//! `/signet/...` is 307 to `/mutinynet/...` and does not open a socket.
//! `/testnet5` is matched before `/testnet`. `/xbt` is a real backend.

use crate::http_types::{
    CollectRequestBodyError, HttpRequest, HttpResponse, MAX_BODY_SIZE, REQUEST_BODY_TIMEOUT,
    collect_request_body, empty_body, full_body, http1_builder_with_header_read_timeout,
    payload_too_large_response,
};
use bytes::{Buf, Bytes};
use clap::{Arg, Command};
use http_body_util::{BodyExt, Full};
use hyper::header::{CONNECTION, HOST, HeaderName, HeaderValue, LOCATION, UPGRADE};
use hyper::server::conn::http2;
use hyper::service::service_fn;
use hyper::{HeaderMap, Method, Request, Response, StatusCode};
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyperlocal::{UnixClientExt, UnixConnector};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Once;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

const DEFAULT_SOCKET_DIR: &str = "/run/splora";
const TLS_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const HTTP1_HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(50);

type UnixHttpClient = Client<UnixConnector, Full<Bytes>>;

/// Indexer HTTP unix instance names (NixOS `services.splora.instances`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkId {
    Mainnet,
    Testnet3,
    Testnet4,
    Testnet5,
    Mutinynet,
    Liquid,
    Xbt,
}

impl NetworkId {
    pub fn http_socket_file_name(self) -> &'static str {
        match self {
            NetworkId::Mainnet => "mainnet.http.sock",
            NetworkId::Testnet3 => "testnet3.http.sock",
            NetworkId::Testnet4 => "testnet4.http.sock",
            NetworkId::Testnet5 => "testnet5.http.sock",
            NetworkId::Mutinynet => "mutinynet.http.sock",
            NetworkId::Liquid => "liquid.http.sock",
            NetworkId::Xbt => "xbt.http.sock",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Redirect307 {
        location: String,
    },
    Proxy {
        network: NetworkId,
        backend_path: String,
    },
    NotFound,
}

/// Path-only routing. Query string is not part of the match.
pub fn route(path: &str) -> Route {
    if let Some(suffix) = strip_named_prefix(path, "/signet") {
        return Route::Redirect307 {
            location: format!("/mutinynet{suffix}"),
        };
    }
    // `/testnet5` before `/testnet` so the longer prefix is not swallowed.
    if let Some(rest) = strip_named_prefix(path, "/testnet5") {
        return proxy_after_network(NetworkId::Testnet5, rest);
    }
    if let Some(rest) = strip_named_prefix(path, "/testnet4") {
        return proxy_after_network(NetworkId::Testnet4, rest);
    }
    if let Some(rest) = strip_named_prefix(path, "/testnet") {
        return proxy_after_network(NetworkId::Testnet3, rest);
    }
    if let Some(rest) = strip_named_prefix(path, "/mutinynet") {
        return proxy_after_network(NetworkId::Mutinynet, rest);
    }
    if let Some(rest) = strip_named_prefix(path, "/liquid") {
        return proxy_after_network(NetworkId::Liquid, rest);
    }
    if let Some(rest) = strip_named_prefix(path, "/xbt") {
        return proxy_after_network(NetworkId::Xbt, rest);
    }
    if path == "/api" || path.starts_with("/api/") {
        return proxy_after_network(NetworkId::Mainnet, path);
    }
    Route::NotFound
}

fn strip_named_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    if path == prefix {
        return Some("");
    }
    let rest = path.strip_prefix(prefix)?;
    if rest.starts_with('/') {
        Some(rest)
    } else {
        None
    }
}

fn proxy_after_network(network: NetworkId, after_network: &str) -> Route {
    if after_network != "/api" && !after_network.starts_with("/api/") {
        return Route::NotFound;
    }
    Route::Proxy {
        network,
        backend_path: backend_path(after_network),
    }
}

/// `/api/v1/ws` stays `/api/v1/ws`. Other `/api/...` REST loses the `/api` prefix.
fn backend_path(path_with_api: &str) -> String {
    if path_with_api == "/api/v1/ws" || path_with_api.starts_with("/api/v1/ws/") {
        return path_with_api.to_string();
    }
    match path_with_api.strip_prefix("/api") {
        Some("") => "/".to_string(),
        Some(rest) => rest.to_string(),
        None => path_with_api.to_string(),
    }
}

pub fn http_socket_path(socket_dir: &Path, network: NetworkId) -> PathBuf {
    socket_dir.join(network.http_socket_file_name())
}

/// True when the last path component looks like an Electrum newline socket.
pub fn is_electrum_socket(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with("electrum.sock"))
}

fn plain_status(status: StatusCode, body: &'static str) -> HttpResponse {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain")
        .body(full_body(body))
        .unwrap_or_else(|_| Response::new(full_body(body)))
}

fn redirect_307(location: &str, query: Option<&str>) -> HttpResponse {
    let location = match query {
        Some(q) => format!("{location}?{q}"),
        None => location.to_string(),
    };
    Response::builder()
        .status(StatusCode::TEMPORARY_REDIRECT)
        .header(LOCATION, location)
        .body(empty_body())
        .unwrap_or_else(|_| Response::new(empty_body()))
}

/// RFC 9110 hop-by-hop headers. When `preserve_upgrade` is true, keep
/// Connection and Upgrade for WebSocket 101.
fn strip_hop_by_hop_headers(headers: &mut HeaderMap, preserve_upgrade: bool) {
    let mut nominated: Vec<HeaderName> = Vec::new();
    if !preserve_upgrade {
        for value in headers.get_all(CONNECTION) {
            if let Ok(s) = value.to_str() {
                for token in s.split(',') {
                    let name = token.trim();
                    if !name.is_empty()
                        && let Ok(hn) = HeaderName::from_bytes(name.as_bytes())
                    {
                        nominated.push(hn);
                    }
                }
            }
        }
    }
    for name in [
        "keep-alive",
        "proxy-connection",
        "transfer-encoding",
        "te",
        "trailer",
    ] {
        headers.remove(name);
    }
    if !preserve_upgrade {
        headers.remove(CONNECTION);
        headers.remove(UPGRADE);
        for name in nominated {
            headers.remove(name);
        }
    }
}

fn ensure_host_from_authority(headers: &mut HeaderMap, uri: &hyper::Uri) {
    if headers.contains_key(HOST) {
        return;
    }
    if let Some(auth) = uri.authority()
        && let Ok(v) = HeaderValue::from_str(auth.as_str())
    {
        headers.insert(HOST, v);
    }
}

fn ensure_crypto_provider() {
    static START: Once = Once::new();
    START.call_once(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

/// TLS 1.3 only. Suites: AES-GCM and ChaCha20-Poly1305. No SHA-1. No MD5.
pub fn tls13_server_config(
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    alpn: &[&[u8]],
) -> Result<Arc<ServerConfig>, String> {
    ensure_crypto_provider();
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.cipher_suites.retain(|cs| {
        matches!(
            cs.suite(),
            rustls::CipherSuite::TLS13_AES_128_GCM_SHA256
                | rustls::CipherSuite::TLS13_AES_256_GCM_SHA384
                | rustls::CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
        )
    });
    let mut config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| e.to_string())?;
    config.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Ok(Arc::new(config))
}

pub fn load_tls_pem(
    cert_pem: &[u8],
    key_pem: &[u8],
) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), String> {
    let certs = CertificateDer::pem_slice_iter(cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("tls cert: {e}"))?;
    if certs.is_empty() {
        return Err("tls cert: no certificates".into());
    }
    let key = PrivateKeyDer::from_pem_slice(key_pem).map_err(|e| format!("tls key: {e}"))?;
    Ok((certs, key))
}

pub fn cli() -> Command {
    Command::new("splora-http")
        .about("TLS path-routing front for indexer HTTP unix sockets. Not Electrum newline.")
        .color(clap::ColorChoice::Never)
        .arg(
            Arg::new("socket-dir")
                .long("socket-dir")
                .num_args(1)
                .default_value(DEFAULT_SOCKET_DIR)
                .help("Directory of <instance>.http.sock files (default /run/splora)."),
        )
        .arg(
            Arg::new("listen")
                .long("listen")
                .num_args(1)
                .required(true)
                .help("TCP listen address for TLS HTTP/1.1 and HTTP/2 (ALPN h2, http/1.1)."),
        )
        .arg(
            Arg::new("quic")
                .long("quic")
                .num_args(1)
                .help("UDP listen address for HTTP/3 (ALPN h3). Defaults to --listen."),
        )
        .arg(
            Arg::new("tls-cert")
                .long("tls-cert")
                .num_args(1)
                .required(true)
                .help("PEM certificate chain."),
        )
        .arg(
            Arg::new("tls-key")
                .long("tls-key")
                .num_args(1)
                .required(true)
                .help("PEM private key."),
        )
}

pub fn run_from_args() -> Result<(), String> {
    let m = cli().get_matches();
    let socket_dir = PathBuf::from(m.get_one::<String>("socket-dir").unwrap());
    let listen: SocketAddr = m
        .get_one::<String>("listen")
        .unwrap()
        .parse()
        .map_err(|e| format!("invalid --listen: {e}"))?;
    let quic: SocketAddr = match m.get_one::<String>("quic") {
        Some(s) => s.parse().map_err(|e| format!("invalid --quic: {e}"))?,
        None => listen,
    };
    let cert = std::fs::read(m.get_one::<String>("tls-cert").unwrap())
        .map_err(|e| format!("tls-cert: {e}"))?;
    let key = std::fs::read(m.get_one::<String>("tls-key").unwrap())
        .map_err(|e| format!("tls-key: {e}"))?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(serve(socket_dir, listen, quic, &cert, &key))
}

pub async fn serve(
    socket_dir: PathBuf,
    listen: SocketAddr,
    quic: SocketAddr,
    cert_pem: &[u8],
    key_pem: &[u8],
) -> Result<(), String> {
    let (certs_tcp, key_tcp) = load_tls_pem(cert_pem, key_pem)?;
    let (certs_quic, key_quic) = load_tls_pem(cert_pem, key_pem)?;
    let tcp_cfg = tls13_server_config(certs_tcp, key_tcp, &[b"h2", b"http/1.1"])?;
    let quic_cfg = tls13_server_config(certs_quic, key_quic, &[b"h3"])?;
    let socket_dir = Arc::new(socket_dir);
    let client = Arc::new(UnixHttpClient::unix());
    let tcp = serve_tcp_tls(
        listen,
        tcp_cfg,
        Arc::clone(&socket_dir),
        Arc::clone(&client),
    );
    let udp = serve_quic(quic, quic_cfg, socket_dir, client);
    tokio::select! {
        r = tcp => r,
        r = udp => r,
    }
}

async fn serve_tcp_tls(
    addr: SocketAddr,
    tls: Arc<ServerConfig>,
    socket_dir: Arc<PathBuf>,
    client: Arc<UnixHttpClient>,
) -> Result<(), String> {
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("tcp bind {addr}: {e}"))?;
    let acceptor = TlsAcceptor::from(tls);
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(s) => s,
            Err(e) => {
                warn!("TCP accept error (retrying): {e}");
                tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                continue;
            }
        };
        let acceptor = acceptor.clone();
        let socket_dir = Arc::clone(&socket_dir);
        let client = Arc::clone(&client);
        tokio::spawn(async move {
            let tls_stream =
                match tokio::time::timeout(TLS_HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
                    Ok(Ok(s)) => s,
                    _ => return,
                };
            let alpn = tls_stream.get_ref().1.alpn_protocol().map(|p| p.to_vec());
            let dir = Arc::clone(&socket_dir);
            let client = Arc::clone(&client);
            let svc = service_fn(move |req: HttpRequest| {
                let dir = Arc::clone(&dir);
                let client = Arc::clone(&client);
                async move {
                    Ok::<_, hyper::Error>(
                        handle_front_with_client(req, dir.as_path(), client.as_ref()).await,
                    )
                }
            });
            let io = TokioIo::new(tls_stream);
            match alpn.as_deref() {
                Some(b"h2") => {
                    let _ = http2::Builder::new(TokioExecutor::new())
                        .serve_connection(io, svc)
                        .await;
                }
                _ => {
                    let _ = http1_builder_with_header_read_timeout(HTTP1_HEADER_READ_TIMEOUT)
                        .serve_connection(io, svc)
                        .with_upgrades()
                        .await;
                }
            }
        });
    }
}

async fn serve_quic(
    addr: SocketAddr,
    tls: Arc<ServerConfig>,
    socket_dir: Arc<PathBuf>,
    client: Arc<UnixHttpClient>,
) -> Result<(), String> {
    let quic_crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls)
        .map_err(|e| format!("quic tls: {e}"))?;
    let server_config = quinn::ServerConfig::with_crypto(Arc::new(quic_crypto));
    let endpoint = quinn::Endpoint::server(server_config, addr)
        .map_err(|e| format!("quic bind {addr}: {e}"))?;
    loop {
        let incoming = match endpoint.accept().await {
            Some(i) => i,
            None => return Ok(()),
        };
        let socket_dir = Arc::clone(&socket_dir);
        let client = Arc::clone(&client);
        tokio::spawn(async move {
            let conn = match tokio::time::timeout(TLS_HANDSHAKE_TIMEOUT, incoming).await {
                Ok(Ok(c)) => c,
                _ => return,
            };
            if let Err(e) = handle_h3_connection(conn, socket_dir, client).await {
                log::debug!("h3 connection: {e}");
            }
        });
    }
}

async fn handle_h3_connection(
    conn: quinn::Connection,
    socket_dir: Arc<PathBuf>,
    client: Arc<UnixHttpClient>,
) -> Result<(), String> {
    // Bytes must be named: h3_quinn::Connection implements Connection<B> for every Buf.
    let mut h3_conn =
        h3::server::Connection::<h3_quinn::Connection, Bytes>::new(h3_quinn::Connection::new(conn))
            .await
            .map_err(|e| e.to_string())?;
    loop {
        match h3_conn.accept().await {
            Ok(Some(resolver)) => {
                let socket_dir = Arc::clone(&socket_dir);
                let client = Arc::clone(&client);
                tokio::spawn(handle_h3_accepted(resolver, socket_dir, client));
            }
            Ok(None) => break,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

async fn handle_h3_accepted(
    resolver: h3::server::RequestResolver<h3_quinn::Connection, Bytes>,
    socket_dir: Arc<PathBuf>,
    client: Arc<UnixHttpClient>,
) {
    match resolver.resolve_request().await {
        Ok((req, stream)) => {
            if let Err(e) = handle_h3_resolved(req, stream, socket_dir, client).await {
                log::debug!("h3 request: {e}");
            }
        }
        Err(e) => log::debug!("h3 resolve: {e}"),
    }
}

/// Frame-by-frame HTTP/3 body cap. Rejects without growing past [`MAX_BODY_SIZE`].
fn handle_h3_body_append(body: &mut Vec<u8>, chunk: &[u8]) -> Result<(), StatusCode> {
    if body.len().saturating_add(chunk.len()) > MAX_BODY_SIZE {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    body.extend_from_slice(chunk);
    Ok(())
}

async fn send_h3_response(
    stream: &mut h3::server::RequestStream<h3_quinn::BidiStream<Bytes>, Bytes>,
    mut resp: HttpResponse,
) -> Result<(), String> {
    strip_hop_by_hop_headers(resp.headers_mut(), false);
    let status = resp.status().as_u16();
    let mut builder = http::Response::builder().status(status);
    for (k, v) in resp.headers().iter() {
        builder = builder.header(k.as_str(), v.as_bytes());
    }
    let out = match resp.into_body().collect().await {
        Ok(c) => c.to_bytes(),
        Err(_) => return Err("body collect failed".into()),
    };
    let h3_resp = builder.body(()).map_err(|e| e.to_string())?;
    stream
        .send_response(h3_resp)
        .await
        .map_err(|e| e.to_string())?;
    if !out.is_empty() {
        stream.send_data(out).await.map_err(|e| e.to_string())?;
    }
    stream.finish().await.map_err(|e| e.to_string())?;
    Ok(())
}

async fn handle_h3_resolved(
    req: http::Request<()>,
    mut stream: h3::server::RequestStream<h3_quinn::BidiStream<Bytes>, Bytes>,
    socket_dir: Arc<PathBuf>,
    client: Arc<UnixHttpClient>,
) -> Result<(), String> {
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    let (network, backend_path) = match route(&path) {
        Route::Proxy {
            network,
            backend_path,
        } => (network, backend_path),
        Route::Redirect307 { location } => {
            return send_h3_response(&mut stream, redirect_307(&location, query.as_deref())).await;
        }
        Route::NotFound => {
            return send_h3_response(
                &mut stream,
                plain_status(StatusCode::NOT_FOUND, "not found"),
            )
            .await;
        }
    };
    let oversize = req
        .headers()
        .get(http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|n| n > MAX_BODY_SIZE as u64);
    if oversize {
        return send_h3_response(&mut stream, payload_too_large_response()).await;
    }
    let mut body = Vec::new();
    let read_res = tokio::time::timeout(REQUEST_BODY_TIMEOUT, async {
        while let Some(mut chunk) = stream.recv_data().await.map_err(|e| e.to_string())? {
            let n = chunk.remaining();
            let bytes = chunk.copy_to_bytes(n);
            if handle_h3_body_append(&mut body, &bytes).is_err() {
                return Ok::<bool, String>(true);
            }
        }
        Ok(false)
    })
    .await;
    match read_res {
        Ok(Ok(true)) => {
            return send_h3_response(&mut stream, payload_too_large_response()).await;
        }
        Ok(Ok(false)) => {}
        Ok(Err(e)) => return Err(e),
        Err(_) => {
            return send_h3_response(
                &mut stream,
                plain_status(StatusCode::REQUEST_TIMEOUT, "Request timeout"),
            )
            .await;
        }
    }
    let method = req.method().clone();
    let mut headers = req.headers().clone();
    ensure_host_from_authority(&mut headers, req.uri());
    let resp = dispatch_proxy(DispatchProxyArgs {
        method,
        network,
        backend_path: &backend_path,
        query: query.as_deref(),
        headers,
        body: Bytes::from(body),
        upgrade: None,
        socket_dir: socket_dir.as_path(),
        client: client.as_ref(),
    })
    .await;
    send_h3_response(&mut stream, resp).await
}

/// Route plus unix HTTP/1.1 proxy. Signet returns 307 without connecting.
pub async fn handle_front<B>(req: Request<B>, socket_dir: &Path) -> HttpResponse
where
    B: hyper::body::Body<Data = Bytes> + Send,
    B::Error: Send + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let client = UnixHttpClient::unix();
    handle_front_with_client(req, socket_dir, &client).await
}

async fn handle_front_with_client<B>(
    mut req: Request<B>,
    socket_dir: &Path,
    client: &UnixHttpClient,
) -> HttpResponse
where
    B: hyper::body::Body<Data = Bytes> + Send,
    B::Error: Send + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    let (network, backend_path) = match route(&path) {
        Route::Proxy {
            network,
            backend_path,
        } => (network, backend_path),
        Route::Redirect307 { location } => return redirect_307(&location, query.as_deref()),
        Route::NotFound => return plain_status(StatusCode::NOT_FOUND, "not found"),
    };
    let method = req.method().clone();
    // hyper 1 CanUpgrade is still Request/Response only, not http::request::Parts.
    let upgrade = if req.headers().get(UPGRADE).is_some() {
        Some(hyper::upgrade::on(&mut req))
    } else {
        None
    };
    let mut headers = req.headers().clone();
    ensure_host_from_authority(&mut headers, req.uri());
    let bytes = match collect_request_body(req).await {
        Ok(c) => c,
        Err(CollectRequestBodyError::PayloadTooLarge) => return payload_too_large_response(),
        Err(CollectRequestBodyError::Timeout) => {
            return plain_status(StatusCode::REQUEST_TIMEOUT, "Request timeout");
        }
        Err(CollectRequestBodyError::Body) => {
            return plain_status(StatusCode::BAD_REQUEST, "bad body");
        }
    };
    dispatch_proxy(DispatchProxyArgs {
        method,
        network,
        backend_path: &backend_path,
        query: query.as_deref(),
        headers,
        body: bytes,
        upgrade,
        socket_dir,
        client,
    })
    .await
}

struct DispatchProxyArgs<'a> {
    method: Method,
    network: NetworkId,
    backend_path: &'a str,
    query: Option<&'a str>,
    headers: HeaderMap,
    body: Bytes,
    upgrade: Option<hyper::upgrade::OnUpgrade>,
    socket_dir: &'a Path,
    client: &'a UnixHttpClient,
}

async fn dispatch_proxy(args: DispatchProxyArgs<'_>) -> HttpResponse {
    let socket = http_socket_path(args.socket_dir, args.network);
    if is_electrum_socket(&socket) {
        return plain_status(StatusCode::INTERNAL_SERVER_ERROR, "electrum socket refused");
    }
    proxy_unix(UnixProxyArgs {
        client: args.client,
        method: args.method,
        socket: &socket,
        backend_path: args.backend_path,
        query: args.query,
        headers: args.headers,
        body: args.body,
        incoming_upgrade: args.upgrade,
    })
    .await
}

struct UnixProxyArgs<'a> {
    client: &'a UnixHttpClient,
    method: Method,
    socket: &'a Path,
    backend_path: &'a str,
    query: Option<&'a str>,
    headers: HeaderMap,
    body: Bytes,
    incoming_upgrade: Option<hyper::upgrade::OnUpgrade>,
}

async fn proxy_unix(args: UnixProxyArgs<'_>) -> HttpResponse {
    let UnixProxyArgs {
        client,
        method,
        socket,
        backend_path,
        query,
        mut headers,
        body,
        incoming_upgrade,
    } = args;
    strip_hop_by_hop_headers(&mut headers, incoming_upgrade.is_some());
    if !headers.contains_key("x-forwarded-proto") {
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
    }
    let uri_path = match query {
        Some(q) => format!("{backend_path}?{q}"),
        None => backend_path.to_string(),
    };
    let uri: hyper::Uri = hyperlocal::Uri::new(socket, &uri_path).into();
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(dst) = builder.headers_mut() {
        *dst = headers;
    }
    let backend_req = match builder.body(Full::new(body)) {
        Ok(r) => r,
        Err(_) => return plain_status(StatusCode::BAD_REQUEST, "bad request"),
    };
    let mut resp = match client.request(backend_req).await {
        Ok(r) => r,
        Err(_) => return plain_status(StatusCode::BAD_GATEWAY, "backend unavailable"),
    };
    if resp.status() == StatusCode::SWITCHING_PROTOCOLS
        && let Some(client_up) = incoming_upgrade
    {
        let server_up = hyper::upgrade::on(&mut resp);
        tokio::spawn(async move {
            if let (Ok(c), Ok(s)) = (client_up.await, server_up.await) {
                let mut c = TokioIo::new(c);
                let mut s = TokioIo::new(s);
                let _ = tokio::io::copy_bidirectional(&mut c, &mut s).await;
            }
        });
        let status = resp.status();
        let headers = std::mem::take(resp.headers_mut());
        let mut out = Response::builder()
            .status(status)
            .body(empty_body())
            .unwrap_or_else(|_| Response::new(empty_body()));
        *out.headers_mut() = headers;
        return out;
    }
    let status = resp.status();
    let mut headers = std::mem::take(resp.headers_mut());
    strip_hop_by_hop_headers(&mut headers, false);
    let bytes = match resp.into_body().collect().await {
        Ok(c) => c.to_bytes(),
        Err(_) => return plain_status(StatusCode::BAD_GATEWAY, "backend unavailable"),
    };
    let mut out = Response::builder()
        .status(status)
        .body(full_body(bytes))
        .unwrap_or_else(|_| Response::new(empty_body()));
    *out.headers_mut() = headers;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use http_body_util::{BodyExt, Empty, Full};
    use hyper::header::{CONNECTION, HOST, HeaderValue, UPGRADE};
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use rustls::ClientConfig;
    use rustls::pki_types::ServerName;
    use std::convert::Infallible;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;
    use tokio::net::TcpStream;
    use tokio::net::UnixListener;
    use tokio_rustls::TlsConnector;

    const TEST_CERT_PEM: &[u8] = b"-----BEGIN CERTIFICATE-----
MIIBfTCCASOgAwIBAgIUYn9RUGf5PQ7jUBggFDmoubk0RF8wCgYIKoZIzj0EAwIw
FDESMBAGA1UEAwwJbG9jYWxob3N0MB4XDTI2MDkwMzAzNDI0OFoXDTM2MDgzMTAz
NDI0OFowFDESMBAGA1UEAwwJbG9jYWxob3N0MFkwEwYHKoZIzj0CAQYIKoZIzj0D
AQcDQgAEBlWuLnC3FsEPsDn+9Na2fMOEdGGTXDbeJSB2ut1sHGAf3iL4rhGRLX8N
sqIONFak8j1nGOUrBxTKpTfwaFchMKNTMFEwHQYDVR0OBBYEFEeNch/pbgFWeEKY
/+s9ueZifITKMB8GA1UdIwQYMBaAFEeNch/pbgFWeEKY/+s9ueZifITKMA8GA1Ud
EwEB/wQFMAMBAf8wCgYIKoZIzj0EAwIDSAAwRQIgFakrQ3eDEi73rggFaTr9dUtM
jWTQj6nDVKBC9vHUCjICIQCg3gCTXoV72gTzXOKcwaCH47A7KxYcWUwaPyhNptqo
3g==
-----END CERTIFICATE-----
";

    const TEST_KEY_PEM: &[u8] = b"-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg7sLa3kwvsw81mxjr
VVljnqHYjWZeoHbN8M+6GN2MtHqhRANCAAQGVa4ucLcWwQ+wOf701rZ8w4R0YZNc
Nt4lIHa63WwcYB/eIviuEZEtfw2yog40VqTyPWcY5SsHFMqlN/BoVyEw
-----END PRIVATE KEY-----
";

    async fn echo_path_server(
        socket: PathBuf,
        hits: Arc<AtomicU64>,
        last_path: Arc<Mutex<String>>,
    ) {
        if socket.exists() {
            let _ = std::fs::remove_file(&socket);
        }
        let listener = UnixListener::bind(&socket).expect("bind unix echo");
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(s) => s,
                Err(_) => break,
            };
            let hits = Arc::clone(&hits);
            let last_path = Arc::clone(&last_path);
            let io = TokioIo::new(stream);
            tokio::spawn(async move {
                let svc = service_fn(move |req: HttpRequest| {
                    let hits = Arc::clone(&hits);
                    let last_path = Arc::clone(&last_path);
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        *last_path.lock().unwrap() = req.uri().path().to_string();
                        Ok::<_, Infallible>(Response::new(full_body(req.uri().path().to_string())))
                    }
                });
                let _ = http1::Builder::new().serve_connection(io, svc).await;
            });
        }
    }

    async fn wait_for_socket(path: &Path) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if path.exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("unix socket did not appear: {:?}", path);
    }

    fn get(path: &str) -> Request<Empty<Bytes>> {
        Request::get(path).body(Empty::new()).unwrap()
    }

    /// Named contract: `/signet/api/tx/x` returns 307 Location `/mutinynet/api/tx/x`
    /// and does not connect a backend.
    #[tokio::test]
    async fn signet_api_tx_returns_307_to_mutinynet_and_does_not_connect_backend() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join("mutinynet.http.sock");
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(sock.clone(), Arc::clone(&hits), last));
        wait_for_socket(&sock).await;

        let resp = handle_front(get("/signet/api/tx/x"), dir.path()).await;
        assert_eq!(resp.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(resp.headers().get(LOCATION).unwrap(), "/mutinynet/api/tx/x");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            hits.load(Ordering::SeqCst),
            0,
            "signet must not open the mutinynet socket"
        );
    }

    /// Named contract: public front has no `/regtest` prefix. `/signet` stays 307 to `/mutinynet`.
    #[test]
    fn regtest_explorer_routes_public_front_has_no_regtest_prefix() {
        assert!(matches!(route("/regtest"), Route::NotFound));
        assert!(matches!(
            route("/regtest/api/blocks/tip/hash"),
            Route::NotFound
        ));
        assert!(
            matches!(route("/signet"), Route::Redirect307 { location } if location == "/mutinynet")
        );
    }

    /// Named contract: `/liquid/api/tx/x` hits liquid UDS with path `/tx/x`.
    #[tokio::test]
    async fn liquid_api_tx_hits_liquid_uds_with_path_tx() {
        let dir = tempfile::tempdir().unwrap();
        let sock = http_socket_path(dir.path(), NetworkId::Liquid);
        assert_eq!(sock.file_name().unwrap(), "liquid.http.sock");
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(
            sock.clone(),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        wait_for_socket(&sock).await;

        let resp = handle_front(get("/liquid/api/tx/x"), dir.path()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body.as_ref(), b"/tx/x");
        assert_eq!(last.lock().unwrap().as_str(), "/tx/x");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!is_electrum_socket(&sock));
    }

    /// Named contract: `/testnet5/api/tx/x` hits testnet5.http.sock with path `/tx/x`.
    #[tokio::test]
    async fn http_front_testnet5_api_hits_testnet5_http_sock() {
        let dir = tempfile::tempdir().unwrap();
        let sock = http_socket_path(dir.path(), NetworkId::Testnet5);
        assert_eq!(sock.file_name().unwrap(), "testnet5.http.sock");
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(
            sock.clone(),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        wait_for_socket(&sock).await;

        let resp = handle_front(get("/testnet5/api/tx/x"), dir.path()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body.as_ref(), b"/tx/x");
        assert_eq!(last.lock().unwrap().as_str(), "/tx/x");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!is_electrum_socket(&sock));
        match route("/testnet5/api/tx/x") {
            Route::Proxy {
                network,
                backend_path,
            } => {
                assert_eq!(network, NetworkId::Testnet5);
                assert_eq!(backend_path, "/tx/x");
                let p = http_socket_path(dir.path(), network);
                assert_eq!(p.file_name().unwrap(), "testnet5.http.sock");
            }
            other => panic!("expected testnet5 proxy, got {:?}", other),
        }
    }

    /// Named contract: `/testnet5` is matched before `/testnet`. `/testnet` stays testnet3.
    #[test]
    fn http_front_matches_testnet5_before_testnet() {
        match route("/testnet5/api/blocks/tip/hash") {
            Route::Proxy {
                network,
                backend_path,
            } => {
                assert_eq!(network, NetworkId::Testnet5);
                assert_ne!(network, NetworkId::Testnet3);
                assert_eq!(backend_path, "/blocks/tip/hash");
                assert_eq!(network.http_socket_file_name(), "testnet5.http.sock");
            }
            other => panic!(
                "/testnet5 must not be swallowed by /testnet, got {:?}",
                other
            ),
        }
        match route("/testnet/api/blocks/tip/hash") {
            Route::Proxy {
                network,
                backend_path,
            } => {
                assert_eq!(network, NetworkId::Testnet3);
                assert_ne!(network, NetworkId::Testnet5);
                assert_eq!(backend_path, "/blocks/tip/hash");
                assert_eq!(network.http_socket_file_name(), "testnet3.http.sock");
            }
            other => panic!("/testnet must stay testnet3, got {:?}", other),
        }
        assert!(
            matches!(
                route("/signet/api/tx/x"),
                Route::Redirect307 { location } if location == "/mutinynet/api/tx/x"
            ),
            "signet stays 307 to mutinynet"
        );
    }

    /// Named contract: `/xbt/api/tx/x` hits xbt.http.sock with path `/tx/x`.
    #[tokio::test]
    async fn http_front_xbt_api_hits_xbt_http_sock() {
        let dir = tempfile::tempdir().unwrap();
        let sock = http_socket_path(dir.path(), NetworkId::Xbt);
        assert_eq!(sock.file_name().unwrap(), "xbt.http.sock");
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(
            sock.clone(),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        wait_for_socket(&sock).await;

        let resp = handle_front(get("/xbt/api/tx/x"), dir.path()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body.as_ref(), b"/tx/x");
        assert_eq!(last.lock().unwrap().as_str(), "/tx/x");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!is_electrum_socket(&sock));
        match route("/xbt/api/tx/x") {
            Route::Proxy {
                network,
                backend_path,
            } => {
                assert_eq!(network, NetworkId::Xbt);
                assert_eq!(backend_path, "/tx/x");
                let p = http_socket_path(dir.path(), network);
                assert_eq!(p.file_name().unwrap(), "xbt.http.sock");
            }
            other => panic!("expected xbt proxy, got {:?}", other),
        }
    }

    /// Named contract: `/api/v1/ws` on mainnet stays `/api/v1/ws` on mainnet.http.sock.
    #[tokio::test]
    async fn mainnet_api_v1_ws_stays_on_mainnet_http_sock() {
        let dir = tempfile::tempdir().unwrap();
        let sock = http_socket_path(dir.path(), NetworkId::Mainnet);
        assert_eq!(sock.file_name().unwrap(), "mainnet.http.sock");
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(
            sock.clone(),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        wait_for_socket(&sock).await;

        let resp = handle_front(get("/api/v1/ws"), dir.path()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body.as_ref(), b"/api/v1/ws");
        assert_eq!(last.lock().unwrap().as_str(), "/api/v1/ws");
        match route("/api/v1/ws") {
            Route::Proxy {
                network,
                backend_path,
            } => {
                assert_eq!(network, NetworkId::Mainnet);
                assert_eq!(backend_path, "/api/v1/ws");
                let p = http_socket_path(dir.path(), network);
                assert_eq!(p.file_name().unwrap(), "mainnet.http.sock");
            }
            other => panic!("expected mainnet proxy, got {:?}", other),
        }
    }

    /// Named contract: electrum.sock is never a target.
    #[tokio::test]
    async fn electrum_sock_is_never_a_proxy_target() {
        let dir = tempfile::tempdir().unwrap();
        let electrum = dir.path().join("mainnet.electrum.sock");
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(electrum.clone(), Arc::clone(&hits), last));
        wait_for_socket(&electrum).await;

        let paths = [
            "/api/tx/x",
            "/api/v1/ws",
            "/api/electrum",
            "/testnet/api/tx/x",
            "/testnet4/api/tx/x",
            "/testnet5/api/tx/x",
            "/mutinynet/api/tx/x",
            "/liquid/api/tx/x",
            "/xbt/api/tx/x",
        ];
        for path in paths {
            match route(path) {
                Route::Proxy { network, .. } => {
                    let sock = http_socket_path(dir.path(), network);
                    assert!(
                        !is_electrum_socket(&sock),
                        "route {path} targeted {:?}",
                        sock
                    );
                    assert!(
                        sock.file_name()
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .ends_with(".http.sock"),
                        "route {path} socket {:?}",
                        sock
                    );
                }
                other => panic!("expected proxy for {path}, got {:?}", other),
            }
        }

        let resp = handle_front(get("/api/tx/x"), dir.path()).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            hits.load(Ordering::SeqCst),
            0,
            "must not connect to mainnet.electrum.sock"
        );
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
        assert!(is_electrum_socket(&electrum));
    }

    /// Named contract: TLS 1.2 handshake refused when this process terminates TLS.
    #[tokio::test]
    async fn tls_1_2_handshake_is_refused() {
        let (certs, key) = load_tls_pem(TEST_CERT_PEM, TEST_KEY_PEM).unwrap();
        let server_cfg = tls13_server_config(certs.clone(), key, &[b"h2", b"http/1.1"]).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let acceptor = TlsAcceptor::from(server_cfg);
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            if acceptor.accept(stream).await.is_ok() {
                panic!("TLS 1.2 handshake must not succeed");
            }
        });

        ensure_crypto_provider();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(certs[0].clone()).unwrap();
        let client_cfg = ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_protocol_versions(&[&rustls::version::TLS12])
        .expect("tls1.2 client")
        .with_root_certificates(roots)
        .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(client_cfg));
        let stream = TcpStream::connect(addr).await.unwrap();
        let name = ServerName::try_from("localhost").unwrap();
        let result = connector.connect(name, stream).await;
        assert!(
            result.is_err(),
            "TLS 1.2 client must be refused by a TLS 1.3-only server"
        );
        server.await.unwrap();
    }

    /// Named contract: oversize POST is HTTP 413 and does not hit the backend.
    #[tokio::test]
    async fn handle_front_oversized_body_returns_413() {
        use std::sync::atomic::AtomicUsize;

        use crate::http_types::{CountingBody, MAX_BODY_SIZE};

        let dir = tempfile::tempdir().unwrap();
        let sock = http_socket_path(dir.path(), NetworkId::Mainnet);
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(
            sock.clone(),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        wait_for_socket(&sock).await;

        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[MAX_BODY_SIZE, 1, 1024], Arc::clone(&polled));
        let req = Request::post("/api/tx/x").body(body).unwrap();
        let resp = handle_front(req, dir.path()).await;
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            hits.load(Ordering::SeqCst),
            0,
            "oversize body must not hit the backend"
        );
        let n = polled.load(Ordering::SeqCst);
        assert!(
            n <= MAX_BODY_SIZE + 1,
            "stream must stop at the cap, polled {n}"
        );
    }

    /// Named contract: HTTP/3 append fails at the cap and does not grow the Vec.
    #[test]
    fn handle_h3_body_append_rejects_over_max() {
        use crate::http_types::MAX_BODY_SIZE;

        let mut body = vec![0u8; MAX_BODY_SIZE];
        assert_eq!(
            handle_h3_body_append(&mut body, &[0]),
            Err(StatusCode::PAYLOAD_TOO_LARGE)
        );
        assert_eq!(
            body.len(),
            MAX_BODY_SIZE,
            "append must not grow past the cap"
        );
        let mut exact = Vec::new();
        handle_h3_body_append(&mut exact, &vec![1u8; MAX_BODY_SIZE]).unwrap();
        assert_eq!(exact.len(), MAX_BODY_SIZE);
    }

    #[test]
    fn hop_by_hop_headers_are_stripped() {
        let mut headers = HeaderMap::new();
        headers.insert(
            CONNECTION,
            HeaderValue::from_static("keep-alive, x-custom-hop"),
        );
        headers.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        headers.insert("transfer-encoding", HeaderValue::from_static("chunked"));
        headers.insert("x-custom-hop", HeaderValue::from_static("1"));
        headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        strip_hop_by_hop_headers(&mut headers, false);
        assert!(headers.get(CONNECTION).is_none());
        assert!(headers.get("keep-alive").is_none());
        assert!(headers.get("transfer-encoding").is_none());
        assert!(headers.get("x-custom-hop").is_none());
        assert!(headers.get(UPGRADE).is_none());
        assert_eq!(headers.get("content-type").unwrap(), "application/json");

        let mut headers = HeaderMap::new();
        headers.insert(CONNECTION, HeaderValue::from_static("Upgrade"));
        headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
        headers.insert("transfer-encoding", HeaderValue::from_static("chunked"));
        headers.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        strip_hop_by_hop_headers(&mut headers, true);
        assert!(headers.get(CONNECTION).is_some());
        assert!(headers.get(UPGRADE).is_some());
        assert!(headers.get("transfer-encoding").is_none());
        assert!(headers.get("keep-alive").is_none());
    }

    /// Named contract: every Connection header nominates hop-by-hop names.
    #[test]
    fn strip_hop_by_hop_headers_strips_names_from_every_connection_header() {
        let mut headers = HeaderMap::new();
        headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
        headers.append(
            CONNECTION,
            HeaderValue::from_static("x-second-connection-hop"),
        );
        headers.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        headers.insert("x-second-connection-hop", HeaderValue::from_static("1"));
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        strip_hop_by_hop_headers(&mut headers, false);
        assert!(headers.get(CONNECTION).is_none());
        assert!(headers.get("keep-alive").is_none());
        assert!(
            headers.get("x-second-connection-hop").is_none(),
            "a second Connection header must still nominate hop-by-hop names"
        );
        assert_eq!(headers.get("content-type").unwrap(), "application/json");

        let mut headers = HeaderMap::new();
        headers.insert(CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
        headers.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        strip_hop_by_hop_headers(&mut headers, true);
        assert!(headers.get(CONNECTION).is_some());
        assert!(headers.get(UPGRADE).is_some());
        assert!(headers.get("keep-alive").is_none());
    }

    /// Named contract: oversize POST to `/signet` is 307 and `/nonexistent` is
    /// 404 without collecting the body or opening a backend socket.
    #[tokio::test]
    async fn redirect_and_not_found_skip_body_collection() {
        let dir = tempfile::tempdir().unwrap();
        let hits = Arc::new(AtomicU64::new(0));
        let last = Arc::new(Mutex::new(String::new()));
        tokio::spawn(echo_path_server(
            dir.path().join("mutinynet.http.sock"),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        tokio::spawn(echo_path_server(
            dir.path().join("mainnet.http.sock"),
            Arc::clone(&hits),
            Arc::clone(&last),
        ));
        wait_for_socket(&dir.path().join("mutinynet.http.sock")).await;
        wait_for_socket(&dir.path().join("mainnet.http.sock")).await;

        let oversize = vec![0u8; MAX_BODY_SIZE + 1];
        let req = hyper::Request::post("/signet/api/tx")
            .body(Full::new(Bytes::from(oversize)))
            .unwrap();
        let resp = handle_front(req, dir.path()).await;
        assert_eq!(resp.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(
            resp.headers().get(LOCATION).and_then(|v| v.to_str().ok()),
            Some("/mutinynet/api/tx")
        );

        let req = hyper::Request::post("/nonexistent")
            .body(Full::new(Bytes::from(vec![0u8; MAX_BODY_SIZE + 1])))
            .unwrap();
        let resp = handle_front(req, dir.path()).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(hits.load(Ordering::SeqCst), 0, "must not hit a backend");
    }

    #[tokio::test]
    async fn authority_is_forwarded_as_host_for_h2_and_h3_nip98() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("mainnet.http.sock");
        let last_host = Arc::new(Mutex::new(String::new()));
        let host_slot = Arc::clone(&last_host);
        tokio::spawn(async move {
            let listener = UnixListener::bind(&socket).unwrap();
            let (st, _) = listener.accept().await.unwrap();
            let io = TokioIo::new(st);
            let svc = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                let host_slot = Arc::clone(&host_slot);
                async move {
                    let host = req
                        .headers()
                        .get(HOST)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    *host_slot.lock().unwrap() = host;
                    Ok::<_, Infallible>(hyper::Response::new(Empty::<Bytes>::new()))
                }
            });
            let _ = http1::Builder::new().serve_connection(io, svc).await;
        });
        wait_for_socket(&dir.path().join("mainnet.http.sock")).await;
        let req = hyper::Request::get("https://splora.surmount.systems/api/tx/x")
            .body(Empty::<Bytes>::new())
            .unwrap();
        assert!(req.headers().get(HOST).is_none());
        let resp = handle_front(req, dir.path()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            last_host.lock().unwrap().as_str(),
            "splora.surmount.systems"
        );
    }
}
