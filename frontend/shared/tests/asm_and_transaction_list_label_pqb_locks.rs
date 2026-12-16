//! ASM and the transaction list label PQB locks.
//!
//! Mempool `bbe6e762e9ab17b68f3f9c8d3d0085a660f7033f`: FAQ for post-quantum
//! locks and PQB labels in ASM and the tx list. FAQ copy is docs. This test
//! is the explorer-visible ASM and tx-list labels.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{asm_lock_markers, transaction_list_lock_labels};

const DUMMY_PUSH: &str = "09300602010102010101";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(), "a788".repeat(8))
}

fn output_json(script: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"nonstandard","value":1}}"#
    )
}

fn vin_json(prevout: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{prevout},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295}}"#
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
fn asm_and_transaction_list_label_pqb_locks() {
    let pqb = pqb_script();
    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    let markers = asm_lock_markers(&pqb);
    assert!(
        markers
            .iter()
            .any(|(index, label)| *index == 0 && label == "Depth guard"),
        "PQB ASM must label the depth guard: {markers:?}"
    );
    assert!(
        markers.iter().any(|(_, label)| label == "Depth guard"),
        "PQB ASM must show the Depth guard label"
    );

    let pqb_tx = parse_tx(&tx_json(
        "pqb-list",
        &vin_json(&output_json(&ordinary)),
        &output_json(&pqb),
    ));
    let list_labels = transaction_list_lock_labels(&pqb_tx);
    assert!(
        list_labels.contains(&"PQB"),
        "transaction list must label a PQB lock: {list_labels:?}"
    );

    let ordinary_tx = parse_tx(&tx_json(
        "ordinary-list",
        &vin_json(&output_json(ordinary)),
        &output_json(ordinary),
    ));
    assert!(asm_lock_markers(ordinary).is_empty());
    assert!(transaction_list_lock_labels(&ordinary_tx).is_empty());
}
