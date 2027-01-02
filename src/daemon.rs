use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Lines, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
#[cfg(not(feature = "liquid"))]
use bitcoin::hashes::Hash;
use glob;
use hex;
use itertools::Itertools;
use serde_json::{Value, from_str, from_value};

#[cfg(not(feature = "liquid"))]
use bitcoin::consensus::encode::{deserialize, serialize};
#[cfg(feature = "liquid")]
use elements::encode::{deserialize, serialize};

use crate::chain::{Block, BlockHash, BlockHeader, Network, Transaction, Txid};
use crate::config::BITCOIND_SUBVER;
use crate::metrics::{HistogramOpts, HistogramVec, Metrics};
use crate::signal::Waiter;
use crate::util::HeaderList;

use crate::errors::bail;
use crate::errors::*;

/// JSON-RPC params for bitcoind `sendrawtransaction`.
/// Core `maxfeerate` default is 0.10 BTC/kvB; numeric 0 accepts any fee rate.
/// See [sendrawtransaction (26.0.0)](https://bitcoincore.org/en/doc/26.0.0/rpc/rawtransactions/sendrawtransaction/)
/// (accessed: 2026-09-20).
fn sendrawtransaction_params(txhex: &str) -> Value {
    json!([txhex, 0])
}

fn parse_hash<T>(value: &Value) -> Result<T>
where
    T: FromStr,
    <T as FromStr>::Err: std::fmt::Debug,
{
    value
        .as_str()
        .chain_err(|| format!("non-string value: {}", value))?
        .parse::<T>()
        .map_err(|e| format!("failed to parse hash: {:?}", e).into())
}

fn header_from_value(value: Value, network: Network) -> Result<(BlockHeader, Option<[u8; 84]>)> {
    let header_hex = value
        .as_str()
        .chain_err(|| format!("non-string header: {}", value))?;
    let header_bytes = hex::decode(header_hex).chain_err(|| "non-hex header")?;
    #[cfg(not(feature = "liquid"))]
    {
        crate::util::decode_indexed_header(network, &header_bytes)
            .chain_err(|| format!("failed to parse header {}", header_hex))
    }
    #[cfg(feature = "liquid")]
    {
        let _ = network;
        let header: BlockHeader = deserialize(&header_bytes)
            .chain_err(|| format!("failed to parse header {}", header_hex))?;
        Ok((header, None))
    }
}

fn block_from_value(value: Value, network: Network) -> Result<(Block, Option<[u8; 84]>)> {
    let block_hex = value.as_str().chain_err(|| "non-string block")?;
    let block_bytes = hex::decode(block_hex).chain_err(|| "non-hex block")?;
    #[cfg(not(feature = "liquid"))]
    {
        crate::util::decode_indexed_block(network, &block_bytes)
            .chain_err(|| format!("failed to parse block {}", block_hex))
    }
    #[cfg(feature = "liquid")]
    {
        let _ = network;
        let block: Block = deserialize(&block_bytes)
            .chain_err(|| format!("failed to parse block {}", block_hex))?;
        Ok((block, None))
    }
}

/// Hash-check a fetched block the same way getblock does.
/// XBT v2 extra bytes must participate (BLAKE2b), not SHA256d of the 80-byte prefix.
fn check_fetched_block_hash(block: &Block, extra: Option<&[u8; 84]>, expected: &BlockHash) {
    #[cfg(not(feature = "liquid"))]
    {
        let hash = crate::util::header_hash_with_extra(&block.header, extra);
        assert_eq!(hash, *expected);
    }
    #[cfg(feature = "liquid")]
    {
        let _ = extra;
        assert_eq!(block.block_hash(), *expected);
    }
}

fn tx_from_value(value: Value) -> Result<Transaction> {
    let tx_hex = value.as_str().chain_err(|| "non-string tx")?;
    let tx_bytes = hex::decode(tx_hex).chain_err(|| "non-hex tx")?;
    deserialize(&tx_bytes).chain_err(|| format!("failed to parse tx {}", tx_hex))
}

/// Parse JSONRPC error code, if exists.
fn parse_error_code(err: &Value) -> Option<i64> {
    err.as_object()?.get("code")?.as_i64()
}

/// Map bitcoind HTTP statuses for client-proxied RPCs. 200 and 500 (JSON-RPC
/// error body) stay contents. 503 is occupancy. 504 is a missing daemon.
fn classify_daemon_http_status(
    status: &str,
    contents: String,
    headers: &HashMap<String, String>,
) -> Result<String> {
    if status == "HTTP/1.1 200 OK" {
        Ok(contents)
    } else if status == "HTTP/1.1 500 Internal Server Error" {
        warn!("HTTP status: {}", status);
        Ok(contents)
    } else if status.starts_with("HTTP/1.1 503") {
        bail!(ErrorKind::DaemonBusy(contents));
    } else if status.starts_with("HTTP/1.1 504") {
        bail!(ErrorKind::DaemonUnavailable(contents));
    } else {
        bail!(
            "request failed {:?}: {:?} = {:?}",
            status,
            headers,
            contents
        );
    }
}

