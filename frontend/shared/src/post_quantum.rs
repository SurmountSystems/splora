//! Post-quantum script labeling (PQB, QSB, Binohash, PQSB).
//!
//! Angular `script.utils.ts`: `isPqbV1Script`, `scriptHash`, and
//! `postQuantumScheme` drive explorer labels on transaction inputs and
//! outputs. This module is the shared labeling surface. It is not the
//! explorer UI.

use std::collections::{BTreeMap, HashSet};

use crate::paths::scripthash_path;
use crate::wire::{Transaction, TxInput, TxOutput};

const PQB_V1_MASKED_SHA256: &str =
    "f298beb86ad45a0c210e52a93bd1cf45d145899af88d8909f06840a60024d99b";
const PQB_PRE_V1_MASKED: [&str; 2] = [
    "865784170f34ad43f37fb9a7dbc6503dbec16acd9ad5c2d646a46bf1997aae69",
    "3fac9df42fc765b3b3bc220a520c1a5657f1143f51893edba6a01bfc63c79112",
];
const PQB_V1_SCRIPT_HEX_LEN: usize = 9392;
const BINOHASH_MIN_POOL: usize = 50;
const BINOHASH_MIN_COMMITMENTS: usize = 8;
const BINOHASH_DUMMY_MIN_BYTES: usize = 9;
const BINOHASH_DUMMY_MAX_BYTES: usize = 12;
const BINOHASH_PUZZLE_REACH: usize = 3;
const COMMITMENT_SIZE: usize = 20;
const PQSB_ROUND_LENGTH: usize = 14;
const PQSB_MIN_STRUCTURAL_BYTES: usize = 1000;
const PQSB_MIN_PUSH20: usize = 20;

const OP_0: u8 = 0x00;
const OP_PUSHDATA1: u8 = 0x4c;
const OP_PUSHDATA2: u8 = 0x4d;
const OP_PUSHDATA4: u8 = 0x4e;
const OP_1: u8 = 0x51;
const OP_16: u8 = 0x60;
const OP_2DUP: u8 = 0x6e;
const OP_DUP: u8 = 0x76;
const OP_OVER: u8 = 0x78;
const OP_PICK: u8 = 0x79;
const OP_ROLL: u8 = 0x7a;
const OP_SWAP: u8 = 0x7c;
const OP_DEPTH: u8 = 0x74;
const OP_SIZE: u8 = 0x82;
const OP_EQUALVERIFY: u8 = 0x88;
const OP_SUB: u8 = 0x94;
const OP_RIPEMD160: u8 = 0xa6;
const OP_SHA1: u8 = 0xa7;
const OP_SHA256: u8 = 0xa8;
const OP_HASH160: u8 = 0xa9;
const OP_HASH256: u8 = 0xaa;
const OP_CODESEPARATOR: u8 = 0xab;
const OP_CHECKSIG: u8 = 0xac;
const OP_CHECKSIGVERIFY: u8 = 0xad;
const OP_CHECKMULTISIG: u8 = 0xae;
const OP_CHECKMULTISIGVERIFY: u8 = 0xaf;

/// Scheme a post-quantum lock script follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostQuantumScheme {
    PqbV1,
    Pqb,
    Qsb,
    Binohash,
    Pqsb,
}

impl PostQuantumScheme {
    /// Explorer badge text for this scheme.
    pub fn label(self) -> &'static str {
        match self {
            Self::PqbV1 => "PQB v1",
            Self::Pqb => "PQB",
            Self::Qsb => "QSB",
            Self::Binohash => "Binohash",
            Self::Pqsb => "PQSB",
        }
    }
}

/// One row of the PQSB protocol-parameter table on a transaction input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqsbParameter {
    pub label: String,
    pub value: String,
}

/// A DER or Schnorr signature shown on a transaction input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureInfo {
    pub signature: String,
    pub pq_puzzle: Option<&'static str>,
}

struct ScriptOp {
    op: u8,
    data: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinohashVariant {
    Qsb,
    PqbV1,
    Pqb,
    Poc,
    Unknown,
}

struct DummyPool {
    start: usize,
    end: usize,
    dummy_count: usize,
    has_interleaved_commitments: bool,
}

struct BinohashAnalysis {
    variant: BinohashVariant,
    pools: Vec<DummyPool>,
    checkmultisig_indices: Vec<usize>,
}

struct PqsbRound {
    op_index: usize,
    size: u32,
}

/// `isPqbV1Script`: a 4,696-byte script whose masked sha256 is the PQB v1 hash.
pub fn is_pqb_v1_script(script_hex: &str) -> bool {
    if script_hex.len() != PQB_V1_SCRIPT_HEX_LEN {
        return false;
    }
    let Some(bytes) = decode_hex(script_hex) else {
        return false;
    };
    masked_pqb_sha256(&bytes) == PQB_V1_MASKED_SHA256
}

/// Esplora/Electrum script hash: sha256 of the script bytes, lowercase hex.
pub fn script_hash_hex(script_hex: &str) -> Option<String> {
    let bytes = decode_hex(script_hex)?;
    Some(hex_lower(&sha256(&bytes)))
}

/// Explorer lock label on a transaction input (prevout or wrapped script).
pub fn input_lock_label(input: &TxInput) -> Option<&'static str> {
    let prev_type = input
        .prevout
        .as_ref()
        .map(|output| output.script_pubkey_type.as_str());
    if prev_type != Some("op_return") {
        if let Some(prevout) = &input.prevout {
            if let Some(scheme) = post_quantum_scheme(&prevout.script_pubkey) {
                return Some(scheme.label());
            }
        }
    }
    if let Some(witness_script) = extract_input_witness_script_hex(input) {
        if let Some(scheme) = post_quantum_scheme(witness_script) {
            return Some(scheme.label());
        }
    }
    if prev_type == Some("p2sh") && input.witness.as_ref().is_none_or(|stack| stack.is_empty()) {
        if let Some(redeem) = extract_last_push_hex(&input.script_sig) {
            if let Some(scheme) = post_quantum_scheme(&redeem) {
                return Some(scheme.label());
            }
        }
    }
    None
}

/// Explorer lock label on a transaction output.
pub fn output_lock_label(output: &TxOutput) -> Option<&'static str> {
    if output.script_pubkey_type == "op_return" {
        return None;
    }
    post_quantum_scheme(&output.script_pubkey).map(PostQuantumScheme::label)
}

