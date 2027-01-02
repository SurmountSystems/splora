use crate::auth::{Allowlist, AuthError};
#[cfg(feature = "liquid")]
use crate::chain::address;
use crate::chain::{
    BlockHash, Network, OutPoint, Script, Transaction, TxIn, TxOut, Txid, TxidCompat,
};
use crate::config::{BITCOIND_SUBVER, Config, VERSION_STRING};
use crate::errors;
use crate::http_types::{
    CollectRequestBodyError, HttpRequest, HttpResponse, collect_request_body_with_timeout,
    empty_body, full_body, http1_builder_with_header_read_timeout, payload_too_large_response,
};
use crate::metrics::Metrics;
use crate::mwck::{ClientState, MwckHub};
use crate::new_index::{Query, SpendingInput, Utxo, compute_script_hash};
use crate::util::{
    BlockHeaderMeta, BlockId, FullHash, HeaderEntry, IsProvablyUnspendable, ScriptToAddr,
    ScriptToAsm, SegwitDetection, TransactionStatus, create_socket, electrum_merkle,
    extract_tx_prevouts, full_hash, get_innerscripts, get_tx_fee, has_prevout, is_coinbase,
    transaction_sigop_count,
};

mod lightning;
mod mining;
mod prices;
mod rbf;
mod statistics;

#[cfg(not(feature = "liquid"))]
use bitcoin::consensus::encode;
#[cfg(not(feature = "liquid"))]
use bitcoin::merkle_tree::MerkleBlock;

#[cfg(feature = "liquid")]
use std::str::FromStr;

use bitcoin::blockdata::opcodes;
#[cfg(not(feature = "liquid"))]
use bitcoin::hashes::Hash;
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use hex::{self, FromHexError};
use hyper::service::service_fn;
use hyper::{
    Method, Response, StatusCode,
    header::{self, HeaderValue},
};
use hyper_util::rt::TokioIo;
use prometheus::{HistogramOpts, HistogramTimer, HistogramVec};
use rayon::iter::ParallelIterator;
use tokio::net::{TcpListener, UnixListener};
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tokio::sync::watch;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::Role;

use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{cmp, fs};
#[cfg(feature = "liquid")]
use {
    crate::elements::{AssetMeta, AssetSorting, IssuanceValue, peg::PegoutValue},
    elements::{
        AssetId,
        confidential::{Asset, Nonce, Value},
        encode,
    },
};

use serde::Serialize;
use serde_json;
use std::collections::HashMap;
use std::num::ParseIntError;
use std::os::unix::fs::FileTypeExt;
use std::sync::Arc;
use std::thread;
use url::form_urlencoded;

const ADDRESS_SEARCH_LIMIT: usize = 10;
// Limit to 300 addresses
const MULTI_ADDRESS_LIMIT: usize = 300;

#[cfg(feature = "liquid")]
const ASSETS_PER_PAGE: usize = 25;
#[cfg(feature = "liquid")]
const ASSETS_MAX_PER_PAGE: usize = 100;
#[cfg(feature = "liquid")]
const ASSETS_SEARCH_DEFAULT_LIMIT: usize = 15;
#[cfg(feature = "liquid")]
const ASSETS_SEARCH_MAX_LIMIT: usize = 100;
#[cfg(feature = "liquid")]
const ASSETS_SEARCH_MAX_QUERY_LEN: usize = 64;

const TTL_LONG: u32 = 157_784_630; // ttl for static resources (5 years)
const TTL_SHORT: u32 = 10; // ttl for volatie resources
const TTL_MEMPOOL_RECENT: u32 = 5; // ttl for GET /mempool/recent
const CONF_FINAL: usize = 10; // reorgs deeper than this are considered unlikely

const REQUEST_BODY_TIMEOUT: Duration = Duration::from_secs(30);
const NIP98_WINDOW_SECS: u64 = 60;
const WS_ALLOWLIST_POLL: Duration = Duration::from_secs(2);
/// HTTP/1 header-read timeout (Blockstream new-index ~10s). hyper 1
/// `http1::Builder::header_read_timeout` plus `TokioTimer`. Closes a client
/// that never finishes the request line and headers. Body collection still
/// uses `REQUEST_BODY_TIMEOUT`. Without a Timer, hyper 1 panics if this is set.
/// Default with a timer is 30 seconds. This crate sets 10 seconds.
const HTTP1_HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

// internal api prefix
const INTERNAL_PREFIX: &str = "internal";

#[derive(Serialize, Deserialize)]
struct BlockValue {
    id: String,
    height: u32,
    version: u32,
    timestamp: u32,
    tx_count: u32,
    size: u32,
    weight: u32,
    merkle_root: String,
    previousblockhash: Option<String>,
    mediantime: u32,

    #[cfg(not(feature = "liquid"))]
    nonce: u32,
    #[cfg(not(feature = "liquid"))]
    bits: u32,
    #[cfg(not(feature = "liquid"))]
    difficulty: f64,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    ext: Option<serde_json::Value>,
}

impl BlockValue {
    #[cfg_attr(feature = "liquid", allow(unused_variables))]
    fn new(blockhm: BlockHeaderMeta) -> Self {
        let header = blockhm.header_entry.header();

        #[cfg(not(feature = "liquid"))]
        let version = header.version.to_consensus() as u32;
        #[cfg(feature = "liquid")]
        let version = header.version;

        BlockValue {
            id: blockhm.header_entry.hash().to_string(),
            height: blockhm.header_entry.height() as u32,
            version,
            timestamp: header.time,
            tx_count: blockhm.meta.tx_count,
            size: blockhm.meta.size,
            weight: blockhm.meta.weight,
            merkle_root: header.merkle_root.to_string(),
            previousblockhash: if header.prev_blockhash != BlockHash::from_byte_array([0u8; 32]) {
                Some(header.prev_blockhash.to_string())
            } else {
                None
            },
            mediantime: blockhm.mtp,

            #[cfg(not(feature = "liquid"))]
            bits: header.bits.to_consensus(),
            #[cfg(not(feature = "liquid"))]
            nonce: header.nonce,
            #[cfg(not(feature = "liquid"))]
            difficulty: difficulty_new(header),

            #[cfg(feature = "liquid")]
            ext: Some(json!(header.ext)),
        }
    }
}

/// Hex for `GET /block/:hash/header`. XBT v2 must be 164 wire bytes, not the 80-byte prefix.
fn rest_block_header_hex(entry: &HeaderEntry) -> String {
    hex::encode(entry.wire_bytes())
}

#[cfg(not(feature = "liquid"))]
fn rest_merkleblock_lookup_hash(entry: &HeaderEntry, merkleblock: &MerkleBlock) -> BlockHash {
    let _ = merkleblock;
    *entry.hash()
}

#[cfg(not(feature = "liquid"))]
fn rest_merkleblock_proof_hex(entry: &HeaderEntry, merkleblock: &MerkleBlock) -> String {
    let serialized = encode::serialize(merkleblock);
    // rust-bitcoin MerkleBlock always encodes an 80-byte header first.
    let rest = serialized.get(80..).unwrap_or(&[]);
    let mut out = entry.wire_bytes();
    out.extend_from_slice(rest);
    hex::encode(out)
}

#[cfg(feature = "liquid")]
#[derive(Serialize)]
struct AssetRegistrySearchResult {
    asset_id: AssetId,
    name: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    ticker: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    domain: Option<String>,
}

#[cfg(feature = "liquid")]
impl AssetRegistrySearchResult {
    fn new(asset_id: &AssetId, meta: &AssetMeta) -> Self {
        let domain = meta.domain().map(String::from);
        Self {
            asset_id: *asset_id,
            name: meta.name.clone(),
            ticker: meta.ticker.clone(),
            domain,
        }
    }
}

/// Calculate the difficulty of a BlockHeader
/// using Bitcoin Core code ported to Rust.
///
/// https://github.com/bitcoin/bitcoin/blob/v25.0/src/rpc/blockchain.cpp#L75-L97
#[cfg_attr(feature = "liquid", allow(dead_code))]
fn difficulty_new(bh: &bitcoin::block::Header) -> f64 {
    let mut n_shift = (bh.bits.to_consensus() >> 24) & 0xff;
    let mut d_diff = (0x0000ffff as f64) / ((bh.bits.to_consensus() & 0x00ffffff) as f64);

    while n_shift < 29 {
        d_diff *= 256.0;
        n_shift += 1;
    }
    while n_shift > 29 {
        d_diff /= 256.0;
        n_shift -= 1;
    }

    d_diff
}

#[derive(Serialize, Deserialize)]
struct TransactionValue {
    txid: Txid,
    version: u32,
    locktime: u32,
    vin: Vec<TxInValue>,
    vout: Vec<TxOutValue>,
    size: u32,
    weight: u32,
    sigops: u32,
    fee: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<TransactionStatus>,
}

impl TransactionValue {
    fn new(
        tx: Transaction,
        blockid: Option<BlockId>,
        txos: &HashMap<OutPoint, TxOut>,
        config: &Config,
    ) -> Result<Self, errors::Error> {
        let prevouts = extract_tx_prevouts(&tx, txos)?;
        let sigops = transaction_sigop_count(&tx, &prevouts)
            .map_err(|_| errors::Error::from("Couldn't count sigops"))? as u32;

        let vins: Vec<TxInValue> = tx
            .input
            .iter()
            .enumerate()
            .map(|(index, txin)| {
                TxInValue::new(txin, prevouts.get(&(index as u32)).cloned(), config)
            })
            .collect();
        let vouts: Vec<TxOutValue> = tx
            .output
            .iter()
            .map(|txout| TxOutValue::new(txout, config))
            .collect();

        let fee = get_tx_fee(&tx, &prevouts, config.network_type);

        #[cfg(not(feature = "liquid"))]
        let size = tx.total_size() as u32;
        #[cfg(feature = "liquid")]
        let size = tx.size() as u32;

        #[cfg(not(feature = "liquid"))]
        let weight = tx.weight().to_wu() as u32;
        #[cfg(feature = "liquid")]
        let weight = tx.weight() as u32;

        #[cfg(not(feature = "liquid"))]
        let version = tx.version.0 as u32;
        #[cfg(feature = "liquid")]
        let version = tx.version;

        #[allow(clippy::unnecessary_cast)]
        Ok(TransactionValue {
            txid: tx.get_txid(),
            version,
            locktime: tx.lock_time.to_consensus_u32(),
            vin: vins,
            vout: vouts,
            size,
            weight,
            sigops,
            fee,
            status: Some(TransactionStatus::from(blockid)),
        })
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct TxInValue {
    txid: Txid,
    vout: u32,
    prevout: Option<TxOutValue>,
    scriptsig: Script,
    scriptsig_asm: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    witness: Option<Vec<String>>,
    is_coinbase: bool,
    sequence: u32,

    #[serde(skip_serializing_if = "Option::is_none")]
    inner_redeemscript_asm: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inner_witnessscript_asm: Option<String>,

    #[cfg(feature = "liquid")]
    is_pegin: bool,
    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    issuance: Option<IssuanceValue>,
}

impl TxInValue {
    fn new(txin: &TxIn, prevout: Option<&TxOut>, config: &Config) -> Self {
        let witness = &txin.witness;
        #[cfg(feature = "liquid")]
        let witness = &witness.script_witness;

        let witness = if !witness.is_empty() {
            Some(witness.iter().map(hex::encode).collect())
        } else {
            None
        };

        let is_coinbase = is_coinbase(txin);

        let innerscripts = prevout.map(|prevout| get_innerscripts(txin, prevout));

        TxInValue {
            txid: txin.previous_output.txid,
            vout: txin.previous_output.vout,
            prevout: prevout.map(|prevout| TxOutValue::new(prevout, config)),
            scriptsig_asm: txin.script_sig.to_asm(),
            witness,

            inner_redeemscript_asm: innerscripts
                .as_ref()
                .and_then(|i| i.redeem_script.as_ref())
                .map(ScriptToAsm::to_asm),
            inner_witnessscript_asm: innerscripts
                .as_ref()
                .and_then(|i| i.witness_script.as_ref())
                .map(ScriptToAsm::to_asm),

            is_coinbase,
            sequence: txin.sequence.to_consensus_u32(),
            #[cfg(feature = "liquid")]
            is_pegin: txin.is_pegin,
            #[cfg(feature = "liquid")]
            issuance: if txin.has_issuance() {
                Some(IssuanceValue::from(txin))
            } else {
                None
            },

            scriptsig: txin.script_sig.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct TxOutValue {
    scriptpubkey: Script,
    scriptpubkey_asm: String,
    scriptpubkey_type: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    scriptpubkey_address: Option<String>,

    #[cfg(not(feature = "liquid"))]
    value: u64,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<u64>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    valuecommitment: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    asset: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    assetcommitment: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pegout: Option<PegoutValue>,
}

impl TxOutValue {
    fn new(txout: &TxOut, config: &Config) -> Self {
        #[cfg(not(feature = "liquid"))]
        let value = txout.value.to_sat();

        #[cfg(feature = "liquid")]
        let value = txout.value.explicit();
        #[cfg(feature = "liquid")]
        let valuecommitment = match txout.value {
            Value::Confidential(..) => Some(hex::encode(encode::serialize(&txout.value))),
            _ => None,
        };

        #[cfg(feature = "liquid")]
        let asset = match txout.asset {
            Asset::Explicit(value) => Some(value.to_string()),
            _ => None,
        };
        #[cfg(feature = "liquid")]
        let assetcommitment = match txout.asset {
            Asset::Confidential(..) => Some(hex::encode(encode::serialize(&txout.asset))),
            _ => None,
        };

        #[cfg(not(feature = "liquid"))]
        let is_fee = false;
        #[cfg(feature = "liquid")]
        let is_fee = txout.is_fee();

        let script = &txout.script_pubkey;
        let script_asm = script.to_asm();
        let script_addr = script.to_address_str(config.network_type);

        // TODO should the following something to put inside rust-elements lib?
        let script_type = if is_fee {
            "fee"
        } else if script.is_empty() {
            "empty"
        } else if script.is_provably_unspendable_() {
            "op_return"
        } else if script.is_p2pk() {
            "p2pk"
        } else if script.is_p2pkh() {
            "p2pkh"
        } else if script.is_p2sh() {
            "p2sh"
        } else if script.segwit_is_p2wpkh() {
            "v0_p2wpkh"
        } else if script.segwit_is_p2wsh() {
            "v0_p2wsh"
        } else if script.segwit_is_p2tr() {
            "v1_p2tr"
        } else if is_anchor(script) {
            "anchor"
        } else if is_bare_multisig(script) {
            "multisig"
        } else {
            "unknown"
        };

        #[cfg(feature = "liquid")]
        let pegout = PegoutValue::from_txout(txout, config.network_type, config.parent_network);

        TxOutValue {
            scriptpubkey: script.clone(),
            scriptpubkey_asm: script_asm,
            scriptpubkey_address: script_addr,
            scriptpubkey_type: script_type.to_string(),
            value,
            #[cfg(feature = "liquid")]
            valuecommitment,
            #[cfg(feature = "liquid")]
            asset,
            #[cfg(feature = "liquid")]
            assetcommitment,
            #[cfg(feature = "liquid")]
            pegout,
        }
    }
}
fn is_bare_multisig(script: &Script) -> bool {
    let len = script.len();
    let bytes = script.as_bytes();
    // 1-of-1 multisig is 37 bytes
    // Max is 15 pubkeys
    // Min is 1
    // First byte must be <= the second to last (4-of-2 makes no sense)
    // We won't check the pubkeys, just assume anything with the form
    //   OP_M ... OP_N OP_CHECKMULTISIG
    // is bare multisig
    len >= 37
        && bytes[len - 1] == opcodes::all::OP_CHECKMULTISIG.to_u8()
        && bytes[len - 2] >= opcodes::all::OP_PUSHNUM_1.to_u8()
        && bytes[len - 2] <= opcodes::all::OP_PUSHNUM_15.to_u8()
        && bytes[0] >= opcodes::all::OP_PUSHNUM_1.to_u8()
        && bytes[0] <= bytes[len - 2]
}

fn is_anchor(script: &Script) -> bool {
    let bytes = script.as_bytes();
    let len = bytes.len();
    len == 4
        && bytes[0] == opcodes::all::OP_PUSHNUM_1.to_u8()
        && bytes[1] == opcodes::all::OP_PUSHBYTES_2.to_u8()
        && bytes[2] == 0x4e
        && bytes[3] == 0x73
}

#[derive(Serialize)]
struct UtxoValue {
    txid: Txid,
    vout: u32,
    status: TransactionStatus,

    #[cfg(not(feature = "liquid"))]
    value: u64,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<u64>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    valuecommitment: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    asset: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    assetcommitment: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    nonce: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Option::is_none")]
    noncecommitment: Option<String>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Vec::is_empty", with = "crate::util::serde_hex")]
    surjection_proof: Vec<u8>,

    #[cfg(feature = "liquid")]
    #[serde(skip_serializing_if = "Vec::is_empty", with = "crate::util::serde_hex")]
    range_proof: Vec<u8>,
}
impl From<Utxo> for UtxoValue {
    fn from(utxo: Utxo) -> Self {
        UtxoValue {
            txid: utxo.txid,
            vout: utxo.vout,
            status: TransactionStatus::from(utxo.confirmed),

            #[cfg(not(feature = "liquid"))]
            value: utxo.value,

            #[cfg(feature = "liquid")]
            value: match utxo.value {
                Value::Explicit(value) => Some(value),
                _ => None,
            },
            #[cfg(feature = "liquid")]
            valuecommitment: match utxo.value {
                Value::Confidential(..) => Some(hex::encode(encode::serialize(&utxo.value))),
                _ => None,
            },
            #[cfg(feature = "liquid")]
            asset: match utxo.asset {
                Asset::Explicit(asset) => Some(asset.to_string()),
                _ => None,
            },
            #[cfg(feature = "liquid")]
            assetcommitment: match utxo.asset {
                Asset::Confidential(..) => Some(hex::encode(encode::serialize(&utxo.asset))),
                _ => None,
            },
            #[cfg(feature = "liquid")]
            nonce: match utxo.nonce {
                Nonce::Explicit(nonce) => Some(hex::encode(nonce)),
                _ => None,
            },
            #[cfg(feature = "liquid")]
            noncecommitment: match utxo.nonce {
                Nonce::Confidential(..) => Some(hex::encode(encode::serialize(&utxo.nonce))),
                _ => None,
            },
            #[cfg(feature = "liquid")]
            surjection_proof: utxo.witness.surjection_proof.to_vec(),
            #[cfg(feature = "liquid")]
            range_proof: utxo.witness.rangeproof.to_vec(),
        }
    }
}

#[derive(Serialize, Default)]
struct SpendingValue {
    spent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    txid: Option<Txid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vin: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<TransactionStatus>,
}
impl From<SpendingInput> for SpendingValue {
    fn from(spend: SpendingInput) -> Self {
        SpendingValue {
            spent: true,
            txid: Some(spend.txid),
            vin: Some(spend.vin),
            status: Some(TransactionStatus::from(spend.confirmed)),
        }
    }
}

fn ttl_for_heights(best_height: usize, height: Option<usize>) -> u32 {
    height.map_or(TTL_SHORT, |height| {
        if best_height.saturating_sub(height) >= CONF_FINAL {
            TTL_LONG
        } else {
            TTL_SHORT
        }
    })
}

fn ttl_by_depth(height: Option<usize>, query: &Query) -> u32 {
    ttl_for_heights(query.chain().best_height(), height)
}

#[cfg(feature = "liquid")]
fn liquid_decimal_supply_scale(precision: u8) -> Result<u32, HttpError> {
    10u32
        .checked_pow(u32::from(precision))
        .ok_or_else(|| HttpError::from("Asset precision is too large".to_string()))
}

enum TxidLocation {
    Mempool,
    Chain(u32), // contains height
    None,
}

#[inline]
fn find_txid(
    txid: &Txid,
    mempool: &crate::new_index::Mempool,
    chain: &crate::new_index::ChainQuery,
) -> TxidLocation {
    if mempool.lookup_txn(txid).is_some() {
        TxidLocation::Mempool
    } else if let Some(block) = chain.tx_confirming_block(txid) {
        TxidLocation::Chain(block.height as u32)
    } else {
        TxidLocation::None
    }
}

#[inline]
fn confirmed_after_txid<'a>(
    after_txid_location: &TxidLocation,
    after_txid: Option<&'a Txid>,
) -> Option<&'a Txid> {
    match after_txid_location {
        // A mempool cursor never exists in chain history, so always
        // start from the newest confirmed tx when crossing the boundary.
        TxidLocation::Mempool | TxidLocation::None => None,
        TxidLocation::Chain(_) => after_txid,
    }
}

/// Parse `max_txs` and clamp it to the existing REST knob used as both default
/// and ceiling. Missing or unparsable query values use `cap`. This is not a
/// hard `MAX_HISTORY_TXS = 100`.
fn clamp_query_max_txs(query_params: &HashMap<String, String>, cap: usize) -> usize {
    cmp::min(
        cap,
        query_params
            .get("max_txs")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(cap),
    )
}

/// Prepare transactions to be serialized in a JSON response
///
/// Any transactions with missing prevouts will be filtered out of the response, rather than returned with incorrect data.
fn prepare_txs(
    txs: Vec<(Transaction, Option<BlockId>)>,
    query: &Query,
    config: &Config,
) -> Vec<TransactionValue> {
    let outpoints = txs
        .iter()
        .flat_map(|(tx, _)| {
            tx.input
                .iter()
                .filter(|txin| has_prevout(txin))
                .map(|txin| txin.previous_output)
        })
        .collect();

    let prevouts = query.lookup_txos(&outpoints);

    txs.into_iter()
        .filter_map(|(tx, blockid)| TransactionValue::new(tx, blockid, &prevouts, config).ok())
        .collect()
}

/// Serialize confirmed or mempool txs for MWCK notify.
pub fn transactions_as_json(
    txs: Vec<(Transaction, Option<BlockId>)>,
    query: &Query,
    config: &Config,
) -> Vec<serde_json::Value> {
    prepare_txs(txs, query, config)
        .into_iter()
        .filter_map(|tv| serde_json::to_value(&tv).ok())
        .collect()
}

/// Outcome of the HTTP / websocket NIP-98 gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpAuthOutcome {
    PublicHealth,
    Pubkey([u8; 32]),
}

fn is_public_health_path(path: &str) -> bool {
    path == "/blocks/tip/hash" || path == "/blocks/tip/height"
}

/// Reconstruct the absolute URL NIP-98 `u` must match: proto from
/// `X-Forwarded-Proto` (first hop) else `http`, host from `Host`, path+query.
pub fn reconstruct_absolute_url(
    forwarded_proto: Option<&str>,
    host: Option<&str>,
    path_and_query: &str,
) -> String {
    let proto = forwarded_proto
        .unwrap_or("http")
        .split(',')
        .next()
        .unwrap_or("http")
        .trim();
    let proto = if proto.is_empty() { "http" } else { proto };
    let host = host.unwrap_or("localhost").trim();
    let host = if host.is_empty() { "localhost" } else { host };
    let path = if path_and_query.is_empty() {
        "/"
    } else {
        path_and_query
    };
    format!("{}://{}{}", proto, host, path)
}

fn reconstruct_from_req<B>(req: &hyper::Request<B>) -> String {
    let proto = req
        .headers()
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok());
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok());
    let pq = req
        .uri()
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or_else(|| req.uri().path());
    reconstruct_absolute_url(proto, host, pq)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Request fields for [`http_ws_auth_gate`] besides allowlist policy.
pub struct HttpWsAuthRequest<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub authorization: Option<&'a str>,
    pub absolute_url: &'a str,
    pub body: &'a [u8],
    pub now_unix: u64,
}