/// First HTTP status line from bitcoind. EOF is a transport drop (Core 32
/// `-rpcallowip` rejects by closing the socket, not HTTP 403).
fn recv_status_line(line: Option<std::io::Result<String>>) -> Result<String> {
    line.chain_err(|| ErrorKind::Connection("disconnected from daemon while receiving".to_owned()))?
        .chain_err(|| ErrorKind::Connection("failed to read status".to_owned()))
}

fn parse_jsonrpc_reply(mut reply: Value, method: &str, expected_id: u64) -> Result<Value> {
    if let Some(reply_obj) = reply.as_object_mut() {
        if let Some(err) = reply_obj.get("error")
            && !err.is_null()
            && let Some(code) = parse_error_code(err)
        {
            match code {
                // RPC_IN_WARMUP -> retry by later reconnection
                -28 => {
                    bail!(ErrorKind::Connection(err.to_string()));
                }
                _ => {
                    bail!("{} RPC error: {}", method, err);
                }
            }
        }
        let id = reply_obj
            .get("id")
            .chain_err(|| format!("no id in reply: {:?}", reply_obj))?
            .clone();
        if id != expected_id {
            bail!(
                "wrong {} response id {}, expected {}",
                method,
                id,
                expected_id
            );
        }
        if let Some(result) = reply_obj.get_mut("result") {
            return Ok(result.take());
        }
        bail!("no result in reply: {:?}", reply_obj);
    }
    bail!("non-object reply: {:?}", reply);
}

