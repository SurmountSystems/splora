//! Indexer-backed explorer cases both apps can call.
//!
//! Bodies are the JSON or plain text the indexer already returns. Paths stay
//! free of `?`, `#`, spaces, and `%`. This module does not fetch and it does
//! not name a widget.

use crate::block_prev_next_links::block_prev_next_links;
use crate::details_open_after_click::details_open_after_click;
use crate::mempool_blocks::{
    MempoolBacklog, first_mempool_block_from_backlog, load_first_mempool_block_after_skeleton_loads,
};
use crate::parse::{ParseError, parse_address_prefix, parse_block_height};
use crate::paths::{
    address_path, address_prefix_path, block_path, block_txs_path, block_txs_start_index_path,
};
use crate::pause_icon_updates::visible_txids_after_pause;
use crate::screen_text::{HighlightCount, highlight_counts, transaction_count_heading};
use crate::wire::{Block, MempoolSummary, RecentTransaction, Transaction};

/// Default `rest_default_chain_txs_per_page` in `src/config.rs`.
pub const BLOCK_TX_PAGE_LEN: u64 = 25;

/// One case name both apps dispatch on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedCase {
    pub name: &'static str,
}

const CASES: &[SharedCase] = &[
    SharedCase {
        name: "home_projected_mempool_block",
    },
    SharedCase {
        name: "home_recent_confirmed_blocks",
    },
    SharedCase {
        name: "search_partial_legacy_address",
    },
    SharedCase {
        name: "search_narrows",
    },
    SharedCase {
        name: "search_bech32_case_insensitive",
    },
    SharedCase {
        name: "search_bech32m_case_insensitive",
    },
    SharedCase {
        name: "address_txs_newest_first",
    },
    SharedCase {
        name: "address_highlight_inputs",
    },
    SharedCase {
        name: "address_highlight_outputs",
    },
    SharedCase {
        name: "address_highlight_both",
    },
    SharedCase {
        name: "address_highlight_several_inputs",
    },
    SharedCase {
        name: "address_highlight_several_outputs",
    },
    SharedCase {
        name: "transaction_inputs_outputs",
    },
    SharedCase {
        name: "transaction_confirmed",
    },
    SharedCase {
        name: "transaction_unconfirmed",
    },
    SharedCase {
        name: "block_by_hash",
    },
    SharedCase {
        name: "block_by_height",
    },
    SharedCase {
        name: "block_height_zero",
    },
    SharedCase {
        name: "block_coinbase_only",
    },
    SharedCase {
        name: "block_next_page",
    },
    SharedCase {
        name: "block_adjacent",
    },
    SharedCase {
        name: "block_genesis_no_previous",
    },
    SharedCase {
        name: "block_tip_no_next",
    },
    SharedCase {
        name: "block_details_toggle",
    },
    SharedCase {
        name: "recent_arrival",
    },
    SharedCase {
        name: "recent_pause",
    },
    SharedCase { name: "recent_cap" },
    SharedCase {
        name: "status_unconfirmed_count",
    },
    SharedCase {
        name: "status_mempool_vsize",
    },
];

pub fn shared_cases() -> &'static [SharedCase] {
    CASES
}

/// `frontend/shared/Cargo.toml` has no features. Package `splora` names `liquid`.
pub fn liquid_rows_painted() -> bool {
    false
}

/// True when a path has no query, fragment, space, or percent-escape.
pub fn indexer_path_is_plain(path: &str) -> bool {
    !path.chars().any(|ch| matches!(ch, '?' | '#' | ' ' | '%'))
}

/// Confirmed block row that opens a block view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedBlockLink {
    pub id: String,
    pub height: u32,
    pub open_path: String,
}

/// Home from `GET /mempool` and `GET /blocks`.
///
/// The projected link is the backlog receipt. `GET /mempool` has no `nTx`
/// and no median fee. `vsize` on that body is virtual bytes, not a byte size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeView {
    pub projected_link_id: String,
    pub projected_open_path: String,
    pub projected_navigable: bool,
    pub confirmed: Vec<ConfirmedBlockLink>,
}

