//! PQSB spends are labeled; taproot inputs skip PQSB checks.
//!
//! Mempool `7115e715e248f8b300949353d6f54f4ed4707d0a`: label PQSB spends
//! across script wrappers. Taproot is never PQSB, so skip those checks.

use splora_frontend_shared::wire::Transaction;
use splora_frontend_shared::{input_lock_label, pqsb_parameters};

const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";

fn pqsb_script() -> String {
    format!("{PQSB_ROUND}21{}ac", format!("02{}", "11".repeat(32)))
}

fn parse_tx(body: &str) -> Transaction {
    serde_json::from_str(body).unwrap_or_else(|error| panic!("parse tx: {error}: {body}"))
}

fn spend_tx(
    prev_type: &str,
    prev_script: &str,
    scriptsig: &str,
    witness: Option<&str>,
) -> Transaction {
    let witness_json = match witness {
        Some(items) => format!(r#","witness":{items}"#),
        None => String::new(),
    };
    parse_tx(&format!(
        r#"{{"txid":"spend","version":2,"locktime":0,"vin":[{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{prev_script}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"{prev_type}","value":1}},"scriptsig":"{scriptsig}","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295{witness_json}}}],"vout":[{{"scriptpubkey":"0014aa","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":false}}}}"#
    ))
}

#[test]
fn pqsb_spends_are_labeled_and_taproot_inputs_skip_pqsb_checks() {
    let pqsb = pqsb_script();
    let p2wsh_spk = format!("0020{}", "00".repeat(32));
    let p2sh_spk = format!("a914{}87", "00".repeat(20));
    let p2tr_spk = format!("5120{}", "00".repeat(32));
    let control_block = format!("c0{}", "aa".repeat(32));

    let p2wsh = spend_tx(
        "v0_p2wsh",
        &p2wsh_spk,
        "",
        Some(&format!(r#"["00","{pqsb}"]"#)),
    );
    assert_eq!(
        input_lock_label(&p2wsh.vin[0]),
        Some("PQSB"),
        "P2WSH PQSB spend must be labeled PQSB"
    );
    assert!(
        pqsb_parameters(&p2wsh.vin[0]).is_some(),
        "P2WSH PQSB spend must run PQSB checks"
    );

    let p2sh_p2wsh = spend_tx(
        "p2sh",
        &p2sh_spk,
        &format!("220020{}", "00".repeat(32)),
        Some(&format!(r#"["00","{pqsb}"]"#)),
    );
    assert_eq!(
        input_lock_label(&p2sh_p2wsh.vin[0]),
        Some("PQSB"),
        "P2SH-P2WSH PQSB spend must be labeled PQSB"
    );

    let redeem_len = format!("{:02x}", pqsb.len() / 2);
    let p2sh = spend_tx("p2sh", &p2sh_spk, &format!("00{redeem_len}{pqsb}"), None);
    assert_eq!(
        input_lock_label(&p2sh.vin[0]),
        Some("PQSB"),
        "P2SH redeem PQSB spend must be labeled PQSB"
    );

    let bare = spend_tx("nonstandard", &pqsb, "", None);
    assert_eq!(
        input_lock_label(&bare.vin[0]),
        Some("PQSB"),
        "bare PQSB spend must be labeled PQSB"
    );

    let taproot = spend_tx(
        "v1_p2tr",
        &p2tr_spk,
        "",
        Some(&format!(r#"["00","{pqsb}","{control_block}","5000"]"#)),
    );
    assert_eq!(
        pqsb_parameters(&taproot.vin[0]),
        None,
        "taproot inputs skip PQSB checks (inscriptions can be megabytes)"
    );
}
