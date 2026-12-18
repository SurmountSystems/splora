//! QSB and PQB Binohash-family locks keep their own names. A lock that is
//! both Binohash-family and PQSB is Legacy PQSB and numbers its tables.
//!
//! Mempool `548a74f74b37566aed5f65d0dd077a34f7621edc`: keep QSB and PQB
//! labels on Binohash locks, number Legacy PQSB tables, name commitments.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{
    PostQuantumScheme, asm_lock_markers, input_lock_label, output_lock_label, post_quantum_scheme,
};

const DUMMY_PUSH: &str = "09300602010102010101";
const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn dummy_pool(n: usize) -> String {
    DUMMY_PUSH.repeat(n)
}

fn compressed_pubkey(fill: char) -> String {
    format!("02{}", fill.to_string().repeat(64))
}

fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(50), "a788".repeat(8))
}

fn qsb_script() -> String {
    let pubkey_push = format!("2102{}", "11".repeat(32));
    format!(
        "{}78ada77cad{}{}a800ac52ae",
        pubkey_push,
        dummy_pool(50),
        "a988".repeat(8)
    )
}

fn two_pool_legacy_pqsb() -> String {
    format!(
        "74010a88{}{}82013a8853ae{}{}82013a8853ae{PQSB_ROUND}21{}ac",
        dummy_pool(25),
        "a988".repeat(8),
        dummy_pool(25),
        "a988".repeat(8),
        compressed_pubkey('1'),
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

fn is_legacy_pqsb_part(label: &str) -> bool {
    label == "ScriptSig item count"
        || label.starts_with("Component ")
        || label.contains("dummy signatures")
}

#[test]
fn qsb_and_pqb_labels_remain_on_binohash_locks() {
    let pqb = pqb_script();
    let qsb = qsb_script();

    assert_eq!(post_quantum_scheme(&pqb), Some(PostQuantumScheme::Pqb));
    assert_eq!(post_quantum_scheme(&qsb), Some(PostQuantumScheme::Qsb));

    let pqb_markers = asm_lock_markers(&pqb);
    assert!(
        pqb_markers.iter().any(|(_, label)| label == "Depth guard"),
        "PQB keeps the Depth guard name: {pqb_markers:?}"
    );
    assert!(
        !pqb_markers
            .iter()
            .any(|(_, label)| is_legacy_pqsb_part(label)),
        "PQB must not be renamed as Legacy PQSB: {pqb_markers:?}"
    );

    let qsb_markers = asm_lock_markers(&qsb);
    assert!(
        qsb_markers.iter().any(|(_, label)| label == "Pinning"),
        "QSB keeps the Pinning name: {qsb_markers:?}"
    );
    assert!(
        !qsb_markers
            .iter()
            .any(|(_, label)| is_legacy_pqsb_part(label)),
        "QSB must not be renamed as Legacy PQSB: {qsb_markers:?}"
    );

    let spend_pqb_create_qsb = parse_tx(&tx_json(
        "keep-pqb-qsb",
        &vin_json(&output_json(&pqb)),
        &output_json(&qsb),
    ));
    assert_eq!(
        input_lock_label(&spend_pqb_create_qsb.vin[0]),
        Some("PQB"),
        "a PQB Binohash lock stays labeled PQB"
    );
    assert_eq!(
        output_lock_label(&spend_pqb_create_qsb.vout[0]),
        Some("QSB"),
        "a QSB Binohash lock stays labeled QSB"
    );

    let two_pool = two_pool_legacy_pqsb();
    assert_eq!(
        post_quantum_scheme(&two_pool),
        Some(PostQuantumScheme::Pqsb),
        "two dummy lists plus a PQSB round is Legacy PQSB"
    );
    let numbered = asm_lock_markers(&two_pool);
    assert!(
        numbered
            .iter()
            .any(|(_, label)| label == "Component 1: dummy signatures (25 entries)"),
        "Legacy PQSB numbers the first dummy table: {numbered:?}"
    );
    assert!(
        numbered
            .iter()
            .any(|(_, label)| label == "Component 2: dummy signatures (25 entries)"),
        "Legacy PQSB numbers the second dummy table: {numbered:?}"
    );
    assert!(
        numbered
            .iter()
            .any(|(_, label)| label == "Component 1: list check"),
        "Legacy PQSB numbers the first list check: {numbered:?}"
    );
    assert!(
        numbered
            .iter()
            .any(|(_, label)| label == "Component 2: list check"),
        "Legacy PQSB numbers the second list check: {numbered:?}"
    );
}
