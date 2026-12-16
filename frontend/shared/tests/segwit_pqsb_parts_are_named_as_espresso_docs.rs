//! SegWit PQSB parts are named as Espresso docs.
//!
//! Mempool `d3e59845e9412aae25aa4f1c12d86ad8158702cc`: name SegWit PQSB
//! script and witness parts as Espresso's docs do.

use splora_frontend_shared::{asm_lock_markers, pqsb_witness_unlock_markers};

const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn compressed_pubkey(fill: char) -> String {
    format!("02{}", fill.to_string().repeat(64))
}

fn pqsb_round_script() -> String {
    format!("{PQSB_ROUND}21{}ac", compressed_pubkey('1'))
}

fn two_position_lock() -> String {
    format!("{PQSB_ROUND}{PQSB_ROUND}21{}ac", compressed_pubkey('1'))
}

/// Canonical DER with a 21-byte R (PQSB k = 1/2).
fn short_nonce_der() -> String {
    format!("30390215{}0220{}01", "11".repeat(21), "22".repeat(32))
}

/// Canonical DER with a 32-byte R (ordinary owner signature).
fn owner_der() -> String {
    format!("30440220{}0220{}01", "33".repeat(32), "44".repeat(32))
}

/// Per-position SegWit PQSB witness: ordinary sig, tag, T/A/T/B, index, script.
fn per_position_witness() -> Vec<String> {
    let t = short_nonce_der();
    vec![
        owner_der(),
        "aa".repeat(20),
        t.clone(),
        compressed_pubkey('a'),
        t.clone(),
        compressed_pubkey('b'),
        "01".to_string(),
        pqsb_round_script(),
    ]
}

#[test]
fn segwit_pqsb_parts_are_named_as_espresso_docs() {
    let lock = two_position_lock();
    let lock_markers = asm_lock_markers(&lock);
    assert!(
        lock_markers.iter().any(|(_, label)| *label == "Position 1"),
        "SegWit PQSB lock must name Position 1: {lock_markers:?}"
    );
    assert!(
        lock_markers.iter().any(|(_, label)| *label == "Position 2"),
        "every SegWit PQSB position is named, not only the first: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| *label == "Ordinary key check"),
        "SegWit PQSB lock must name the ordinary key check: {lock_markers:?}"
    );

    let unlock = pqsb_witness_unlock_markers(&per_position_witness())
        .expect("per-position SegWit PQSB witness layout");
    let labels: Vec<&str> = unlock.iter().map(|(_, label)| label.as_str()).collect();
    assert!(
        labels.iter().any(|label| *label == "Ordinary signature"),
        "SegWit PQSB witness must name the ordinary signature: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| *label == "Position 1: tag"),
        "SegWit PQSB witness must name the position tag: {labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|label| *label == "Position 1: signature T, key A, opening, key B"),
        "SegWit PQSB witness must name the position group: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| *label == "Position 1: index"),
        "SegWit PQSB witness must name the position index: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| *label == "PQSB witness script"),
        "SegWit PQSB witness must name the witness script: {labels:?}"
    );
}