pub fn home_view(mempool_json: &str, blocks_json: &str) -> Result<HomeView, ParseError> {
    let summary: MempoolSummary = serde_json::from_str(mempool_json)?;
    let backlog = MempoolBacklog {
        count: summary.count,
        vsize: summary.vsize,
        total_fee: summary.total_fee,
        fee_histogram_len: summary.fee_histogram.len(),
    };
    let projected = first_mempool_block_from_backlog(backlog);
    let opened = load_first_mempool_block_after_skeleton_loads();
    let blocks: Vec<Block> = serde_json::from_str(blocks_json)?;
    let confirmed = blocks
        .iter()
        .map(|block| ConfirmedBlockLink {
            id: block.id.clone(),
            height: block.height,
            open_path: block_path(&block.id),
        })
        .collect();
    Ok(HomeView {
        projected_link_id: projected.link_id,
        projected_open_path: opened.route,
        projected_navigable: projected.block_link_exists && projected.skeleton_gone,
        confirmed,
    })
}

/// `GET /address-prefix/:prefix` for one typed string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixLookup {
    pub path: String,
    pub folded: bool,
}

pub fn prefix_lookup(typed: &str) -> Result<PrefixLookup, ParseError> {
    let len = typed.chars().count();
    if !(1..=64).contains(&len) {
        return Err(ParseError::new("address prefix length is out of range"));
    }
    if typed
        .chars()
        .any(|ch| matches!(ch, '/' | '?' | '#' | ' ' | '%') || ch.is_control())
    {
        return Err(ParseError::new("address prefix is not a plain path"));
    }
    let lowered = typed.to_ascii_lowercase();
    let folded = lowered.starts_with("bc1");
    let segment = if folded { lowered.as_str() } else { typed };
    let path = address_prefix_path(segment);
    if !indexer_path_is_plain(&path) {
        return Err(ParseError::new("address prefix path is not plain"));
    }
    Ok(PrefixLookup { path, folded })
}

/// Addresses from a prefix body that still match `typed`.
///
/// Order is the served array order. A folded `bc1` prefix compares in
/// lowercase. Any other prefix compares the typed characters.
pub fn prefix_hits(typed: &str, body: &str) -> Result<Vec<String>, ParseError> {
    let lookup = prefix_lookup(typed)?;
    let addresses = parse_address_prefix(body)?;
    let needle = if lookup.folded {
        typed.to_ascii_lowercase()
    } else {
        typed.to_string()
    };
    Ok(addresses
        .into_iter()
        .filter(|address| {
            if lookup.folded {
                address.to_ascii_lowercase().starts_with(&needle)
            } else {
                address.starts_with(typed)
            }
        })
        .collect())
}

/// Search-form address classification on one Bitcoin network.
///
/// Go to needs the regex plus a valid checksum and BIP-350 encoding on
/// `network` (mempool `425a51a`). Enter needs only the regex: mempool
/// `9394dd5` removed `isValidAddress` from `search()`, so an invalid
/// checksum still navigates to `/address/{typed}`.
/// A `bc1q` string shorter than a 42-character P2WPKH, or a `bc1p` string
/// shorter than a 62-character P2TR, is not an address; web search folds it
/// to GET /address-prefix/{lowercased}.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchAddressMatch {
    pub offers_go_to: bool,
    pub matches_address_shape: bool,
    pub address_valid: bool,
    pub other_networks: Vec<&'static str>,
    pub enter_path: Option<String>,
}

pub fn search_address_match(typed: &str, network: &str) -> SearchAddressMatch {
    let network = if network.is_empty() {
        "mainnet"
    } else {
        network
    };
    let matches_address_shape = address_shape_matches(typed, network);
    let address_valid = is_valid_address(typed, network);
    SearchAddressMatch {
        offers_go_to: matches_address_shape && address_valid,
        matches_address_shape,
        address_valid,
        other_networks: find_other_networks(typed, network),
        enter_path: matches_address_shape.then(|| address_path(typed)),
    }
}

pub fn address_view_path(address: &str) -> String {
    address_path(address)
}

/// Address transactions in served order, with highlight counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressTxList {
    pub txids: Vec<String>,
    pub marks: Vec<HighlightCount>,
}

pub fn address_tx_list(address: &str, txs_json: &str) -> Result<AddressTxList, ParseError> {
    let txs: Vec<Transaction> = serde_json::from_str(txs_json)?;
    let marks = highlight_counts(address, &txs);
    let txids = txs.into_iter().map(|tx| tx.txid).collect();
    Ok(AddressTxList { txids, marks })
}

/// One transaction from a block list or from the mempool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionView {
    pub txid: String,
    pub input_count: usize,
    pub output_count: usize,
    pub confirmed: bool,
    pub block_hash: Option<String>,
}

