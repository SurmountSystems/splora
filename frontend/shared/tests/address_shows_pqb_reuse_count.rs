//! Address page shows the PQB reuse count.
//!
//! Mempool `55c904f3d6d9b0e08ffac857629460e86f71c5a4`: Electrum and Esplora
//! funded counts drive the reuse number on a PQB v1 lock.

use splora_frontend_shared::pqb_reuse_count;
use splora_frontend_shared::pqb_reuse_warning;
use splora_frontend_shared::wire::Transaction;

const DUMMY_PUSH: &str = "09300602010102010101";
const PQB_V1: &str = include_str!("../../native/tests/pqb_v1_script.hex");

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(), "a788".repeat(8))
}

fn parse_tx(body: &str) -> Transaction {
    serde_json::from_str(body).unwrap_or_else(|error| panic!("parse tx: {error}: {body}"))
}

fn output_json(script: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"nonstandard","value":1}}"#
    )
}

fn fund_tx(txid: &str, script: &str) -> Transaction {
    parse_tx(&format!(
        r#"{{"txid":"{txid}","version":2,"locktime":0,"vin":[{{"txid":"coinbase","vout":0,"prevout":null,"scriptsig":"","scriptsig_asm":"","is_coinbase":true,"sequence":4294967295}}],"vout":[{}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":true}}}}"#,
        output_json(script)
    ))
}

fn spend_tx(prev_txid: &str, script: &str) -> Transaction {
    parse_tx(&format!(
        r#"{{"txid":"spend-{prev_txid}","version":2,"locktime":0,"vin":[{{"txid":"{prev_txid}","vout":0,"prevout":{},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295}}],"vout":[{{"scriptpubkey":"0014aa","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":true}}}}"#,
        output_json(script)
    ))
}

#[test]
fn address_shows_pqb_reuse_count() {
    let pqb_v1 = PQB_V1.trim();
    assert_eq!(pqb_reuse_count(pqb_v1, 2, 1, false, &[]), 3);
    let warning = pqb_reuse_warning(pqb_v1, 3, false, true).expect("count 3 warning");
    assert_eq!(warning.count, 3);
    assert!(
        warning.text().contains("paid 3 times"),
        "address warning must show the reuse count: {}",
        warning.text()
    );

    let fund_a = fund_tx("fund-a", pqb_v1);
    let fund_b = fund_tx("fund-b", pqb_v1);
    let spend_a = spend_tx("fund-a", pqb_v1);
    let electrum_txs = [fund_a, fund_b, spend_a];
    assert_eq!(pqb_reuse_count(pqb_v1, 99, 99, true, &electrum_txs), 2);

    let pqb = pqb_script();
    assert_eq!(pqb_reuse_count(&pqb, 5, 1, false, &[]), 0);
    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert_eq!(pqb_reuse_count(ordinary, 5, 1, false, &[]), 0);
}