/// HTTP and `/api/v1/ws` NIP-98 gate. `--public-health` skips auth only for
/// GET `/blocks/tip/hash` and GET `/blocks/tip/height`. An empty allowlist is
/// 401 for everything else. Localhost is not an exception.
pub fn http_ws_auth_gate(
    req: &HttpWsAuthRequest<'_>,
    public_health: bool,
    allow: &Allowlist,
) -> Result<HttpAuthOutcome, AuthError> {
    if public_health && req.method.eq_ignore_ascii_case("GET") && is_public_health_path(req.path) {
        return Ok(HttpAuthOutcome::PublicHealth);
    }
    let pk = crate::auth::verify_nip98(
        req.authorization,
        req.method,
        req.absolute_url,
        req.body,
        req.now_unix,
        NIP98_WINDOW_SECS,
        allow,
    )?;
    Ok(HttpAuthOutcome::Pubkey(pk))
}

fn unauthorized_response(err: &AuthError) -> HttpResponse {
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header("Content-Type", "text/plain")
        .header("WWW-Authenticate", "Nostr")
        .body(full_body(err.to_string()))
        .unwrap()
}

fn cors_origin_header(origins: &str) -> Option<HeaderValue> {
    match origins.parse() {
        Ok(value) => Some(value),
        Err(_) => {
            warn!("ignoring invalid --cors header value: {}", origins);
            None
        }
    }
}

fn apply_common_headers(resp: &mut HttpResponse, config: &Config) {
    resp.headers_mut()
        .insert("X-Powered-By", HeaderValue::from_static(&VERSION_STRING));
    if let Some(ref origins) = config.cors
        && let Some(value) = cors_origin_header(origins)
    {
        resp.headers_mut()
            .insert("Access-Control-Allow-Origin", value);
    }
    if let Some(subver) = BITCOIND_SUBVER.get() {
        resp.headers_mut()
            .insert("X-Bitcoin-Version", HeaderValue::from_static(subver));
    }
}

fn is_websocket_upgrade<B>(req: &hyper::Request<B>) -> bool {
    let upgrade = req
        .headers()
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);
    let conn = req
        .headers()
        .get(header::CONNECTION)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_ascii_lowercase().contains("upgrade"))
        .unwrap_or(false);
    upgrade && conn
}

fn auth_header_from<B>(req: &hyper::Request<B>) -> Option<String> {
    req.headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

/// HTTP status for GET /api/v1/ws after the NIP-98 gate. This does not run
/// the hyper upgrade. 401 when the gate fails; 101 when listed plus websocket
/// headers; 400 when authorized but the request is not a websocket upgrade.
pub fn mwck_upgrade_http_status(
    gate: Result<HttpAuthOutcome, AuthError>,
    is_websocket_upgrade: bool,
    has_sec_websocket_key: bool,
) -> StatusCode {
    match gate {
        Ok(HttpAuthOutcome::Pubkey(_)) => {
            if !is_websocket_upgrade || !has_sec_websocket_key {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::SWITCHING_PROTOCOLS
            }
        }
        Ok(HttpAuthOutcome::PublicHealth) | Err(_) => StatusCode::UNAUTHORIZED,
    }
}

async fn handle_mwck_upgrade<B>(
    req: hyper::Request<B>,
    allow: Arc<Allowlist>,
    hub: Arc<MwckHub>,
    public_health: bool,
) -> HttpResponse {
    let authorization = auth_header_from(&req);
    let absolute = reconstruct_from_req(&req);
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let gate = http_ws_auth_gate(
        &HttpWsAuthRequest {
            method: &method,
            path: &path,
            authorization: authorization.as_deref(),
            absolute_url: &absolute,
            body: b"",
            now_unix: now_unix(),
        },
        public_health,
        &allow,
    );
    let ws = is_websocket_upgrade(&req);
    let has_key = req.headers().get("sec-websocket-key").is_some();
    match mwck_upgrade_http_status(gate.clone(), ws, has_key) {
        StatusCode::UNAUTHORIZED => {
            return unauthorized_response(match &gate {
                Err(e) => e,
                Ok(_) => &AuthError::NotAllowlisted,
            });
        }
        StatusCode::BAD_REQUEST => {
            let msg = if !ws {
                "expected WebSocket upgrade on GET /api/v1/ws"
            } else {
                "missing Sec-WebSocket-Key"
            };
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("Content-Type", "text/plain")
                .body(full_body(msg))
                .unwrap();
        }
        _ => {}
    }
    let pubkey = match gate {
        Ok(HttpAuthOutcome::Pubkey(pk)) => pk,
        _ => return unauthorized_response(&AuthError::NotAllowlisted),
    };

    let key = match req.headers().get("sec-websocket-key") {
        Some(k) => k.clone(),
        None => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("Content-Type", "text/plain")
                .body(full_body("missing Sec-WebSocket-Key"))
                .unwrap();
        }
    };
    let accept = derive_accept_key(key.as_bytes());
    let on_upgrade = hyper::upgrade::on(req);
    tokio::spawn(async move {
        match on_upgrade.await {
            Ok(upgraded) => {
                let io = TokioIo::new(upgraded);
                let ws = WebSocketStream::from_raw_socket(io, Role::Server, None).await;
                run_mwck_socket(ws, allow, hub, pubkey).await;
            }
            Err(e) => warn!("websocket upgrade failed: {}", e),
        }
    });

    Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(header::UPGRADE, "websocket")
        .header(header::CONNECTION, "Upgrade")
        .header("Sec-WebSocket-Accept", accept)
        .body(empty_body())
        .unwrap()
}

async fn run_mwck_socket(
    ws: WebSocketStream<TokioIo<hyper::upgrade::Upgraded>>,
    allow: Arc<Allowlist>,
    hub: Arc<MwckHub>,
    pubkey: [u8; 32],
) {
    let (mut sink, mut stream) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let id = hub.register_socket(tx);
    let mut state = ClientState::default();
    let mut tick = tokio::time::interval(WS_ALLOWLIST_POLL);

    loop {
        if !allow.contains(&pubkey) {
            break;
        }
        tokio::select! {
            _ = tick.tick() => {
                if !allow.contains(&pubkey) {
                    break;
                }
            }
            maybe_out = rx.recv() => {
                match maybe_out {
                    Some(v) => {
                        if sink.send(WsMessage::Text(v.to_string().into())).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(WsMessage::Text(t))) => {
                        if !allow.contains(&pubkey) {
                            break;
                        }
                        let msg: serde_json::Value = match serde_json::from_str(&t) {
                            Ok(v) => v,
                            Err(_) => continue,
                        };
                        let reply = hub.handle_socket(&allow, &pubkey, &mut state, msg).await;
                        hub.set_client_state(id, state.clone());
                        if let Some(out) = reply
                            && sink.send(WsMessage::Text(out.to_string().into())).await.is_err()
                        {
                            break;
                        }
                    }
                    Some(Ok(WsMessage::Ping(p))) => {
                        if sink.send(WsMessage::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(WsMessage::Binary(_)))
                    | Some(Ok(WsMessage::Pong(_)))
                    | Some(Ok(WsMessage::Frame(_))) => {}
                }
            }
        }
    }
    hub.detach_client(id);
    let _ = sink.send(WsMessage::Close(None)).await;
}

fn request_timeout_response() -> HttpResponse {
    Response::builder()
        .status(StatusCode::REQUEST_TIMEOUT)
        .header("Content-Type", "text/plain")
        .body(full_body("Request timeout"))
        .unwrap()
}

fn rest_collect_body_error_response(
    mut resp: HttpResponse,
    config: &Config,
    timer: HistogramTimer,
) -> HttpResponse {
    apply_common_headers(&mut resp, config);
    timer.observe_duration();
    resp
}

fn rest_response_for_collect_error(err: CollectRequestBodyError) -> HttpResponse {
    match err {
        CollectRequestBodyError::PayloadTooLarge => payload_too_large_response(),
        CollectRequestBodyError::Timeout => request_timeout_response(),
        CollectRequestBodyError::Body => Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("Content-Type", "text/plain")
            .body(full_body("bad body"))
            .unwrap(),
    }
}

/// Bounded collect used by [`handle_one_rest_request`].
/// [`collect_request_body_with_timeout`] applies Limited, Content-Length
/// fast-fail, and [`REQUEST_BODY_TIMEOUT`].
async fn collect_one_rest_request_body<B>(req: hyper::Request<B>) -> Result<Bytes, HttpResponse>
where
    B: hyper::body::Body<Data = Bytes> + Send,
    B::Error: Send + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    collect_request_body_with_timeout(req, REQUEST_BODY_TIMEOUT)
        .await
        .map_err(rest_response_for_collect_error)
}