pub fn transaction_view(tx_json: &str) -> Result<TransactionView, ParseError> {
    let tx: Transaction = serde_json::from_str(tx_json)?;
    let (confirmed, block_hash) = match tx.status {
        Some(status) => (status.confirmed, status.block_hash),
        None => (false, None),
    };
    Ok(TransactionView {
        txid: tx.txid,
        input_count: tx.vin.len(),
        output_count: tx.vout.len(),
        confirmed,
        block_hash,
    })
}

/// Block opened from `GET /block/:hash` or from a height lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockOpen {
    pub hash: String,
    pub height: u32,
    pub tx_count: u32,
    pub heading: String,
    pub open_path: String,
}

pub fn block_open(block_json: &str) -> Result<BlockOpen, ParseError> {
    let block: Block = serde_json::from_str(block_json)?;
    Ok(BlockOpen {
        hash: block.id.clone(),
        height: block.height,
        tx_count: block.tx_count,
        heading: transaction_count_heading(block.tx_count),
        open_path: block_path(&block.id),
    })
}

pub fn block_open_from_height(
    height: u32,
    height_body: &str,
    block_json: &str,
) -> Result<BlockOpen, ParseError> {
    let hash = parse_block_height(height_body)?;
    let opened = block_open(block_json)?;
    if opened.hash != hash || opened.height != height {
        return Err(ParseError::new("block height did not match the block"));
    }
    Ok(opened)
}

/// One page of `GET /block/:hash/txs` or `GET /block/:hash/txs/:start_index`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockTxPage {
    pub txids: Vec<String>,
    pub confirmed: Vec<bool>,
    pub input_counts: Vec<usize>,
    pub output_counts: Vec<usize>,
}

pub fn block_tx_page(txs_json: &str) -> Result<BlockTxPage, ParseError> {
    let txs: Vec<Transaction> = serde_json::from_str(txs_json)?;
    let mut page = BlockTxPage {
        txids: Vec::with_capacity(txs.len()),
        confirmed: Vec::with_capacity(txs.len()),
        input_counts: Vec::with_capacity(txs.len()),
        output_counts: Vec::with_capacity(txs.len()),
    };
    for tx in txs {
        page.txids.push(tx.txid);
        page.confirmed.push(
            tx.status
                .as_ref()
                .map(|status| status.confirmed)
                .unwrap_or(false),
        );
        page.input_counts.push(tx.vin.len());
        page.output_counts.push(tx.vout.len());
    }
    Ok(page)
}

pub fn block_pages_differ(page_json: &str, next_json: &str) -> Result<bool, ParseError> {
    let page = block_tx_page(page_json)?;
    let next = block_tx_page(next_json)?;
    Ok(page.txids != next.txids)
}

pub fn block_tx_page_path(hash: &str, start_index: u64) -> String {
    if start_index == 0 {
        block_txs_path(hash)
    } else {
        block_txs_start_index_path(hash, start_index)
    }
}

pub fn next_block_tx_path(hash: &str) -> String {
    block_tx_page_path(hash, BLOCK_TX_PAGE_LEN)
}

/// Previous and next heights. Genesis has no previous. The tip has no next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdjacentBlocks {
    pub previous_height: Option<u32>,
    pub next_height: Option<u32>,
    pub previous_shown: bool,
    pub next_shown: bool,
}

pub fn adjacent_blocks(height: u32, tip_height: u32) -> AdjacentBlocks {
    let (previous_shown, next_shown) = block_prev_next_links(Some(height), tip_height);
    AdjacentBlocks {
        previous_height: height.checked_sub(1).filter(|_| previous_shown),
        next_height: height.checked_add(1).filter(|_| next_shown),
        previous_shown,
        next_shown,
    }
}

pub fn block_details_open(open: bool) -> bool {
    details_open_after_click(open)
}

pub fn recent_unconfirmed(body: &str) -> Result<Vec<String>, ParseError> {
    let rows: Vec<RecentTransaction> = serde_json::from_str(body)?;
    Ok(rows.into_iter().map(|row| row.txid).collect())
}

/// Newest first. An id already visible stays where it was.
pub fn recent_with_arrival(visible: &[String], arrived: &str) -> Vec<String> {
    if visible.iter().any(|id| id == arrived) {
        return visible.to_vec();
    }
    let mut next = Vec::with_capacity(visible.len() + 1);
    next.push(arrived.to_string());
    next.extend(visible.iter().cloned());
    next
}

