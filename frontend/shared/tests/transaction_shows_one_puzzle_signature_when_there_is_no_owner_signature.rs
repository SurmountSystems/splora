//! One puzzle signature when there is no owner signature.
//!
//! Mempool `ca7bf6834f1073f5c4fc3d4658a5c4807a1fedd7`: show only the
//! owner's signatures; an input signed only by puzzle signatures shows
//! one of them.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{process_input_signatures, transaction_displayed_signatures};

const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn compressed_pubkey(fill: char) -> String {
    format!("02{}", fill.to_string().repeat(64))
}

fn pqsb_lock_script() -> String {
    format!("{PQSB_ROUND}21{}ac", compressed_pubkey('1'))
}

/// Canonical DER with a 21-byte R (PQSB k = 1/2).
fn short_nonce_der() -> String {
    format!("30390215{}0220{}01", "11".repeat(21), "22".repeat(32))
}

/// Canonical DER with a 32-byte R (ordinary owner signature).
fn owner_der() -> String {
    format!("30440220{}0220{}01", "33".repeat(32), "44".repeat(32))
}

fn pushbytes_asm(hex: &str) -> String {
    format!("OP_PUSHBYTES_{} {hex}", hex.len() / 2)
}

fn tx_with_prevout_and_scriptsig(script: &str, scriptsig_asm: &str) -> Transaction {
    let json = format!(
        r#"{{"txid":"spend","version":2,"locktime":0,"vin":[{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_OVER","scriptpubkey_type":"nonstandard","value":1}},"scriptsig":"00","scriptsig_asm":"{scriptsig_asm}","is_coinbase":false,"sequence":4294967295}}],"vout":[{{"scriptpubkey":"0014aa","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":false}}}}"#
    );
    serde_json::from_str(&json).expect("tx json")
}

#[test]
fn transaction_shows_one_puzzle_signature_when_there_is_no_owner_signature() {
    let lock = pqsb_lock_script();
    let puzzle = short_nonce_der();
    let owner = owner_der();
    let two_puzzles = format!("{} {}", pushbytes_asm(&puzzle), pushbytes_asm(&puzzle));
    let puzzle_then_owner = format!("{} {}", pushbytes_asm(&puzzle), pushbytes_asm(&owner));

    let puzzle_only = tx_with_prevout_and_scriptsig(&lock, &two_puzzles);
    let all_puzzle = process_input_signatures(&puzzle_only.vin[0]);
    assert_eq!(
        all_puzzle.len(),
        2,
        "both short-nonce DERs are puzzle signatures: {all_puzzle:?}"
    );
    assert!(
        all_puzzle.iter().all(|sig| sig.pq_puzzle == Some("PQSB")),
        "PQSB short-nonce DERs must be puzzle signatures: {all_puzzle:?}"
    );
    let shown_puzzle = transaction_displayed_signatures(&puzzle_only);
    assert_eq!(shown_puzzle.len(), 1, "one input: {shown_puzzle:?}");
    assert_eq!(
        shown_puzzle[0].len(),
        1,
        "an input signed only by puzzle signatures shows one of them: {shown_puzzle:?}"
    );
    assert_eq!(shown_puzzle[0][0].signature, puzzle);
    assert_eq!(shown_puzzle[0][0].pq_puzzle, Some("PQSB"));

    let mixed = tx_with_prevout_and_scriptsig(&lock, &puzzle_then_owner);
    let all_mixed = process_input_signatures(&mixed.vin[0]);
    assert_eq!(all_mixed.len(), 2, "puzzle and owner: {all_mixed:?}");
    let shown_mixed = transaction_displayed_signatures(&mixed);
    assert_eq!(shown_mixed.len(), 1);
    assert_eq!(
        shown_mixed[0].len(),
        1,
        "owner signatures hide puzzle signatures: {shown_mixed:?}"
    );
    assert_eq!(shown_mixed[0][0].signature, owner);
    assert_eq!(shown_mixed[0][0].pq_puzzle, None);
}