async fn handle_one_rest_request<B>(
    req: hyper::Request<B>,
    query: Option<Arc<Query>>,
    config: Arc<Config>,
    allow: Arc<Allowlist>,
    hub: Arc<MwckHub>,
    metric: HistogramVec,
) -> Result<HttpResponse, hyper::Error>
where
    B: hyper::body::Body<Data = Bytes> + Send,
    B::Error: Send + Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let timer = metric.with_label_values(&["all_methods"]).start_timer();
    if req.uri().path() == "/api/v1/ws" {
        let mut resp = handle_mwck_upgrade(req, allow, hub, config.public_health).await;
        apply_common_headers(&mut resp, &config);
        timer.observe_duration();
        return Ok(resp);
    }

    let authorization = auth_header_from(&req);
    let absolute = reconstruct_from_req(&req);
    let method = req.method().clone();
    let uri = req.uri().clone();
    let body = match collect_one_rest_request_body(req).await {
        Ok(bytes) => bytes,
        Err(resp) => {
            return Ok(rest_collect_body_error_response(resp, &config, timer));
        }
    };

    if let Err(e) = http_ws_auth_gate(
        &HttpWsAuthRequest {
            method: method.as_str(),
            path: uri.path(),
            authorization: authorization.as_deref(),
            absolute_url: &absolute,
            body: &body,
            now_unix: now_unix(),
        },
        config.public_health,
        &allow,
    ) {
        let mut resp = unauthorized_response(&e);
        apply_common_headers(&mut resp, &config);
        timer.observe_duration();
        return Ok(resp);
    }

    let query = query.expect("REST Query is required after the request body is collected");
    let mut resp =
        tokio::task::block_in_place(|| handle_request(method, uri, body, &query, &config))
            .unwrap_or_else(|err| {
                warn!("{:?}", err);
                Response::builder()
                    .status(err.0)
                    .header("Content-Type", "text/plain")
                    .body(full_body(err.1))
                    .unwrap()
            });
    apply_common_headers(&mut resp, &config);
    timer.observe_duration();
    Ok(resp)
}

fn spawn_rest_http1<IO>(
    stream: IO,
    http_shutdown_tx: &watch::Sender<()>,
    query: &Arc<Query>,
    config: &Arc<Config>,
    allow: &Arc<Allowlist>,
    hub: &Arc<MwckHub>,
    metric: &HistogramVec,
) where
    IO: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let query = Arc::clone(query);
    let config = Arc::clone(config);
    let allow = Arc::clone(allow);
    let hub = Arc::clone(hub);
    let metric = metric.clone();
    let mut http_shutdown_rx = http_shutdown_tx.subscribe();
    let io = TokioIo::new(stream);
    let builder = http1_builder_with_header_read_timeout(HTTP1_HEADER_READ_TIMEOUT);
    let conn = builder
        .serve_connection(
            io,
            service_fn(move |req: HttpRequest| {
                let query = Arc::clone(&query);
                let config = Arc::clone(&config);
                let allow = Arc::clone(&allow);
                let hub = Arc::clone(&hub);
                let metric = metric.clone();
                async move {
                    handle_one_rest_request(req, Some(query), config, allow, hub, metric).await
                }
            }),
        )
        .with_upgrades();
    // with_upgrades() is required for GET /api/v1/ws 101. hyper-util 0.1.20
    // does not impl GracefulConnection for http1::UpgradeableConnection.
    tokio::spawn(async move {
        tokio::pin!(conn);
        tokio::select! {
            biased;
            r = conn.as_mut() => {
                let _ = r;
            }
            _ = http_shutdown_rx.changed() => {
                conn.as_mut().graceful_shutdown();
                let _ = conn.await;
            }
        }
    });
}

#[tokio::main]
async fn run_server(
    config: Arc<Config>,
    query: Arc<Query>,
    rx: oneshot::Receiver<()>,
    metric: HistogramVec,
    allow: Arc<Allowlist>,
    hub: Arc<MwckHub>,
) {
    let addr = config.http_addr;
    let socket_file = config.http_socket_file.clone();
    let (http_shutdown_tx, _) = watch::channel(());
    let mut rx = rx;

    match socket_file {
        None => {
            info!("REST server running on {}", addr);

            let socket = create_socket(&addr);
            socket.listen(511).expect("setting backlog failed");
            let std_listener: std::net::TcpListener = socket.into();
            std_listener
                .set_nonblocking(true)
                .expect("REST TCP nonblocking");
            let listener = TcpListener::from_std(std_listener).expect("REST TCP from_std failed");

            loop {
                tokio::select! {
                    biased;
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, _)) => {
                                spawn_rest_http1(
                                    stream,
                                    &http_shutdown_tx,
                                    &query,
                                    &config,
                                    &allow,
                                    &hub,
                                    &metric,
                                );
                            }
                            Err(e) => {
                                warn!("REST TCP accept error (retrying): {}", e);
                                tokio::time::sleep(Duration::from_millis(50)).await;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        Some(path) => {
            if let Ok(meta) = fs::metadata(&path) {
                // Cleanup socket file left by previous execution
                if meta.file_type().is_socket() {
                    fs::remove_file(&path).ok();
                }
            }

            info!("REST server running on unix socket {}", path.display());

            let listener = UnixListener::bind(&path).expect("REST unix bind failed");
            loop {
                tokio::select! {
                    biased;
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, _)) => {
                                spawn_rest_http1(
                                    stream,
                                    &http_shutdown_tx,
                                    &query,
                                    &config,
                                    &allow,
                                    &hub,
                                    &metric,
                                );
                            }
                            Err(e) => {
                                warn!("REST unix accept error (retrying): {}", e);
                                tokio::time::sleep(Duration::from_millis(50)).await;
                                continue;
                            }
                        }
                    }
                }
            }
        }
    }

    let _ = http_shutdown_tx.send(());
    http_shutdown_tx.closed().await;
}

pub fn start(
    config: Arc<Config>,
    query: Arc<Query>,
    metrics: &Metrics,
    allow: Arc<Allowlist>,
    hub: Arc<MwckHub>,
) -> Handle {
    let (tx, rx) = oneshot::channel::<()>();
    let response_timer = metrics.histogram_vec(
        HistogramOpts::new("electrs_rest_api", "Electrs REST API response timings"),
        &["method"],
    );

    Handle {
        tx,
        thread: crate::util::spawn_thread("rest-server", move || {
            run_server(config, query, rx, response_timer, allow, hub);
        }),
    }
}

pub struct Handle {
    tx: oneshot::Sender<()>,
    thread: thread::JoinHandle<()>,
}

impl Handle {
    pub fn stop(self) {
        self.tx.send(()).expect("failed to send shutdown signal");
        self.thread.join().expect("REST server failed");
    }
}