/// Ids captured at pause. A later id that was not visible is left out.
pub fn recent_while_paused(visible: &[String], later: &[String]) -> Vec<String> {
    let visible_ref: Vec<&str> = visible.iter().map(String::as_str).collect();
    let later_ref: Vec<&str> = later.iter().map(String::as_str).collect();
    visible_txids_after_pause(&visible_ref, &later_ref)
        .into_iter()
        .map(str::to_string)
        .collect()
}

pub fn recent_capped(txids: &[String], cap: usize) -> Vec<String> {
    txids.iter().take(cap).cloned().collect()
}

/// `count`, `vsize`, and `total_fee` from `GET /mempool`.
///
/// `vsize` is virtual bytes. The body has no byte size, no incoming rate,
/// and no projected block `nTx` or median fee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MempoolStatus {
    pub unconfirmed_count: u32,
    pub vsize: u32,
    pub total_fee_sats: u64,
}

pub fn status_from_mempool(body: &str) -> Result<MempoolStatus, ParseError> {
    let summary: MempoolSummary = serde_json::from_str(body)?;
    Ok(MempoolStatus {
        unconfirmed_count: summary.count,
        vsize: summary.vsize,
        total_fee_sats: summary.total_fee,
    })
}

const SEARCH_NETWORKS: &[&str] = &[
    "mainnet",
    "xbt",
    "testnet4",
    "testnet5",
    "testnet",
    "signet",
    "regtest",
    "liquid",
    "liquidtestnet",
];

const BASE58_ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const BECH32_ALPHABET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

fn find_other_networks(typed: &str, skip: &str) -> Vec<&'static str> {
    SEARCH_NETWORKS
        .iter()
        .copied()
        .filter(|network| *network != skip && address_shape_matches(typed, network))
        .collect()
}

fn address_shape_matches(typed: &str, network: &str) -> bool {
    let bytes = typed.as_bytes();
    if pubkey_shape(bytes) {
        return true;
    }
    match network {
        "mainnet" | "xbt" => mainnet_base58_shape(bytes) || bech32_hrp_shape(bytes, b"bc1", b"BC1"),
        "testnet" | "testnet4" | "testnet5" | "signet" => {
            testnet_base58_shape(bytes) || bech32_hrp_shape(bytes, b"tb1", b"TB1")
        }
        "regtest" => testnet_base58_shape(bytes) || bech32_hrp_shape(bytes, b"bcrt1", b"BCRT1"),
        "liquid" => {
            liquid_base58_shape(bytes)
                || bech32_hrp_shape(bytes, b"ex1", b"EX1")
                || bech32_hrp_shape(bytes, b"lq1", b"LQ1")
        }
        "liquidtestnet" => {
            liquid_testnet_base58_shape(bytes)
                || bech32_hrp_shape(bytes, b"tex1", b"TEX1")
                || bech32_hrp_shape(bytes, b"tlq1", b"TLQ1")
        }
        _ => false,
    }
}

fn pubkey_shape(bytes: &[u8]) -> bool {
    let hex = bytes.iter().all(|b| b.is_ascii_hexdigit());
    (bytes.len() == 130 && bytes.starts_with(b"04") && hex)
        || (bytes.len() == 66 && (bytes.starts_with(b"02") || bytes.starts_with(b"03")) && hex)
}

fn is_base58_byte(b: u8) -> bool {
    BASE58_ALPHABET.contains(&b)
}

fn mainnet_base58_shape(bytes: &[u8]) -> bool {
    matches!(bytes.first(), Some(b'1' | b'3'))
        && (27..=34).contains(&bytes.len())
        && bytes.iter().all(|b| is_base58_byte(*b))
}

fn testnet_base58_shape(bytes: &[u8]) -> bool {
    matches!(bytes.first(), Some(b'm' | b'n' | b'2'))
        && (34..=35).contains(&bytes.len())
        && bytes.iter().all(|b| is_base58_byte(*b))
}

fn liquid_base58_shape(bytes: &[u8]) -> bool {
    let all_b58 = bytes.iter().all(|b| is_base58_byte(*b));
    (bytes.len() == 34 && matches!(bytes.first(), Some(b'G' | b'H' | b'P' | b'Q')) && all_b58)
        || (bytes.len() == 80
            && bytes.first() == Some(&b'V')
            && matches!(bytes.get(1), Some(b'T' | b'J'))
            && all_b58)
}

