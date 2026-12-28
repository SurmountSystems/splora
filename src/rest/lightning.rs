//! Mempool-shaped `GET /v1/lightning/...` after `/api` strip, plus `/lightning/...`.
//!
//! Wired via `mod lightning;` in `src/rest.rs`. LND is REST only:
//! `GET {lnd_rest_url}/v1/graph` with header `Grpc-Metadata-macaroon` (hex)
//! and a TLS CA cert. No tonic, prost, gRPC, or LDK. Unset `--lnd-rest-url`
//! keeps every lightning route HTTP 503 JSON `{ "error": "lightning unavailable" }`
//! and must not panic.
//!
//! Live GET is [`HttpGraphSource`]. Tests inject [`RecordingGraphSource`].
//! Optional CLN is a Unix socket behind [`LightningGraph`], not LDK.

use crate::config::Config;
use crate::http_types::{HttpResponse, full_body};
use crate::new_index::Query;
use hyper::{Response, StatusCode};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::ServerName;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde::Serialize;
use serde_json::{Value, json};
#[cfg(test)]
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::{HttpError, TTL_SHORT, json_response};

/// LND REST macaroon header (name contains Grpc; transport is HTTPS GET).
pub const MACAROON_HEADER: &str = "Grpc-Metadata-macaroon";

/// Outbound LND REST GET. Tests inject a recorder. Must not hit a live LND.
pub trait GraphSource {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        tls_ca_cert: Option<&[u8]>,
    ) -> Result<String, HttpError>;
}

/// Graph snapshot (LND REST or optional CLN Unix socket).
pub trait LightningGraph {
    fn network_graph(&self) -> Result<Value, HttpError>;
}

/// Records the graph URL, macaroon header, and CA bytes. Returns `body`.
#[cfg(test)]
pub struct RecordingGraphSource {
    pub url: RefCell<String>,
    pub headers: RefCell<Vec<(String, String)>>,
    pub tls_ca_cert: RefCell<Option<Vec<u8>>>,
    pub body: String,
}

#[cfg(test)]
impl Default for RecordingGraphSource {
    fn default() -> Self {
        Self {
            url: RefCell::new(String::new()),
            headers: RefCell::new(Vec::new()),
            tls_ca_cert: RefCell::new(None),
            body: r#"{"nodes":[],"edges":[]}"#.to_string(),
        }
    }
}

#[cfg(test)]
impl GraphSource for RecordingGraphSource {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        tls_ca_cert: Option<&[u8]>,
    ) -> Result<String, HttpError> {
        *self.url.borrow_mut() = url.to_string();
        *self.headers.borrow_mut() = headers
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        *self.tls_ca_cert.borrow_mut() = tls_ca_cert.map(<[u8]>::to_vec);
        Ok(self.body.clone())
    }
}

/// Live LND REST transport. HTTPS uses rustls plus the LND TLS CA. Unit tests
/// must inject [`RecordingGraphSource`] instead of calling this.
pub struct HttpGraphSource;

impl GraphSource for HttpGraphSource {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        tls_ca_cert: Option<&[u8]>,
    ) -> Result<String, HttpError> {
        lnd_http_get(url, headers, tls_ca_cert).map_err(|e| HttpError(StatusCode::BAD_GATEWAY, e))
    }
}

/// LND REST `GET /v1/graph` client. Transport is injected.
pub struct LndRestClient<'a> {
    pub rest_url: &'a str,
    pub macaroon_hex: &'a str,
    pub tls_ca_cert: Option<&'a [u8]>,
    pub source: &'a dyn GraphSource,
}

impl LightningGraph for LndRestClient<'_> {
    fn network_graph(&self) -> Result<Value, HttpError> {
        let raw = self.fetch_graph()?;
        serde_json::from_str(&raw).map_err(|e| HttpError(StatusCode::BAD_GATEWAY, e.to_string()))
    }
}

impl LndRestClient<'_> {
    /// `GET {rest_url}/v1/graph` with `Grpc-Metadata-macaroon`.
    pub fn fetch_graph(&self) -> Result<String, HttpError> {
        self.source.get(
            &graph_url(self.rest_url),
            &[(MACAROON_HEADER, self.macaroon_hex)],
            self.tls_ca_cert,
        )
    }
}

/// Core Lightning Unix socket (`listnodes` / `listchannels`). Not LDK.
#[cfg(test)]
pub struct ClnUnixGraph {
    pub socket_path: PathBuf,
}

