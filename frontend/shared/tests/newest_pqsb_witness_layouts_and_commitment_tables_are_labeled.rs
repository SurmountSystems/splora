//! Newest PQSB witness layouts and commitment tables labeled.
//!
//! Mempool `cb384f6e97c7254bf7ed73b3d8adaacd51df52f7`: label grouped
//! SegWit PQSB witness stacks and 32-byte leading commitment tables.

use splora_frontend_shared::{asm_lock_markers, pqsb_witness_unlock_markers};

const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn compressed_pubkey(fill: char) -> String {
    format!("02{}", fill.to_string().repeat(64))
}

fn pqsb_round_script() -> String {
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

fn pqsb_with_32_byte_commitments() -> String {
    let push32 = format!("20{}", "aa".repeat(32));
    format!("{}{}", push32.repeat(20), pqsb_round_script())
}

fn grouped_witness() -> Vec<String> {
    let t = short_nonce_der();
    vec![
        owner_der(),
        t.clone(),
        compressed_pubkey('a'),
        t.clone(),
        compressed_pubkey('b'),
        t.clone(),
        compressed_pubkey('c'),
        t,
        compressed_pubkey('d'),
        "aa".repeat(20),
        "bb".repeat(20),
        "01".to_string(),
        "02".to_string(),
        pqsb_round_script(),
    ]
}

#[test]
fn newest_pqsb_witness_layouts_and_commitment_tables_are_labeled() {
    let lock = pqsb_with_32_byte_commitments();
    let lock_markers = asm_lock_markers(&lock);
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| *label == "Commitments (20 entries)"),
        "32-byte leading commitment tables must be labeled: {lock_markers:?}"
    );
    assert!(
        lock_markers.iter().any(|(_, label)| *label == "Position 1"),
        "PQSB round after the table must stay Position 1: {lock_markers:?}"
    );

    let unlock = pqsb_witness_unlock_markers(&grouped_witness())
        .expect("grouped SegWit PQSB witness layout");
    let labels: Vec<&str> = unlock.iter().map(|(_, label)| label.as_str()).collect();
    assert!(
        labels.iter().any(|label| *label == "Ordinary signature"),
        "grouped witness must name the ordinary signature: {labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|label| *label == "Position 2: signature T, key A, opening, key B"),
        "grouped witness must name position signature groups: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| *label == "Tags (2 entries)"),
        "grouped tags must be labeled as a run: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| *label == "Indices (2 entries)"),
        "grouped indices must be labeled as a run: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| *label == "PQSB witness script"),
        "grouped witness must name the PQSB witness script: {labels:?}"
    );
}