fn liquid_testnet_base58_shape(bytes: &[u8]) -> bool {
    let all_b58 = bytes.iter().all(|b| is_base58_byte(*b));
    bytes.len() == 34 && matches!(bytes.first(), Some(b'8' | b'9')) && all_b58
}

fn bech32_hrp_shape(bytes: &[u8], lower_hrp: &[u8], upper_hrp: &[u8]) -> bool {
    let rest_ok = if bytes.starts_with(lower_hrp) {
        let rest = &bytes[lower_hrp.len()..];
        (6..=100).contains(&rest.len()) && rest.iter().all(|b| is_bech32_lower(*b))
    } else if bytes.starts_with(upper_hrp) {
        let rest = &bytes[upper_hrp.len()..];
        (6..=100).contains(&rest.len()) && rest.iter().all(|b| is_bech32_upper(*b))
    } else {
        false
    };
    rest_ok && !is_short_bc1_witness_prefix(bytes)
}

/// Mempool's address regex is `bc1` plus 6..=100 bech32 chars, which treats
/// `bc1qexample` as an address. Explorer search folds a `bc1q` string shorter
/// than 42 characters, or a `bc1p` string shorter than 62, to a prefix lookup.
fn is_short_bc1_witness_prefix(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    let prefix = [
        bytes[0].to_ascii_lowercase(),
        bytes[1].to_ascii_lowercase(),
        bytes[2].to_ascii_lowercase(),
        bytes[3].to_ascii_lowercase(),
    ];
    match &prefix {
        b"bc1q" => bytes.len() < 42,
        b"bc1p" => bytes.len() < 62,
        _ => false,
    }
}

fn is_bech32_lower(b: u8) -> bool {
    matches!(b, b'a' | b'c'..=b'h' | b'j'..=b'n' | b'p'..=b'z' | b'0' | b'2'..=b'9')
}

fn is_bech32_upper(b: u8) -> bool {
    matches!(b, b'A' | b'C'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'0' | b'2'..=b'9')
}

fn is_testnet_like(network: &str) -> bool {
    matches!(network, "testnet" | "testnet4" | "testnet5" | "signet")
}

fn is_valid_address(address: &str, network: &str) -> bool {
    if !matches!(
        network,
        "" | "mainnet" | "xbt" | "testnet" | "testnet4" | "testnet5" | "signet"
    ) || address.starts_with('0')
    {
        return true;
    }
    let hrp = if is_testnet_like(network) {
        "tb1"
    } else {
        "bc1"
    };
    if address.to_ascii_lowercase().starts_with(hrp) {
        let uniform_case =
            address == address.to_ascii_lowercase() || address == address.to_ascii_uppercase();
        return uniform_case && bech32_witness_valid(address, network);
    }
    base58_spk_valid(address, network)
}

