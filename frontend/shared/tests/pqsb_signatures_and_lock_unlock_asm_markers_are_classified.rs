//! PQSB signatures and lock/unlock ASM markers are classified.
//!
//! Mempool `84ca89fbc90f3d540a7be06fb407379427528752`: short-nonce DER
//! signatures are PQSB puzzle signatures, and PQSB lock/unlock ASM
//! sections are labeled.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{
    PostQuantumScheme, asm_lock_markers, input_unlock_markers, is_short_nonce_der_sig,
    post_quantum_scheme,
};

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

fn pubkey_asm(fill: char) -> String {
    pushbytes_asm(&compressed_pubkey(fill))
}

/// One public-scalars group plus Component 0's T, A, B: enough items for
/// `pqsbUnlockMarkers` (>= 12).
fn pqsb_public_scalars_scriptsig_asm() -> String {
    let t = pushbytes_asm(&short_nonce_der());
    let opening = format!("OP_PUSHBYTES_20 {}", "aa".repeat(20));
    let mut items = Vec::new();
    // Component 2 then 1: T, A, B, dummy, dummy, two openings, two indices
    items.push(t.clone());
    items.push(pubkey_asm('a'));
    items.push(pubkey_asm('b'));
    items.push(pubkey_asm('c'));
    items.push(pubkey_asm('d'));
    items.push(opening.clone());
    items.push(opening);
    items.push("OP_0".to_string());
    items.push("OP_PUSHNUM_1".to_string());
    // Component 0: T, A, B
    items.push(t);
    items.push(pubkey_asm('e'));
    items.push(pubkey_asm('f'));
    items.join(" ")
}

fn tx_with_prevout_and_scriptsig(script: &str, scriptsig_asm: &str) -> Transaction {
    let json = format!(
        r#"{{"txid":"spend","version":2,"locktime":0,"vin":[{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_OVER","scriptpubkey_type":"nonstandard","value":1}},"scriptsig":"00","scriptsig_asm":"{scriptsig_asm}","is_coinbase":false,"sequence":4294967295}}],"vout":[{{"scriptpubkey":"0014aa","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":false}}}}"#
    );
    serde_json::from_str(&json).expect("tx json")
}

#[test]
fn pqsb_signatures_and_lock_unlock_asm_markers_are_classified() {
    let short = short_nonce_der();
    let owner = owner_der();
    assert!(
        is_short_nonce_der_sig(&short),
        "21-byte R DER is a PQSB puzzle signature: {short}"
    );
    assert!(
        !is_short_nonce_der_sig(&owner),
        "32-byte R DER is an owner signature, not a puzzle signature"
    );
    assert!(!is_short_nonce_der_sig(""));
    assert!(!is_short_nonce_der_sig("30"));

    let lock = pqsb_lock_script();
    assert_eq!(post_quantum_scheme(&lock), Some(PostQuantumScheme::Pqsb));
    let lock_markers = asm_lock_markers(&lock);
    assert!(
        lock_markers.iter().any(|(_, label)| *label == "Position 1"),
        "PQSB lock ASM must label Position 1: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| *label == "Ordinary key check"),
        "PQSB lock ASM must label the ordinary key check: {lock_markers:?}"
    );

    let spend = tx_with_prevout_and_scriptsig(&lock, &pqsb_public_scalars_scriptsig_asm());
    let unlock = input_unlock_markers(&spend.vin[0]).expect("PQSB ScriptSig markers");
    let labels: Vec<&str> = unlock.iter().map(|(_, label)| label.as_str()).collect();
    assert!(
        labels.iter().any(|label| label.contains("signature T")),
        "PQSB unlock ASM must classify puzzle signature T: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| label.contains("keys A and B")),
        "PQSB unlock ASM must classify keys A and B: {labels:?}"
    );

    let ordinary = tx_with_prevout_and_scriptsig("0014aa", &pqsb_public_scalars_scriptsig_asm());
    assert_eq!(input_unlock_markers(&ordinary.vin[0]), None);
}
