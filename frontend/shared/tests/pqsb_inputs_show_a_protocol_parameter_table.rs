//! A PQSB input shows a table of protocol parameters named as Espresso's
//! docs name them.
//!
//! Mempool `4b244e469dece212db8f6553b8f837c4f9f2e13a`: show a table of PQSB
//! protocol parameters for PQSB inputs.

use splora_frontend_shared::pqsb_parameters;
use splora_frontend_shared::wire::Transaction;

const DUMMY_PUSH: &str = "09300602010102010101";
const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn compressed_pubkey(fill: char) -> String {
    format!("02{}", fill.to_string().repeat(64))
}

fn pqsb_script() -> String {
    format!("{PQSB_ROUND}21{}ac", compressed_pubkey('1'))
}

fn legacy_pqsb_lock() -> String {
    format!(
        "74010a8821{}ad{}{}82013a8853ae{PQSB_ROUND}21{}ac",
        compressed_pubkey('c'),
        dummy_pool(),
        "a988".repeat(8),
        compressed_pubkey('1'),
    )
}

fn output_json(script: &str, script_type: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_CHECKSIG","scriptpubkey_type":"{script_type}","value":1}}"#
    )
}

fn vin_json(prevout: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{prevout},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295}}"#
    )
}

fn p2wsh_vin_json(prevout: &str, witness_script: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{prevout},"scriptsig":"","scriptsig_asm":"","witness":["00","{witness_script}"],"is_coinbase":false,"sequence":4294967295}}"#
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

fn row<'a>(rows: &'a [splora_frontend_shared::PqsbParameter], label: &str) -> Option<&'a str> {
    rows.iter()
        .find(|row| row.label == label)
        .map(|row| row.value.as_str())
}

#[test]
fn pqsb_inputs_show_a_protocol_parameter_table() {
    let segwit_lock = pqsb_script();
    let segwit = parse_tx(&tx_json(
        "segwit-table",
        &p2wsh_vin_json(
            &output_json(
                "0020bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "v0_p2wsh",
            ),
            &segwit_lock,
        ),
        &output_json("0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "v0_p2wpkh"),
    ));
    let segwit_rows = pqsb_parameters(&segwit.vin[0]).expect("SegWit PQSB table");
    assert_eq!(row(&segwit_rows, "lock"), Some("SegWit PQSB"));
    assert_eq!(row(&segwit_rows, "positions"), Some("1"));
    assert_eq!(row(&segwit_rows, "lengths of T"), Some("58 bytes"));
    let segwit_key = compressed_pubkey('1');
    let segwit_size = format!("{} bytes", segwit_lock.len() / 2);
    assert_eq!(row(&segwit_rows, "ordinary key"), Some(segwit_key.as_str()));
    assert_eq!(row(&segwit_rows, "script size"), Some(segwit_size.as_str()));
    assert!(
        row(&segwit_rows, "components").is_none(),
        "SegWit PQSB uses positions, not components: {segwit_rows:?}"
    );
    assert!(
        row(&segwit_rows, "openings").is_none(),
        "SegWit PQSB has no dummy-list openings: {segwit_rows:?}"
    );
    assert!(
        row(&segwit_rows, "list entries").is_none(),
        "SegWit PQSB has no dummy list: {segwit_rows:?}"
    );

    let taproot = parse_tx(&tx_json(
        "taproot-skip",
        &vin_json(&output_json(
            "5120cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "v1_p2tr",
        )),
        &output_json("0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "v0_p2wpkh"),
    ));
    assert_eq!(
        pqsb_parameters(&taproot.vin[0]),
        None,
        "taproot inputs skip the PQSB parameter table"
    );

    let legacy_lock = legacy_pqsb_lock();
    let legacy = parse_tx(&tx_json(
        "legacy-table",
        &vin_json(&output_json(&legacy_lock, "nonstandard")),
        &output_json("0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "v0_p2wpkh"),
    ));
    let legacy_rows = pqsb_parameters(&legacy.vin[0]).expect("Legacy PQSB table");
    assert_eq!(row(&legacy_rows, "lock"), Some("Legacy PQSB"));
    assert_eq!(
        row(&legacy_rows, "components"),
        Some("2"),
        "each SIZE check is a T length: {legacy_rows:?}"
    );
    assert_eq!(row(&legacy_rows, "lengths of T"), Some("2 × 58 bytes"));
    assert_eq!(
        row(&legacy_rows, "openings"),
        Some("1"),
        "CHECKMULTISIG n minus the two public keys: {legacy_rows:?}"
    );
    assert_eq!(
        row(&legacy_rows, "list entries"),
        Some("50"),
        "the dummy list length is a protocol parameter: {legacy_rows:?}"
    );
    let cosign_key = compressed_pubkey('c');
    let legacy_size = format!("{} bytes", legacy_lock.len() / 2);
    assert_eq!(
        row(&legacy_rows, "co-signature key"),
        Some(cosign_key.as_str())
    );
    assert_eq!(row(&legacy_rows, "script size"), Some(legacy_size.as_str()));
    assert!(
        row(&legacy_rows, "positions").is_none(),
        "Legacy PQSB uses components, not positions: {legacy_rows:?}"
    );
    assert!(
        row(&legacy_rows, "ordinary key").is_none(),
        "Legacy PQSB does not list an ordinary key row: {legacy_rows:?}"
    );
}