fn handle_request(
    method: Method,
    uri: hyper::Uri,
    body: Bytes,
    query: &Query,
    config: &Config,
) -> Result<HttpResponse, HttpError> {
    // TODO it looks hyper does not have routing and query parsing :(
    let path: Vec<&str> = uri.path().split('/').skip(1).collect();
    let query_params = match uri.query() {
        Some(value) => form_urlencoded::parse(value.as_bytes())
            .into_owned()
            .collect::<HashMap<String, String>>(),
        None => HashMap::new(),
    };

    info!("handle {:?} {:?}", method, uri);
    let query_string = uri.query().unwrap_or("");
    if method == Method::GET && mining::is_mining_path(&path) {
        return mining::handle(method.as_str(), &path, query_string, query, config);
    }
    if method == Method::GET
        && ((path.first() == Some(&"v1") && path.get(1) == Some(&"statistics"))
            || (path.first() == Some(&"api")
                && path.get(1) == Some(&"v1")
                && path.get(2) == Some(&"statistics")))
    {
        return statistics::handle(method.as_str(), &path, query_string, query, config);
    }
    if method == Method::GET
        && ((path.first() == Some(&"v1")
            && matches!(
                path.get(1).copied(),
                Some("prices") | Some("historical-price")
            ))
            || (path.first() == Some(&"api")
                && path.get(1) == Some(&"v1")
                && matches!(
                    path.get(2).copied(),
                    Some("prices") | Some("historical-price")
                )))
    {
        let mut history = prices::DbPriceHistory::new(query.chain().store().prices_db());
        let body = prices::handle(
            method.as_str(),
            &path,
            Some(query_string),
            config.prices_url.as_deref(),
            &prices::fetch_prices_bytes,
            &mut history,
        );
        return Ok(prices::into_http_response(body));
    }
    if method == Method::GET && rbf::rbf_route(&path).is_some() {
        return rbf::handle(method.as_str(), &path, query_string, query, config);
    }
    if method == Method::GET && lightning::is_lightning_path(&path) {
        return lightning::handle(method.as_str(), &path, query_string, query, config);
    }
    match (
        &method,
        path.first(),
        path.get(1),
        path.get(2),
        path.get(3),
        path.get(4),
    ) {
        (&Method::GET, Some(&"blocks"), Some(&"tip"), Some(&"hash"), None, None) => http_message(
            StatusCode::OK,
            query.chain().best_hash().to_string(),
            TTL_SHORT,
        ),

        (&Method::GET, Some(&"blocks"), Some(&"tip"), Some(&"height"), None, None) => http_message(
            StatusCode::OK,
            query.chain().best_height().to_string(),
            TTL_SHORT,
        ),

        (&Method::GET, Some(&"block-template"), None, None, None, None) => {
            handle_block_template(query, config)
        }

        // Authenticated Electrum JSON-RPC over HTTP. Production Electrum is
        // this path plus `--rpc-socket-file`. Do not treat raw TCP Electrum
        // as the production listener.
        (&Method::POST, Some(&"electrum"), None, None, None, None) => {
            let body_str = std::str::from_utf8(&body)
                .map_err(|_| HttpError::from("Electrum JSON-RPC body must be UTF-8".to_string()))?;
            let value = crate::electrum::handle_http_jsonrpc_body(query, body_str);
            json_response_no_store(value)
        }

        (&Method::GET, Some(&"blocks"), start_height, None, None, None) => {
            let start_height = start_height.and_then(|height| height.parse::<usize>().ok());
            blocks(query, config, start_height)
        }
        (&Method::GET, Some(&"block-height"), Some(height), None, None, None) => {
            let height = height.parse::<usize>()?;
            let header = query
                .chain()
                .header_by_height(height)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;
            let ttl = ttl_by_depth(Some(height), query);
            http_message(StatusCode::OK, header.hash().to_string(), ttl)
        }
        (&Method::GET, Some(&"block"), Some(hash), None, None, None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let blockhm = query
                .chain()
                .get_block_with_meta(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;
            let block_value = BlockValue::new(blockhm);
            json_response(block_value, TTL_LONG)
        }
        (&Method::GET, Some(&"block"), Some(hash), Some(&"status"), None, None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let status = query.chain().get_block_status(&hash);
            let ttl = ttl_by_depth(status.height, query);
            json_response(status, ttl)
        }
        (&Method::GET, Some(&"block"), Some(hash), Some(&"txids"), None, None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let txids = query
                .chain()
                .get_block_txids(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;
            json_response(txids, TTL_LONG)
        }
        (&Method::GET, Some(&INTERNAL_PREFIX), Some(&"block"), Some(hash), Some(&"txs"), None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let block_id = query.chain().blockid_by_hash(&hash);
            let txs = query
                .chain()
                .get_block_txs(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?
                .into_iter()
                .map(|tx| (tx, block_id.clone()))
                .collect();

            let ttl = ttl_by_depth(block_id.map(|b| b.height), query);
            json_response(prepare_txs(txs, query, config), ttl)
        }
        (&Method::GET, Some(&"block"), Some(hash), Some(&"header"), None, None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let entry = query
                .chain()
                .header_by_hash(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;
            http_message(StatusCode::OK, rest_block_header_hex(&entry), TTL_LONG)
        }
        (&Method::GET, Some(&"block"), Some(hash), Some(&"raw"), None, None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let raw = query
                .chain()
                .get_block_raw(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;

            Ok(Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", "application/octet-stream")
                .header("Cache-Control", format!("public, max-age={:}", TTL_LONG))
                .body(full_body(raw))
                .unwrap())
        }
        (&Method::GET, Some(&"block"), Some(hash), Some(&"txid"), Some(index), None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let index: usize = index.parse()?;
            let txids = query
                .chain()
                .get_block_txids(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;
            if index >= txids.len() {
                bail!(HttpError::not_found("tx index out of range".to_string()));
            }
            http_message(StatusCode::OK, txids[index].to_string(), TTL_LONG)
        }
        (&Method::GET, Some(&"block"), Some(hash), Some(&"txs"), start_index, None) => {
            let hash = hash
                .parse::<BlockHash>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let txids = query
                .chain()
                .get_block_txids(&hash)
                .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;

            let start_index = start_index.map_or(0usize, |el| el.parse().unwrap_or(0));
            if start_index >= txids.len() {
                bail!(HttpError::not_found("start index out of range".to_string()));
            } else if !start_index.is_multiple_of(config.rest_default_chain_txs_per_page) {
                bail!(HttpError::from(format!(
                    "start index must be a multipication of {}",
                    config.rest_default_chain_txs_per_page
                )));
            }

            // blockid_by_hash() only returns the BlockId for non-orphaned blocks,
            // or None for orphaned
            let confirmed_blockid = query.chain().blockid_by_hash(&hash);

            let txs = txids
                .iter()
                .skip(start_index)
                .take(config.rest_default_chain_txs_per_page)
                .map(|txid| {
                    query
                        .lookup_txn(txid)
                        .map(|tx| (tx, confirmed_blockid.clone()))
                        .ok_or_else(|| "missing tx".to_string())
                })
                .collect::<Result<Vec<(Transaction, Option<BlockId>)>, _>>()?;

            // XXX orphraned blocks alway get TTL_SHORT
            let ttl = ttl_by_depth(confirmed_blockid.map(|b| b.height), query);

            json_response(prepare_txs(txs, query, config), ttl)
        }
        (&Method::GET, Some(script_type @ &"address"), Some(script_str), None, None, None)
        | (&Method::GET, Some(script_type @ &"scripthash"), Some(script_str), None, None, None) => {
            let script_hash = to_scripthash(script_type, script_str, config.network_type)?;
            let stats = query.stats(&script_hash[..]);
            json_response(
                json!({
                    *script_type: script_str,
                    "chain_stats": stats.0,
                    "mempool_stats": stats.1,
                }),
                TTL_SHORT,
            )
        }
        (
            &Method::GET,
            Some(script_type @ &"address"),
            Some(script_str),
            Some(&"txs"),
            None,
            None,
        )
        | (
            &Method::GET,
            Some(script_type @ &"scripthash"),
            Some(script_str),
            Some(&"txs"),
            None,
            None,
        ) => {
            let script_hash = to_scripthash(script_type, script_str, config.network_type)?;
            let max_txs = clamp_query_max_txs(&query_params, config.rest_default_max_mempool_txs);
            let after_txid = query_params
                .get("after_txid")
                .and_then(|s| s.parse::<Txid>().ok());

            let mut txs = vec![];

            let after_txid_location = if let Some(txid) = &after_txid {
                find_txid(txid, &query.mempool(), query.chain())
            } else {
                TxidLocation::Mempool
            };

            let confirmed_block_height = match after_txid_location {
                TxidLocation::Mempool => {
                    txs.extend(
                        query
                            .mempool()
                            .history(&script_hash[..], after_txid.as_ref(), max_txs)
                            .into_iter()
                            .map(|tx| (tx, None)),
                    );
                    None
                }
                TxidLocation::None => {
                    return Err(HttpError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        String::from("after_txid not found"),
                    ));
                }
                TxidLocation::Chain(height) => Some(height),
            };

            if txs.len() < max_txs {
                let after_txid_ref =
                    confirmed_after_txid(&after_txid_location, after_txid.as_ref());
                let mut confirmed_txs = query
                    .chain()
                    .history(
                        &script_hash[..],
                        after_txid_ref,
                        confirmed_block_height,
                        max_txs - txs.len(),
                    )
                    .map(|res| {
                        res.map(|(tx, blockid, tx_position)| (tx, Some(blockid), tx_position))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                confirmed_txs.sort_unstable_by(
                    |(_, blockid1, tx_position1), (_, blockid2, tx_position2)| {
                        blockid2
                            .as_ref()
                            .map(|b| b.height)
                            .cmp(&blockid1.as_ref().map(|b| b.height))
                            .then_with(|| tx_position2.cmp(tx_position1))
                    },
                );
                txs.extend(
                    confirmed_txs
                        .into_iter()
                        .map(|(tx, blockid, _)| (tx, blockid)),
                );
            }

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }

        (&Method::POST, Some(script_types @ &"addresses"), Some(&"txs"), None, None, None)
        | (&Method::POST, Some(script_types @ &"scripthashes"), Some(&"txs"), None, None, None) => {
            let script_type = match *script_types {
                "addresses" => "address",
                "scripthashes" => "scripthash",
                _ => "",
            };

            if multi_address_too_long(&body) {
                return Err(HttpError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    String::from("body too long"),
                ));
            }

            let script_hashes: Vec<String> =
                serde_json::from_slice(&body).map_err(|err| HttpError::from(err.to_string()))?;

            if script_hashes.len() > MULTI_ADDRESS_LIMIT {
                return Err(HttpError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    String::from("body too long"),
                ));
            }

            let script_hashes: Vec<[u8; 32]> = script_hashes
                .iter()
                .filter_map(|script_str| {
                    to_scripthash(script_type, script_str, config.network_type).ok()
                })
                .collect();

            let max_txs = clamp_query_max_txs(&query_params, config.rest_default_max_mempool_txs);
            let after_txid = query_params
                .get("after_txid")
                .and_then(|s| s.parse::<Txid>().ok());

            let mut txs = vec![];

            let after_txid_location = if let Some(txid) = &after_txid {
                find_txid(txid, &query.mempool(), query.chain())
            } else {
                TxidLocation::Mempool
            };

            let confirmed_block_height = match after_txid_location {
                TxidLocation::Mempool => {
                    txs.extend(
                        query
                            .mempool()
                            .history_group(&script_hashes, after_txid.as_ref(), max_txs)
                            .into_iter()
                            .map(|tx| (tx, None)),
                    );
                    None
                }
                TxidLocation::None => {
                    return Err(HttpError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        String::from("after_txid not found"),
                    ));
                }
                TxidLocation::Chain(height) => Some(height),
            };

            if txs.len() < max_txs {
                let after_txid_ref =
                    confirmed_after_txid(&after_txid_location, after_txid.as_ref());
                let mut confirmed_txs = query
                    .chain()
                    .history_group(
                        &script_hashes,
                        after_txid_ref,
                        confirmed_block_height,
                        max_txs - txs.len(),
                    )
                    .map(|res| {
                        res.map(|(tx, blockid, tx_position)| (tx, Some(blockid), tx_position))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                confirmed_txs.sort_unstable_by(
                    |(_, blockid1, tx_position1), (_, blockid2, tx_position2)| {
                        blockid2
                            .as_ref()
                            .map(|b| b.height)
                            .cmp(&blockid1.as_ref().map(|b| b.height))
                            .then_with(|| tx_position2.cmp(tx_position1))
                    },
                );
                txs.extend(
                    confirmed_txs
                        .into_iter()
                        .map(|(tx, blockid, _)| (tx, blockid)),
                );
            }

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }

        (
            &Method::GET,
            Some(script_type @ &"address"),
            Some(script_str),
            Some(&"txs"),
            Some(&"chain"),
            last_seen_txid,
        )
        | (
            &Method::GET,
            Some(script_type @ &"scripthash"),
            Some(script_str),
            Some(&"txs"),
            Some(&"chain"),
            last_seen_txid,
        ) => {
            let script_hash = to_scripthash(script_type, script_str, config.network_type)?;
            let last_seen_txid = last_seen_txid.and_then(|txid| txid.parse::<Txid>().ok());
            let max_txs =
                clamp_query_max_txs(&query_params, config.rest_default_chain_txs_per_page);

            let mut txs = query
                .chain()
                .history(&script_hash[..], last_seen_txid.as_ref(), None, max_txs)
                .map(|res| res.map(|(tx, blockid, tx_position)| (tx, Some(blockid), tx_position)))
                .collect::<Result<Vec<_>, _>>()?;
            txs.sort_unstable_by(|(_, blockid1, tx_position1), (_, blockid2, tx_position2)| {
                blockid2
                    .as_ref()
                    .map(|b| b.height)
                    .cmp(&blockid1.as_ref().map(|b| b.height))
                    .then_with(|| tx_position2.cmp(tx_position1))
            });
            json_response(
                prepare_txs(
                    txs.into_iter()
                        .map(|(tx, blockid, _)| (tx, blockid))
                        .collect(),
                    query,
                    config,
                ),
                TTL_SHORT,
            )
        }
        (
            &Method::GET,
            Some(script_type @ &"address"),
            Some(script_str),
            Some(&"txs"),
            Some(&"summary"),
            last_seen_txid,
        )
        | (
            &Method::GET,
            Some(script_type @ &"scripthash"),
            Some(script_str),
            Some(&"txs"),
            Some(&"summary"),
            last_seen_txid,
        ) => {
            let script_hash = to_scripthash(script_type, script_str, config.network_type)?;
            let last_seen_txid = last_seen_txid.and_then(|txid| txid.parse::<Txid>().ok());
            let max_txs =
                clamp_query_max_txs(&query_params, config.rest_default_max_address_summary_txs);

            let last_seen_txid_location = if let Some(txid) = &last_seen_txid {
                find_txid(txid, &query.mempool(), query.chain())
            } else {
                TxidLocation::Mempool
            };

            let confirmed_block_height = match last_seen_txid_location {
                TxidLocation::Mempool => None,
                TxidLocation::None => {
                    return Err(HttpError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        String::from("after_txid not found"),
                    ));
                }
                TxidLocation::Chain(height) => Some(height),
            };

            let summary = query.chain().summary(
                &script_hash[..],
                last_seen_txid.as_ref(),
                confirmed_block_height,
                max_txs,
            );

            json_response(summary, TTL_SHORT)
        }
        (
            &Method::POST,
            Some(script_types @ &"addresses"),
            Some(&"txs"),
            Some(&"summary"),
            last_seen_txid,
            None,
        )
        | (
            &Method::POST,
            Some(script_types @ &"scripthashes"),
            Some(&"txs"),
            Some(&"summary"),
            last_seen_txid,
            None,
        ) => {
            let script_type = match *script_types {
                "addresses" => "address",
                "scripthashes" => "scripthash",
                _ => "",
            };

            if multi_address_too_long(&body) {
                return Err(HttpError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    String::from("body too long"),
                ));
            }

            let script_hashes: Vec<String> =
                serde_json::from_slice(&body).map_err(|err| HttpError::from(err.to_string()))?;

            if script_hashes.len() > MULTI_ADDRESS_LIMIT {
                return Err(HttpError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    String::from("body too long"),
                ));
            }

            let script_hashes: Vec<[u8; 32]> = script_hashes
                .iter()
                .filter_map(|script_str| {
                    to_scripthash(script_type, script_str, config.network_type).ok()
                })
                .collect();

            let last_seen_txid = last_seen_txid.and_then(|txid| txid.parse::<Txid>().ok());
            let max_txs =
                clamp_query_max_txs(&query_params, config.rest_default_max_address_summary_txs);

            let last_seen_txid_location = if let Some(txid) = &last_seen_txid {
                find_txid(txid, &query.mempool(), query.chain())
            } else {
                TxidLocation::Mempool
            };

            let confirmed_block_height = match last_seen_txid_location {
                TxidLocation::Mempool => None,
                TxidLocation::None => {
                    return Err(HttpError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        String::from("after_txid not found"),
                    ));
                }
                TxidLocation::Chain(height) => Some(height),
            };

            let summary = query.chain().summary_group(
                &script_hashes,
                last_seen_txid.as_ref(),
                confirmed_block_height,
                max_txs,
            );

            json_response(summary, TTL_SHORT)
        }
        (
            &Method::GET,
            Some(script_type @ &"address"),
            Some(script_str),
            Some(&"txs"),
            Some(&"mempool"),
            None,
        )
        | (
            &Method::GET,
            Some(script_type @ &"scripthash"),
            Some(script_str),
            Some(&"txs"),
            Some(&"mempool"),
            None,
        ) => {
            let script_hash = to_scripthash(script_type, script_str, config.network_type)?;
            let max_txs = clamp_query_max_txs(&query_params, config.rest_default_max_mempool_txs);

            let txs = query
                .mempool()
                .history(&script_hash[..], None, max_txs)
                .into_iter()
                .map(|tx| (tx, None))
                .collect();

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }

        (
            &Method::GET,
            Some(script_type @ &"address"),
            Some(script_str),
            Some(&"utxo"),
            None,
            None,
        )
        | (
            &Method::GET,
            Some(script_type @ &"scripthash"),
            Some(script_str),
            Some(&"utxo"),
            None,
            None,
        ) => {
            let script_hash = to_scripthash(script_type, script_str, config.network_type)?;
            let utxos: Vec<UtxoValue> = query
                .utxo(&script_hash[..])?
                .into_iter()
                .map(UtxoValue::from)
                .collect();
            // XXX paging?
            json_response(utxos, TTL_SHORT)
        }
        (&Method::GET, Some(&"address-prefix"), Some(prefix), None, None, None) => {
            if !config.address_search {
                return Err(HttpError::from("address search disabled".to_string()));
            }
            let results = query.chain().address_search(prefix, ADDRESS_SEARCH_LIMIT);
            json_response(results, TTL_SHORT)
        }
        (&Method::GET, Some(&"tx"), Some(hash), None, None, None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let tx = query
                .lookup_txn(&hash)
                .ok_or_else(|| HttpError::not_found("Transaction not found".to_string()))?;
            let blockid = query.chain().tx_confirming_block(&hash);
            let ttl = ttl_by_depth(blockid.as_ref().map(|b| b.height), query);

            let mut tx = prepare_txs(vec![(tx, blockid)], query, config);

            if tx.is_empty() {
                http_message(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Transaction missing prevouts",
                    0,
                )
            } else {
                json_response(tx.remove(0), ttl)
            }
        }
        (&Method::POST, Some(&INTERNAL_PREFIX), Some(&"txs"), None, None, None) => {
            let txid_strings: Vec<String> =
                serde_json::from_slice(&body).map_err(|err| HttpError::from(err.to_string()))?;

            match txid_strings
                .into_iter()
                .map(|txid| txid.parse::<Txid>())
                .collect::<Result<Vec<Txid>, _>>()
            {
                Ok(txids) => {
                    let txs: Vec<(Transaction, Option<BlockId>)> = txids
                        .iter()
                        .filter_map(|txid| {
                            query
                                .lookup_txn(txid)
                                .map(|tx| (tx, query.chain().tx_confirming_block(txid)))
                        })
                        .collect();
                    json_response(prepare_txs(txs, query, config), 0)
                }
                Err(err) => http_message(StatusCode::BAD_REQUEST, err.to_string(), 0),
            }
        }
        (&Method::GET, Some(&"tx"), Some(hash), Some(out_type @ &"hex"), None, None)
        | (&Method::GET, Some(&"tx"), Some(hash), Some(out_type @ &"raw"), None, None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let rawtx = query
                .lookup_raw_txn(&hash)
                .ok_or_else(|| HttpError::not_found("Transaction not found".to_string()))?;

            let (content_type, body) = match *out_type {
                "raw" => ("application/octet-stream", full_body(rawtx)),
                "hex" => ("text/plain", full_body(hex::encode(rawtx))),
                _ => unreachable!(),
            };
            let ttl = ttl_by_depth(query.get_tx_status(&hash).block_height, query);

            Ok(Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", content_type)
                .header("Cache-Control", format!("public, max-age={:}", ttl))
                .body(body)
                .unwrap())
        }
        (&Method::GET, Some(&"tx"), Some(hash), Some(&"status"), None, None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let status = query.get_tx_status(&hash);
            let ttl = ttl_by_depth(status.block_height, query);
            json_response(status, ttl)
        }

        (&Method::GET, Some(&"tx"), Some(hash), Some(&"merkle-proof"), None, None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let blockid = query.chain().tx_confirming_block(&hash).ok_or_else(|| {
                HttpError::not_found("Transaction not found or is unconfirmed".to_string())
            })?;
            let (merkle, pos) =
                electrum_merkle::get_tx_merkle_proof(query.chain(), &hash, &blockid.hash)?;
            let merkle: Vec<String> = merkle.into_iter().map(|txid| txid.to_string()).collect();
            let ttl = ttl_by_depth(Some(blockid.height), query);
            json_response(
                json!({ "block_height": blockid.height, "merkle": merkle, "pos": pos }),
                ttl,
            )
        }
        #[cfg(not(feature = "liquid"))]
        (&Method::GET, Some(&"tx"), Some(hash), Some(&"merkleblock-proof"), None, None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;

            let (entry, merkleblock) =
                query.chain().get_merkleblock_proof(&hash).ok_or_else(|| {
                    HttpError::not_found("Transaction not found or is unconfirmed".to_string())
                })?;

            let height = query
                .chain()
                .height_by_hash(&rest_merkleblock_lookup_hash(&entry, &merkleblock));

            http_message(
                StatusCode::OK,
                rest_merkleblock_proof_hex(&entry, &merkleblock),
                ttl_by_depth(height, query),
            )
        }
        (&Method::GET, Some(&"tx"), Some(hash), Some(&"outspend"), Some(index), None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let outpoint = OutPoint {
                txid: hash,
                vout: index.parse::<u32>()?,
            };
            let spend = query
                .lookup_spend(&outpoint)
                .map_or_else(SpendingValue::default, SpendingValue::from);
            let ttl = ttl_by_depth(
                spend.status.as_ref().and_then(|status| status.block_height),
                query,
            );
            json_response(spend, ttl)
        }
        (&Method::GET, Some(&"tx"), Some(hash), Some(&"outspends"), None, None) => {
            let hash = hash
                .parse::<Txid>()
                .map_err(|err| HttpError::from(err.to_string()))?;
            let tx = query
                .lookup_txn(&hash)
                .ok_or_else(|| HttpError::not_found("Transaction not found".to_string()))?;
            let spends: Vec<SpendingValue> = query
                .lookup_tx_spends(tx)
                .into_iter()
                .map(|spend| spend.map_or_else(SpendingValue::default, SpendingValue::from))
                .collect();
            // @TODO long ttl if all outputs are either spent long ago or unspendable
            json_response(spends, TTL_SHORT)
        }
        (&Method::GET, Some(&"broadcast"), None, None, None, None)
        | (&Method::POST, Some(&"tx"), None, None, None, None) => {
            // accept both POST and GET for backward compatibility.
            // GET will eventually be removed in favor of POST.
            let txhex = match method {
                Method::POST => String::from_utf8(body.to_vec())?,
                Method::GET => query_params
                    .get("tx")
                    .cloned()
                    .ok_or_else(|| HttpError::from("Missing tx".to_string()))?,
                _ => return http_message(StatusCode::METHOD_NOT_ALLOWED, "Invalid method", 0),
            };
            let txid = query.broadcast_raw(&txhex)?;
            http_message(StatusCode::OK, txid.to_string(), 0)
        }
        (&Method::POST, Some(&"txs"), Some(&"test"), None, None, None) => {
            let txhexes: Vec<String> =
                serde_json::from_str(String::from_utf8(body.to_vec())?.as_str())?;

            if txhexes.len() > 25 {
                Result::Err(HttpError::from(
                    "Exceeded maximum of 25 transactions".to_string(),
                ))?
            }

            let maxfeerate = query_params
                .get("maxfeerate")
                .map(|s| {
                    s.parse::<f64>()
                        .map_err(|_| HttpError::from("Invalid maxfeerate".to_string()))
                })
                .transpose()?;

            // pre-checks
            txhexes.iter().enumerate().try_for_each(|(index, txhex)| {
                // each transaction must be of reasonable size (more than 60 bytes, within 400kWU standardness limit)
                if !(120..800_000).contains(&txhex.len()) {
                    Result::Err(HttpError::from(format!(
                        "Invalid transaction size for item {}",
                        index
                    )))
                } else {
                    // must be a valid hex string
                    hex::decode(txhex)
                        .map_err(|_| {
                            HttpError::from(format!("Invalid transaction hex for item {}", index))
                        })
                        .map(|_| ())
                }
            })?;

            let result = query.test_mempool_accept(txhexes, maxfeerate)?;

            json_response(result, TTL_SHORT)
        }
        (&Method::POST, Some(&"txs"), Some(&"package"), None, None, None) => {
            let txhexes: Vec<String> =
                serde_json::from_str(String::from_utf8(body.to_vec())?.as_str())?;

            if txhexes.len() > 25 {
                Result::Err(HttpError::from(
                    "Exceeded maximum of 25 transactions".to_string(),
                ))?
            }

            let maxfeerate = query_params
                .get("maxfeerate")
                .map(|s| {
                    s.parse::<f64>()
                        .map_err(|_| HttpError::from("Invalid maxfeerate".to_string()))
                })
                .transpose()?;

            let maxburnamount = query_params
                .get("maxburnamount")
                .map(|s| {
                    s.parse::<f64>()
                        .map_err(|_| HttpError::from("Invalid maxburnamount".to_string()))
                })
                .transpose()?;

            // pre-checks
            txhexes.iter().enumerate().try_for_each(|(index, txhex)| {
                // each transaction must be of reasonable size (more than 60 bytes, within 400kWU standardness limit)
                if !(120..800_000).contains(&txhex.len()) {
                    Result::Err(HttpError::from(format!(
                        "Invalid transaction size for item {}",
                        index
                    )))
                } else {
                    // must be a valid hex string
                    hex::decode(txhex)
                        .map_err(|_| {
                            HttpError::from(format!("Invalid transaction hex for item {}", index))
                        })
                        .map(|_| ())
                }
            })?;

            let result = query.submit_package(txhexes, maxfeerate, maxburnamount)?;

            json_response(result, TTL_SHORT)
        }
        (&Method::GET, Some(&"txs"), Some(&"outspends"), None, None, None) => {
            let txid_strings: Vec<&str> = query_params
                .get("txids")
                .ok_or(HttpError::from("No txids specified".to_string()))?
                .as_str()
                .split(',')
                .collect();

            if txid_strings.len() > 50 {
                return http_message(StatusCode::BAD_REQUEST, "Too many txids requested", 0);
            }

            let spends: Vec<Vec<SpendingValue>> = txid_strings
                .into_iter()
                .map(|txid_str| {
                    txid_str
                        .parse::<Txid>()
                        .ok()
                        .and_then(|txid| query.lookup_txn(&txid))
                        .map_or_else(Vec::new, |tx| {
                            query
                                .lookup_tx_spends(tx)
                                .into_iter()
                                .map(|spend| {
                                    spend.map_or_else(SpendingValue::default, SpendingValue::from)
                                })
                                .collect()
                        })
                })
                .collect();

            json_response(spends, TTL_SHORT)
        }
        (
            &Method::POST,
            Some(&INTERNAL_PREFIX),
            Some(&"txs"),
            Some(&"outspends"),
            Some(&"by-txid"),
            None,
        ) => {
            let txid_strings: Vec<String> =
                serde_json::from_slice(&body).map_err(|err| HttpError::from(err.to_string()))?;

            let spends: Vec<Vec<SpendingValue>> = txid_strings
                .into_iter()
                .map(|txid_str| {
                    txid_str
                        .parse::<Txid>()
                        .ok()
                        .and_then(|txid| query.lookup_txn(&txid))
                        .map_or_else(Vec::new, |tx| {
                            query
                                .lookup_tx_spends(tx)
                                .into_iter()
                                .map(|spend| {
                                    spend.map_or_else(SpendingValue::default, SpendingValue::from)
                                })
                                .collect()
                        })
                })
                .collect();

            json_response(spends, TTL_SHORT)
        }
        (
            &Method::POST,
            Some(&INTERNAL_PREFIX),
            Some(&"txs"),
            Some(&"outspends"),
            Some(&"by-outpoint"),
            None,
        ) => {
            let outpoint_strings: Vec<String> =
                serde_json::from_slice(&body).map_err(|err| HttpError::from(err.to_string()))?;

            let spends: Vec<SpendingValue> = outpoint_strings
                .into_iter()
                .map(|outpoint_str| {
                    let mut parts = outpoint_str.split(':');
                    let hash_part = parts.next();
                    let index_part = parts.next();

                    if let (Some(hash), Some(index)) = (hash_part, index_part)
                        && let (Ok(txid), Ok(vout)) = (hash.parse::<Txid>(), index.parse::<u32>())
                    {
                        let outpoint = OutPoint { txid, vout };
                        return query
                            .lookup_spend(&outpoint)
                            .map_or_else(SpendingValue::default, SpendingValue::from);
                    }
                    SpendingValue::default()
                })
                .collect();

            json_response(spends, TTL_SHORT)
        }

        (&Method::GET, Some(&"mempool"), None, None, None, None) => {
            json_response(query.mempool().backlog_stats(), TTL_SHORT)
        }
        (&Method::GET, Some(&"mempool"), Some(&"txids"), None, None, None) => {
            json_response(query.mempool().txids(), TTL_SHORT)
        }
        (&Method::GET, Some(&"mempool"), Some(&"txids"), Some(&"page"), last_seen_txid, None) => {
            let last_seen_txid = last_seen_txid.and_then(|txid| txid.parse::<Txid>().ok());
            let max_txs =
                clamp_query_max_txs(&query_params, config.rest_max_mempool_txid_page_size);
            json_response(
                query.mempool().txids_page(max_txs, last_seen_txid),
                TTL_SHORT,
            )
        }
        (
            &Method::GET,
            Some(&INTERNAL_PREFIX),
            Some(&"mempool"),
            Some(&"txs"),
            Some(&"all"),
            None,
        ) => {
            let txs = query
                .mempool()
                .txs()
                .into_iter()
                .map(|tx| (tx, None))
                .collect();

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }
        (&Method::POST, Some(&INTERNAL_PREFIX), Some(&"mempool"), Some(&"txs"), None, None) => {
            let txid_strings: Vec<String> =
                serde_json::from_slice(&body).map_err(|err| HttpError::from(err.to_string()))?;

            match txid_strings
                .into_iter()
                .map(|txid| txid.parse::<Txid>())
                .collect::<Result<Vec<Txid>, _>>()
            {
                Ok(txids) => {
                    let txs: Vec<(Transaction, Option<BlockId>)> = {
                        let mempool = query.mempool();
                        txids
                            .iter()
                            .filter_map(|txid| mempool.lookup_txn(txid).map(|tx| (tx, None)))
                            .collect()
                    };

                    json_response(prepare_txs(txs, query, config), 0)
                }
                Err(err) => http_message(StatusCode::BAD_REQUEST, err.to_string(), 0),
            }
        }
        (
            &Method::GET,
            Some(&INTERNAL_PREFIX),
            Some(&"mempool"),
            Some(&"txs"),
            last_seen_txid,
            None,
        ) => {
            let last_seen_txid = last_seen_txid.and_then(|txid| txid.parse::<Txid>().ok());
            let max_txs = clamp_query_max_txs(&query_params, config.rest_max_mempool_page_size);
            let txs = query
                .mempool()
                .txs_page(max_txs, last_seen_txid)
                .into_iter()
                .map(|tx| (tx, None))
                .collect();

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }
        (&Method::GET, Some(&"mempool"), Some(&"recent"), None, None, None) => {
            let mempool = query.mempool();
            let recent = mempool.recent_txs_overview();
            json_response(recent, TTL_MEMPOOL_RECENT)
        }

        (&Method::GET, Some(&"fee-estimates"), None, None, None, None) => {
            json_response(query.estimate_fee_map(), TTL_SHORT)
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"assets"), Some(&"registry"), Some(&"search"), None, None) => {
            let search = query_params.get("q").map(|q| q.trim()).unwrap_or("");
            let assets = if search.is_empty() {
                vec![]
            } else if search.chars().count() > ASSETS_SEARCH_MAX_QUERY_LEN {
                return Err(HttpError(
                    StatusCode::BAD_REQUEST,
                    "search query too long".to_string(),
                ));
            } else {
                let limit = query_params
                    .get("limit")
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(ASSETS_SEARCH_DEFAULT_LIMIT)
                    .min(ASSETS_SEARCH_MAX_LIMIT);

                query
                    .search_registry_assets(search, limit, AssetRegistrySearchResult::new)
                    .map_err(|e| {
                        HttpError(StatusCode::SERVICE_UNAVAILABLE, e.description().to_string())
                    })?
            };

            Ok(Response::builder()
                // Disable caching because we don't currently support caching with query string params
                .header("Cache-Control", "no-store")
                .header("Content-Type", "application/json")
                .body(full_body(serde_json::to_string(&assets)?))
                .unwrap())
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"assets"), Some(&"registry"), None, None, None) => {
            let start_index: usize = query_params
                .get("start_index")
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);

            let limit: usize = query_params
                .get("limit")
                .and_then(|n| n.parse().ok())
                .map(|n: usize| n.min(ASSETS_MAX_PER_PAGE))
                .unwrap_or(ASSETS_PER_PAGE);

            let sorting = AssetSorting::from_query_params(&query_params)?;

            let (total_num, assets) = query.list_registry_assets(start_index, limit, sorting)?;

            Ok(Response::builder()
                // Disable caching because we don't currently support caching with query string params
                .header("Cache-Control", "no-store")
                .header("Content-Type", "application/json")
                .header("X-Total-Results", total_num.to_string())
                .body(full_body(serde_json::to_string(&assets)?))
                .unwrap())
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"assets"), Some(&"registry"), Some(asset_str), None, None) => {
            let asset_id =
                AssetId::from_str(asset_str).map_err(|err| HttpError::from(err.to_string()))?;
            let registry_entry = query
                .lookup_registry_asset(&asset_id)
                .map_err(|e| {
                    HttpError(StatusCode::SERVICE_UNAVAILABLE, e.description().to_string())
                })?
                .ok_or_else(|| {
                    HttpError::not_found("Asset id not found in registry".to_string())
                })?;

            json_response(registry_entry, TTL_SHORT)
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"asset"), Some(asset_str), None, None, None) => {
            let asset_id =
                AssetId::from_str(asset_str).map_err(|err| HttpError::from(err.to_string()))?;
            let asset_entry = query
                .lookup_asset(&asset_id)?
                .ok_or_else(|| HttpError::not_found("Asset id not found".to_string()))?;

            json_response(asset_entry, TTL_SHORT)
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"asset"), Some(asset_str), Some(&"txs"), None, None) => {
            let asset_id =
                AssetId::from_str(asset_str).map_err(|err| HttpError::from(err.to_string()))?;

            let mut txs = vec![];

            txs.extend(
                query
                    .mempool()
                    .asset_history(&asset_id, config.rest_default_max_mempool_txs)
                    .into_iter()
                    .map(|tx| (tx, None)),
            );

            let mut confirmed_txs = query
                .chain()
                .asset_history(&asset_id, None, config.rest_default_chain_txs_per_page)
                .map(|res| res.map(|(tx, blockid, tx_position)| (tx, Some(blockid), tx_position)))
                .collect::<Result<Vec<_>, _>>()?;
            confirmed_txs.sort_unstable_by(
                |(_, blockid1, tx_position1), (_, blockid2, tx_position2)| {
                    blockid2
                        .as_ref()
                        .map(|b| b.height)
                        .cmp(&blockid1.as_ref().map(|b| b.height))
                        .then_with(|| tx_position2.cmp(tx_position1))
                },
            );
            txs.extend(
                confirmed_txs
                    .into_iter()
                    .map(|(tx, blockid, _)| (tx, blockid)),
            );

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }

        #[cfg(feature = "liquid")]
        (
            &Method::GET,
            Some(&"asset"),
            Some(asset_str),
            Some(&"txs"),
            Some(&"chain"),
            last_seen_txid,
        ) => {
            let asset_id =
                AssetId::from_str(asset_str).map_err(|err| HttpError::from(err.to_string()))?;
            let last_seen_txid = last_seen_txid.and_then(|txid| txid.parse::<Txid>().ok());

            let mut txs = query
                .chain()
                .asset_history(
                    &asset_id,
                    last_seen_txid.as_ref(),
                    config.rest_default_chain_txs_per_page,
                )
                .map(|res| res.map(|(tx, blockid, tx_position)| (tx, Some(blockid), tx_position)))
                .collect::<Result<Vec<_>, _>>()?;

            txs.sort_unstable_by(|(_, blockid1, tx_position1), (_, blockid2, tx_position2)| {
                blockid2
                    .as_ref()
                    .map(|b| b.height)
                    .cmp(&blockid1.as_ref().map(|b| b.height))
                    .then_with(|| tx_position2.cmp(tx_position1))
            });

            json_response(
                prepare_txs(
                    txs.into_iter()
                        .map(|(tx, blockid, _)| (tx, blockid))
                        .collect(),
                    query,
                    config,
                ),
                TTL_SHORT,
            )
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"asset"), Some(asset_str), Some(&"txs"), Some(&"mempool"), None) => {
            let asset_id =
                AssetId::from_str(asset_str).map_err(|err| HttpError::from(err.to_string()))?;

            let txs = query
                .mempool()
                .asset_history(&asset_id, config.rest_default_max_mempool_txs)
                .into_iter()
                .map(|tx| (tx, None))
                .collect();

            json_response(prepare_txs(txs, query, config), TTL_SHORT)
        }

        #[cfg(feature = "liquid")]
        (&Method::GET, Some(&"asset"), Some(asset_str), Some(&"supply"), param, None) => {
            let asset_id =
                AssetId::from_str(asset_str).map_err(|err| HttpError::from(err.to_string()))?;
            let asset_entry = query
                .lookup_asset(&asset_id)?
                .ok_or_else(|| HttpError::not_found("Asset id not found".to_string()))?;

            let supply = asset_entry
                .supply()
                .ok_or_else(|| HttpError::from("Asset supply is blinded".to_string()))?;
            let precision = asset_entry.precision();

            if param == Some(&"decimal") && precision > 0 {
                let scale = liquid_decimal_supply_scale(precision)?;
                let supply_dec = supply as f64 / scale as f64;
                http_message(StatusCode::OK, supply_dec.to_string(), TTL_SHORT)
            } else {
                http_message(StatusCode::OK, supply.to_string(), TTL_SHORT)
            }
        }

        _ => Err(HttpError::not_found(format!(
            "endpoint does not exist {:?}",
            uri.path()
        ))),
    }
}