fn bech32_witness_valid(address: &str, network: &str) -> bool {
    let Some((prefix, program, encoding)) = decode_bech32_program(address) else {
        return false;
    };
    let expected = if is_testnet_like(network) { "tb" } else { "bc" };
    if prefix != expected {
        return false;
    }
    match encoding {
        Bech32Encoding::Bech32 => program.version == 0 && matches!(program.bytes.len(), 20 | 32),
        Bech32Encoding::Bech32m => {
            program.version >= 1 && {
                let opcode = u32::from(program.version).saturating_add(0x50);
                opcode <= 0x60 && (2..=40).contains(&program.bytes.len())
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bech32Encoding {
    Bech32,
    Bech32m,
}

struct WitnessProgram {
    version: u8,
    bytes: Vec<u8>,
}

fn decode_bech32_program(address: &str) -> Option<(String, WitnessProgram, Bech32Encoding)> {
    let (prefix, payload, encoding) = bech32_decode(address)?;
    let (version, rest) = payload.split_first()?;
    let bytes = convert_bits(rest, 5, 8, false)?;
    Some((
        prefix,
        WitnessProgram {
            version: *version,
            bytes,
        },
        encoding,
    ))
}

fn bech32_decode(address: &str) -> Option<(String, Vec<u8>, Bech32Encoding)> {
    let normalized = address.to_ascii_lowercase();
    let separator = normalized.rfind('1')?;
    if separator == 0 {
        return None;
    }
    let prefix = normalized[..separator].to_string();
    let encoded = &normalized[separator + 1..];
    if encoded.len() < 6 {
        return None;
    }
    let mut words = Vec::with_capacity(encoded.len());
    for ch in encoded.bytes() {
        let value = BECH32_ALPHABET.iter().position(|&b| b == ch)?;
        words.push(value as u8);
    }
    let polymod = bech32_polymod(&prefix, &words);
    let encoding = match polymod {
        1 => Bech32Encoding::Bech32,
        0x2bc830a3 => Bech32Encoding::Bech32m,
        _ => return None,
    };
    let payload_len = words.len().checked_sub(6)?;
    Some((prefix, words[..payload_len].to_vec(), encoding))
}

fn bech32_polymod(prefix: &str, words: &[u8]) -> u32 {
    let mut chk = prefix_chk(prefix);
    for &word in words {
        chk = polymod_step(chk) ^ u32::from(word);
    }
    chk
}

fn polymod_step(pre: u32) -> u32 {
    const GENERATORS: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    let b = pre >> 25;
    ((pre & 0x1ffffff) << 5)
        ^ ((if b & 1 != 0 { GENERATORS[0] } else { 0 })
            ^ (if b & 2 != 0 { GENERATORS[1] } else { 0 })
            ^ (if b & 4 != 0 { GENERATORS[2] } else { 0 })
            ^ (if b & 8 != 0 { GENERATORS[3] } else { 0 })
            ^ (if b & 16 != 0 { GENERATORS[4] } else { 0 }))
}

fn prefix_chk(prefix: &str) -> u32 {
    let mut chk = 1;
    for c in prefix.bytes() {
        chk = polymod_step(chk) ^ u32::from(c >> 5);
    }
    chk = polymod_step(chk);
    for c in prefix.bytes() {
        chk = polymod_step(chk) ^ u32::from(c & 0x1f);
    }
    chk
}

fn convert_bits(data: &[u8], from_bits: u32, to_bits: u32, pad: bool) -> Option<Vec<u8>> {
    let mut acc = 0u32;
    let mut bits = 0u32;
    let mut ret = Vec::new();
    let max_v = (1u32 << to_bits) - 1;
    for &value in data {
        if u32::from(value) >> from_bits != 0 {
            return None;
        }
        acc = (acc << from_bits) | u32::from(value);
        bits += from_bits;
        while bits >= to_bits {
            bits -= to_bits;
            ret.push(((acc >> bits) & max_v) as u8);
        }
    }
    if pad {
        if bits > 0 {
            ret.push(((acc << (to_bits - bits)) & max_v) as u8);
        }
    } else if bits >= from_bits || ((acc << (to_bits - bits)) & max_v) != 0 {
        return None;
    }
    Some(ret)
}

fn base58_spk_valid(address: &str, network: &str) -> bool {
    let Some(decoded) = base58_decode(address) else {
        return false;
    };
    if decoded.len() != 25 {
        return false;
    }
    let version = decoded[0];
    let payload = &decoded[1..21];
    let checksum = &decoded[21..25];
    let mut versioned = Vec::with_capacity(21);
    versioned.push(version);
    versioned.extend_from_slice(payload);
    let hash1 = sha256(&versioned);
    let hash2 = sha256(&hash1);
    if checksum != &hash2[..4] {
        return false;
    }
    let p2pkh = if is_testnet_like(network) { 0x6f } else { 0x00 };
    let p2sh = if is_testnet_like(network) { 0xc4 } else { 0x05 };
    version == p2pkh || version == p2sh
}

fn base58_decode(address: &str) -> Option<Vec<u8>> {
    let mut acc = vec![0u8];
    for ch in address.bytes() {
        let value = BASE58_ALPHABET.iter().position(|&b| b == ch)? as u16;
        let mut carry = value;
        for byte in acc.iter_mut().rev() {
            let n = u16::from(*byte) * 58 + carry;
            *byte = (n & 0xff) as u8;
            carry = n >> 8;
        }
        while carry > 0 {
            acc.insert(0, (carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let pad = address.bytes().take_while(|&b| b == b'1').count();
    let start = acc.iter().position(|&b| b != 0).unwrap_or(acc.len());
    let mut out = vec![0u8; pad];
    out.extend_from_slice(&acc[start..]);
    Some(out)
}

fn sha256(message: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (message.len() as u64).saturating_mul(8);
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}