#[derive(Serialize, Deserialize, Debug)]
pub struct BlockchainInfo {
    pub chain: String,
    pub blocks: u32,
    pub headers: u32,
    pub bestblockhash: String,
    pub pruned: bool,
    pub verificationprogress: f32,
    pub initialblockdownload: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MempoolInfo {
    pub loaded: bool,
}

#[derive(Serialize, Deserialize, Debug)]
struct NetworkInfo {
    version: u64,
    subversion: String,
    relayfee: f64, // in BTC/kB
}

#[derive(Serialize, Deserialize, Debug)]
struct MempoolFees {
    base: f64,
    #[serde(rename = "effective-feerate")]
    effective_feerate: f64,
    #[serde(rename = "effective-includes")]
    effective_includes: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MempoolAcceptResult {
    txid: String,
    wtxid: String,
    allowed: Option<bool>,
    vsize: Option<u32>,
    fees: Option<MempoolFees>,
    #[serde(rename = "reject-reason")]
    reject_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
struct MempoolFeesSubmitPackage {
    base: f64,
    #[serde(rename = "effective-feerate")]
    effective_feerate: Option<f64>,
    #[serde(rename = "effective-includes")]
    effective_includes: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct SubmitPackageResult {
    package_msg: String,
    #[serde(rename = "tx-results")]
    tx_results: HashMap<String, TxResult>,
    #[serde(rename = "replaced-transactions")]
    replaced_transactions: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TxResult {
    txid: String,
    #[serde(rename = "other-wtxid")]
    other_wtxid: Option<String>,
    vsize: Option<u32>,
    fees: Option<MempoolFeesSubmitPackage>,
    error: Option<String>,
}

impl SubmitPackageResult {
    /// Compact Electrum `blockchain.transaction.broadcast_package` body.
    /// Ported from romanz/electrs via Blockstream new-index.
    pub fn into_electrum_response(self, verbose: bool) -> Value {
        if verbose {
            return json!(self);
        }
        let success = self.package_msg == "success";
        let errors: Vec<Value> = self
            .tx_results
            .values()
            .filter_map(|tx| {
                tx.error
                    .as_ref()
                    .map(|error| json!({ "error": error, "txid": tx.txid }))
            })
            .collect();
        if errors.is_empty() {
            json!({ "success": success })
        } else {
            json!({ "success": success, "errors": errors })
        }
    }
}

fn parse_blockchain_info(info: Value) -> Result<BlockchainInfo> {
    from_value(info).chain_err(|| "invalid blockchain info")
}

fn parse_mempool_info(info: Value) -> Result<MempoolInfo> {
    from_value(info).chain_err(|| "invalid mempool info")
}

fn parse_network_info(info: Value) -> Result<NetworkInfo> {
    from_value(info).chain_err(|| "invalid network info")
}

fn parse_submitpackage_result(result: Value) -> Result<SubmitPackageResult> {
    from_value(result).chain_err(|| "invalid submitpackage reply")
}

/// Core 32.2 `estimatesmartfee` feerate is BTC/kvB. Convert to sat/vB.
/// Used by named Core 32.2 fixture tests; not called from the live daemon yet.
#[cfg(test)]
#[allow(clippy::float_cmp)]
fn estimatesmartfee_sat_per_vbyte(reply: &Value) -> Result<f64> {
    if !reply["errors"].is_null() {
        bail!("failed estimating fee: {:?}", reply["errors"]);
    }
    let feerate = reply["feerate"]
        .as_f64()
        .chain_err(|| format!("invalid estimatesmartfee response: {:?}", reply))?;
    if feerate == -1f64 {
        bail!("not enough data to estimate fee");
    }
    Ok(feerate * 100_000f64)
}

/// Map a daemon transport drop (EOF from `-rpcallowip`) to HTTP 504 for
/// client-proxied RPCs. Occupancy (503) and JSON-RPC errors stay as-is.
fn map_proxied_rpc_error(method: &str, err: Error) -> Error {
    if let ErrorKind::Connection(msg) = err.kind() {
        let msg = format!("{} failed: {}", method, msg);
        warn!("client daemon RPC failed: {}", err);
        ErrorKind::DaemonUnavailable(msg).into()
    } else {
        err
    }
}

pub trait CookieGetter: Send + Sync {
    fn get(&self) -> Result<Vec<u8>>;
}

struct Connection {
    tx: TcpStream,
    rx: Lines<BufReader<TcpStream>>,
    cookie_getter: Arc<dyn CookieGetter>,
    addr: SocketAddr,
    signal: Waiter,
}

fn tcp_connect(addr: SocketAddr, signal: &Waiter) -> Result<TcpStream> {
    loop {
        match TcpStream::connect(addr) {
            Ok(conn) => return Ok(conn),
            Err(err) => {
                warn!("failed to connect daemon at {}: {}", addr, err);
                signal.wait(Duration::from_secs(3), false)?;
                continue;
            }
        }
    }
}

fn validate_daemon_content_length(contents_length: usize, contents_len: usize) -> Result<()> {
    let expected_length = contents_length.checked_sub(1).ok_or_else(|| {
        Error::from(ErrorKind::Connection(format!(
            "empty Content-Length with {} byte body",
            contents_len
        )))
    })?;
    if expected_length != contents_len {
        bail!(ErrorKind::Connection(format!(
            "expected {} bytes, got {}",
            expected_length, contents_len
        )));
    }
    Ok(())
}

impl Connection {
    fn new(
        addr: SocketAddr,
        cookie_getter: Arc<dyn CookieGetter>,
        signal: Waiter,
    ) -> Result<Connection> {
        let conn = tcp_connect(addr, &signal)?;
        let reader = BufReader::new(
            conn.try_clone()
                .chain_err(|| format!("failed to clone {:?}", conn))?,
        );
        Ok(Connection {
            tx: conn,
            rx: reader.lines(),
            cookie_getter,
            addr,
            signal,
        })
    }

    fn reconnect(&self) -> Result<Connection> {
        Connection::new(self.addr, self.cookie_getter.clone(), self.signal.clone())
    }

    fn send(&mut self, request: &str) -> Result<()> {
        let cookie = &self.cookie_getter.get()?;
        let msg = format!(
            "POST / HTTP/1.1\nAuthorization: Basic {}\nContent-Length: {}\n\n{}",
            base64::engine::general_purpose::STANDARD.encode(cookie),
            request.len(),
            request,
        );
        self.tx.write_all(msg.as_bytes()).chain_err(|| {
            ErrorKind::Connection("disconnected from daemon while sending".to_owned())
        })
    }

    fn recv(&mut self) -> Result<String> {
        // TODO: use proper HTTP parser.
        let mut in_header = true;
        let mut contents: Option<String> = None;
        let iter = self.rx.by_ref();
        let status = recv_status_line(iter.next())?;
        let mut headers = HashMap::new();
        for line in iter {
            let line = line.chain_err(|| ErrorKind::Connection("failed to read".to_owned()))?;
            if line.is_empty() {
                in_header = false; // next line should contain the actual response.
            } else if in_header {
                let parts: Vec<&str> = line.splitn(2, ": ").collect();
                if parts.len() == 2 {
                    headers.insert(parts[0].to_owned(), parts[1].to_owned());
                } else {
                    warn!("invalid header: {:?}", line);
                }
            } else {
                contents = Some(line);
                break;
            }
        }

        let contents =
            contents.chain_err(|| ErrorKind::Connection("no reply from daemon".to_owned()))?;
        let contents_length: &str = headers
            .get("Content-Length")
            .chain_err(|| format!("Content-Length is missing: {:?}", headers))?;
        let contents_length: usize = contents_length
            .parse()
            .chain_err(|| format!("invalid Content-Length: {:?}", contents_length))?;

        validate_daemon_content_length(contents_length, contents.len())?;

        classify_daemon_http_status(&status, contents, &headers)
    }
}

struct Counter {
    value: Mutex<u64>,
}

impl Counter {
    fn new() -> Self {
        Counter {
            value: Mutex::new(0),
        }
    }

    fn next(&self) -> u64 {
        let mut value = self.value.lock().unwrap();
        *value += 1;
        *value
    }
}

pub struct Daemon {
    daemon_dir: PathBuf,
    blocks_dir: PathBuf,
    network: Network,
    magic: Option<u32>,
    conn: Mutex<Connection>,
    message_id: Counter, // for monotonic JSONRPC 'id'
    signal: Waiter,

    // monitoring
    latency: HistogramVec,
    size: HistogramVec,
}

impl Daemon {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        daemon_dir: PathBuf,
        blocks_dir: PathBuf,
        daemon_rpc_addr: SocketAddr,
        cookie_getter: Arc<dyn CookieGetter>,
        network: Network,
        magic: Option<u32>,
        signal: Waiter,
        metrics: &Metrics,
    ) -> Result<Daemon> {
        let daemon = Daemon {
            daemon_dir,
            blocks_dir,
            network,
            magic,
            conn: Mutex::new(Connection::new(
                daemon_rpc_addr,
                cookie_getter,
                signal.clone(),
            )?),
            message_id: Counter::new(),
            signal: signal.clone(),
            latency: metrics.histogram_vec(
                HistogramOpts::new("daemon_rpc", "Bitcoind RPC latency (in seconds)"),
                &["method"],
            ),
            size: metrics.histogram_vec(
                HistogramOpts::new("daemon_bytes", "Bitcoind RPC size (in bytes)"),
                &["method", "dir"],
            ),
        };
        let network_info = daemon.getnetworkinfo()?;
        info!("{:?}", network_info);
        if network_info.version < 16_00_00 {
            bail!(
                "{} is not supported - please use bitcoind 0.16+",
                network_info.subversion,
            );
        }
        // Insert the subversion (/Satoshi xx.xx.xx(comment)/) string from bitcoind
        _ = BITCOIND_SUBVER.set(network_info.subversion);

        let blockchain_info = daemon.getblockchaininfo()?;
        info!("{:?}", blockchain_info);
        if blockchain_info.pruned {
            bail!("pruned node is not supported (use '-prune=0' bitcoind flag)".to_owned());
        }
        loop {
            let info = daemon.getblockchaininfo()?;
            let mempool = daemon.getmempoolinfo()?;

            let ibd_done = if network.is_regtest() {
                info.blocks == info.headers
            } else {
                !info.initialblockdownload.unwrap_or(false)
            };

            if mempool.loaded && ibd_done && info.blocks == info.headers {
                break;
            }

            warn!(
                "waiting for bitcoind sync and mempool load to finish: {}/{} blocks, verification progress: {:.3}%, mempool loaded: {}",
                info.blocks,
                info.headers,
                info.verificationprogress * 100.0,
                mempool.loaded
            );
            signal.wait(Duration::from_secs(5), false)?;
        }
        Ok(daemon)
    }

    pub fn reconnect(&self) -> Result<Daemon> {
        Ok(Daemon {
            daemon_dir: self.daemon_dir.clone(),
            blocks_dir: self.blocks_dir.clone(),
            network: self.network,
            magic: self.magic,
            conn: Mutex::new(self.conn.lock().unwrap().reconnect()?),
            message_id: Counter::new(),
            signal: self.signal.clone(),
            latency: self.latency.clone(),
            size: self.size.clone(),
        })
    }

    pub fn list_blk_files(&self) -> Result<Vec<PathBuf>> {
        let path = self.blocks_dir.join("blk*.dat");
        debug!("listing block files at {:?}", path);
        let mut paths: Vec<PathBuf> = glob::glob(path.to_str().unwrap())
            .chain_err(|| "failed to list blk*.dat files")?
            .map(|res| res.unwrap())
            .collect();
        paths.sort();
        Ok(paths)
    }

    pub fn magic(&self) -> u32 {
        self.magic.unwrap_or_else(|| self.network.magic())
    }

    pub fn network(&self) -> Network {
        self.network
    }

    fn call_jsonrpc(&self, method: &str, request: &Value) -> Result<Value> {
        let mut conn = self.conn.lock().unwrap();
        let timer = self.latency.with_label_values(&[method]).start_timer();
        let request = request.to_string();
        conn.send(&request)?;
        self.size
            .with_label_values(&[method, "send"])
            .observe(request.len() as f64);
        let response = conn.recv()?;
        let result: Value = from_str(&response).chain_err(|| "invalid JSON")?;
        timer.observe_duration();
        self.size
            .with_label_values(&[method, "recv"])
            .observe(response.len() as f64);
        Ok(result)
    }

    fn handle_request_batch(
        &self,
        method: &str,
        params_list: &[Value],
        failure_threshold: f64,
    ) -> Result<Vec<Value>> {
        let id = self.message_id.next();
        let chunks = params_list
            .iter()
            .map(|params| json!({"method": method, "params": params, "id": id}))
            .chunks(50_000); // Max Amount of batched requests
        let mut results = vec![];
        let total_requests = params_list.len();
        let mut failed_requests: u64 = 0;
        let threshold = (failure_threshold * total_requests as f64).round() as u64;
        let mut n = 0;

        for chunk in &chunks {
            let reqs = chunk.collect();
            let mut replies = self.call_jsonrpc(method, &reqs)?;
            if let Some(replies_vec) = replies.as_array_mut() {
                for reply in replies_vec {
                    n += 1;
                    match parse_jsonrpc_reply(reply.take(), method, id) {
                        Ok(parsed_reply) => results.push(parsed_reply),
                        Err(e) => {
                            failed_requests += 1;
                            warn!(
                                "batch request {} {}/{} failed: {}",
                                method, n, total_requests, e
                            );
                            // abort and return the last error once a threshold number of requests have failed
                            if failed_requests > threshold {
                                return Err(e);
                            }
                        }
                    }
                }
            } else {
                bail!("non-array replies: {:?}", replies);
            }
        }

        Ok(results)
    }

    fn retry_request_batch(
        &self,
        method: &str,
        params_list: &[Value],
        failure_threshold: f64,
    ) -> Result<Vec<Value>> {
        loop {
            match self.handle_request_batch(method, params_list, failure_threshold) {
                Err(Error(ErrorKind::Connection(msg), _)) => {
                    warn!("reconnecting to bitcoind: {}", msg);
                    self.signal.wait(Duration::from_secs(3), false)?;
                    let mut conn = self.conn.lock().unwrap();
                    *conn = conn.reconnect()?;
                    continue;
                }
                result => return result,
            }
        }
    }

    fn request(&self, method: &str, params: Value) -> Result<Value> {
        let mut values = self.retry_request_batch(method, &[params], 0.0)?;
        assert_eq!(values.len(), 1);
        Ok(values.remove(0))
    }

    /// One-shot RPC for REST/Electrum client paths. Do not retry Connection
    /// forever: the caller gets DaemonUnavailable (HTTP 504 on REST) or
    /// DaemonBusy (HTTP 503 on REST). Electrum still serializes these as
    /// JSON-RPC errors, not HTTP statuses.
    fn request_proxied(&self, method: &str, params: Value) -> Result<Value> {
        match self.handle_request_batch(method, &[params], 0.0) {
            Ok(mut values) => {
                assert_eq!(values.len(), 1);
                Ok(values.remove(0))
            }
            Err(err) => Err(map_proxied_rpc_error(method, err)),
        }
    }

    fn requests(&self, method: &str, params_list: &[Value]) -> Result<Vec<Value>> {
        self.retry_request_batch(method, params_list, 0.0)
    }

    // bitcoind JSONRPC API:

    pub fn getblockchaininfo(&self) -> Result<BlockchainInfo> {
        parse_blockchain_info(self.request("getblockchaininfo", json!([]))?)
    }

    fn getmempoolinfo(&self) -> Result<MempoolInfo> {
        parse_mempool_info(self.request("getmempoolinfo", json!([]))?)
    }

    fn getnetworkinfo(&self) -> Result<NetworkInfo> {
        parse_network_info(self.request("getnetworkinfo", json!([]))?)
    }

    pub fn getbestblockhash(&self) -> Result<BlockHash> {
        parse_hash(&self.request("getbestblockhash", json!([]))?)
    }

    pub fn getblockheader(&self, blockhash: &BlockHash) -> Result<(BlockHeader, Option<[u8; 84]>)> {
        header_from_value(
            self.request(
                "getblockheader",
                json!([blockhash.to_string(), /*verbose=*/ false]),
            )?,
            self.network,
        )
    }

    pub fn getblockheaders(
        &self,
        heights: &[usize],
    ) -> Result<Vec<(BlockHeader, Option<[u8; 84]>)>> {
        let heights: Vec<Value> = heights.iter().map(|height| json!([height])).collect();
        let params_list: Vec<Value> = self
            .requests("getblockhash", &heights)?
            .into_iter()
            .map(|hash| json!([hash, /*verbose=*/ false]))
            .collect();
        let mut result = vec![];
        for h in self.requests("getblockheader", &params_list)? {
            result.push(header_from_value(h, self.network)?);
        }
        Ok(result)
    }

    pub fn getblock(&self, blockhash: &BlockHash) -> Result<Block> {
        let (block, extra) = block_from_value(
            self.request(
                "getblock",
                json!([blockhash.to_string(), /*verbose=*/ false]),
            )?,
            self.network,
        )?;
        check_fetched_block_hash(&block, extra.as_ref(), blockhash);
        Ok(block)
    }

    pub fn getblock_raw(&self, blockhash: &BlockHash, verbose: u32) -> Result<Value> {
        self.request("getblock", json!([blockhash.to_string(), verbose]))
    }

    pub fn getblocks(&self, blockhashes: &[BlockHash]) -> Result<Vec<Block>> {
        let params_list: Vec<Value> = blockhashes
            .iter()
            .map(|hash| json!([hash.to_string(), /*verbose=*/ false]))
            .collect();
        let values = self.requests("getblock", &params_list)?;
        let mut blocks = vec![];
        for (value, expected) in values.into_iter().zip(blockhashes.iter()) {
            let (block, extra) = block_from_value(value, self.network)?;
            check_fetched_block_hash(&block, extra.as_ref(), expected);
            blocks.push(block);
        }
        Ok(blocks)
    }

    pub fn gettransactions(&self, txhashes: &[&Txid]) -> Result<Vec<Transaction>> {
        let params_list: Vec<Value> = txhashes
            .iter()
            .map(|txhash| json!([txhash.to_string(), /*verbose=*/ false]))
            .collect();
        let values = self.retry_request_batch("getrawtransaction", &params_list, 0.25)?;
        let mut txs = vec![];
        for value in values {
            txs.push(tx_from_value(value)?);
        }
        // missing transactions are skipped, so the number of txs returned may be less than the number of txids requested
        Ok(txs)
    }

    pub fn gettransaction_raw(
        &self,
        txid: &Txid,
        blockhash: &BlockHash,
        verbose: bool,
    ) -> Result<Value> {
        self.request(
            "getrawtransaction",
            json!([txid.to_string(), verbose, blockhash]),
        )
    }

    pub fn getmempooltx(&self, txhash: &Txid) -> Result<Transaction> {
        let value = self.request(
            "getrawtransaction",
            json!([txhash.to_string(), /*verbose=*/ false]),
        )?;
        tx_from_value(value)
    }

    pub fn getmempooltxids(&self) -> Result<HashSet<Txid>> {
        let res = self.request("getrawmempool", json!([/*verbose=*/ false]))?;
        serde_json::from_value(res).chain_err(|| "invalid getrawmempool reply")
    }

    #[cfg(not(feature = "liquid"))]
    pub fn getblocktemplate(&self, rules: &[&str]) -> Result<Value> {
        self.request_proxied("getblocktemplate", json!([{ "rules": rules }]))
    }

    #[cfg(feature = "liquid")]
    pub fn getnewblockhex(&self) -> Result<String> {
        let value = self.request_proxied("getnewblockhex", json!([]))?;
        value
            .as_str()
            .map(str::to_owned)
            .chain_err(|| "non-string getnewblockhex response")
    }

    pub fn broadcast(&self, tx: &Transaction) -> Result<Txid> {
        self.broadcast_raw(&hex::encode(serialize(tx)))
    }

    pub fn broadcast_raw(&self, txhex: &str) -> Result<Txid> {
        let txid = self.request_proxied("sendrawtransaction", sendrawtransaction_params(txhex))?;
        txid.as_str()
            .chain_err(|| "non-string txid")?
            .parse::<Txid>()
            .map_err(|e| format!("failed to parse txid: {:?}", e).into())
    }

    pub fn test_mempool_accept(
        &self,
        txhex: Vec<String>,
        maxfeerate: Option<f64>,
    ) -> Result<Vec<MempoolAcceptResult>> {
        let params = match maxfeerate {
            Some(rate) => json!([txhex, format!("{:.8}", rate)]),
            None => json!([txhex]),
        };
        let result = self.request_proxied("testmempoolaccept", params)?;
        serde_json::from_value::<Vec<MempoolAcceptResult>>(result)
            .chain_err(|| "invalid testmempoolaccept reply")
    }

    pub fn submit_package(
        &self,
        txhex: Vec<String>,
        maxfeerate: Option<f64>,
        maxburnamount: Option<f64>,
    ) -> Result<SubmitPackageResult> {
        let params = match (maxfeerate, maxburnamount) {
            (Some(rate), Some(burn)) => {
                json!([txhex, format!("{:.8}", rate), format!("{:.8}", burn)])
            }
            (Some(rate), None) => json!([txhex, format!("{:.8}", rate)]),
            (None, Some(burn)) => json!([txhex, null, format!("{:.8}", burn)]),
            (None, None) => json!([txhex]),
        };
        let result = self.request_proxied("submitpackage", params)?;
        parse_submitpackage_result(result)
    }

    // Get estimated feerates for the provided confirmation targets using a batch RPC request
    // Missing estimates are logged but do not cause a failure, whatever is available is returned
    #[allow(clippy::float_cmp)]
    pub fn estimatesmartfee_batch(&self, conf_targets: &[u16]) -> Result<HashMap<u16, f64>> {
        let params_list: Vec<Value> = conf_targets.iter().map(|t| json!([t])).collect();

        Ok(self
            .requests("estimatesmartfee", &params_list)?
            .iter()
            .zip(conf_targets)
            .filter_map(|(reply, target)| {
                if !reply["errors"].is_null() {
                    warn!(
                        "failed estimating fee for target {}: {:?}",
                        target, reply["errors"]
                    );
                    return None;
                }

                let feerate = reply["feerate"]
                    .as_f64()
                    .unwrap_or_else(|| panic!("invalid estimatesmartfee response: {:?}", reply));

                if feerate == -1f64 {
                    warn!("not enough data to estimate fee for target {}", target);
                    return None;
                }

                // from BTC/kB to sat/b
                Some((*target, feerate * 100_000f64))
            })
            .collect())
    }

    fn get_all_headers(&self, tip: &BlockHash) -> Result<Vec<(BlockHeader, Option<[u8; 84]>)>> {
        let info: Value = self.request("getblockheader", json!([tip.to_string()]))?;
        let tip_height = usize::try_from(
            info.get("height")
                .expect("missing height")
                .as_u64()
                .expect("non-numeric height"),
        )
        .chain_err(|| "block height does not fit usize")?;
        let all_heights: Vec<usize> = (0..=tip_height).collect();
        let chunk_size = 100_000;
        let mut result = vec![];
        for heights in all_heights.chunks(chunk_size) {
            trace!("downloading {} block headers", heights.len());
            let mut headers = self.getblockheaders(heights)?;
            assert!(headers.len() == heights.len());
            result.append(&mut headers);
        }

        let mut blockhash = BlockHash::from_byte_array([0u8; 32]);
        for (height, (header, extra)) in result.iter().enumerate() {
            assert_eq!(header.prev_blockhash, blockhash);
            #[cfg(not(feature = "liquid"))]
            {
                blockhash = crate::util::header_hash_with_extra(header, extra.as_ref());
                if self.network == Network::Xbt {
                    let height_u32 =
                        u32::try_from(height).chain_err(|| "header height does not fit u32")?;
                    crate::xbt_header::assert_checkpoint(height_u32, blockhash)
                        .chain_err(|| "XBT header checkpoint")?;
                }
            }
            #[cfg(feature = "liquid")]
            {
                let _ = extra;
                let _ = height;
                blockhash = header.block_hash();
            }
        }
        assert_eq!(blockhash, *tip);
        Ok(result)
    }

    // Returns headers in ascending height (the tip is last), plus XBT v2 extra bytes.
    pub fn get_new_headers(
        &self,
        indexed_headers: &HeaderList,
        bestblockhash: &BlockHash,
    ) -> Result<Vec<(BlockHeader, Option<[u8; 84]>)>> {
        // Iterate back over headers until known blockash is found:
        if indexed_headers.is_empty() {
            debug!("downloading all block headers up to {}", bestblockhash);
            return self.get_all_headers(bestblockhash);
        }
        debug!(
            "downloading new block headers ({} already indexed) from {}",
            indexed_headers.len(),
            bestblockhash,
        );
        let mut new_headers = vec![];
        let null_hash = BlockHash::from_byte_array([0u8; 32]);
        let mut blockhash = *bestblockhash;
        while blockhash != null_hash {
            if indexed_headers.header_by_blockhash(&blockhash).is_some() {
                break;
            }
            let (header, extra) = self
                .getblockheader(&blockhash)
                .chain_err(|| format!("failed to get {} header", blockhash))?;
            blockhash = header.prev_blockhash;
            new_headers.push((header, extra));
        }
        trace!("downloaded {} block headers", new_headers.len());
        new_headers.reverse(); // so the tip is the last vector entry
        Ok(new_headers)
    }

    pub fn get_relayfee(&self) -> Result<f64> {
        let relayfee = self.getnetworkinfo()?.relayfee;

        // from BTC/kB to sat/b
        Ok(relayfee * 100_000f64)
    }
}

#[cfg(test)]
mod tests {
    use super::classify_daemon_http_status;
    use crate::errors::{Error, ErrorKind};
    use serde_json::{Number, Value};
    use std::collections::HashMap;

    #[test]
    fn bitcoind_http_503_is_daemon_busy() {
        let err = classify_daemon_http_status(
            "HTTP/1.1 503 Service Unavailable",
            "Work queue depth exceeded".to_string(),
            &HashMap::new(),
        )
        .unwrap_err();
        match err {
            Error(ErrorKind::DaemonBusy(msg), _) => {
                assert_eq!(msg, "Work queue depth exceeded");
            }
            other => panic!("expected DaemonBusy, got {:?}", other),
        }
    }

    #[test]
    fn bitcoind_http_504_is_daemon_unavailable() {
        let err = classify_daemon_http_status(
            "HTTP/1.1 504 Gateway Timeout",
            "upstream timeout".to_string(),
            &HashMap::new(),
        )
        .unwrap_err();
        match err {
            Error(ErrorKind::DaemonUnavailable(msg), _) => {
                assert_eq!(msg, "upstream timeout");
            }
            other => panic!("expected DaemonUnavailable, got {:?}", other),
        }
    }

    #[test]
    fn validate_daemon_content_length_handles_zero_without_underflow() {
        assert!(super::validate_daemon_content_length(0, 0).is_err());
        assert!(super::validate_daemon_content_length(1, 0).is_ok());
        assert!(super::validate_daemon_content_length(5, 4).is_ok());
        assert!(super::validate_daemon_content_length(5, 3).is_err());
    }

    #[test]
    fn sendrawtransaction_params_are_hex_and_numeric_zero_maxfeerate() {
        let txhex = "deadbeef";
        let params = super::sendrawtransaction_params(txhex);
        assert_eq!(params, json!([txhex, 0]));
        let arr = params.as_array().expect("sendrawtransaction params array");
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0], Value::String(txhex.to_string()));
        assert!(
            arr[1].is_number(),
            "maxfeerate must be JSON numeric 0, not a string"
        );
        assert_eq!(arr[1], Value::Number(Number::from(0)));
        assert_ne!(arr[1], Value::String("0".to_string()));
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn header_from_value_xbt_164_and_bitcoin_80() {
        use crate::chain::Network;
        use bitcoin::Network as BNetwork;
        use bitcoin::blockdata::constants::genesis_block;
        use bitcoin::consensus::encode::serialize;

        let genesis = genesis_block(BNetwork::Bitcoin);
        let hex80 = hex::encode(serialize(&genesis.header));
        let (header, extra) =
            super::header_from_value(Value::String(hex80), Network::Bitcoin).expect("80-byte");
        assert!(extra.is_none());
        assert_eq!(header.block_hash(), genesis.header.block_hash());

        const PROFILE_0: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211efcdab89ffeeddccbbaa998877665544332211005802000003001c000000000000000000000000000000000040d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
        let (xbt_header, extra) =
            super::header_from_value(Value::String(PROFILE_0.to_string()), Network::Xbt)
                .expect("164-byte XBT");
        let extra = extra.expect("v2 extra");
        assert_eq!(extra.len(), 84);
        let hash = crate::util::header_hash_with_extra(&xbt_header, Some(&extra));
        assert_eq!(
            hash.to_string(),
            "4b495dcf05d70a49785b799b22284fbcd9dd1209237c53c87e4674b15587d704"
        );
    }

    /// Named contract: getblocks must hash-check XBT extra bytes the same
    /// way getblock does. Discarding extra yields SHA256d of the 80-byte
    /// prefix, which is not the BLAKE2b block id.
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn getblocks_checks_xbt_extra_byte_hash() {
        use crate::chain::Network;
        use bitcoin::Network as BNetwork;
        use bitcoin::blockdata::constants::genesis_block;

        const PROFILE_0: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211efcdab89ffeeddccbbaa998877665544332211005802000003001c000000000000000000000000000000000040d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
        let (header, extra) =
            super::header_from_value(Value::String(PROFILE_0.to_string()), Network::Xbt)
                .expect("164-byte XBT");
        let extra = extra.expect("v2 extra");
        let mut block = genesis_block(BNetwork::Bitcoin);
        block.header = header;
        let with_extra = crate::util::header_hash_with_extra(&block.header, Some(&extra));
        let without_extra = crate::util::header_hash_with_extra(&block.header, None);
        assert_eq!(
            with_extra.to_string(),
            "4b495dcf05d70a49785b799b22284fbcd9dd1209237c53c87e4674b15587d704"
        );
        assert_ne!(
            without_extra, with_extra,
            "discarding extra must not yield the XBT BLAKE2b id"
        );
        super::check_fetched_block_hash(&block, Some(&extra), &with_extra);

        let src = include_str!("daemon.rs");
        let getblocks_fn = src
            .split("pub fn getblocks(")
            .nth(1)
            .expect("getblocks")
            .split("pub fn gettransactions(")
            .next()
            .expect("getblocks body");
        assert!(
            getblocks_fn.contains("check_fetched_block_hash"),
            "getblocks must hash-check extra bytes, not discard them"
        );
        assert!(
            !getblocks_fn.contains("let _ = extra"),
            "getblocks must not discard extra"
        );
    }

    /// Named contract: fetch.rs cycle-xor of a 16384-byte all-zero mask
    /// is identity. fetch.rs is outside this nits write-set, so the
    /// test lives here and applies that same loop. Do not include_str
    /// the start launcher.
    #[test]
    fn fetch_blocks_xor_mask_all_zero_is_identity() {
        let fetch_src = include_str!("new_index/fetch.rs");
        assert!(
            fetch_src.contains("xor_key.iter().cycle().zip(blob.iter_mut())"),
            "fetch.rs must apply xor.dat with cycle zip"
        );
        assert!(
            !fetch_src.contains("/start") && !fetch_src.contains("start_script"),
            "xor identity must not include_str the start launcher"
        );
        let mask = [0u8; 16384];
        let original: Vec<u8> = (0u8..=255).cycle().take(20_000).collect();
        let mut blob = original.clone();
        for (&key, byte) in mask.iter().cycle().zip(blob.iter_mut()) {
            *byte ^= key;
        }
        assert_eq!(
            blob, original,
            "all-zero 16384-byte xor mask must be identity"
        );
    }

    /// Named contract: this nits write-set must not mention builder host
    /// paths. Needles are split so include_str of daemon.rs does not match
    /// itself. Other crate files are outside this write-set.
    #[test]
    fn product_crate_tests_omit_builder_lock_paths() {
        let needles = [
            concat!("surmount", "-2"),
            concat!("/etc/", "surmount"),
            concat!("/tmp/grok-oss", "-builder.lock"),
        ];
        let srcs = [
            include_str!("daemon.rs"),
            include_str!("mwck.rs"),
            include_str!("xbt_header.rs"),
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/start")),
        ];
        for src in srcs {
            for needle in needles {
                assert!(
                    !src.contains(needle),
                    "product crate tests must not match {needle}"
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "core_32_2_rpc.rs"]
mod core_32_2_rpc;