/// Lock labels that a transaction list row shows, inputs then outputs.
pub fn transaction_list_lock_labels(tx: &Transaction) -> Vec<&'static str> {
    let mut labels = Vec::new();
    for input in &tx.vin {
        if let Some(label) = input_lock_label(input) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    for output in &tx.vout {
        if let Some(label) = output_lock_label(output) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    labels
}

/// Protocol parameters a PQSB input's lock and witness fix.
pub fn pqsb_parameters(input: &TxInput) -> Option<Vec<PqsbParameter>> {
    let prev_type = input
        .prevout
        .as_ref()
        .map(|output| output.script_pubkey_type.as_str());
    let witness_script = if prev_type == Some("v1_p2tr") {
        None
    } else {
        extract_input_witness_script_hex(input)
    };
    let hex = witness_script.or_else(|| {
        input
            .prevout
            .as_ref()
            .map(|output| output.script_pubkey.as_str())
    })?;
    if post_quantum_scheme(hex) != Some(PostQuantumScheme::Pqsb) {
        return None;
    }
    let bytes = decode_hex(hex)?;
    let ops = parse_script_ops(&bytes);
    let analysis = binohash_analysis(&bytes, &ops);
    let legacy = analysis.is_some();
    let lengths: Vec<u32> = ops
        .iter()
        .enumerate()
        .filter_map(|(index, op)| {
            if is_exact_op(op, OP_SIZE)
                && ops
                    .get(index + 2)
                    .is_some_and(|next| is_exact_op(next, OP_EQUALVERIFY))
            {
                ops.get(index + 1)
                    .and_then(|size| small_script_number(size, 2))
            } else {
                None
            }
        })
        .collect();
    let mut runs = Vec::new();
    let mut start = 0;
    while start < lengths.len() {
        let mut end = start;
        while end < lengths.len() && lengths[end] == lengths[start] {
            end += 1;
        }
        if end - start > 1 {
            runs.push(format!("{} × {}", end - start, lengths[start]));
        } else {
            runs.push(format!("{}", lengths[start]));
        }
        start = end;
    }
    let in_bytes = |size: &str| format!("{size} bytes");
    let key = |op: Option<&ScriptOp>| {
        op.and_then(|op| op.data.as_ref())
            .filter(|data| data.len() == 33)
            .map(|data| hex_lower(data))
    };
    let mut rows: Vec<(&str, Option<String>)> = vec![
        (
            "lock",
            Some(if legacy {
                String::from("Legacy PQSB")
            } else {
                String::from("SegWit PQSB")
            }),
        ),
        (
            if legacy { "components" } else { "positions" },
            Some(lengths.len().to_string()),
        ),
        (
            "lengths of T",
            if runs.is_empty() {
                None
            } else {
                Some(in_bytes(&runs.join(", ")))
            },
        ),
    ];
    if let Some(analysis) = analysis.as_ref() {
        let openings = analysis
            .checkmultisig_indices
            .iter()
            .filter_map(|&index| {
                let count = small_script_number(ops.get(index.checked_sub(1)?)?, 1)?;
                Some((count as i32 - 2).to_string())
            })
            .collect::<Vec<_>>()
            .join(", ");
        rows.push((
            "openings",
            if openings.is_empty() {
                None
            } else {
                Some(openings)
            },
        ));
        let entries = analysis
            .pools
            .iter()
            .map(|pool| pool.dummy_count.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        rows.push((
            if analysis.pools.len() > 1 {
                "table entries"
            } else {
                "list entries"
            },
            if entries.is_empty() {
                None
            } else {
                Some(entries)
            },
        ));
        if ops
            .get(4)
            .is_some_and(|op| is_exact_op(op, OP_CHECKSIGVERIFY))
        {
            rows.push(("co-signature key", key(ops.get(3))));
        }
    } else {
        let commitments = pqsb_leading_commitments(&ops);
        rows.push((
            "commitments",
            if commitments == 0 {
                None
            } else {
                Some(commitments.to_string())
            },
        ));
        let tag_label = if ops.iter().any(|op| is_exact_op(op, OP_SUB)) {
            "tags"
        } else {
            "pins"
        };
        let tag_count = if witness_script.is_some() {
            input
                .witness
                .as_ref()
                .map(|stack| {
                    if stack.len() >= 2 {
                        stack[1..stack.len() - 1]
                            .iter()
                            .filter(|item| is_pqsb_tag_item(item))
                            .count()
                    } else {
                        0
                    }
                })
                .unwrap_or(0)
        } else {
            0
        };
        rows.push((
            tag_label,
            if tag_count == 0 {
                None
            } else {
                Some(tag_count.to_string())
            },
        ));
        let ordinary = ops.last().is_some_and(|op| is_exact_op(op, OP_CHECKSIG));
        rows.push((
            "ordinary key",
            if ordinary {
                key(ops.get(ops.len().saturating_sub(2)))
            } else {
                None
            },
        ));
    }
    rows.push(("script size", Some(in_bytes(&bytes.len().to_string()))));
    Some(
        rows.into_iter()
            .filter_map(|(label, value)| {
                let value = value.filter(|text| !text.is_empty() && text != "0")?;
                Some(PqsbParameter {
                    label: label.to_string(),
                    value,
                })
            })
            .collect(),
    )
}

/// QSB ScriptSig labels keyed by ASM instruction index.
pub fn qsb_unlock_markers(scriptsig_asm: &str) -> Option<Vec<(usize, String)>> {
    if scriptsig_asm.is_empty() {
        return None;
    }
    let items: Vec<&str> = scriptsig_asm
        .split("OP_")
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect();
    if items.len() < 10 {
        return None;
    }
    let body_end = items.len() - 2;
    if !is_qsb_pubkey(items[body_end]) || !is_qsb_pubkey(items[body_end + 1]) {
        return None;
    }

    let mut rounds = Vec::new();
    let mut index = 0;
    while index < body_end {
        let keys_start = index;
        while index < body_end && is_qsb_pubkey(items[index]) {
            index += 1;
        }
        let key_count = index - keys_start;
        let secrets_start = index;
        while index < body_end && is_qsb_secret(items[index]) {
            index += 1;
        }
        let secret_count = index - secrets_start;
        let indices_start = index;
        while index < body_end && is_qsb_small_int(items[index]) {
            index += 1;
        }
        let index_count = index - indices_start;
        if key_count < 3 || secret_count < 1 || index_count < 2 {
            return None;
        }
        rounds.push((keys_start, secrets_start - 1, secrets_start, indices_start));
    }
    if rounds.is_empty() {
        return None;
    }

    let mut markers = Vec::new();
    let total_rounds = rounds.len();
    for (round_index, (keys_start, puzzle_key, secrets_start, indices_start)) in
        rounds.into_iter().enumerate()
    {
        let round_number = total_rounds - round_index;
        markers.push((keys_start, format!("Round {round_number}: recovered keys")));
        markers.push((puzzle_key, format!("Round {round_number}: puzzle key")));
        markers.push((
            secrets_start,
            format!("Round {round_number}: revealed secrets"),
        ));
        markers.push((
            indices_start,
            format!("Round {round_number}: selection indices (stack positions)"),
        ));
    }
    markers.push((body_end, String::from("Pinning puzzle key")));
    markers.push((body_end + 1, String::from("Pinning recovered key")));
    Some(markers)
}

/// Unlock labels on a transaction input when the spent lock is QSB or PQSB.
pub fn input_unlock_markers(input: &TxInput) -> Option<Vec<(usize, String)>> {
    let prevout = input.prevout.as_ref()?;
    if prevout.script_pubkey_type == "op_return" {
        return None;
    }
    if prevout.script_pubkey_type == "v1_p2tr" {
        return None;
    }
    match post_quantum_scheme(&prevout.script_pubkey) {
        Some(PostQuantumScheme::Qsb) => qsb_unlock_markers(&input.script_sig_asm),
        Some(PostQuantumScheme::Pqsb) => pqsb_unlock_markers(&input.script_sig_asm),
        _ => None,
    }
}

/// DER/Schnorr signatures on one input, with PQSB puzzle signatures marked.
pub fn process_input_signatures(input: &TxInput) -> Vec<SignatureInfo> {
    if input
        .prevout
        .as_ref()
        .is_some_and(|prevout| is_pqb_v1_script(&prevout.script_pubkey))
    {
        return Vec::new();
    }
    let address_type = input
        .prevout
        .as_ref()
        .map(|output| output.script_pubkey_type.as_str());
    let bare_scheme = if address_type != Some("op_return") {
        input
            .prevout
            .as_ref()
            .and_then(|prevout| post_quantum_scheme(&prevout.script_pubkey))
    } else {
        None
    };
    let witness_script = if address_type != Some("v1_p2tr") {
        extract_input_witness_script_hex(input)
    } else {
        None
    };
    let witness_scheme = witness_script.and_then(post_quantum_scheme);
    let redeem_script = if address_type == Some("p2sh")
        && input.witness.as_ref().is_none_or(|stack| stack.is_empty())
    {
        extract_last_push_hex(&input.script_sig)
    } else {
        None
    };
    let redeem_scheme = redeem_script.as_deref().and_then(post_quantum_scheme);
    let is_pqsb = bare_scheme == Some(PostQuantumScheme::Pqsb)
        || witness_scheme == Some(PostQuantumScheme::Pqsb)
        || redeem_scheme == Some(PostQuantumScheme::Pqsb);

    let mut signatures = match address_type {
        Some("p2pk" | "multisig" | "p2pkh") => extract_der_signatures_asm(&input.script_sig_asm),
        Some("p2sh") => {
            if input
                .witness
                .as_ref()
                .is_some_and(|stack| !stack.is_empty())
            {
                extract_der_signatures_witness(input.witness.as_deref().unwrap_or(&[]))
            } else {
                let mut sigs = extract_der_signatures_asm(&input.script_sig_asm);
                if let Some(redeem_asm) = &input.inner_redeem_script_asm {
                    sigs.extend(extract_der_signatures_asm(redeem_asm));
                }
                sigs
            }
        }
        Some("v0_p2wpkh" | "v0_p2wsh") => {
            extract_der_signatures_witness(input.witness.as_deref().unwrap_or(&[]))
        }
        Some("v1_p2tr") => extract_schnorr_signatures(input.witness.as_deref().unwrap_or(&[])),
        _ => {
            if bare_scheme == Some(PostQuantumScheme::Pqsb) {
                extract_der_signatures_asm(&input.script_sig_asm)
            } else {
                Vec::new()
            }
        }
    };
    if is_pqsb {
        for sig in &mut signatures {
            if is_short_nonce_der_sig(&sig.signature) {
                sig.pq_puzzle = Some("PQSB");
            }
        }
    }
    signatures
}

/// Signatures a transaction list row shows: owner signatures, or one puzzle signature.
pub fn transaction_displayed_signatures(tx: &Transaction) -> Vec<Vec<SignatureInfo>> {
    if tx.vin.first().is_some_and(|input| input.is_coinbase) {
        return Vec::new();
    }
    tx.vin
        .iter()
        .map(|input| {
            let sigs = process_input_signatures(input);
            let owners: Vec<_> = sigs
                .iter()
                .filter(|sig| sig.pq_puzzle.is_none())
                .cloned()
                .collect();
            if owners.is_empty() {
                sigs.into_iter().take(1).collect()
            } else {
                owners
            }
        })
        .collect()
}

/// True when the default transaction-list view shows the signature column.
pub fn transaction_shows_signature_column(tx: &Transaction) -> bool {
    transaction_displayed_signatures(tx)
        .iter()
        .flatten()
        .any(signature_is_interesting)
}

fn signature_is_interesting(sig: &SignatureInfo) -> bool {
    if sig.pq_puzzle.is_some() {
        return true;
    }
    if sig.signature.len() == 128 {
        return false;
    }
    let flag = sig
        .signature
        .get(sig.signature.len().saturating_sub(2)..)
        .unwrap_or("");
    !matches!(flag.to_ascii_lowercase().as_str(), "00" | "01")
}

/// True when hex is a canonical DER signature using a short nonce (PQSB k = 1/2).
pub fn is_short_nonce_der_sig(hex: &str) -> bool {
    parse_canonical_der_r_length(hex).is_some_and(|r_length| r_length <= 24)
}

fn is_standard_der_sig(hex: &str) -> bool {
    parse_canonical_der_r_length(hex).is_some_and(|r_length| r_length > 24)
}

fn parse_canonical_der_r_length(hex: &str) -> Option<usize> {
    if hex.len() < 18 || hex.len() % 2 != 0 || !hex.starts_with("30") {
        return None;
    }
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let sighash = &hex[hex.len() - 2..];
    if !matches!(
        sighash.to_ascii_lowercase().as_str(),
        "01" | "02" | "03" | "81" | "82" | "83"
    ) {
        return None;
    }
    let compound_length = usize::from_str_radix(&hex[2..4], 16).ok()?;
    if hex.len() != compound_length * 2 + 6 || &hex[4..6] != "02" {
        return None;
    }
    let r_length = usize::from_str_radix(&hex[6..8], 16).ok()?;
    if r_length < 1 || hex.len() < r_length * 2 + 10 {
        return None;
    }
    let s_offset = 8 + r_length * 2;
    if hex.len() < s_offset + 4 || &hex[s_offset..s_offset + 2] != "02" {
        return None;
    }
    let s_length = usize::from_str_radix(&hex[s_offset + 2..s_offset + 4], 16).ok()?;
    if s_length < 1 || hex.len() != (r_length + s_length) * 2 + 14 {
        return None;
    }
    Some(r_length)
}

fn extract_asm_push_hex(item: &str) -> Option<&str> {
    let mut parts = item.split_whitespace();
    let opcode = parts.next()?;
    let hex = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let is_push = opcode.starts_with("PUSHBYTES_")
        || opcode.eq_ignore_ascii_case("PUSHDATA1")
        || opcode.eq_ignore_ascii_case("PUSHDATA2")
        || opcode.eq_ignore_ascii_case("PUSHDATA4");
    if !is_push
        || hex.len() % 2 != 0
        || hex.is_empty()
        || !hex.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    Some(hex)
}

fn is_pqsb_secret_item(item: &str) -> bool {
    if let Some(hex) = item.strip_prefix("PUSHBYTES_20 ") {
        return hex.len() == 40 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    if let Some(hex) = item.strip_prefix("PUSHBYTES_32 ") {
        return hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    false
}

fn pqsb_public_scalars_unlock_markers(items: &[&str]) -> Option<Vec<(usize, String)>> {
    if items.len() < 4 {
        return None;
    }
    let top_start = items.len() - 3;
    if top_start < 1
        || !extract_asm_push_hex(items[top_start]).is_some_and(is_short_nonce_der_sig)
        || !is_qsb_pubkey(items[top_start + 1])
        || !is_qsb_pubkey(items[top_start + 2])
    {
        return None;
    }
    let mut groups = Vec::new();
    let mut index = 0;
    while index < top_start {
        let start = index;
        if !extract_asm_push_hex(items[index]).is_some_and(is_short_nonce_der_sig) {
            return None;
        }
        index += 1;
        let keys_start = index;
        while index < top_start && is_qsb_pubkey(items[index]) {
            index += 1;
        }
        let key_count = index - keys_start;
        let openings_start = index;
        while index < top_start && is_pqsb_secret_item(items[index]) {
            index += 1;
        }
        let opening_count = index - openings_start;
        let indices_start = index;
        while index < top_start && is_qsb_small_int(items[index]) {
            index += 1;
        }
        let index_count = index - indices_start;
        if opening_count < 1
            || key_count.saturating_sub(2) != opening_count
            || index_count != opening_count
        {
            return None;
        }
        groups.push((
            start,
            keys_start,
            openings_start,
            indices_start,
            opening_count,
        ));
    }
    if groups.is_empty() {
        return None;
    }
    let mut markers = Vec::new();
    let total = groups.len();
    for (group_index, (start, keys_start, openings_start, indices_start, entries)) in
        groups.into_iter().enumerate()
    {
        let n = total - group_index;
        markers.push((start, format!("Component {n}: signature T, keys A and B")));
        markers.push((
            keys_start + 2,
            format!("Component {n}: dummy keys ({entries} entries)"),
        ));
        markers.push((
            openings_start,
            format!("Component {n}: table openings ({entries} entries)"),
        ));
        markers.push((
            indices_start,
            format!("Component {n}: table indices ({entries} entries)"),
        ));
    }
    markers.push((
        top_start,
        String::from("Component 0: signature T, keys A and B"),
    ));
    Some(markers)
}

/// Labels for the ScriptSig items of a Legacy PQSB spend, keyed by ASM index.
pub fn pqsb_unlock_markers(scriptsig_asm: &str) -> Option<Vec<(usize, String)>> {
    if scriptsig_asm.is_empty() {
        return None;
    }
    let items: Vec<&str> = scriptsig_asm
        .split("OP_")
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect();
    if items.len() < 12 {
        return None;
    }
    let owner_sig_idx = items.len() - 1;
    if !extract_asm_push_hex(items[owner_sig_idx]).is_some_and(is_standard_der_sig) {
        return pqsb_public_scalars_unlock_markers(&items);
    }
    let pinning_start = owner_sig_idx.checked_sub(5)?;
    if pinning_start < 6
        || !is_qsb_small_int(items[pinning_start])
        || !extract_asm_push_hex(items[pinning_start + 1]).is_some_and(is_short_nonce_der_sig)
        || !is_qsb_pubkey(items[pinning_start + 2])
        || !extract_asm_push_hex(items[pinning_start + 3]).is_some_and(is_short_nonce_der_sig)
        || !is_qsb_pubkey(items[pinning_start + 4])
    {
        return None;
    }

    let mut rounds = Vec::new();
    let mut index = 0;
    while index < pinning_start {
        if !is_qsb_small_int(items[index]) {
            return None;
        }
        let menu_index = index;
        index += 1;
        let sigs_start = index;
        while index < pinning_start
            && extract_asm_push_hex(items[index]).is_some_and(is_short_nonce_der_sig)
        {
            index += 1;
        }
        let sig_count = index - sigs_start;
        let keys_start = index;
        while index < pinning_start && is_qsb_pubkey(items[index]) {
            index += 1;
        }
        let key_count = index - keys_start;
        let secrets_start = index;
        while index < pinning_start && is_pqsb_secret_item(items[index]) {
            index += 1;
        }
        let secret_count = index - secrets_start;
        let indices_start = index;
        while index < pinning_start
            && is_qsb_small_int(items[index])
            && !(index + 1 < pinning_start
                && extract_asm_push_hex(items[index + 1]).is_some_and(is_short_nonce_der_sig))
        {
            index += 1;
        }
        let index_count = index - indices_start;
        if sig_count != 2
            || secret_count < 1
            || key_count.saturating_sub(2) != secret_count
            || index_count != secret_count
        {
            return None;
        }
        rounds.push((
            menu_index,
            sigs_start,
            keys_start,
            secrets_start,
            indices_start,
            secret_count,
        ));
    }
    if rounds.is_empty() {
        return None;
    }
    let mut markers = Vec::new();
    let total_rounds = rounds.len();
    for (
        round_index,
        (menu_index, sigs_start, keys_start, secrets_start, indices_start, entries),
    ) in rounds.into_iter().enumerate()
    {
        let n = total_rounds - round_index;
        markers.push((menu_index, format!("Component {n}: scalar index")));
        markers.push((
            sigs_start,
            format!("Component {n}: opening, signature T, keys A and B"),
        ));
        markers.push((
            keys_start + 2,
            format!("Component {n}: dummy keys ({entries} entries)"),
        ));
        markers.push((
            secrets_start,
            format!("Component {n}: list openings ({entries} entries)"),
        ));
        markers.push((
            indices_start,
            format!("Component {n}: list indices ({entries} entries)"),
        ));
    }
    markers.push((pinning_start, String::from("Component 0: scalar index")));
    markers.push((
        pinning_start + 1,
        String::from("Component 0 opening, key B, signature T, key A"),
    ));
    markers.push((owner_sig_idx, String::from("Co-signature")));
    Some(markers)
}

/// Labels for SegWit PQSB witness stack items, keyed by witness index.
pub fn pqsb_witness_unlock_markers(witness: &[String]) -> Option<Vec<(usize, String)>> {
    if witness.len() < 7 || !is_standard_der_sig(&witness[0]) {
        return None;
    }
    let script_idx = witness.len() - 1;
    let mut rounds = Vec::new();
    let mut index = 1;
    while index < script_idx {
        let mut secret_idx = None;
        if is_pqsb_tag_item(&witness[index]) {
            secret_idx = Some(index);
            index += 1;
        }
        let sigs_start = index;
        if index + 4 >= script_idx
            || !is_short_nonce_der_sig(&witness[index])
            || !is_compressed_pubkey_hex(&witness[index + 1])
            || !is_short_nonce_der_sig(&witness[index + 2])
            || !is_compressed_pubkey_hex(&witness[index + 3])
            || witness[index + 4].len() > 4
        {
            return pqsb_grouped_witness_unlock_markers(witness);
        }
        let index_idx = index + 4;
        rounds.push((secret_idx, sigs_start, index_idx));
        index += 5;
    }
    if rounds.is_empty() {
        return None;
    }
    let mut markers = vec![(0, String::from("Ordinary signature"))];
    let total = rounds.len();
    for (round_index, (secret_idx, sigs_start, index_idx)) in rounds.into_iter().enumerate() {
        let n = total - round_index;
        if let Some(secret_idx) = secret_idx {
            markers.push((secret_idx, format!("Position {n}: tag")));
        }
        markers.push((
            sigs_start,
            format!("Position {n}: signature T, key A, opening, key B"),
        ));
        markers.push((index_idx, format!("Position {n}: index")));
    }
    markers.push((script_idx, String::from("PQSB witness script")));
    Some(markers)
}

fn pqsb_grouped_witness_unlock_markers(witness: &[String]) -> Option<Vec<(usize, String)>> {
    let script_idx = witness.len() - 1;
    let mut markers = Vec::new();
    let mut rounds = Vec::new();
    let mut index_runs = Vec::new();
    let mut index = 1;
    while index < script_idx {
        let start = index;
        if index + 4 <= script_idx
            && is_short_nonce_der_sig(&witness[index])
            && is_compressed_pubkey_hex(&witness[index + 1])
            && is_short_nonce_der_sig(&witness[index + 2])
            && is_compressed_pubkey_hex(&witness[index + 3])
        {
            rounds.push(index);
            index += 4;
        } else if is_pqsb_tag_item(&witness[index]) {
            while index < script_idx && is_pqsb_tag_item(&witness[index]) {
                index += 1;
            }
            let count = index - start;
            markers.push((
                start,
                if count == 1 {
                    String::from("Tag")
                } else {
                    format!("Tags ({count} entries)")
                },
            ));
        } else if witness[index].len() <= 4 {
            while index < script_idx && witness[index].len() <= 4 {
                index += 1;
            }
            index_runs.push((start, index - start));
        } else {
            return None;
        }
    }
    if rounds.is_empty() {
        return None;
    }
    markers.push((0, String::from("Ordinary signature")));
    let total = rounds.len();
    for (round_index, sigs_start) in rounds.iter().enumerate() {
        let n = total - round_index;
        markers.push((
            *sigs_start,
            format!("Position {n}: signature T, key A, opening, key B"),
        ));
    }
    let indices_follow_rounds = index_runs.len() == rounds.len()
        && index_runs
            .iter()
            .enumerate()
            .all(|(idx, (start, count))| *count == 1 && *start == rounds[idx] + 4);
    for (run_index, (start, count)) in index_runs.into_iter().enumerate() {
        let label = if indices_follow_rounds {
            format!("Position {}: index", total - run_index)
        } else if count == 1 {
            String::from("Index")
        } else {
            format!("Indices ({count} entries)")
        };
        markers.push((start, label));
    }
    markers.push((script_idx, String::from("PQSB witness script")));
    Some(markers)
}

fn is_compressed_pubkey_hex(hex: &str) -> bool {
    hex.len() == 66
        && hex.as_bytes()[0] == b'0'
        && (hex.as_bytes()[1] == b'2' || hex.as_bytes()[1] == b'3')
        && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_pqsb_tag_item(item: &str) -> bool {
    (item.len() == 40 || item.len() == 64) && !is_short_nonce_der_sig(item)
}

fn pqsb_leading_commitments(ops: &[ScriptOp]) -> usize {
    let commitment_size = ops
        .first()
        .and_then(|op| op.data.as_ref())
        .map(|data| data.len())
        .filter(|&len| len == 32)
        .unwrap_or(COMMITMENT_SIZE);
    let mut count = 0;
    while ops
        .get(count)
        .and_then(|op| op.data.as_ref())
        .is_some_and(|data| data.len() == commitment_size)
    {
        count += 1;
    }
    if count >= PQSB_MIN_PUSH20 { count } else { 0 }
}

fn pqsb_commitments_label(count: usize) -> Option<String> {
    if count >= PQSB_MIN_PUSH20 {
        Some(format!("Commitments ({count} entries)"))
    } else {
        None
    }
}

fn extract_der_signatures_asm(script_asm: &str) -> Vec<SignatureInfo> {
    if script_asm.is_empty() {
        return Vec::new();
    }
    let ops: Vec<&str> = script_asm.split_whitespace().collect();
    let mut signatures = Vec::new();
    let mut index = 0;
    while index + 1 < ops.len() {
        if ops[index].starts_with("OP_PUSHBYTES_")
            && parse_canonical_der_r_length(ops[index + 1]).is_some()
        {
            signatures.push(SignatureInfo {
                signature: ops[index + 1].to_string(),
                pq_puzzle: None,
            });
        }
        index += 1;
    }
    signatures
}

fn extract_der_signatures_witness(witness: &[String]) -> Vec<SignatureInfo> {
    witness
        .iter()
        .filter(|item| parse_canonical_der_r_length(item).is_some())
        .map(|item| SignatureInfo {
            signature: item.clone(),
            pq_puzzle: None,
        })
        .collect()
}

fn extract_schnorr_signatures(witness: &[String]) -> Vec<SignatureInfo> {
    witness
        .iter()
        .filter(|item| item.len() == 128 || item.len() == 130)
        .map(|item| SignatureInfo {
            signature: item.clone(),
            pq_puzzle: None,
        })
        .collect()
}

fn is_qsb_pubkey(item: &str) -> bool {
    let Some(hex) = item.strip_prefix("PUSHBYTES_33 ") else {
        return false;
    };
    hex.len() == 66
        && hex.as_bytes()[0] == b'0'
        && (hex.as_bytes()[1] == b'2' || hex.as_bytes()[1] == b'3')
        && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_qsb_secret(item: &str) -> bool {
    let Some(hex) = item.strip_prefix("PUSHBYTES_20 ") else {
        return false;
    };
    hex.len() == 40 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_qsb_small_int(item: &str) -> bool {
    if item == "0" {
        return true;
    }
    if let Some(number) = item.strip_prefix("PUSHNUM_") {
        if let Ok(value) = number.parse::<u8>() {
            return (1..=16).contains(&value);
        }
    }
    if let Some(hex) = item.strip_prefix("PUSHBYTES_1 ") {
        return hex.len() == 2 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    if let Some(hex) = item.strip_prefix("PUSHBYTES_2 ") {
        return hex.len() == 4 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    false
}

/// ASM section labels keyed by instruction index.
pub fn asm_lock_markers(script_hex: &str) -> Vec<(usize, String)> {
    if script_hex.len() < PQSB_ROUND_LENGTH * 2
        || script_hex.len() % 2 != 0
        || script_hex.starts_with("6a")
    {
        return Vec::new();
    }
    if is_pqb_v1_script(script_hex) {
        return pqb_v1_asm_lock_markers()
            .iter()
            .map(|(index, label)| (*index, (*label).to_string()))
            .collect();
    }
    let maybe_binohash = script_hex.len() >= BINOHASH_MIN_POOL * BINOHASH_DUMMY_MIN_BYTES * 2;
    let has_round_tail = contains_ignore_ascii_case(script_hex, "78adabadad");
    let maybe_structural_pqsb = script_hex.len() >= PQSB_MIN_STRUCTURAL_BYTES * 2;
    if !maybe_binohash && !has_round_tail && !maybe_structural_pqsb {
        return Vec::new();
    }
    let Some(bytes) = decode_hex(script_hex) else {
        return Vec::new();
    };
    let ops = parse_script_ops(&bytes);
    let binohash = if maybe_binohash {
        binohash_analysis(&bytes, &ops)
    } else {
        None
    };
    let pqsb_rounds = if has_round_tail {
        find_pqsb_rounds(&ops)
    } else {
        Vec::new()
    };
    let structural_pqsb = maybe_structural_pqsb && is_structural_pqsb_ops(&bytes, &ops);
    if binohash.is_none() && pqsb_rounds.is_empty() && !structural_pqsb {
        return Vec::new();
    }
    let pqsb_legacy = binohash.as_ref().is_some_and(|analysis| {
        matches!(
            analysis.variant,
            BinohashVariant::Poc | BinohashVariant::Unknown
        ) && (!pqsb_rounds.is_empty() || structural_pqsb)
    });
    let mut markers: BTreeMap<usize, String> = BTreeMap::new();
    if let Some(analysis) = binohash.as_ref() {
        push_binohash_lock_markers(&mut markers, &ops, analysis, pqsb_legacy);
    }
    if !pqsb_rounds.is_empty() || structural_pqsb {
        if binohash.is_none() {
            if let Some(label) = pqsb_commitments_label(pqsb_leading_commitments(&ops)) {
                markers.entry(0).or_insert(label);
            }
        }
        for (idx, round) in pqsb_rounds.iter().enumerate() {
            markers.entry(round.op_index).or_insert_with(|| {
                if binohash.is_some() {
                    format!("Component {} (T of {} bytes)", idx, round.size)
                } else {
                    format!("Position {}", idx + 1)
                }
            });
        }
        if let Some(opening) = find_pqsb_legacy_opening_round(&ops) {
            markers
                .entry(opening.op_index)
                .or_insert_with(|| format!("Component 0 (T of {} bytes)", opening.size));
        }
        for (idx, op_index) in find_pqsb_closing_rounds(&ops).into_iter().enumerate() {
            markers
                .entry(op_index)
                .or_insert_with(|| format!("Component {}: second check", idx + 1));
        }
        if ops.len() >= 2
            && ops[ops.len() - 2]
                .data
                .as_ref()
                .is_some_and(|data| data.len() == 33)
            && is_exact_op(&ops[ops.len() - 1], OP_CHECKSIG)
        {
            markers
                .entry(ops.len() - 2)
                .or_insert_with(|| String::from("Ordinary key check"));
        }
    }
    markers.into_iter().collect()
}

fn push_binohash_lock_markers(
    markers: &mut BTreeMap<usize, String>,
    ops: &[ScriptOp],
    analysis: &BinohashAnalysis,
    pqsb_legacy: bool,
) {
    if ops.first().is_some_and(|op| is_exact_op(op, OP_DEPTH))
        && ops.get(2).is_some_and(|op| is_exact_op(op, OP_EQUALVERIFY))
    {
        markers.insert(
            0,
            if pqsb_legacy {
                String::from("ScriptSig item count")
            } else {
                String::from("Depth guard")
            },
        );
        let owner_hash = ops.get(3).is_some_and(|op| is_exact_op(op, OP_DUP))
            && ops.get(4).is_some_and(|op| is_exact_op(op, OP_HASH160))
            && ops
                .get(5)
                .and_then(|op| op.data.as_ref())
                .is_some_and(|data| data.len() == COMMITMENT_SIZE)
            && ops.get(6).is_some_and(|op| is_exact_op(op, OP_EQUALVERIFY))
            && ops
                .get(7)
                .is_some_and(|op| is_exact_op(op, OP_CHECKSIGVERIFY));
        if owner_hash {
            markers.insert(
                3,
                if pqsb_legacy {
                    String::from("Co-signature")
                } else {
                    String::from("ECDSA co-signature")
                },
            );
            markers.insert(5, String::from("Owner's public key hash"));
            if ops.get(8).is_some_and(|op| is_exact_op(op, OP_2DUP))
                && ops
                    .get(9)
                    .is_some_and(|op| is_exact_op(op, OP_CHECKSIGVERIFY))
            {
                markers.insert(8, String::from("Pinning"));
            }
        } else if ops
            .get(3)
            .and_then(|op| op.data.as_ref())
            .is_some_and(|data| data.len() == 33)
            && ops
                .get(4)
                .is_some_and(|op| is_exact_op(op, OP_CHECKSIGVERIFY))
        {
            markers.insert(
                3,
                if pqsb_legacy {
                    String::from("Co-signature")
                } else {
                    String::from("ECDSA co-signature")
                },
            );
        }
    } else if analysis.variant == BinohashVariant::Qsb {
        markers.insert(0, String::from("Pinning"));
    }
    let multi_pool = analysis.pools.len() > 1;
    for (idx, pool) in analysis.pools.iter().enumerate() {
        if !pool.has_interleaved_commitments {
            let mut commit_start = pool.start;
            while commit_start > 0
                && ops
                    .get(commit_start - 1)
                    .and_then(|op| op.data.as_ref())
                    .is_some_and(|data| data.len() == COMMITMENT_SIZE)
            {
                commit_start -= 1;
            }
            let commit_count = pool.start - commit_start;
            if commit_count >= BINOHASH_MIN_POOL / 2 {
                markers.entry(commit_start).or_insert_with(|| {
                    if pqsb_legacy {
                        format!(
                            "Component {}: table commitments ({} entries)",
                            idx + 1,
                            commit_count
                        )
                    } else if multi_pool {
                        format!("Commitment table {} ({} entries)", idx + 1, commit_count)
                    } else {
                        format!("Commitment table ({commit_count} entries)")
                    }
                });
            }
            markers.entry(pool.start).or_insert_with(|| {
                if pqsb_legacy {
                    format!(
                        "Component {}: dummy signatures ({} entries)",
                        idx + 1,
                        pool.dummy_count
                    )
                } else if multi_pool {
                    format!("Nonce pool {} ({} entries)", idx + 1, pool.dummy_count)
                } else {
                    String::from("Nonce pool")
                }
            });
        } else {
            let table_start = if pool.start > 0
                && ops
                    .get(pool.start - 1)
                    .is_some_and(|op| is_exact_op(op, OP_1))
            {
                pool.start - 1
            } else {
                pool.start
            };
            markers.entry(table_start).or_insert_with(|| {
                if pqsb_legacy {
                    if multi_pool {
                        format!("Table {} ({} entries)", idx + 1, pool.dummy_count)
                    } else {
                        format!("List ({} entries)", pool.dummy_count)
                    }
                } else if multi_pool {
                    format!("Nonce pool {} ({} entries)", idx + 1, pool.dummy_count)
                } else {
                    format!("Shared table ({} entries)", pool.dummy_count)
                }
            });
        }
    }
    let mut prev_cms: Option<usize> = None;
    for (idx, &cms_index) in analysis.checkmultisig_indices.iter().enumerate() {
        let mut round_start = None;
        for pool in &analysis.pools {
            if pool.end <= cms_index && prev_cms.is_none_or(|prev| pool.end > prev) {
                round_start = Some(pool.end);
            }
        }
        if round_start.is_none() {
            if let Some(prev) = prev_cms {
                round_start = Some(prev + 1);
            }
        }
        if let Some(start) = round_start {
            if start < cms_index {
                markers.entry(start).or_insert_with(|| {
                    if pqsb_legacy {
                        format!("Component {}: list check", idx + 1)
                    } else {
                        format!("Round {}", idx + 1)
                    }
                });
            }
        }
        prev_cms = Some(cms_index);
    }
}

/// PQB v1 ASM section labels, keyed by instruction index.
pub fn pqb_v1_asm_lock_markers() -> &'static [(usize, &'static str)] {
    &[
        (0, "Depth guard"),
        (3, "ECDSA co-signature"),
        (5, "Owner's public key hash"),
        (8, "Pinning"),
        (34, "Shared table (109 entries)"),
        (253, "Round 1"),
        (378, "Round 2"),
    ]
}

/// Script-hash page for a post-quantum lock script.
pub struct ScriptHashPage {
    pub title: &'static str,
    pub hash: String,
    pub path: String,
    pub lock_label: Option<&'static str>,
}

/// Open-graph / preview card for an address or script-hash page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptHashPreview {
    pub title: &'static str,
    pub show_qr: bool,
    pub validate_confidential_address: bool,
    pub faq: Option<&'static str>,
}

/// Guards Liquid script-hash previews: no QR, no confidential-address lookup, no Bitcoin FAQ.
pub fn script_hash_preview(network: &str, is_script_hash: bool) -> ScriptHashPreview {
    let is_liquid = network == "liquid" || network == "liquidtestnet";
    ScriptHashPreview {
        title: if is_script_hash {
            "Script hash"
        } else {
            "Address"
        },
        show_qr: !is_script_hash,
        validate_confidential_address: is_liquid && !is_script_hash,
        faq: if is_liquid {
            None
        } else if is_script_hash {
            Some("what-is-a-post-quantum-output")
        } else {
            None
        },
    }
}

/// Title, Electrum hash, path, and lock label for a script-hash page.
pub fn script_hash_page(script_hex: &str) -> Option<ScriptHashPage> {
    let hash = script_hash_hex(script_hex)?;
    let lock_label = post_quantum_scheme(script_hex).map(PostQuantumScheme::label);
    Some(ScriptHashPage {
        title: "Script hash",
        path: scripthash_path(&hash),
        hash,
        lock_label,
    })
}

/// Address-page warning when a PQB v1 lock has been paid more than once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqbReuseWarning {
    pub count: u64,
    pub is_lower_bound: bool,
}

impl PqbReuseWarning {
    /// Explorer alert text for this reuse count.
    pub fn text(&self) -> String {
        const BODY: &str = "Its secrets are one-time: spending it a second time publishes another set and lowers its hash-based security from about 64 to about 45 Grover bits.";
        if self.is_lower_bound {
            format!(
                "This PQB lock was paid at least {} times. {BODY}",
                self.count
            )
        } else {
            format!("This PQB lock was paid {} times. {BODY}", self.count)
        }
    }
}

/// PQB reuse warning only when `is_pqb_v1_script` is true and the lock was paid more than once.
pub fn pqb_reuse_warning(
    script_hex: &str,
    funded_count: u64,
    electrum: bool,
    fully_loaded: bool,
) -> Option<PqbReuseWarning> {
    if !is_pqb_v1_script(script_hex) || funded_count <= 1 {
        return None;
    }
    Some(PqbReuseWarning {
        count: funded_count,
        is_lower_bound: electrum && !fully_loaded,
    })
}

/// How many times this PQB v1 lock was paid. Zero when the script is not PQB v1.
pub fn pqb_reuse_count(
    script_hex: &str,
    chain_funded_txo_count: u64,
    mempool_funded_txo_count: u64,
    electrum: bool,
    txs: &[Transaction],
) -> u64 {
    if !is_pqb_v1_script(script_hex) {
        return 0;
    }
    if electrum {
        return electrum_pqb_funded_count(script_hex, txs);
    }
    chain_funded_txo_count.saturating_add(mempool_funded_txo_count)
}

fn electrum_pqb_funded_count(script_hex: &str, txs: &[Transaction]) -> u64 {
    let mut funded = HashSet::new();
    for tx in txs {
        for (index, output) in tx.vout.iter().enumerate() {
            if output.script_pubkey == script_hex {
                funded.insert(format!("{}:{index}", tx.txid));
            }
        }
        for input in &tx.vin {
            if input
                .prevout
                .as_ref()
                .is_some_and(|prevout| prevout.script_pubkey == script_hex)
            {
                funded.insert(format!("{}:{}", input.txid, input.vout));
            }
        }
    }
    funded.len() as u64
}

/// The post-quantum lock scheme a script follows, if any.
pub fn post_quantum_scheme(hex: &str) -> Option<PostQuantumScheme> {
    if hex.len() < PQSB_ROUND_LENGTH * 2 || hex.len() % 2 != 0 || hex.starts_with("6a") {
        return None;
    }
    let maybe_binohash = hex.len() >= BINOHASH_MIN_POOL * BINOHASH_DUMMY_MIN_BYTES * 2;
    let has_round_tail = contains_ignore_ascii_case(hex, "78adabadad");
    let maybe_structural_pqsb = hex.len() >= PQSB_MIN_STRUCTURAL_BYTES * 2;
    if !maybe_binohash && !has_round_tail && !maybe_structural_pqsb {
        return None;
    }
    let bytes = decode_hex(hex)?;
    let ops = parse_script_ops(&bytes);
    if maybe_binohash {
        if let Some(binohash) = analyze_binohash_ops(&bytes, &ops) {
            return Some(binohash);
        }
    }
    if (has_round_tail && !find_pqsb_rounds(&ops).is_empty())
        || (maybe_structural_pqsb && is_structural_pqsb_ops(&bytes, &ops))
    {
        return Some(PostQuantumScheme::Pqsb);
    }
    None
}

fn analyze_binohash_ops(bytes: &[u8], ops: &[ScriptOp]) -> Option<PostQuantumScheme> {
    let analysis = binohash_analysis(bytes, ops)?;
    match analysis.variant {
        BinohashVariant::Qsb => Some(PostQuantumScheme::Qsb),
        BinohashVariant::PqbV1 => Some(PostQuantumScheme::PqbV1),
        BinohashVariant::Pqb => Some(PostQuantumScheme::Pqb),
        BinohashVariant::Poc | BinohashVariant::Unknown => {
            let has_round_tail = contains_ignore_ascii_case(&hex_lower(bytes), "78adabadad");
            let maybe_structural_pqsb = bytes.len() >= PQSB_MIN_STRUCTURAL_BYTES;
            if (has_round_tail && !find_pqsb_rounds(ops).is_empty())
                || (maybe_structural_pqsb && is_structural_pqsb_ops(bytes, ops))
            {
                Some(PostQuantumScheme::Pqsb)
            } else {
                Some(PostQuantumScheme::Binohash)
            }
        }
    }
}

fn binohash_analysis(bytes: &[u8], ops: &[ScriptOp]) -> Option<BinohashAnalysis> {
    let mut pools = Vec::new();
    let mut run_start = None;
    let mut run_end = 0usize;
    let mut dummy_count = 0usize;
    let mut has_interleaved = false;
    let mut saw_commitment_after_dummy = false;
    let mut pool_total = 0usize;
    for (index, op) in ops.iter().enumerate() {
        if is_dummy_signature(op) {
            if run_start.is_none() {
                run_start = Some(index);
            }
            if saw_commitment_after_dummy {
                has_interleaved = true;
            }
            dummy_count += 1;
            run_end = index + 1;
        } else if op
            .data
            .as_ref()
            .is_some_and(|data| data.len() == COMMITMENT_SIZE)
            || is_exact_op(op, OP_1)
        {
            if dummy_count > 0
                && op
                    .data
                    .as_ref()
                    .is_some_and(|data| data.len() == COMMITMENT_SIZE)
            {
                saw_commitment_after_dummy = true;
                run_end = index + 1;
            }
        } else if let Some(pool) = take_dummy_pool(
            &mut run_start,
            run_end,
            &mut dummy_count,
            &mut has_interleaved,
            &mut saw_commitment_after_dummy,
        ) {
            pool_total += pool.dummy_count;
            pools.push(pool);
        }
    }
    if let Some(pool) = take_dummy_pool(
        &mut run_start,
        run_end,
        &mut dummy_count,
        &mut has_interleaved,
        &mut saw_commitment_after_dummy,
    ) {
        pool_total += pool.dummy_count;
        pools.push(pool);
    }
    if pool_total < BINOHASH_MIN_POOL {
        return None;
    }

    let mut has_digest_round = false;
    let mut checkmultisig_indices = Vec::new();
    let mut commitments = 0usize;
    let mut sha1_commitments = 0usize;
    let mut hash_to_sig = false;
    let mut size_puzzle = false;
    for (index, op) in ops.iter().enumerate() {
        if is_exact_op(op, OP_CHECKMULTISIG) || is_exact_op(op, OP_CHECKMULTISIGVERIFY) {
            if index > 0 {
                if let Some(count) = small_script_number(&ops[index - 1], 1) {
                    if count >= 2 {
                        has_digest_round = true;
                        checkmultisig_indices.push(index);
                    }
                }
            }
        }
        if op.data.is_none() && is_pq_hash_op(op.op) {
            if ops
                .get(index + 1)
                .is_some_and(|next| is_exact_op(next, OP_EQUALVERIFY))
            {
                commitments += 1;
                if op.op == OP_SHA1 {
                    sha1_commitments += 1;
                }
            }
            if !hash_to_sig {
                for reach in 1..=BINOHASH_PUZZLE_REACH {
                    if let Some(target) = ops.get(index + reach) {
                        if is_exact_op(target, OP_CHECKSIG)
                            || is_exact_op(target, OP_CHECKSIGVERIFY)
                        {
                            hash_to_sig = true;
                            break;
                        }
                    }
                }
            }
        }
        if !size_puzzle
            && is_exact_op(op, OP_SIZE)
            && ops.get(index + 1).is_some_and(|next| next.data.is_some())
            && ops
                .get(index + 2)
                .is_some_and(|next| is_exact_op(next, OP_EQUALVERIFY))
        {
            size_puzzle = true;
        }
    }
    if !has_digest_round || commitments < BINOHASH_MIN_COMMITMENTS || !(hash_to_sig || size_puzzle)
    {
        return None;
    }

    let mut variant = BinohashVariant::Unknown;
    if ops.first().is_some_and(|op| op.data.is_some())
        && ops.get(1).is_some_and(|op| is_exact_op(op, OP_OVER))
        && ops
            .get(2)
            .is_some_and(|op| is_exact_op(op, OP_CHECKSIGVERIFY))
        && ops
            .get(3)
            .is_some_and(|op| op.data.is_none() && is_pq_hash_op(op.op))
        && ops.get(4).is_some_and(|op| is_exact_op(op, OP_SWAP))
        && ops
            .get(5)
            .is_some_and(|op| is_exact_op(op, OP_CHECKSIGVERIFY))
    {
        variant = BinohashVariant::Qsb;
    } else if ops.first().is_some_and(|op| is_exact_op(op, OP_DEPTH))
        && ops.get(2).is_some_and(|op| is_exact_op(op, OP_EQUALVERIFY))
    {
        if hash_to_sig && sha1_commitments > 0 {
            let masked = masked_pqb_sha256(bytes);
            variant = if masked == PQB_V1_MASKED_SHA256 {
                BinohashVariant::PqbV1
            } else {
                BinohashVariant::Pqb
            };
        } else if size_puzzle && !hash_to_sig {
            variant = BinohashVariant::Poc;
        }
    }
    Some(BinohashAnalysis {
        variant,
        pools,
        checkmultisig_indices,
    })
}

fn take_dummy_pool(
    start: &mut Option<usize>,
    end: usize,
    dummy_count: &mut usize,
    has_interleaved: &mut bool,
    saw_commitment: &mut bool,
) -> Option<DummyPool> {
    let pool = if *dummy_count >= BINOHASH_MIN_POOL / 2 {
        start.map(|start| DummyPool {
            start,
            end,
            dummy_count: *dummy_count,
            has_interleaved_commitments: *has_interleaved,
        })
    } else {
        None
    };
    *start = None;
    *dummy_count = 0;
    *has_interleaved = false;
    *saw_commitment = false;
    pool
}

fn find_pqsb_rounds(ops: &[ScriptOp]) -> Vec<PqsbRound> {
    let mut rounds = Vec::new();
    let mut index = 0;
    while index + PQSB_ROUND_LENGTH <= ops.len() {
        let size = small_script_number(&ops[index + 7], 2);
        if is_exact_op(&ops[index], OP_OVER)
            && small_script_number(&ops[index + 1], 2).is_some()
            && is_exact_op(&ops[index + 2], OP_PICK)
            && is_exact_op(&ops[index + 3], OP_CHECKSIGVERIFY)
            && small_script_number(&ops[index + 4], 2).is_some()
            && is_exact_op(&ops[index + 5], OP_PICK)
            && is_exact_op(&ops[index + 6], OP_SIZE)
            && size.is_some()
            && is_exact_op(&ops[index + 8], OP_EQUALVERIFY)
            && is_exact_op(&ops[index + 9], OP_OVER)
            && is_exact_op(&ops[index + 10], OP_CHECKSIGVERIFY)
            && is_exact_op(&ops[index + 11], OP_CODESEPARATOR)
            && is_exact_op(&ops[index + 12], OP_CHECKSIGVERIFY)
            && is_exact_op(&ops[index + 13], OP_CHECKSIGVERIFY)
        {
            if let Some(size) = size {
                rounds.push(PqsbRound {
                    op_index: index,
                    size,
                });
                index += PQSB_ROUND_LENGTH;
                continue;
            }
        }
        index += 1;
    }
    rounds
}

fn find_pqsb_legacy_opening_round(ops: &[ScriptOp]) -> Option<PqsbRound> {
    let mut index = 0;
    while index + 15 <= ops.len() {
        let size = small_script_number(&ops[index + 6], 2);
        if small_script_number(&ops[index], 2).is_some()
            && is_exact_op(&ops[index + 1], OP_PICK)
            && is_exact_op(&ops[index + 2], OP_OVER)
            && is_exact_op(&ops[index + 3], OP_CHECKSIGVERIFY)
            && is_exact_op(&ops[index + 4], OP_OVER)
            && is_exact_op(&ops[index + 5], OP_SIZE)
            && size.is_some()
            && is_exact_op(&ops[index + 7], OP_EQUALVERIFY)
            && small_script_number(&ops[index + 8], 2).is_some()
            && is_exact_op(&ops[index + 9], OP_PICK)
            && is_exact_op(&ops[index + 10], OP_CHECKSIGVERIFY)
            && is_exact_op(&ops[index + 11], OP_CODESEPARATOR)
            && is_exact_op(&ops[index + 12], OP_CHECKSIGVERIFY)
            && is_exact_op(&ops[index + 13], OP_2DUP)
            && is_exact_op(&ops[index + 14], OP_CHECKSIGVERIFY)
        {
            return Some(PqsbRound {
                op_index: index,
                size: size?,
            });
        }
        index += 1;
    }
    None
}

fn find_pqsb_closing_rounds(ops: &[ScriptOp]) -> Vec<usize> {
    let mut rounds = Vec::new();
    let mut index = 0;
    while index + 11 <= ops.len() {
        if is_exact_op(&ops[index], OP_CODESEPARATOR)
            && small_script_number(&ops[index + 1], 2).is_some()
            && is_exact_op(&ops[index + 2], OP_ROLL)
            && small_script_number(&ops[index + 3], 2).is_some()
            && is_exact_op(&ops[index + 4], OP_ROLL)
            && small_script_number(&ops[index + 5], 2).is_some()
            && is_exact_op(&ops[index + 6], OP_ROLL)
            && small_script_number(&ops[index + 7], 2).is_some()
            && is_exact_op(&ops[index + 8], OP_ROLL)
            && is_exact_op(&ops[index + 9], OP_CHECKSIGVERIFY)
            && (is_exact_op(&ops[index + 10], OP_CHECKSIGVERIFY)
                || is_exact_op(&ops[index + 10], OP_CHECKSIG))
        {
            rounds.push(index);
            index += 11;
        } else {
            index += 1;
        }
    }
    rounds
}

fn is_structural_pqsb_ops(bytes: &[u8], ops: &[ScriptOp]) -> bool {
    if bytes.len() < PQSB_MIN_STRUCTURAL_BYTES {
        return false;
    }
    let mut push20_count = 0usize;
    let mut has_code_separator = false;
    let mut has_size_check = false;
    let mut has_sig_verify = false;
    for (index, op) in ops.iter().enumerate() {
        if op
            .data
            .as_ref()
            .is_some_and(|data| data.len() == COMMITMENT_SIZE)
        {
            push20_count += 1;
        } else if op.data.is_none() {
            if op.op == OP_CODESEPARATOR {
                has_code_separator = true;
            } else if op.op == OP_CHECKSIGVERIFY || op.op == OP_CHECKMULTISIGVERIFY {
                has_sig_verify = true;
            } else if op.op == OP_SIZE
                && ops
                    .get(index + 1)
                    .and_then(|next| small_script_number(next, 2))
                    .is_some()
                && ops
                    .get(index + 2)
                    .is_some_and(|next| is_exact_op(next, OP_EQUALVERIFY))
            {
                has_size_check = true;
            }
        }
    }
    push20_count >= PQSB_MIN_PUSH20 && has_code_separator && has_size_check && has_sig_verify
}

fn extract_input_witness_script_hex(input: &TxInput) -> Option<&str> {
    let prev_type = input
        .prevout
        .as_ref()
        .map(|output| output.script_pubkey_type.as_str());
    let witness = input.witness.as_ref()?;
    if witness.is_empty() {
        return None;
    }
    if prev_type == Some("v0_p2wsh") {
        return witness.last().map(String::as_str);
    }
    if prev_type == Some("p2sh") && input.script_sig.starts_with("220020") {
        return witness.last().map(String::as_str);
    }
    if prev_type == Some("v1_p2tr") && witness.len() >= 2 {
        return tapscript_leaf_hex(witness);
    }
    None
}

fn tapscript_leaf_hex(witness: &[String]) -> Option<&str> {
    let mut end = witness.len();
    if witness.last().is_some_and(|item| item.starts_with("50")) {
        end -= 1;
    }
    if end < 2 {
        return None;
    }
    let control_block = &witness[end - 1];
    if control_block.len() < 66 {
        return None;
    }
    let leaf_version = u8::from_str_radix(&control_block[..2], 16).ok()?;
    if leaf_version & 0xfe != 0xc0 {
        return None;
    }
    Some(witness[end - 2].as_str())
}

fn extract_last_push_hex(script_hex: &str) -> Option<String> {
    if script_hex.len() < 2 || script_hex.len() % 2 != 0 {
        return None;
    }
    let bytes = decode_hex(script_hex)?;
    let ops = parse_script_ops(&bytes);
    let last = ops.last()?;
    last.data.as_ref().map(|data| hex_lower(data))
}

fn parse_script_ops(bytes: &[u8]) -> Vec<ScriptOp> {
    let mut ops = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let op = bytes[index];
        index += 1;
        if op > OP_0 && op <= OP_PUSHDATA4 {
            let length = if op == OP_PUSHDATA1 {
                if index + 1 > bytes.len() {
                    break;
                }
                let length = bytes[index] as usize;
                index += 1;
                length
            } else if op == OP_PUSHDATA2 {
                if index + 2 > bytes.len() {
                    break;
                }
                let length = bytes[index] as usize | ((bytes[index + 1] as usize) << 8);
                index += 2;
                length
            } else if op == OP_PUSHDATA4 {
                if index + 4 > bytes.len() {
                    break;
                }
                let length = (bytes[index] as usize)
                    | ((bytes[index + 1] as usize) << 8)
                    | ((bytes[index + 2] as usize) << 16)
                    | ((bytes[index + 3] as usize) << 24);
                index += 4;
                length
            } else {
                op as usize
            };
            if index + length > bytes.len() {
                break;
            }
            ops.push(ScriptOp {
                op,
                data: Some(bytes[index..index + length].to_vec()),
            });
            index += length;
        } else {
            ops.push(ScriptOp { op, data: None });
        }
    }
    ops
}

fn small_script_number(op: &ScriptOp, max_push_bytes: usize) -> Option<u32> {
    if op.data.is_none() && (OP_1..=OP_16).contains(&op.op) {
        return Some(u32::from(op.op - OP_1 + 1));
    }
    let data = op.data.as_ref()?;
    if data.is_empty() || data.len() > max_push_bytes {
        return None;
    }
    let mut value = 0u32;
    for (offset, byte) in data.iter().enumerate() {
        value |= u32::from(*byte) << (8 * offset);
    }
    Some(value)
}

fn is_dummy_signature(op: &ScriptOp) -> bool {
    let Some(data) = op.data.as_ref() else {
        return false;
    };
    data.len() >= BINOHASH_DUMMY_MIN_BYTES
        && data.len() <= BINOHASH_DUMMY_MAX_BYTES
        && data[0] == 0x30
        && data[1] as usize == data.len().saturating_sub(3)
        && data[2] == 0x02
}

fn is_exact_op(op: &ScriptOp, code: u8) -> bool {
    op.data.is_none() && op.op == code
}

fn is_pq_hash_op(op: u8) -> bool {
    matches!(
        op,
        OP_RIPEMD160 | OP_SHA1 | OP_SHA256 | OP_HASH160 | OP_HASH256
    )
}

fn masked_pqb_sha256(bytes: &[u8]) -> String {
    let mut masked = bytes.to_vec();
    let mut index = 0;
    while index < masked.len() {
        let op = masked[index];
        index += 1;
        if op == 0 || op > OP_PUSHDATA4 {
            continue;
        }
        let length = if op == OP_PUSHDATA1 {
            if index + 1 > masked.len() {
                break;
            }
            let length = masked[index] as usize;
            index += 1;
            length
        } else if op == OP_PUSHDATA2 {
            if index + 2 > masked.len() {
                break;
            }
            let length = masked[index] as usize | ((masked[index + 1] as usize) << 8);
            index += 2;
            length
        } else if op == OP_PUSHDATA4 {
            if index + 4 > masked.len() {
                break;
            }
            let length = (masked[index] as usize)
                | ((masked[index + 1] as usize) << 8)
                | ((masked[index + 2] as usize) << 16)
                | ((masked[index + 3] as usize) << 24);
            index += 4;
            length
        } else {
            op as usize
        };
        if length == COMMITMENT_SIZE {
            let end = (index + COMMITMENT_SIZE).min(masked.len());
            for byte in &mut masked[index..end] {
                *byte = 0;
            }
        }
        index = index.saturating_add(length);
    }
    hex_lower(&sha256(&masked))
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let high = hex_nibble(bytes[index])?;
        let low = hex_nibble(bytes[index + 1])?;
        out.push((high << 4) | low);
        index += 2;
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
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
    for chunk in padded.chunks_exact(64) {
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