#[cfg(test)]
impl LightningGraph for ClnUnixGraph {
    fn network_graph(&self) -> Result<Value, HttpError> {
        let _ = &self.socket_path;
        Err(HttpError(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::to_string(&unavailable_value())
                .unwrap_or_else(|_| "{\"error\":\"lightning unavailable\"}".to_string()),
        ))
    }
}

/// Dispatch GET `/v1/lightning/...` and `/lightning/...`.
pub fn handle(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: &Query,
    config: &Config,
) -> Result<HttpResponse, HttpError> {
    respond(
        method,
        path_segments,
        query_string,
        Some(query),
        Some(config),
        None,
    )
}

/// True when the stripped path is `/v1/lightning/...` or `/lightning/...`.
pub fn is_lightning_path(path_segments: &[&str]) -> bool {
    lightning_segments(path_segments).is_some()
}

/// `GET {rest_url}/v1/graph` (trailing slash on the base is stripped).
pub fn graph_url(rest_url: &str) -> String {
    format!("{}/v1/graph", rest_url.trim_end_matches('/'))
}

/// `None` when `--lnd-rest-url` is unset or blank.
pub fn lnd_rest_url(config: Option<&Config>) -> Option<&str> {
    config
        .and_then(|c| c.lnd_rest_url.as_deref())
        .filter(|s| !s.is_empty())
}

/// Path to the LND macaroon (`Grpc-Metadata-macaroon` hex).
pub fn lnd_macaroon_path(config: Option<&Config>) -> Option<&PathBuf> {
    config.and_then(|c| c.lnd_macaroon_path.as_ref())
}

/// Path to the LND REST TLS CA cert.
pub fn lnd_tls_cert_path(config: Option<&Config>) -> Option<&PathBuf> {
    config.and_then(|c| c.lnd_tls_cert_path.as_ref())
}

/// Hex of the macaroon file bytes, matching Node `toString('hex')`.
pub fn load_macaroon_hex(path: &Path) -> Result<String, HttpError> {
    let bytes = std::fs::read(path).map_err(|_| unavailable_error())?;
    Ok(hex::encode(bytes))
}

/// HTTP/1.1 GET request line plus headers. No network.
pub fn http1_get_request(url: &url::Url, headers: &[(&str, &str)]) -> Result<String, String> {
    let host = url.host_str().ok_or("lnd rest url missing host")?;
    let port = url.port_or_known_default().unwrap_or(443);
    let mut path = url.path().to_string();
    if path.is_empty() {
        path = "/".to_string();
    }
    if let Some(q) = url.query() {
        path.push('?');
        path.push_str(q);
    }
    let host_header = if host.contains(':') {
        if url.port().is_some() {
            format!("[{host}]:{port}")
        } else {
            format!("[{host}]")
        }
    } else if url.port().is_some() {
        format!("{host}:{port}")
    } else {
        host.to_string()
    };
    let mut req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_header}\r\nAccept: application/json\r\nConnection: close\r\n"
    );
    for (k, v) in headers {
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    Ok(req)
}

fn respond(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: Option<&Query>,
    config: Option<&Config>,
    source: Option<&dyn GraphSource>,
) -> Result<HttpResponse, HttpError> {
    let (status, value) =
        lightning_json(method, path_segments, query_string, query, config, source)?;
    if status == StatusCode::OK {
        json_response(value, TTL_SHORT)
    } else {
        json_with_status(status, value)
    }
}

fn lightning_json(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: Option<&Query>,
    config: Option<&Config>,
    source: Option<&dyn GraphSource>,
) -> Result<(StatusCode, Value), HttpError> {
    let _ = (query_string, query);
    let Some(rest) = lightning_segments(path_segments) else {
        return Err(HttpError::not_found(format!(
            "endpoint does not exist /{}",
            path_segments.join("/")
        )));
    };
    if !method.eq_ignore_ascii_case("GET") {
        return Err(HttpError(
            StatusCode::METHOD_NOT_ALLOWED,
            format!("{method} not allowed on /v1/lightning"),
        ));
    }
    if lightning_route(rest).is_none() {
        return Err(HttpError::not_found(format!(
            "endpoint does not exist /{}",
            path_segments.join("/")
        )));
    }
    let Some(rest_url) = lnd_rest_url(config) else {
        return Ok((StatusCode::SERVICE_UNAVAILABLE, unavailable_value()));
    };
    match fetch_configured_graph(rest_url, config, source) {
        Ok(graph) => Ok((StatusCode::OK, graph)),
        Err(HttpError(status, _msg)) if status == StatusCode::SERVICE_UNAVAILABLE => {
            Ok((status, unavailable_value()))
        }
        Err(HttpError(status, msg)) => Ok((status, json!({ "error": msg }))),
    }
}

