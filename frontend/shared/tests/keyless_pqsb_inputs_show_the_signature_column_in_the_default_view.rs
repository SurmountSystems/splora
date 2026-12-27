//! A keyless PQSB input's puzzle signature is interesting, so the default
//! transaction-list view shows the signature column.
//!
//! Mempool `5c242f61cd7943234802d9d77046c2911595d79a`: show the signature
//! column for keyless PQSB inputs in the default view.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{
    process_input_signatures, transaction_displayed_signatures, transaction_shows_signature_column,
};

const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn short_nonce_der() -> String {
    format!("30390215{}0220{}01", "11".repeat(21), "22".repeat(32))
}

fn owner_der() -> String {
    format!("30440220{}0220{}01", "33".repeat(32), "44".repeat(32))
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

fn pqsb_script() -> String {
    format!("{PQSB_ROUND}21{}ac", compressed_pubkey('1'))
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

fn output_json(script: &str, script_type: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_CHECKSIG","scriptpubkey_type":"{script_type}","value":1}}"#
    )
}

fn vin_json(prevout: &str, scriptsig_asm: &str, script_type: &str) -> String {
    let _ = script_type;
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
fn keyless_pqsb_inputs_show_the_signature_column_in_the_default_view() {
    let keyless = parse_tx(&tx_json(
        "keyless-column",
        &vin_json(
            &output_json(&pqsb_script(), "nonstandard"),
            &pqsb_public_scalars_scriptsig_asm(),
            "nonstandard",
        ),
        &output_json("0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "v0_p2wpkh"),
    ));
    let shown = transaction_displayed_signatures(&keyless);
    assert_eq!(shown.len(), 1);
    assert_eq!(
        shown[0].len(),
        1,
        "a keyless spend shows one puzzle signature"
    );
    assert_eq!(shown[0][0].pq_puzzle, Some("PQSB"));
    assert!(
        process_input_signatures(&keyless.vin[0])
            .iter()
            .any(|sig| sig.pq_puzzle == Some("PQSB")),
        "keyless PQSB signatures are puzzle signatures"
    );
    assert!(
        transaction_shows_signature_column(&keyless),
        "the default view must show the signature column for a keyless PQSB puzzle signature"
    );

    let p2pkh_all = parse_tx(&tx_json(
        "p2pkh-all",
        &vin_json(
            &output_json(
                "76a914aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa88ac",
                "p2pkh",
            ),
            &format!("{} {}", pushbytes_asm(&owner_der()), pubkey_asm('k')),
            "p2pkh",
        ),
        &output_json("0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "v0_p2wpkh"),
    ));
    let ordinary = transaction_displayed_signatures(&p2pkh_all);
    assert_eq!(ordinary[0].len(), 1);
    assert_eq!(ordinary[0][0].pq_puzzle, None);
    assert!(
        !transaction_shows_signature_column(&p2pkh_all),
        "SIGHASH_ALL owner signatures stay hidden in the default view"
    );
}
