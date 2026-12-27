//! QSB ScriptSig is annotated on the transaction.
//!
//! Mempool `4e5d5d6e88e8770d3492397f06f6e07843df736b`: `qsbUnlockMarkers`
//! labels recovered keys, puzzle key, secrets, selection indices, and pinning
//! keys on a QSB spend's ScriptSig.

use splora_frontend_shared::input_unlock_markers;
use splora_frontend_shared::wire::Transaction;

const DUMMY_PUSH: &str = "09300602010102010101";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn qsb_script() -> String {
    let pubkey_push = format!("2102{}", "11".repeat(32));
    format!(
        "{}78ada77cad{}{}a800ac52ae",
        pubkey_push,
        dummy_pool(),
        "a988".repeat(8)
    )
}

fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(), "a788".repeat(8))
}

fn pubkey_asm(fill: char) -> String {
    format!("OP_PUSHBYTES_33 02{}", fill.to_string().repeat(64))
}

fn secret_asm(fill: char) -> String {
    format!("OP_PUSHBYTES_20 {}", fill.to_string().repeat(40))
}

fn qsb_scriptsig_asm() -> String {
    let mut items = Vec::new();
    for fill in ['1', '2', '3'] {
        items.push(pubkey_asm(fill));
    }
    items.push(secret_asm('a'));
    items.push("OP_0".to_string());
    items.push("OP_PUSHNUM_1".to_string());
    for fill in ['4', '5', '6'] {
        items.push(pubkey_asm(fill));
    }
    items.push(secret_asm('b'));
    items.push("OP_PUSHNUM_2".to_string());
    items.push("OP_PUSHNUM_3".to_string());
    items.push(pubkey_asm('7'));
    items.push(pubkey_asm('8'));
    items.join(" ")
}

fn tx_with_prevout_and_scriptsig(script: &str, scriptsig_asm: &str) -> Transaction {
    let json = format!(
        r#"{{"txid":"spend","version":2,"locktime":0,"vin":[{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"nonstandard","value":1}},"scriptsig":"00","scriptsig_asm":"{scriptsig_asm}","is_coinbase":false,"sequence":4294967295}}],"vout":[{{"scriptpubkey":"0014aa","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":false}}}}"#
    );
    serde_json::from_str(&json).expect("tx json")
}

#[test]
fn qsb_scriptsig_is_annotated_on_the_transaction() {
    let qsb = tx_with_prevout_and_scriptsig(&qsb_script(), &qsb_scriptsig_asm());
    let markers = input_unlock_markers(&qsb.vin[0]).expect("QSB ScriptSig markers");
    let labels: Vec<&str> = markers.iter().map(|(_, label)| label.as_str()).collect();
    assert_eq!(
        markers
            .iter()
            .find(|(index, _)| *index == 0)
            .map(|(_, label)| label.as_str()),
        Some("Round 2: recovered keys")
    );
    assert!(labels.contains(&"Round 2: puzzle key"));
    assert!(labels.contains(&"Round 2: revealed secrets"));
    assert!(labels.contains(&"Round 2: selection indices (stack positions)"));
    assert!(labels.contains(&"Round 1: recovered keys"));
    assert!(labels.contains(&"Round 1: puzzle key"));
    assert!(labels.contains(&"Round 1: revealed secrets"));
    assert!(labels.contains(&"Round 1: selection indices (stack positions)"));
    assert!(labels.contains(&"Pinning puzzle key"));
    assert!(labels.contains(&"Pinning recovered key"));

    let ordinary = tx_with_prevout_and_scriptsig("0014aa", &qsb_scriptsig_asm());
    assert_eq!(input_unlock_markers(&ordinary.vin[0]), None);

    let pqb = tx_with_prevout_and_scriptsig(&pqb_script(), &qsb_scriptsig_asm());
    assert_eq!(input_unlock_markers(&pqb.vin[0]), None);

    let empty_qsb = tx_with_prevout_and_scriptsig(&qsb_script(), "");
    assert_eq!(input_unlock_markers(&empty_qsb.vin[0]), None);
}
