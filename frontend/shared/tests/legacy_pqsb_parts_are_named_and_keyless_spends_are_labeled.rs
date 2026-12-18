//! Legacy PQSB lock parts are named as Espresso's docs name them, and a
//! keyless spend of that lock is labeled.
//!
//! Mempool `72f9b58e2f6738b4ef652eeeb20d936f0054b0d0`: name Legacy PQSB parts
//! as Espresso does and label keyless spends.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{
    PostQuantumScheme, asm_lock_markers, input_lock_label, input_unlock_markers,
    post_quantum_scheme,
};

const DUMMY_PUSH: &str = "09300602010102010101";
const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn compressed_pubkey(fill: char) -> String {
    format!("02{}", fill.to_string().repeat(64))
}

fn pubkey_asm(fill: char) -> String {
    format!("OP_PUSHBYTES_33 {}", compressed_pubkey(fill))
}

fn pushbytes_asm(hex: &str) -> String {
    format!("OP_PUSHBYTES_{} {hex}", hex.len() / 2)
}

fn short_nonce_der() -> String {
    format!("30390215{}0220{}01", "11".repeat(21), "22".repeat(32))
}

fn hash160_commitments() -> String {
    "a988".repeat(8)
}

/// DEPTH `<1B>` EQUALVERIFY, co-signature key CHECKSIGVERIFY, dummy pool,
/// HASH160 commitments, SIZE puzzle, CHECKMULTISIG, a PQSB round, and an
/// ordinary key check. Binohash-family plus a PQSB round is Legacy PQSB.
fn legacy_pqsb_lock() -> String {
    format!(
        "74010a8821{}ad{}{}82013a8853ae{PQSB_ROUND}21{}ac",
        compressed_pubkey('c'),
        dummy_pool(),
        hash160_commitments(),
        compressed_pubkey('1'),
    )
}

fn pqsb_public_scalars_scriptsig_asm() -> String {
    let t = pushbytes_asm(&short_nonce_der());
    let opening = format!("OP_PUSHBYTES_20 {}", "aa".repeat(20));
    [
        t.clone(),
        pubkey_asm('a'),
        pubkey_asm('b'),
        pubkey_asm('c'),
        pubkey_asm('d'),
        opening.clone(),
        opening,
        "OP_0".to_string(),
        "OP_PUSHNUM_1".to_string(),
        t,
        pubkey_asm('e'),
        pubkey_asm('f'),
    ]
    .join(" ")
}

fn output_json(script: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"nonstandard","value":1}}"#
    )
}

fn vin_json(prevout: &str, scriptsig_asm: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{prevout},"scriptsig":"","scriptsig_asm":"{scriptsig_asm}","is_coinbase":false,"sequence":4294967295}}"#
    )
}

fn tx_json(txid: &str, vin: &str, vout: &str) -> String {
    format!(
        r#"{{"txid":"{txid}","version":2,"locktime":0,"vin":[{vin}],"vout":[{vout}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":false}}}}"#
    )
}

fn parse_tx(body: &str) -> Transaction {
    serde_json::from_str(body).unwrap_or_else(|error| panic!("parse tx: {error}: {body}"))
}

#[test]
fn legacy_pqsb_parts_are_named_and_keyless_spends_are_labeled() {
    let lock = legacy_pqsb_lock();
    assert_eq!(
        post_quantum_scheme(&lock),
        Some(PostQuantumScheme::Pqsb),
        "a Binohash-family lock with a PQSB round is Legacy PQSB"
    );

    let lock_markers = asm_lock_markers(&lock);
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| label == "ScriptSig item count"),
        "Legacy PQSB names the depth guard as Espresso's ScriptSig item count: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| label == "Co-signature"),
        "Legacy PQSB names the co-signature as Espresso's docs do: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| label == "Component 1: dummy signatures (50 entries)"),
        "Legacy PQSB names the dummy list as Espresso's docs do: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| label == "Component 1: list check"),
        "Legacy PQSB names the list check as Espresso's docs do: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| label == "Component 0 (T of 58 bytes)"),
        "Legacy PQSB names component 0's T as Espresso's docs do: {lock_markers:?}"
    );
    assert!(
        lock_markers
            .iter()
            .any(|(_, label)| label == "Ordinary key check"),
        "Legacy PQSB still names the ordinary key check: {lock_markers:?}"
    );
    assert!(
        !lock_markers.iter().any(|(_, label)| label == "Depth guard"),
        "Legacy PQSB must not keep the Binohash Depth guard name: {lock_markers:?}"
    );
    assert!(
        !lock_markers.iter().any(|(_, label)| label == "Nonce pool"),
        "Legacy PQSB must not keep the Binohash Nonce pool name: {lock_markers:?}"
    );

    let keyless = parse_tx(&tx_json(
        "legacy-keyless",
        &vin_json(&output_json(&lock), &pqsb_public_scalars_scriptsig_asm()),
        &output_json("0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
    ));
    assert_eq!(
        input_lock_label(&keyless.vin[0]),
        Some("PQSB"),
        "a keyless Legacy PQSB spend is still a PQSB lock"
    );
    let unlock = input_unlock_markers(&keyless.vin[0]).expect("keyless Legacy PQSB ScriptSig");
    let labels: Vec<&str> = unlock.iter().map(|(_, label)| label.as_str()).collect();
    assert!(
        labels.contains(&"Component 1: signature T, keys A and B"),
        "a keyless spend names subset component 1's public scalars: {labels:?}"
    );
    assert!(
        labels.contains(&"Component 1: dummy keys (2 entries)"),
        "a keyless spend names the dummy keys: {labels:?}"
    );
    assert!(
        labels.contains(&"Component 1: table openings (2 entries)"),
        "a keyless spend names the table openings: {labels:?}"
    );
    assert!(
        labels.contains(&"Component 1: table indices (2 entries)"),
        "a keyless spend names the table indices: {labels:?}"
    );
    assert!(
        labels.contains(&"Component 0: signature T, keys A and B"),
        "a keyless spend names component 0's public scalars: {labels:?}"
    );
    assert!(
        !labels.contains(&"Co-signature"),
        "a keyless spend has no co-signature item: {labels:?}"
    );
}