fn http_message(
    status: StatusCode,
    message: impl Into<Bytes>,
    ttl: u32,
) -> Result<HttpResponse, HttpError> {
    Ok(Response::builder()
        .status(status)
        .header("Content-Type", "text/plain")
        .header("Cache-Control", format!("public, max-age={:}", ttl))
        .body(full_body(message))
        .unwrap())
}

fn json_response<T: Serialize>(value: T, ttl: u32) -> Result<HttpResponse, HttpError> {
    let value = serde_json::to_string(&value)?;
    Ok(Response::builder()
        .header("Content-Type", "application/json")
        .header("Cache-Control", format!("public, max-age={:}", ttl))
        .body(full_body(value))
        .unwrap())
}

fn json_response_no_store<T: Serialize>(value: T) -> Result<HttpResponse, HttpError> {
    let value = serde_json::to_string(&value)?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json")
        .header("Cache-Control", "no-store")
        .body(full_body(value))
        .unwrap())
}

/// When mining REST is off, GET /block-template is forbidden.
fn mining_rest_disabled_error(enable_mining_rest: bool) -> Option<HttpError> {
    if enable_mining_rest {
        None
    } else {
        Some(HttpError::forbidden(
            "mining REST endpoints are disabled".to_string(),
        ))
    }
}

fn handle_block_template(query: &Query, config: &Config) -> Result<HttpResponse, HttpError> {
    if let Some(err) = mining_rest_disabled_error(config.enable_mining_rest) {
        return Err(err);
    }
    #[cfg(not(feature = "liquid"))]
    {
        let value = query.getblocktemplate()?;
        json_response_no_store(value)
    }
    #[cfg(feature = "liquid")]
    {
        let hex = query.getnewblockhex()?;
        json_response_no_store(hex)
    }
}

// fn json_maybe_error_response<T: Serialize>(
//     value: Result<T, errors::Error>,
//     ttl: u32,
// ) -> Result<Response<Body>, HttpError> {
//     let response = Response::builder()
//         .header("Content-Type", "application/json")
//         .header("Cache-Control", format!("public, max-age={:}", ttl));
//     Ok(match value {
//         Ok(v) => response
//             .body(Body::from(serde_json::to_string(&v)?))
//             .expect("Valid http response"),
//         Err(e) => response
//             .status(500)
//             .body(Body::from(serde_json::to_string(
//                 &json!({ "error": e.to_string() }),
//             )?))
//             .expect("Valid http response"),
//     })
// }