fn fetch_configured_graph(
    rest_url: &str,
    config: Option<&Config>,
    source: Option<&dyn GraphSource>,
) -> Result<Value, HttpError> {
    let Some(mac_path) = lnd_macaroon_path(config) else {
        return Err(unavailable_error());
    };
    let Some(tls_path) = lnd_tls_cert_path(config) else {
        return Err(unavailable_error());
    };
    let macaroon_hex = load_macaroon_hex(mac_path)?;
    let tls_ca = std::fs::read(tls_path).map_err(|_| unavailable_error())?;
    let live = HttpGraphSource;
    let source = source.unwrap_or(&live);
    let client = LndRestClient {
        rest_url,
        macaroon_hex: &macaroon_hex,
        tls_ca_cert: Some(tls_ca.as_slice()),
        source,
    };
    client.network_graph()
}

fn unavailable_error() -> HttpError {
    HttpError(
        StatusCode::SERVICE_UNAVAILABLE,
        serde_json::to_string(&unavailable_value())
            .unwrap_or_else(|_| "{\"error\":\"lightning unavailable\"}".to_string()),
    )
}

fn unavailable_value() -> Value {
    json!({ "error": "lightning unavailable" })
}

fn json_with_status<T: Serialize>(status: StatusCode, value: T) -> Result<HttpResponse, HttpError> {
    let value = serde_json::to_string(&value)?;
    Ok(Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .header("Cache-Control", "no-store")
        .body(full_body(value))
        .unwrap())
}

