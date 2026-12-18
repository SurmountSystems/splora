//! Transaction inputs and outputs show PQB and QSB lock labels.
//!
//! Mempool `4e5d5d6e88e8770d3492397f06f6e07843df736b`: label PQB and QSB
//! post-quantum locks on inputs and outputs.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{input_lock_label, output_lock_label};

const DUMMY_PUSH: &str = "09300602010102010101";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

/// Non-v1 PQB: DEPTH `<1B>` EQUALVERIFY, dummy pool, 8× SHA1 EQUALVERIFY,
/// SHA256 OP_0 CHECKSIG, OP_2 CHECKMULTISIG.
fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(), "a788".repeat(8))
}

/// QSB: `<pubkey>` OVER CHECKSIGVERIFY SHA1 SWAP CHECKSIGVERIFY, dummy pool,
/// 8× HASH160 EQUALVERIFY, SHA256 OP_0 CHECKSIG, OP_2 CHECKMULTISIG.
fn qsb_script() -> String {
    let pubkey_push = format!("2102{}", "11".repeat(32));
    format!(
        "{}78ada77cad{}{}a800ac52ae",
        pubkey_push,
        dummy_pool(),
        "a988".repeat(8)
    )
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
fn transaction_inputs_and_outputs_label_pqb_and_qsb_locks() {
    let pqb = pqb_script();
    let qsb = qsb_script();
    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    let spend_pqb_create_qsb = parse_tx(&tx_json(
        "spend-pqb",
        &vin_json(&output_json(&pqb)),
        &output_json(&qsb),
    ));
    assert_eq!(
        input_lock_label(&spend_pqb_create_qsb.vin[0]),
        Some("PQB"),
        "spending a PQB lock must label the input PQB"
    );
    assert_eq!(
        output_lock_label(&spend_pqb_create_qsb.vout[0]),
        Some("QSB"),
        "creating a QSB lock must label the output QSB"
    );

    let spend_qsb_create_pqb = parse_tx(&tx_json(
        "spend-qsb",
        &vin_json(&output_json(&qsb)),
        &output_json(&pqb),
    ));
    assert_eq!(
        input_lock_label(&spend_qsb_create_pqb.vin[0]),
        Some("QSB"),
        "spending a QSB lock must label the input QSB"
    );
    assert_eq!(
        output_lock_label(&spend_qsb_create_pqb.vout[0]),
        Some("PQB"),
        "creating a PQB lock must label the output PQB"
    );

    let ordinary_tx = parse_tx(&tx_json(
        "ordinary",
        &vin_json(&output_json(ordinary)),
        &output_json(ordinary),
    ));
    assert_eq!(input_lock_label(&ordinary_tx.vin[0]), None);
    assert_eq!(output_lock_label(&ordinary_tx.vout[0]), None);
}