fn blocks(
    query: &Query,
    config: &Config,
    start_height: Option<usize>,
) -> Result<HttpResponse, HttpError> {
    let mut values = Vec::new();
    let mut current_hash = match start_height {
        Some(height) => *query
            .chain()
            .header_by_height(height)
            .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?
            .hash(),
        None => query.chain().best_hash(),
    };

    let zero = [0u8; 32];
    for _ in 0..config.rest_default_block_limit {
        let blockhm = query
            .chain()
            .get_block_with_meta(&current_hash)
            .ok_or_else(|| HttpError::not_found("Block not found".to_string()))?;
        current_hash = blockhm.header_entry.header().prev_blockhash;

        #[allow(unused_mut)]
        let mut value = BlockValue::new(blockhm);

        #[cfg(feature = "liquid")]
        {
            // exclude ExtData in block list view
            value.ext = None;
        }
        values.push(value);

        if current_hash.as_byte_array() == &zero {
            break;
        }
    }
    json_response(values, TTL_SHORT)
}

fn to_scripthash(
    script_type: &str,
    script_str: &str,
    network: Network,
) -> Result<FullHash, HttpError> {
    match script_type {
        "address" => address_to_scripthash(script_str, network),
        "scripthash" => parse_scripthash(script_str),
        _ => {
            bail!("Invalid script type".to_string());
        }
    }
}

fn address_to_scripthash(addr: &str, network: Network) -> Result<FullHash, HttpError> {
    #[cfg(not(feature = "liquid"))]
    let addr = {
        use bitcoin::address::NetworkUnchecked;
        let unchecked: bitcoin::Address<NetworkUnchecked> = addr.parse()?;
        // rust-bitcoin 0.32 has no Testnet5 variant. Testnet5 uses Testnet4
        // version bytes (`tb`). Xbt uses Bitcoin mainnet version bytes (`bc`).
        match network {
            Network::Testnet
            | Network::Regtest
            | Network::Signet
            | Network::Testnet4
            | Network::Testnet5 => {
                let testnet_family = [
                    bitcoin::Network::Testnet,
                    bitcoin::Network::Regtest,
                    bitcoin::Network::Signet,
                    bitcoin::Network::Testnet4,
                ];
                testnet_family
                    .iter()
                    .find_map(|&net| unchecked.clone().require_network(net).ok())
                    .ok_or_else(|| HttpError::from("Address on invalid network".to_string()))?
            }
            Network::Bitcoin | Network::Xbt => unchecked
                .require_network(bitcoin::Network::Bitcoin)
                .map_err(|_| HttpError::from("Address on invalid network".to_string()))?,
        }
    };
    #[cfg(feature = "liquid")]
    let addr = {
        let addr = address::Address::parse_with_params(addr, network.address_params())?;
        if addr.params != network.address_params() {
            return Err(HttpError::from("Address on invalid network".to_string()));
        }
        addr
    };

    Ok(compute_script_hash(&addr.script_pubkey()))
}

fn parse_scripthash(scripthash: &str) -> Result<FullHash, HttpError> {
    let bytes = hex::decode(scripthash)?;
    if bytes.len() != 32 {
        Err(HttpError::from("Invalid scripthash".to_string()))
    } else {
        Ok(full_hash(&bytes))
    }
}

#[inline]
fn multi_address_too_long(body: &Bytes) -> bool {
    // ("",) (3) (quotes and comma between each entry)
    // (\n    ) (5) (allows for pretty printed JSON with 4 space indent)
    // The opening [] and whatnot don't need to be accounted for, we give more than enough leeway
    // p2tr and p2wsh are 55 length, scripthashes are 64.
    body.len() > (8 + 64) * MULTI_ADDRESS_LIMIT
}

#[derive(Debug)]
struct HttpError(StatusCode, String);

impl HttpError {
    fn not_found(msg: String) -> Self {
        HttpError(StatusCode::NOT_FOUND, msg)
    }

    fn forbidden(msg: String) -> Self {
        HttpError(StatusCode::FORBIDDEN, msg)
    }
}

