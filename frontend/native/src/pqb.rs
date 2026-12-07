//! PQB v1 lock classification from `scriptpubkey` hex.
//!
//! Angular `isPqbV1Script` in `script.utils.ts`: a 4,696-byte script whose
//! sha256, with every 20-byte push zeroed, matches the PQB v1 masked hash.
//! `scriptHash` is the plain sha256 of the script bytes.

use crate::signer::sha256_hex;

const PQB_V1_MASKED_SHA256: &str =
    "f298beb86ad45a0c210e52a93bd1cf45d145899af88d8909f06840a60024d99b";
const PQB_V1_SCRIPT_HEX_LEN: usize = 9392;
const COMMITMENT_SIZE: usize = 20;
const OP_PUSHDATA1: u8 = 0x4c;
const OP_PUSHDATA2: u8 = 0x4d;
const OP_PUSHDATA4: u8 = 0x4e;

/// Esplora/Electrum script hash: sha256 of the script bytes, lowercase hex.
pub fn script_hash_hex(script_hex: &str) -> Option<String> {
    let bytes = decode_hex(script_hex)?;
    Some(sha256_hex(&bytes))
}

/// `isPqbV1Script`: 4,696-byte script whose masked sha256 is the PQB v1 hash.
pub fn is_pqb_v1_script(script_hex: &str) -> bool {
    if script_hex.len() != PQB_V1_SCRIPT_HEX_LEN {
        return false;
    }
    let Some(bytes) = decode_hex(script_hex) else {
        return false;
    };
    masked_pqb_sha256(&bytes) == PQB_V1_MASKED_SHA256
}

fn masked_pqb_sha256(bytes: &[u8]) -> String {
    let mut masked = bytes.to_vec();
    let mut i = 0;
    while i < masked.len() {
        let op = masked[i];
        i += 1;
        if op == 0 || op > OP_PUSHDATA4 {
            continue;
        }
        let length = if op == OP_PUSHDATA1 {
            if i + 1 > masked.len() {
                break;
            }
            let length = masked[i] as usize;
            i += 1;
            length
        } else if op == OP_PUSHDATA2 {
            if i + 2 > masked.len() {
                break;
            }
            let length = masked[i] as usize | ((masked[i + 1] as usize) << 8);
            i += 2;
            length
        } else if op == OP_PUSHDATA4 {
            if i + 4 > masked.len() {
                break;
            }
            let length = (masked[i] as usize)
                | ((masked[i + 1] as usize) << 8)
                | ((masked[i + 2] as usize) << 16)
                | ((masked[i + 3] as usize) << 24);
            i += 4;
            length
        } else {
            op as usize
        };
        if length == COMMITMENT_SIZE {
            let end = (i + COMMITMENT_SIZE).min(masked.len());
            for byte in &mut masked[i..end] {
                *byte = 0;
            }
        }
        i = i.saturating_add(length);
    }
    sha256_hex(&masked)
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

#[cfg(test)]
mod tests {
    use super::{is_pqb_v1_script, script_hash_hex};

    const CYPRESS_HASH: &str = "94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe";

    #[test]
    fn cypress_script_is_pqb_v1_and_hashes_to_the_scripthash() {
        let hex = include_str!("../tests/pqb_v1_script.hex").trim();
        assert_eq!(hex.len(), 9392);
        assert!(is_pqb_v1_script(hex));
        assert_eq!(script_hash_hex(hex).as_deref(), Some(CYPRESS_HASH));
        assert!(!is_pqb_v1_script("0014aa"));
    }
}