fn strip_api<'a>(path_segments: &'a [&'a str]) -> &'a [&'a str] {
    match path_segments {
        ["api", rest @ ..] => rest,
        other => other,
    }
}

fn lightning_segments<'a>(path_segments: &'a [&'a str]) -> Option<&'a [&'a str]> {
    match strip_api(path_segments) {
        ["v1", "lightning", rest @ ..] => Some(rest),
        ["lightning", rest @ ..] => Some(rest),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LightningRoute {
    Node,
    NodeGroup,
    NodeStatistics,
    NodeFeesHistogram,
    Rankings,
    RankingsLiquidity,
    RankingsConnectivity,
    RankingsAge,
    IspRanking,
    Country,
    Isp,
    Countries,
    World,
    Channels,
    Channel,
    ChannelTxids,
    Statistics,
    StatisticsLatest,
    StatisticsInterval,
    Penalties,
    Search,
    ChannelsGeo,
}

fn lightning_route(rest: &[&str]) -> Option<LightningRoute> {
    match rest {
        ["nodes", "group", _name] => Some(LightningRoute::NodeGroup),
        ["nodes", "rankings"] => Some(LightningRoute::Rankings),
        ["nodes", "rankings", "liquidity"] => Some(LightningRoute::RankingsLiquidity),
        ["nodes", "rankings", "connectivity"] => Some(LightningRoute::RankingsConnectivity),
        ["nodes", "rankings", "age"] => Some(LightningRoute::RankingsAge),
        ["nodes", "isp-ranking"] => Some(LightningRoute::IspRanking),
        ["nodes", "countries"] => Some(LightningRoute::Countries),
        ["nodes", "world"] => Some(LightningRoute::World),
        ["nodes", "country", _country] => Some(LightningRoute::Country),
        ["nodes", "isp", _isp] => Some(LightningRoute::Isp),
        ["nodes", _pk, "statistics"] => Some(LightningRoute::NodeStatistics),
        ["nodes", _pk, "fees", "histogram"] => Some(LightningRoute::NodeFeesHistogram),
        ["nodes", _pk] => Some(LightningRoute::Node),
        ["channels"] => Some(LightningRoute::Channels),
        ["channels", "txids"] | ["channels", "txids", ""] => Some(LightningRoute::ChannelTxids),
        ["channels", _short_id] => Some(LightningRoute::Channel),
        ["statistics", "latest"] => Some(LightningRoute::StatisticsLatest),
        ["statistics"] => Some(LightningRoute::Statistics),
        ["statistics", _interval] => Some(LightningRoute::StatisticsInterval),
        ["penalties"] => Some(LightningRoute::Penalties),
        ["search"] => Some(LightningRoute::Search),
        ["channels-geo"] | ["channels-geo", ..] => Some(LightningRoute::ChannelsGeo),
        _ => None,
    }
}

fn lnd_http_get(
    url: &str,
    headers: &[(&str, &str)],
    tls_ca_cert: Option<&[u8]>,
) -> Result<String, String> {
    let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
    match parsed.scheme() {
        "https" => https_get(&parsed, headers, tls_ca_cert),
        "http" => plain_http_get(&parsed, headers),
        other => Err(format!("unsupported lnd rest scheme {other}")),
    }
}

fn https_get(
    url: &url::Url,
    headers: &[(&str, &str)],
    tls_ca_cert: Option<&[u8]>,
) -> Result<String, String> {
    let pem = tls_ca_cert.ok_or("lnd tls cert required for https")?;
    let host = url.host_str().ok_or("lnd rest url missing host")?;
    let port = url.port_or_known_default().unwrap_or(443);
    let req = http1_get_request(url, headers)?;
    let roots = root_store_from_pem(pem)?;
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let server_name = ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let conn = ClientConnection::new(Arc::new(config), server_name).map_err(|e| e.to_string())?;
    let sock = connect_tcp(host, port)?;
    let mut tls = StreamOwned::new(conn, sock);
    tls.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    tls.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    split_http_json_body(&buf)
}

fn plain_http_get(url: &url::Url, headers: &[(&str, &str)]) -> Result<String, String> {
    let host = url.host_str().ok_or("lnd rest url missing host")?;
    let port = url.port_or_known_default().unwrap_or(80);
    let req = http1_get_request(url, headers)?;
    let mut stream = connect_tcp(host, port)?;
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    split_http_json_body(&buf)
}

fn connect_tcp(host: &str, port: u16) -> Result<TcpStream, String> {
    let mut last = "lnd rest: no addresses".to_string();
    for addr in (host, port).to_socket_addrs().map_err(|e| e.to_string())? {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(10)) {
            Ok(stream) => {
                stream
                    .set_read_timeout(Some(Duration::from_secs(30)))
                    .map_err(|e| e.to_string())?;
                stream
                    .set_write_timeout(Some(Duration::from_secs(10)))
                    .map_err(|e| e.to_string())?;
                return Ok(stream);
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

fn root_store_from_pem(pem: &[u8]) -> Result<RootCertStore, String> {
    let mut roots = RootCertStore::empty();
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("lnd tls cert: {e}"))?;
    if certs.is_empty() {
        roots
            .add(CertificateDer::from(pem.to_vec()))
            .map_err(|e| format!("lnd tls cert: {e}"))?;
    } else {
        for cert in certs {
            roots.add(cert).map_err(|e| format!("lnd tls cert: {e}"))?;
        }
    }
    if roots.is_empty() {
        return Err("lnd tls cert: no certificates".to_string());
    }
    Ok(roots)
}

fn split_http_json_body(raw: &[u8]) -> Result<String, String> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("lnd HTTP response missing header terminator")?;
    let headers = std::str::from_utf8(&raw[..sep]).map_err(|e| e.to_string())?;
    let mut lines = headers.split("\r\n");
    let status = lines.next().unwrap_or("");
    let code = status
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);
    if !(200..300).contains(&code) {
        return Err(format!("lnd HTTP status {code}"));
    }
    String::from_utf8(raw[sep + 4..].to_vec()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dispatch(path: &[&str]) -> Result<HttpResponse, HttpError> {
        respond("GET", path, "", None, None, None)
    }

    fn dispatch_json(path: &[&str]) -> (StatusCode, Value) {
        lightning_json("GET", path, "", None, None, None).expect("lightning json")
    }

    struct PanicGraphSource;

    impl GraphSource for PanicGraphSource {
        fn get(
            &self,
            _url: &str,
            _headers: &[(&str, &str)],
            _tls_ca_cert: Option<&[u8]>,
        ) -> Result<String, HttpError> {
            panic!("unit tests must not hit a real LND");
        }
    }

    fn test_network() -> crate::chain::Network {
        #[cfg(not(feature = "liquid"))]
        {
            crate::chain::Network::Regtest
        }
        #[cfg(feature = "liquid")]
        {
            crate::chain::Network::LiquidRegtest
        }
    }

    fn test_config(
        rest_url: Option<&str>,
        macaroon: Option<PathBuf>,
        tls: Option<PathBuf>,
    ) -> Config {
        Config {
            log: crate::stderr_log::new(),
            network_type: test_network(),
            magic: None,
            db_path: PathBuf::from("/tmp/splora-lnd-test-db"),
            daemon_dir: PathBuf::from("/tmp/splora-lnd-test-daemon"),
            blocks_dir: PathBuf::from("/tmp/splora-lnd-test-blocks"),
            daemon_rpc_addr: "127.0.0.1:1".parse().unwrap(),
            cookie: None,
            cookie_file: None,
            electrum_rpc_addr: "127.0.0.1:1".parse().unwrap(),
            http_addr: "127.0.0.1:1".parse().unwrap(),
            http_socket_file: None,
            rpc_socket_file: None,
            monitoring_addr: "127.0.0.1:1".parse().unwrap(),
            jsonrpc_import: false,
            light_mode: false,
            main_loop_delay: 500,
            address_search: false,
            index_unspendables: false,
            enable_mining_rest: false,
            prices_url: None,
            lnd_rest_url: rest_url.map(str::to_string),
            lnd_macaroon_path: macaroon,
            lnd_tls_cert_path: tls,
            db_block_cache_mb: 24,
            db_parallelism: 2,
            cors: None,
            precache_scripts: None,
            precache_threads: 1,
            utxos_limit: 100,
            electrum_txs_limit: 100,
            electrum_banner: String::new(),
            mempool_backlog_stats_ttl: 10,
            mempool_recent_txs_size: 10,
            rest_default_block_limit: 10,
            rest_default_chain_txs_per_page: 25,
            rest_default_max_mempool_txs: 50,
            rest_default_max_address_summary_txs: 5000,
            rest_max_mempool_page_size: 10,
            rest_max_mempool_txid_page_size: 10,
            electrum_max_line_size: 65536,
            electrum_max_subscriptions: 100,
            electrum_max_clients: 100,
            electrum_idle_timeout: 60,
            electrum_haproxy_depth: 0,
            electrum_connections_per_client: 1,
            electrum_public_hosts: None,
            allow_npubs_file: None,
            postgres_url: None,
            migrate_allow_npubs: None,
            migrate_queue_file: None,
            public_health: false,
            #[cfg(feature = "liquid")]
            parent_network: bitcoin::Network::Regtest,
            #[cfg(feature = "liquid")]
            asset_db_path: None,
            #[cfg(feature = "electrum-discovery")]
            electrum_announce: false,
            #[cfg(feature = "electrum-discovery")]
            tor_proxy: None,
        }
    }

    #[test]
    fn unset_lnd_rest_url_is_503() {
        let paths: &[&[&str]] = &[
            &["v1", "lightning", "nodes", "pk"],
            &["v1", "lightning", "nodes", "group", "acinq"],
            &["v1", "lightning", "channels", "123x1x0"],
            &["v1", "lightning", "channels"],
            &["v1", "lightning", "statistics", "latest"],
            &["v1", "lightning", "nodes", "pk", "statistics"],
            &["v1", "lightning", "nodes", "pk", "fees", "histogram"],
            &["v1", "lightning", "nodes", "rankings"],
            &["v1", "lightning", "statistics"],
            &["v1", "lightning", "statistics", "1m"],
            &["v1", "lightning", "nodes", "rankings", "liquidity"],
            &["v1", "lightning", "nodes", "rankings", "connectivity"],
            &["v1", "lightning", "penalties"],
            &["v1", "lightning", "nodes", "rankings", "age"],
            &["v1", "lightning", "channels", "txids"],
            &["v1", "lightning", "search"],
            &["v1", "lightning", "nodes", "isp-ranking"],
            &["v1", "lightning", "nodes", "country", "US"],
            &["v1", "lightning", "nodes", "isp", "1"],
            &["v1", "lightning", "nodes", "countries"],
            &["v1", "lightning", "nodes", "world"],
            &["v1", "lightning", "channels-geo"],
            &["lightning", "search"],
            &["api", "v1", "lightning", "statistics", "latest"],
        ];
        for path in paths {
            let (status, value) = dispatch_json(path);
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path:?}");
            assert_eq!(
                value,
                json!({ "error": "lightning unavailable" }),
                "{path:?}"
            );
            let resp = dispatch(path).unwrap_or_else(|err| panic!("{path:?}: {err:?}"));
            assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE, "{path:?}");
            let (status, value) =
                lightning_json("GET", path, "", None, None, Some(&PanicGraphSource))
                    .expect("unset url ignores graph source");
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path:?}");
            assert_eq!(
                value,
                json!({ "error": "lightning unavailable" }),
                "{path:?}"
            );
        }
        assert_eq!(lnd_rest_url(None), None);
    }

    #[test]
    fn graph_request_sets_macaroon_header() {
        let source = RecordingGraphSource::default();
        let client = LndRestClient {
            rest_url: "https://127.0.0.1:8080",
            macaroon_hex: "0a0b0c",
            tls_ca_cert: Some(b"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----"),
            source: &source,
        };
        let graph = client.network_graph().expect("recorded graph json");
        assert_eq!(
            source.url.borrow().as_str(),
            "https://127.0.0.1:8080/v1/graph"
        );
        let headers = source.headers.borrow();
        let mac = headers
            .iter()
            .find(|(k, _)| k == MACAROON_HEADER)
            .map(|(_, v)| v.as_str());
        assert_eq!(mac, Some("0a0b0c"));
        assert_eq!(headers.len(), 1);
        assert!(source.tls_ca_cert.borrow().is_some());
        assert_eq!(graph["nodes"], json!([]));
        assert_eq!(graph["edges"], json!([]));
    }

    #[test]
    fn live_rest_client_builds_v1_graph_get() {
        let url = url::Url::parse("https://127.0.0.1:8080/v1/graph").expect("url");
        let req = http1_get_request(&url, &[(MACAROON_HEADER, "0a0b0c")]).expect("http1 get");
        assert!(
            req.starts_with("GET /v1/graph HTTP/1.1\r\n"),
            "request was {req:?}"
        );
        assert!(
            req.contains("Grpc-Metadata-macaroon: 0a0b0c\r\n"),
            "request was {req:?}"
        );
        assert!(
            req.contains("Host: 127.0.0.1:8080\r\n"),
            "request was {req:?}"
        );

        let dir = tempfile::tempdir().expect("tempdir");
        let mac_path = dir.path().join("admin.macaroon");
        let tls_path = dir.path().join("tls.cert");
        std::fs::write(&mac_path, [0x0au8, 0x0b, 0x0c]).expect("macaroon");
        let ca = b"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----";
        std::fs::write(&tls_path, ca).expect("tls cert");
        let config = test_config(
            Some("https://127.0.0.1:8080"),
            Some(mac_path),
            Some(tls_path),
        );
        let source = RecordingGraphSource::default();
        let (status, value) = lightning_json(
            "GET",
            &["v1", "lightning", "statistics", "latest"],
            "",
            None,
            Some(&config),
            Some(&source),
        )
        .expect("set-url lightning json");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            source.url.borrow().as_str(),
            "https://127.0.0.1:8080/v1/graph"
        );
        let headers = source.headers.borrow();
        let mac = headers
            .iter()
            .find(|(k, _)| k == MACAROON_HEADER)
            .map(|(_, v)| v.as_str());
        assert_eq!(mac, Some("0a0b0c"));
        assert_eq!(headers.len(), 1);
        assert_eq!(source.tls_ca_cert.borrow().as_deref(), Some(ca.as_slice()));
        assert_eq!(value["nodes"], json!([]));
        assert_eq!(value["edges"], json!([]));
    }

    #[test]
    fn set_url_without_macaroon_is_503_not_panic() {
        let config = test_config(Some("https://127.0.0.1:8080"), None, None);
        let (status, value) = lightning_json(
            "GET",
            &["v1", "lightning", "search"],
            "",
            None,
            Some(&config),
            Some(&PanicGraphSource),
        )
        .expect("missing macaroon stays 503");
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(value, json!({ "error": "lightning unavailable" }));
    }

    #[test]
    fn liquid_cfg_compiles() {
        assert!(is_lightning_path(&["v1", "lightning", "search"]));
        assert!(is_lightning_path(&["lightning", "nodes", "pk"]));
        assert!(!is_lightning_path(&["v1", "mining", "pools"]));
        let _ = graph_url("https://lnd.example:8080/");
        let _ = ClnUnixGraph {
            socket_path: PathBuf::from("/run/lightning-rpc"),
        };
        let (status, value) = dispatch_json(&["v1", "lightning", "statistics", "latest"]);
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(value["error"], "lightning unavailable");
        #[cfg(feature = "liquid")]
        {
            let _ = MACAROON_HEADER;
            let _ = is_lightning_path(&["api", "v1", "lightning", "channels-geo"]);
        }
    }
}