impl From<String> for HttpError {
    fn from(msg: String) -> Self {
        HttpError(StatusCode::BAD_REQUEST, msg)
    }
}
impl From<ParseIntError> for HttpError {
    fn from(_e: ParseIntError) -> Self {
        //HttpError::from(e.description().to_string())
        HttpError::from("Invalid number".to_string())
    }
}
impl From<FromHexError> for HttpError {
    fn from(_e: FromHexError) -> Self {
        //HttpError::from(e.description().to_string())
        HttpError::from("Invalid hex string".to_string())
    }
}
impl From<bitcoin::hashes::hex::HexToArrayError> for HttpError {
    fn from(_e: bitcoin::hashes::hex::HexToArrayError) -> Self {
        HttpError::from("Invalid hex hash".to_string())
    }
}
impl From<bitcoin::address::ParseError> for HttpError {
    fn from(_e: bitcoin::address::ParseError) -> Self {
        //HttpError::from(e.description().to_string())
        HttpError::from("Invalid Bitcoin address".to_string())
    }
}
impl From<errors::Error> for HttpError {
    fn from(e: errors::Error) -> Self {
        warn!("errors::Error: {:?}", e);
        // Downstream daemon failures on REST proxy paths are not client 400s.
        match e.kind() {
            errors::ErrorKind::DaemonBusy(_) => {
                return HttpError(StatusCode::SERVICE_UNAVAILABLE, e.to_string());
            }
            errors::ErrorKind::DaemonUnavailable(_) => {
                return HttpError(StatusCode::GATEWAY_TIMEOUT, e.to_string());
            }
            errors::ErrorKind::Connection(msg) => {
                return HttpError(StatusCode::GATEWAY_TIMEOUT, msg.clone());
            }
            _ => {}
        }
        match e.description().to_string().as_ref() {
            "getblock RPC error: {\"code\":-5,\"message\":\"Block not found\"}" => {
                HttpError::not_found("Block not found".to_string())
            }
            _ => HttpError::from(e.to_string()),
        }
    }
}
impl From<serde_json::Error> for HttpError {
    fn from(e: serde_json::Error) -> Self {
        HttpError::from(e.to_string())
    }
}
impl From<encode::Error> for HttpError {
    fn from(e: encode::Error) -> Self {
        HttpError::from(e.to_string())
    }
}
impl From<std::string::FromUtf8Error> for HttpError {
    fn from(e: std::string::FromUtf8Error) -> Self {
        HttpError::from(e.to_string())
    }
}
#[cfg(feature = "liquid")]
impl From<address::AddressError> for HttpError {
    fn from(e: address::AddressError) -> Self {
        HttpError::from(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{TxidLocation, confirmed_after_txid, mining_rest_disabled_error};
    use crate::chain::Txid;
    use crate::rest::HttpError;
    #[cfg(not(feature = "liquid"))]
    use bitcoin::consensus::encode;
    use hyper::StatusCode;
    use nostr::prelude::*;
    use serde_json::Value;
    use std::collections::HashMap;

    #[test]
    fn mining_rest_disabled_is_forbidden() {
        let err = mining_rest_disabled_error(false).expect("forbidden when mining REST is off");
        assert_eq!(err.0, StatusCode::FORBIDDEN);
        assert!(mining_rest_disabled_error(true).is_none());
    }

    /// Named contract: REST paths that proxy to bitcoind (broadcast, package,
    /// block-template, testmempoolaccept) map daemon occupancy to HTTP 503 and
    /// a missing or timed-out daemon to HTTP 504. Electrum JSON-RPC stays JSON
    /// on the wire, not these HTTP statuses.
    #[test]
    fn daemon_proxy_failures_map_to_503_and_504() {
        use crate::errors::{Error, ErrorKind};

        let busy = HttpError::from(Error::from(ErrorKind::DaemonBusy(
            "all client RPC slots are in use".to_string(),
        )));
        assert_eq!(busy.0, StatusCode::SERVICE_UNAVAILABLE);

        let unavailable = HttpError::from(Error::from(ErrorKind::DaemonUnavailable(
            "sendrawtransaction failed".to_string(),
        )));
        assert_eq!(unavailable.0, StatusCode::GATEWAY_TIMEOUT);

        let rejected = HttpError::from("min relay fee not met".to_string());
        assert_eq!(rejected.0, StatusCode::BAD_REQUEST);
    }

    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    fn npub_of(keys: &Keys) -> String {
        keys.public_key().to_bech32().unwrap()
    }

    fn write_allowlist(dir: &tempfile::TempDir, npubs: &[&str]) -> std::path::PathBuf {
        let path = dir.path().join("allowlist");
        let mut body = String::new();
        for n in npubs {
            body.push_str(n);
            body.push('\n');
        }
        std::fs::write(&path, body).unwrap();
        path
    }

    fn sign_header(
        keys: &nostr::key::Keys,
        method: nostr::nips::nip98::HttpMethod,
        url: &str,
        created_at: u64,
    ) -> String {
        use base64::Engine as _;
        use nostr::nips::nip98::HttpData;
        use nostr::prelude::*;
        let parsed = Url::parse(url).expect("url");
        let data = HttpData::new(parsed, method);
        let event = data
            .into_event_builder()
            .custom_created_at(Timestamp::from(created_at))
            .finalize(keys)
            .expect("sign");
        let json = serde_json::to_vec(&event).expect("json");
        format!(
            "Nostr {}",
            base64::engine::general_purpose::STANDARD.encode(&json)
        )
    }

    /// Named contract: HTTP and WS gate use the live allowlist. Localhost is
    /// not an exception. Empty allowlist is 401 except public-health tip routes.
    #[test]
    fn http_ws_gate_uses_live_allowlist() {
        use super::{HttpAuthOutcome, http_ws_auth_gate};
        use crate::auth::Allowlist;
        use nostr::nips::nip98::HttpMethod;

        let keys = Keys::generate();
        let dir = tempfile::tempdir().unwrap();
        let path = write_allowlist(&dir, &[&npub_of(&keys)]);
        let allow = Allowlist::load(&path).unwrap();
        let url = "http://127.0.0.1:3000/api/v1/ws";
        let t = now();
        let header = sign_header(&keys, HttpMethod::GET, url, t);
        let out = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/api/v1/ws",
                authorization: Some(&header),
                absolute_url: url,
                body: b"",
                now_unix: t,
            },
            false,
            &allow,
        )
        .expect("listed npub on WS upgrade");
        match out {
            HttpAuthOutcome::Pubkey(_) => {}
            other => panic!("expected pubkey, got {:?}", other),
        }

        std::fs::write(&path, "").unwrap();
        allow.reload().unwrap();
        let header2 = sign_header(&keys, HttpMethod::GET, url, now());
        let err = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/api/v1/ws",
                authorization: Some(&header2),
                absolute_url: url,
                body: b"",
                now_unix: now(),
            },
            false,
            &allow,
        )
        .unwrap_err();
        assert_eq!(err, crate::auth::AuthError::NotAllowlisted);
    }

    #[test]
    fn http_ws_gate_empty_allowlist_is_401_even_localhost() {
        use super::http_ws_auth_gate;
        use crate::auth::Allowlist;
        use nostr::nips::nip98::HttpMethod;

        let keys = Keys::generate();
        let dir = tempfile::tempdir().unwrap();
        let path = write_allowlist(&dir, &[]);
        let allow = Allowlist::load(&path).unwrap();
        let url = "http://127.0.0.1/blocks/tip/hash";
        let header = sign_header(&keys, HttpMethod::GET, url, now());
        let err = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/blocks/tip/hash",
                authorization: Some(&header),
                absolute_url: url,
                body: b"",
                now_unix: now(),
            },
            false,
            &allow,
        )
        .unwrap_err();
        assert_eq!(err, crate::auth::AuthError::NotAllowlisted);

        let err = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/tx/abc",
                authorization: None,
                absolute_url: "http://127.0.0.1/tx/abc",
                body: b"",
                now_unix: now(),
            },
            false,
            &allow,
        )
        .unwrap_err();
        assert_eq!(err, crate::auth::AuthError::MissingHeader);
    }

    #[test]
    fn http_ws_gate_public_health_allows_tip_without_auth() {
        use super::{HttpAuthOutcome, http_ws_auth_gate};
        use crate::auth::Allowlist;

        let dir = tempfile::tempdir().unwrap();
        let path = write_allowlist(&dir, &[]);
        let allow = Allowlist::load(&path).unwrap();
        let out = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/blocks/tip/hash",
                authorization: None,
                absolute_url: "http://example/blocks/tip/hash",
                body: b"",
                now_unix: now(),
            },
            true,
            &allow,
        )
        .unwrap();
        assert_eq!(out, HttpAuthOutcome::PublicHealth);
        let out = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/blocks/tip/height",
                authorization: None,
                absolute_url: "http://example/blocks/tip/height",
                body: b"",
                now_unix: now(),
            },
            true,
            &allow,
        )
        .unwrap();
        assert_eq!(out, HttpAuthOutcome::PublicHealth);
        let err = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/block-template",
                authorization: None,
                absolute_url: "http://example/block-template",
                body: b"",
                now_unix: now(),
            },
            true,
            &allow,
        )
        .unwrap_err();
        assert_eq!(err, crate::auth::AuthError::MissingHeader);
    }

    #[test]
    fn reconstruct_absolute_url_uses_host_and_forwarded_proto() {
        use super::reconstruct_absolute_url;
        assert_eq!(
            reconstruct_absolute_url(Some("https"), Some("splora.example"), "/electrum"),
            "https://splora.example/electrum"
        );
        assert_eq!(
            reconstruct_absolute_url(Some("https, http"), Some("splora.example"), "/api/v1/ws"),
            "https://splora.example/api/v1/ws"
        );
        assert_eq!(
            reconstruct_absolute_url(None, Some("127.0.0.1:3000"), "/blocks/tip/hash"),
            "http://127.0.0.1:3000/blocks/tip/hash"
        );
    }

    /// Named contract: empty allowlist is 401 on `/api/v1/ws`; listed npub plus
    /// websocket headers is 101. This tests the upgrade decision, not a live
    /// hyper SWITCHING_PROTOCOLS handshake.
    #[test]
    fn mwck_upgrade_requires_live_allowlist() {
        use super::{HttpAuthOutcome, http_ws_auth_gate, mwck_upgrade_http_status};
        use crate::auth::Allowlist;
        use nostr::nips::nip98::HttpMethod;

        let keys = Keys::generate();
        let dir = tempfile::tempdir().unwrap();
        let empty = write_allowlist(&dir, &[]);
        let allow_empty = Allowlist::load(&empty).unwrap();
        let url = "http://127.0.0.1:3000/api/v1/ws";
        let t = now();
        let header = sign_header(&keys, HttpMethod::GET, url, t);
        let gate = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/api/v1/ws",
                authorization: Some(&header),
                absolute_url: url,
                body: b"",
                now_unix: t,
            },
            false,
            &allow_empty,
        );
        assert_eq!(
            mwck_upgrade_http_status(gate, true, true),
            StatusCode::UNAUTHORIZED
        );

        let path = write_allowlist(&dir, &[&npub_of(&keys)]);
        let allow = Allowlist::load(&path).unwrap();
        let header = sign_header(&keys, HttpMethod::GET, url, t);
        let gate = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/api/v1/ws",
                authorization: Some(&header),
                absolute_url: url,
                body: b"",
                now_unix: t,
            },
            false,
            &allow,
        );
        match &gate {
            Ok(HttpAuthOutcome::Pubkey(_)) => {}
            other => panic!("expected listed pubkey, got {:?}", other),
        }
        assert_eq!(
            mwck_upgrade_http_status(gate.clone(), true, true),
            StatusCode::SWITCHING_PROTOCOLS
        );
        assert_eq!(
            mwck_upgrade_http_status(gate.clone(), false, true),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            mwck_upgrade_http_status(gate, true, false),
            StatusCode::BAD_REQUEST
        );

        std::fs::write(&path, "").unwrap();
        allow.reload().unwrap();
        let header2 = sign_header(&keys, HttpMethod::GET, url, now());
        let gate2 = http_ws_auth_gate(
            &super::HttpWsAuthRequest {
                method: "GET",
                path: "/api/v1/ws",
                authorization: Some(&header2),
                absolute_url: url,
                body: b"",
                now_unix: now(),
            },
            false,
            &allow,
        );
        assert_eq!(
            mwck_upgrade_http_status(gate2, true, true),
            StatusCode::UNAUTHORIZED
        );
    }

    /// Named contract: a live hyper 1 HTTP/1.1 server (not the gate helper)
    /// returns 401 on empty allowlist GET /api/v1/ws, 101 for a listed npub,
    /// and closes the socket after an allowlist reload drops that npub. This
    /// fixture is not a full indexer.
    #[tokio::test]
    async fn live_hyper_ws_101_handshake_allowlist() {
        use super::handle_mwck_upgrade;
        use crate::auth::Allowlist;
        use crate::http_types::{HttpRequest, http1_builder_with_header_read_timeout};
        use crate::mwck::MwckHub;
        use futures_util::{SinkExt, StreamExt};
        use hyper::service::service_fn;
        use hyper_util::rt::TokioIo;
        use nostr::nips::nip98::HttpMethod;
        use std::sync::Arc;
        use std::time::Duration;
        use tokio::net::{TcpListener, TcpStream};
        use tokio_tungstenite::client_async;
        use tokio_tungstenite::tungstenite::Error as WsError;
        use tokio_tungstenite::tungstenite::Message;
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;

        let keys = Keys::generate();
        let dir = tempfile::tempdir().unwrap();
        let path = write_allowlist(&dir, &[]);
        // Allowlist::load already returns Arc<Allowlist>.
        let allow = Allowlist::load(&path).unwrap();
        let allow_server = Arc::clone(&allow);

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let listener = TcpListener::from_std(listener).expect("from_std");
        let hub = MwckHub::handshake_fixture();
        let server = tokio::spawn(async move {
            loop {
                let (stream, _) = match listener.accept().await {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let allow = Arc::clone(&allow_server);
                let hub = Arc::clone(&hub);
                let io = TokioIo::new(stream);
                let builder = http1_builder_with_header_read_timeout(Duration::from_secs(10));
                tokio::spawn(async move {
                    let svc = service_fn(move |req: HttpRequest| {
                        let allow = Arc::clone(&allow);
                        let hub = Arc::clone(&hub);
                        async move {
                            Ok::<_, hyper::Error>(handle_mwck_upgrade(req, allow, hub, false).await)
                        }
                    });
                    let _ = builder.serve_connection(io, svc).with_upgrades().await;
                });
            }
        });
        for _ in 0..50 {
            if TcpStream::connect(addr).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let http_url = format!("http://{}/api/v1/ws", addr);
        let ws_url = format!("ws://{}/api/v1/ws", addr);

        async fn handshake(
            addr: std::net::SocketAddr,
            ws_url: &str,
            auth: &str,
        ) -> Result<
            (
                tokio_tungstenite::WebSocketStream<TcpStream>,
                tokio_tungstenite::tungstenite::http::Response<Option<Vec<u8>>>,
            ),
            WsError,
        > {
            let mut req = ws_url.into_client_request().expect("ws request");
            req.headers_mut().insert(
                tokio_tungstenite::tungstenite::http::header::AUTHORIZATION,
                auth.parse().expect("auth header"),
            );
            let stream = TcpStream::connect(addr).await.expect("connect");
            client_async(req, stream).await
        }

        let header = sign_header(&keys, HttpMethod::GET, &http_url, now());
        match handshake(addr, &ws_url, &header).await {
            Err(WsError::Http(resp)) => {
                assert_eq!(resp.status().as_u16(), StatusCode::UNAUTHORIZED.as_u16());
            }
            other => panic!("empty allowlist must be HTTP 401, got {:?}", other),
        }

        std::fs::write(&path, format!("{}\n", npub_of(&keys))).unwrap();
        allow.reload().unwrap();
        let header = sign_header(&keys, HttpMethod::GET, &http_url, now());
        let (mut ws, resp) = handshake(addr, &ws_url, &header)
            .await
            .expect("listed npub yields a live 101 handshake");
        assert_eq!(
            resp.status().as_u16(),
            StatusCode::SWITCHING_PROTOCOLS.as_u16()
        );

        std::fs::write(&path, "").unwrap();
        allow.reload().unwrap();
        let _ = ws.send(Message::Text("{}".into())).await;
        let closed = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match ws.next().await {
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return true,
                    Some(Ok(_)) => {}
                }
            }
        })
        .await
        .expect("socket must close after allowlist reload drop");
        assert!(closed);

        server.abort();
    }

    /// Named contract: production REST uses hyper 1
    /// `http1::Builder::header_read_timeout` plus `TokioTimer` for 10 seconds.
    /// This module does not compile if that helper is missing. Default with a
    /// timer is 30 seconds. Callers must pass the 10 second constant.
    #[test]
    fn http1_header_read_timeout_is_ten_seconds() {
        assert_eq!(
            super::HTTP1_HEADER_READ_TIMEOUT,
            std::time::Duration::from_secs(10)
        );
        let _apply: fn(std::time::Duration) -> hyper::server::conn::http1::Builder =
            crate::http_types::http1_builder_with_header_read_timeout;
        let _ = _apply(super::HTTP1_HEADER_READ_TIMEOUT);
    }

    /// Named contract: a live hyper 1 HTTP/1.1 server with a short
    /// `header_read_timeout` closes a client that never finishes the HTTP/1
    /// request line. Same helper REST and queue unix listeners call. This
    /// fixture is not a full indexer.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn http1_header_read_timeout_closes_incomplete_request_line() {
        use crate::http_types::{HttpRequest, full_body, http1_builder_with_header_read_timeout};
        use hyper::Response;
        use hyper::service::service_fn;
        use hyper_util::rt::TokioIo;
        use std::io::{Read, Write};
        use std::time::Duration;
        use tokio::net::TcpListener;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let listener = TcpListener::from_std(listener).expect("from_std");
        let short = Duration::from_millis(400);
        let server = tokio::spawn(async move {
            loop {
                let (stream, _) = match listener.accept().await {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let io = TokioIo::new(stream);
                let builder = http1_builder_with_header_read_timeout(short);
                tokio::spawn(async move {
                    let svc = service_fn(|_req: HttpRequest| async {
                        Ok::<_, hyper::Error>(Response::new(full_body("ok")))
                    });
                    let _ = builder.serve_connection(io, svc).await;
                });
            }
        });
        for _ in 0..50 {
            if std::net::TcpStream::connect(addr).is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let mut stream = std::net::TcpStream::connect(addr).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(b"GET / ").expect("partial request line");
        stream.flush().ok();
        let mut buf = [0u8; 16];
        match stream.read(&mut buf) {
            Ok(0) => {}
            Err(e)
                if e.kind() == std::io::ErrorKind::ConnectionReset
                    || e.kind() == std::io::ErrorKind::BrokenPipe
                    || e.kind() == std::io::ErrorKind::UnexpectedEof => {}
            Ok(n) => panic!("server must close on incomplete headers, wrote {} bytes", n),
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                panic!("header-read timeout did not close the connection: {}", e)
            }
            Err(e) => panic!("unexpected read error: {}", e),
        }
        server.abort();
    }

    /// Named contract: query `max_txs` is `min()`'d against the existing REST
    /// knobs (`rest_default_max_mempool_txs` 50, `rest_default_chain_txs_per_page`
    /// 25, `rest_default_max_address_summary_txs` 5000,
    /// `rest_max_mempool_page_size` 1000, `rest_max_mempool_txid_page_size`
    /// 10000). A huge `max_txs` is clamped. Address summary default stays 5000.
    /// This is not mononaut/page-sizes `MAX_HISTORY_TXS = 100`.
    #[test]
    fn huge_max_txs_is_clamped_to_rest_knobs_summary_default_stays_5000() {
        let mut query_params = HashMap::new();
        query_params.insert("max_txs".to_string(), "999999".to_string());

        assert_eq!(super::clamp_query_max_txs(&query_params, 50), 50);
        assert_eq!(super::clamp_query_max_txs(&query_params, 25), 25);
        assert_eq!(super::clamp_query_max_txs(&query_params, 1000), 1000);
        assert_eq!(super::clamp_query_max_txs(&query_params, 10000), 10000);

        let summary_cap = 5000;
        assert_eq!(super::clamp_query_max_txs(&query_params, summary_cap), 5000);
        assert_ne!(super::clamp_query_max_txs(&query_params, summary_cap), 100);

        let empty = HashMap::new();
        assert_eq!(super::clamp_query_max_txs(&empty, summary_cap), 5000);

        query_params.insert("max_txs".to_string(), "10".to_string());
        assert_eq!(super::clamp_query_max_txs(&query_params, 50), 10);

        query_params.insert("max_txs".to_string(), "aaa".to_string());
        assert_eq!(super::clamp_query_max_txs(&query_params, 50), 50);
    }

    #[test]
    fn test_parse_query_param() {
        let mut query_params = HashMap::new();

        query_params.insert("limit", "10");
        let limit = query_params
            .get("limit")
            .map_or(10u32, |el| el.parse().unwrap_or(10u32))
            .min(30u32);
        assert_eq!(10, limit);

        query_params.insert("limit", "100");
        let limit = query_params
            .get("limit")
            .map_or(10u32, |el| el.parse().unwrap_or(10u32))
            .min(30u32);
        assert_eq!(30, limit);

        query_params.insert("limit", "5");
        let limit = query_params
            .get("limit")
            .map_or(10u32, |el| el.parse().unwrap_or(10u32))
            .min(30u32);
        assert_eq!(5, limit);

        query_params.insert("limit", "aaa");
        let limit = query_params
            .get("limit")
            .map_or(10u32, |el| el.parse().unwrap_or(10u32))
            .min(30u32);
        assert_eq!(10, limit);

        query_params.remove("limit");
        let limit = query_params
            .get("limit")
            .map_or(10u32, |el| el.parse().unwrap_or(10u32))
            .min(30u32);
        assert_eq!(10, limit);
    }

    #[test]
    fn test_parse_value_param() {
        let v: Value = json!({ "confirmations": 10 });

        let confirmations = v
            .get("confirmations")
            .and_then(|el| el.as_u64())
            .ok_or(HttpError::from(
                "confirmations absent or not a u64".to_string(),
            ))
            .unwrap();

        assert_eq!(10, confirmations);

        let err = v
            .get("notexist")
            .and_then(|el| el.as_u64())
            .ok_or(HttpError::from("notexist absent or not a u64".to_string()));

        assert!(err.is_err());
    }

    #[test]
    fn test_confirmed_after_txid_uses_chain_cursor_only() {
        let txid: Txid = "0000000000000000000000000000000000000000000000000000000000000001"
            .parse()
            .unwrap();

        assert_eq!(
            confirmed_after_txid(&TxidLocation::Mempool, Some(&txid)),
            None
        );
        assert_eq!(confirmed_after_txid(&TxidLocation::None, Some(&txid)), None);
        assert_eq!(
            confirmed_after_txid(&TxidLocation::Chain(123), Some(&txid)),
            Some(&txid)
        );
    }

    #[test]
    fn test_confirmed_after_txid_allows_mempool_chain_boundary_progress() {
        let txid: Txid = "0000000000000000000000000000000000000000000000000000000000000002"
            .parse()
            .unwrap();

        // If a mempool cursor returns no newer mempool txs, confirmed history
        // must start from the newest confirmed tx instead of seeking this txid.
        assert_eq!(
            confirmed_after_txid(&TxidLocation::Mempool, Some(&txid)),
            None
        );
    }

    #[test]
    fn test_difficulty_new() {
        use super::difficulty_new;

        let vectors = [
            (
                // bits in header
                0x17053894,
                // expected output (Rust)
                53911173001054.586,
                // Block hash where found (for getblockheader)
                "0000000000000000000050b050758dd2ccb0ba96ad5e95db84efd2f6c05e4e90",
                // difficulty returned by Bitcoin Core v25
                "53911173001054.59",
            ),
            (
                0x1a0c2a12,
                1379192.2882280778,
                "0000000000000bc7636ffbc1cf90cf4a2674de7fcadbc6c9b63d31f07cb3c2c2",
                "1379192.288228078",
            ),
            (
                0x19262222,
                112628548.66634709,
                "000000000000000996b1f06771a81bcf7b15c5f859b6f8329016f01b0442ca72",
                "112628548.6663471",
            ),
            (
                0x1d00c428,
                1.3050621315915245,
                "0000000034014d731a3e1ad6078662ce19b08179dcc7ec0f5f717d4b58060736",
                "1.305062131591525",
            ),
            (
                0,
                f64::INFINITY,
                "[No Blockhash]",
                "[No Core difficulty, just checking edge cases]",
            ),
            (
                0x00000001,
                4.523059468369196e74,
                "[No Blockhash]",
                "[No Core difficulty, just checking edge cases]",
            ),
            (
                0x1d00ffff,
                1.0,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET]",
            ),
            (
                0x1c7fff80,
                2.0,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET >> 1]",
            ),
            (
                0x1b00ffff,
                65536.0,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET >> 16]",
            ),
            (
                0x1a7fff80,
                131072.0,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET >> 17]",
            ),
            (
                0x1d01fffe,
                0.5,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET << 1]",
            ),
            (
                0x1f000080,
                0.007812380790710449,
                "[No Blockhash]",
                "[No Core difficulty, just checking 2**255]",
            ),
            (
                0x1e00ffff,
                0.00390625, // 2.0**-8
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET << 8]",
            ),
            (
                0x1e00ff00,
                0.0039215087890625,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET << 8 - two `f` chars]",
            ),
            (
                0x1f0000ff,
                0.0039215087890625,
                "[No Blockhash]",
                "[No Core difficulty, just checking MAX_TARGET << 8]",
            ),
        ];

        let to_bh = |b| bitcoin::block::Header {
            version: bitcoin::block::Version::ONE,
            prev_blockhash: "0000000000000000000000000000000000000000000000000000000000000000"
                .parse()
                .unwrap(),
            merkle_root: "0000000000000000000000000000000000000000000000000000000000000000"
                .parse()
                .unwrap(),
            time: 0,
            bits: bitcoin::CompactTarget::from_consensus(b),
            nonce: 0,
        };

        for (bits, expected, hash, core_difficulty) in vectors {
            let result = difficulty_new(&to_bh(bits));
            assert_eq!(
                result, expected,
                "Block {} difficulty is {} but Core difficulty is {}",
                hash, result, core_difficulty,
            );
        }
    }

    /// BIP173 P2WPKH vectors. testnet / signet / testnet4 / testnet5 share `tb`.
    #[cfg(not(feature = "liquid"))]
    const REST_TB_P2WPKH: &str = "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx";
    #[cfg(not(feature = "liquid"))]
    const REST_BC_P2WPKH: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";

    /// Named contract: REST address matching accepts `Network::Testnet5` the
    /// same way testnet, signet, and testnet4 already do (`tb` / testnet-family).
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn rest_serves_testnet5_network() {
        use super::address_to_scripthash;
        use crate::chain::Network;

        let expected = address_to_scripthash(REST_TB_P2WPKH, Network::Testnet)
            .expect("REST already accepts a testnet tb address");
        assert_eq!(
            address_to_scripthash(REST_TB_P2WPKH, Network::Signet).expect("signet tb"),
            expected
        );
        assert_eq!(
            address_to_scripthash(REST_TB_P2WPKH, Network::Testnet4).expect("testnet4 tb"),
            expected
        );
        assert_eq!(
            address_to_scripthash(REST_TB_P2WPKH, Network::Testnet5)
                .expect("REST must accept a testnet-family address on Network::Testnet5"),
            expected
        );

        let err = address_to_scripthash(REST_BC_P2WPKH, Network::Testnet5).unwrap_err();
        assert_eq!(err.0, StatusCode::BAD_REQUEST);
        assert_eq!(err.1, "Address on invalid network");
    }

    /// Named contract: REST address matching accepts `Network::Xbt` the same
    /// way bitcoin already does (`bc` / mainnet version bytes).
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn rest_serves_xbt_network() {
        use super::address_to_scripthash;
        use crate::chain::Network;

        let expected = address_to_scripthash(REST_BC_P2WPKH, Network::Bitcoin)
            .expect("REST already accepts a bitcoin bc address");
        assert_eq!(
            address_to_scripthash(REST_BC_P2WPKH, Network::Xbt)
                .expect("REST must accept a mainnet address on Network::Xbt"),
            expected
        );

        let err = address_to_scripthash(REST_TB_P2WPKH, Network::Xbt).unwrap_err();
        assert_eq!(err.0, StatusCode::BAD_REQUEST);
        assert_eq!(err.1, "Address on invalid network");
    }

    /// Knots `block_header_v2.json` profile 0 (synthetic 164-byte header).
    #[cfg(not(feature = "liquid"))]
    const REST_XBT_V2_HEADER_HEX: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211efcdab89ffeeddccbbaa998877665544332211005802000003001c000000000000000000000000000000000040d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
    #[cfg(not(feature = "liquid"))]
    const REST_XBT_V2_BLAKE2B_HASH: &str =
        "4b495dcf05d70a49785b799b22284fbcd9dd1209237c53c87e4674b15587d704";

    #[cfg(not(feature = "liquid"))]
    fn rest_xbt_v2_header_entry() -> crate::util::HeaderEntry {
        use crate::chain::{BlockHash, BlockHeader, Network};
        use crate::util::{HeaderList, decode_indexed_header, header_hash_with_extra};
        use crate::xbt_header::{XBT_HEADER_LEN, decode_header, header_hash};
        use bitcoin::hashes::Hash;

        let bytes = hex::decode(REST_XBT_V2_HEADER_HEX).expect("xbt v2 fixture hex");
        assert_eq!(bytes.len(), XBT_HEADER_LEN);
        let xbt = decode_header(&bytes).expect("xbt_header::decode_header");
        assert_eq!(header_hash(&xbt).to_string(), REST_XBT_V2_BLAKE2B_HASH);

        let (header, extra) = decode_indexed_header(Network::Xbt, &bytes).expect("indexed header");
        let extra = extra.expect("164-byte extra");
        let hash = header_hash_with_extra(&header, Some(&extra));
        assert_eq!(hash.to_string(), REST_XBT_V2_BLAKE2B_HASH);

        let dummy_prev = BlockHeader {
            version: bitcoin::block::Version::ONE,
            prev_blockhash: BlockHash::from_byte_array([0u8; 32]),
            merkle_root: bitcoin::TxMerkleNode::from_byte_array([0u8; 32]),
            time: 0,
            bits: bitcoin::CompactTarget::from_consensus(0x1d00ffff),
            nonce: 0,
        };
        let mut map = HashMap::new();
        map.insert(header.prev_blockhash, (dummy_prev, None));
        map.insert(hash, (header, Some(extra)));
        HeaderList::new_with_extra(map, hash)
            .header_by_blockhash(&hash)
            .expect("indexed XBT v2 tip")
            .clone()
    }

    #[cfg(not(feature = "liquid"))]
    fn rest_bitcoin_genesis_header_entry() -> crate::util::HeaderEntry {
        use crate::util::HeaderList;
        let genesis = bitcoin::blockdata::constants::genesis_block(bitcoin::Network::Bitcoin);
        HeaderList::empty()
            .order(vec![genesis.header])
            .into_iter()
            .next()
            .expect("genesis header entry")
    }

    /// Named contract: REST block JSON `id` is the indexed BLAKE2b hash, not
    /// SHA256d of the 80-byte prefix.
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn rest_block_value_id_uses_header_entry_hash_for_xbt() {
        use crate::util::{BlockHeaderMeta, BlockMeta};

        let entry = rest_xbt_v2_header_entry();
        let blake = entry.hash().to_string();
        let sha256d = entry.header().block_hash().to_string();
        assert_ne!(blake, sha256d);
        assert_eq!(blake, REST_XBT_V2_BLAKE2B_HASH);

        let value = super::BlockValue::new(BlockHeaderMeta {
            header_entry: entry,
            meta: BlockMeta {
                tx_count: 1,
                size: 164,
                weight: 320,
                pool: None,
            },
            mtp: 0,
        });
        assert_eq!(value.id, blake);
        assert_ne!(value.id, sha256d);
        assert_eq!(value.weight, 320);
        assert_ne!(value.version & 0x8000_0000, 0);
    }

    /// Named contract: `GET /block/:hash/header` is 164 wire bytes (328 hex).
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn rest_block_header_endpoint_returns_164_wire_bytes_for_xbt() {
        let entry = rest_xbt_v2_header_entry();
        let hex = super::rest_block_header_hex(&entry);
        assert_eq!(hex.len(), 328);
        assert_eq!(hex, hex::encode(entry.wire_bytes()));
        assert_eq!(entry.wire_bytes().len(), 164);
        assert_ne!(hex, hex::encode(encode::serialize(entry.header())));
    }

    /// Named contract: Bitcoin headers stay 80 bytes (160 hex).
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn rest_block_header_endpoint_stays_80_bytes_for_bitcoin() {
        let entry = rest_bitcoin_genesis_header_entry();
        let hex = super::rest_block_header_hex(&entry);
        assert_eq!(hex.len(), 160);
        assert_eq!(entry.wire_bytes().len(), 80);
        assert_eq!(hex, hex::encode(entry.wire_bytes()));
        assert_eq!(hex, hex::encode(encode::serialize(entry.header())));
    }

    /// Named contract: merkleblock-proof height lookup and serialization use
    /// the indexed HeaderEntry (BLAKE2b hash, 164-byte wire header).
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn rest_merkleblock_proof_uses_indexed_header_entry_for_xbt() {
        use bitcoin::hashes::Hash;
        use bitcoin::merkle_tree::MerkleBlock;

        let entry = rest_xbt_v2_header_entry();
        let txid = Txid::from_byte_array([1u8; 32]);
        let merkleblock =
            MerkleBlock::from_header_txids_with_predicate(entry.header(), &[txid], |t| *t == txid);
        let sha256d = merkleblock.header.block_hash();
        assert_ne!(sha256d, *entry.hash());

        let lookup = super::rest_merkleblock_lookup_hash(&entry, &merkleblock);
        assert_eq!(lookup, *entry.hash());
        assert_ne!(lookup, sha256d);

        let hex = super::rest_merkleblock_proof_hex(&entry, &merkleblock);
        let wire = entry.wire_bytes();
        assert_eq!(wire.len(), 164);
        assert!(
            hex.starts_with(&hex::encode(&wire)),
            "merkleblock proof must start with the 164-byte indexed wire header"
        );
        let legacy = encode::serialize(&merkleblock);
        assert_eq!(
            legacy.len().saturating_sub(80) + 164,
            hex::decode(&hex).unwrap().len()
        );
    }

    /// Named contract: [`super::handle_one_rest_request`] returns HTTP 413
    /// without an unbounded collect. Polled bytes stay at the cap.
    #[tokio::test]
    async fn handle_one_rest_request_oversized_body_returns_413_without_unbounded_collect() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        use crate::http_types::{CountingBody, MAX_BODY_SIZE};
        use http_body_util::BodyExt;

        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[MAX_BODY_SIZE, 1, 1024], Arc::clone(&polled));
        let req = hyper::Request::post("/tx").body(body).unwrap();
        let err = super::collect_one_rest_request_body(req)
            .await
            .expect_err("oversize REST body must be 413");
        assert_eq!(err.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let text = err.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&text[..], b"Request body too large");
        let n = polled.load(Ordering::SeqCst);
        assert!(
            n <= MAX_BODY_SIZE + 1,
            "polled bytes must stay at the cap, polled {n}"
        );
        assert_eq!(
            super::REQUEST_BODY_TIMEOUT,
            std::time::Duration::from_secs(30)
        );
    }

    fn rest_test_config() -> crate::config::Config {
        #[cfg(not(feature = "liquid"))]
        let args = [
            "splora",
            "--daemon-dir",
            "/tmp/splora-rest-pr02-daemon",
            "--db-dir",
            "/tmp/splora-rest-pr02-db",
        ];
        #[cfg(feature = "liquid")]
        let args = [
            "splora",
            "--daemon-dir",
            "/tmp/splora-rest-pr02-daemon",
            "--db-dir",
            "/tmp/splora-rest-pr02-db",
            "--network",
            "liquid",
        ];
        let m = crate::config::Config::indexer_clap_app()
            .try_get_matches_from(args)
            .expect("test config clap");
        crate::config::Config::from_matches(&m, false)
    }

    /// Named contract: reorgs where the tx height is above the tip must not
    /// underflow. CONF_FINAL is 10.
    #[test]
    fn ttl_for_heights_does_not_underflow_on_reorg() {
        assert_eq!(super::CONF_FINAL, 10);
        assert_eq!(super::ttl_for_heights(100, Some(105)), super::TTL_SHORT);
        assert_eq!(super::ttl_for_heights(100, Some(91)), super::TTL_SHORT);
        assert_eq!(super::ttl_for_heights(100, Some(90)), super::TTL_LONG);
        assert_eq!(super::ttl_for_heights(100, None), super::TTL_SHORT);
    }

    /// Named contract: Liquid decimal supply uses checked 10u32.pow. Precision
    /// 10 and above is an HttpError, not a panic.
    #[cfg(feature = "liquid")]
    #[test]
    fn liquid_decimal_supply_checked_pow_rejects_precision_ge_10() {
        assert!(10u32.checked_pow(10).is_none());
        let err = super::liquid_decimal_supply_scale(10).expect_err("precision 10 overflows u32");
        assert_eq!(err.0, StatusCode::BAD_REQUEST);
        assert!(super::liquid_decimal_supply_scale(9).is_ok());
        let src = include_str!("rest.rs");
        let product = src
            .split("#[cfg(test)]\nmod tests {")
            .next()
            .expect("product source before tests module");
        assert!(
            product.contains("checked_pow"),
            "liquid decimal supply must use checked exponentiation"
        );
        let unbounded = format!("{}{}", "10u32", ".pow(");
        assert!(
            !product.contains(&unbounded),
            "liquid decimal supply must not call unbounded u32 exponentiation"
        );
    }

    /// Named contract: an invalid --cors value is ignored. X-Powered-By stays.
    #[test]
    fn apply_common_headers_ignores_invalid_cors() {
        assert!(super::cors_origin_header("\n").is_none());
        let star = super::cors_origin_header("*").expect("star origin is a valid header");
        assert_eq!(star, "*");

        let mut config = rest_test_config();
        config.cors = Some("\n".to_string());
        let mut resp = hyper::Response::builder()
            .status(StatusCode::OK)
            .body(crate::http_types::empty_body())
            .unwrap();
        super::apply_common_headers(&mut resp, &config);
        assert_eq!(
            resp.headers()
                .get("X-Powered-By")
                .and_then(|v| v.to_str().ok()),
            Some(crate::config::VERSION_STRING.as_str())
        );
        assert!(resp.headers().get("Access-Control-Allow-Origin").is_none());
    }

    /// Named contract: REST 413 and 408 collect errors get common headers and
    /// a duration sample. payload_too_large_response alone has no X-Powered-By.
    #[tokio::test]
    async fn rest_413_and_408_apply_common_headers_and_duration() {
        use std::sync::Arc;
        use std::sync::atomic::AtomicUsize;

        use crate::http_types::{CountingBody, MAX_BODY_SIZE};
        use prometheus::{HistogramOpts, HistogramVec};

        let raw_413 = crate::http_types::payload_too_large_response();
        assert_eq!(raw_413.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(
            raw_413.headers().get("X-Powered-By").is_none(),
            "raw 413 from payload_too_large_response must not already set X-Powered-By"
        );

        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[MAX_BODY_SIZE, 1, 1024], Arc::clone(&polled));
        let req = hyper::Request::post("/tx").body(body).unwrap();
        let collected_413 = super::collect_one_rest_request_body(req)
            .await
            .expect_err("oversize REST body must be 413");
        assert_eq!(collected_413.status(), StatusCode::PAYLOAD_TOO_LARGE);

        let config = rest_test_config();
        let metric = HistogramVec::new(
            HistogramOpts::new(
                "splora_rest_collect_error_headers",
                "REST collect-error header test",
            ),
            &["method"],
        )
        .unwrap();
        let hist_413 = metric.with_label_values(&["all_methods"]);
        assert_eq!(hist_413.get_sample_count(), 0);
        let resp_413 =
            super::rest_collect_body_error_response(collected_413, &config, hist_413.start_timer());
        assert_eq!(resp_413.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            resp_413
                .headers()
                .get("X-Powered-By")
                .and_then(|v| v.to_str().ok()),
            Some(crate::config::VERSION_STRING.as_str())
        );
        assert_eq!(hist_413.get_sample_count(), 1);

        let raw_408 = super::rest_response_for_collect_error(
            crate::http_types::CollectRequestBodyError::Timeout,
        );
        assert_eq!(raw_408.status(), StatusCode::REQUEST_TIMEOUT);
        assert!(
            raw_408.headers().get("X-Powered-By").is_none(),
            "raw 408 must not already set X-Powered-By"
        );
        let hist_408 = metric.with_label_values(&["timeout"]);
        assert_eq!(hist_408.get_sample_count(), 0);
        let resp_408 =
            super::rest_collect_body_error_response(raw_408, &config, hist_408.start_timer());
        assert_eq!(resp_408.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(
            resp_408
                .headers()
                .get("X-Powered-By")
                .and_then(|v| v.to_str().ok()),
            Some(crate::config::VERSION_STRING.as_str())
        );
        let text = http_body_util::BodyExt::collect(resp_408.into_body())
            .await
            .unwrap()
            .to_bytes();
        assert_eq!(&text[..], b"Request timeout");
        assert_eq!(hist_408.get_sample_count(), 1);
    }

    /// Named contract: [`super::handle_one_rest_request`] applies common
    /// headers and a duration sample on REST 413 and 408. The helper-only
    /// test does not call this path. tokio in this crate has no test-util,
    /// so this waits the real [`super::REQUEST_BODY_TIMEOUT`] for 408.
    #[tokio::test]
    async fn handle_one_rest_request_413_and_408_apply_common_headers_and_duration() {
        use std::convert::Infallible;
        use std::pin::Pin;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::task::{Context, Poll};

        use crate::auth::Allowlist;
        use crate::http_types::{CountingBody, MAX_BODY_SIZE};
        use crate::mwck::MwckHub;
        use http_body_util::BodyExt;
        use prometheus::{HistogramOpts, HistogramVec};

        struct PendingBody;

        impl hyper::body::Body for PendingBody {
            type Data = bytes::Bytes;
            type Error = Infallible;

            fn poll_frame(
                self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
            ) -> Poll<Option<Result<hyper::body::Frame<Self::Data>, Self::Error>>> {
                Poll::Pending
            }
        }

        let config = Arc::new(rest_test_config());
        let allow = Allowlist::deny_all();
        let hub = MwckHub::handshake_fixture();
        let metric = HistogramVec::new(
            HistogramOpts::new(
                "splora_rest_handle_one_collect_error_headers",
                "handle_one_rest_request collect-error header test",
            ),
            &["method"],
        )
        .unwrap();
        let hist = metric.with_label_values(&["all_methods"]);
        assert_eq!(hist.get_sample_count(), 0);

        let polled = Arc::new(AtomicUsize::new(0));
        let body = CountingBody::chunks(&[MAX_BODY_SIZE, 1, 1024], Arc::clone(&polled));
        let req_413 = hyper::Request::post("/tx").body(body).unwrap();
        let resp_413 = super::handle_one_rest_request(
            req_413,
            None,
            Arc::clone(&config),
            Arc::clone(&allow),
            Arc::clone(&hub),
            metric.clone(),
        )
        .await
        .expect("413 is an HTTP response, not a hyper error");
        assert_eq!(resp_413.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            resp_413
                .headers()
                .get("X-Powered-By")
                .and_then(|v| v.to_str().ok()),
            Some(crate::config::VERSION_STRING.as_str())
        );
        let text_413 = resp_413.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&text_413[..], b"Request body too large");
        let n = polled.load(Ordering::SeqCst);
        assert!(
            n <= MAX_BODY_SIZE + 1,
            "polled bytes must stay at the cap, polled {n}"
        );
        assert_eq!(hist.get_sample_count(), 1);

        let req_408 = hyper::Request::post("/tx").body(PendingBody).unwrap();
        let resp_408 = tokio::time::timeout(
            super::REQUEST_BODY_TIMEOUT + std::time::Duration::from_secs(5),
            super::handle_one_rest_request(req_408, None, config, allow, hub, metric),
        )
        .await
        .expect("408 must arrive within REQUEST_BODY_TIMEOUT plus slack")
        .expect("408 is an HTTP response, not a hyper error");
        assert_eq!(resp_408.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(
            resp_408
                .headers()
                .get("X-Powered-By")
                .and_then(|v| v.to_str().ok()),
            Some(crate::config::VERSION_STRING.as_str())
        );
        let text_408 = resp_408.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&text_408[..], b"Request timeout");
        assert_eq!(hist.get_sample_count(), 2);
    }
}
