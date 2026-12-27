//! Post-quantum Goggles badge explains spend and create.
//!
//! Mempool `003297493af87a0e11e2d5d525d8012f91a5f6a8`, merged
//! `9d3485d6613fc4d0b394f4276488acf5f39bcd31`: Bitcoin tx details link the
//! Post-Quantum badge to `/docs/faq` fragment `what-is-a-post-quantum-output`
//! and set the tooltip from spend, SegWit-once-spent, or create sentences.

use splora_frontend_shared::post_quantum_reason;
use splora_frontend_shared::wire::Transaction;

const DUMMY_PUSH: &str = "09300602010102010101";
const PQSB_ROUND: &str = "785379ad537982013a8878adabadad";
const SEGWIT_NOTE: &str = "SegWit locks are only recognized once they are spent.";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(), "a788".repeat(8))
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

fn pqsb_script() -> String {
    format!("{PQSB_ROUND}2102{}ac", "11".repeat(32))
}

fn output_json(script: &str, script_type: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"{script_type}","value":1}}"#
    )
}

fn vin_json(prevout: &str, scriptsig: &str, witness: Option<&str>) -> String {
    let witness_json = match witness {
        Some(items) => format!(r#","witness":{items}"#),
        None => String::new(),
    };
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{prevout},"scriptsig":"{scriptsig}","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295{witness_json}}}"#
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
fn post_quantum_badge_explains_spend_and_create() {
    let pqb = pqb_script();
    let qsb = qsb_script();
    let pqsb = pqsb_script();
    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let p2wsh_spk = format!("0020{}", "00".repeat(32));
    let p2sh_spk = format!("a914{}87", "00".repeat(20));

    let spend_and_create = parse_tx(&tx_json(
        "spend-pqb",
        &vin_json(&output_json(&pqb, "nonstandard"), "", None),
        &output_json(&qsb, "nonstandard"),
    ));
    let spend = post_quantum_reason(&spend_and_create, "mainnet").expect("spend reason");
    assert_eq!(spend.sentence, "Spends a PQB lock.");
    assert_eq!(spend.faq, Some("what-is-a-post-quantum-output"));

    let create_only = parse_tx(&tx_json(
        "create-qsb",
        &vin_json(&output_json(ordinary, "v0_p2wpkh"), "", None),
        &output_json(&qsb, "nonstandard"),
    ));
    let create = post_quantum_reason(&create_only, "").expect("create reason");
    assert_eq!(create.sentence, "Creates a QSB lock.");
    assert_eq!(create.faq, Some("what-is-a-post-quantum-output"));

    let liquid_create =
        post_quantum_reason(&create_only, "liquid").expect("liquid still names create");
    assert_eq!(liquid_create.sentence, "Creates a QSB lock.");
    assert_eq!(
        liquid_create.faq, None,
        "Liquid omits the Bitcoin post-quantum FAQ fragment"
    );
    let liquid_testnet = post_quantum_reason(&create_only, "liquidtestnet")
        .expect("liquidtestnet still names create");
    assert_eq!(liquid_testnet.faq, None);

    let p2wsh = parse_tx(&tx_json(
        "p2wsh-pqsb",
        &vin_json(
            &output_json(&p2wsh_spk, "v0_p2wsh"),
            "",
            Some(&format!(r#"["00","{pqsb}"]"#)),
        ),
        &output_json(ordinary, "v0_p2wpkh"),
    ));
    let p2wsh_reason = post_quantum_reason(&p2wsh, "mainnet").expect("p2wsh spend");
    assert_eq!(
        p2wsh_reason.sentence,
        format!("Spends a PQSB lock. {SEGWIT_NOTE}")
    );

    let p2sh_p2wsh = parse_tx(&tx_json(
        "p2sh-p2wsh-pqsb",
        &vin_json(
            &output_json(&p2sh_spk, "p2sh"),
            &format!("220020{}", "00".repeat(32)),
            Some(&format!(r#"["00","{pqsb}"]"#)),
        ),
        &output_json(ordinary, "v0_p2wpkh"),
    ));
    let nested = post_quantum_reason(&p2sh_p2wsh, "mainnet").expect("p2sh-p2wsh spend");
    assert_eq!(
        nested.sentence,
        format!("Spends a PQSB lock. {SEGWIT_NOTE}")
    );

    let redeem_len = format!("{:02x}", pqsb.len() / 2);
    let p2sh = parse_tx(&tx_json(
        "p2sh-redeem-pqsb",
        &vin_json(
            &output_json(&p2sh_spk, "p2sh"),
            &format!("00{redeem_len}{pqsb}"),
            None,
        ),
        &output_json(ordinary, "v0_p2wpkh"),
    ));
    let redeem = post_quantum_reason(&p2sh, "mainnet").expect("p2sh redeem spend");
    assert_eq!(
        redeem.sentence, "Spends a PQSB lock.",
        "legacy P2SH redeem is not the SegWit-once-spent note"
    );

    let taproot = parse_tx(&tx_json(
        "taproot-not-segwit-note",
        &vin_json(
            &output_json(&format!("5120{}", "00".repeat(32)), "v1_p2tr"),
            "",
            Some(&format!(r#"["00","{pqsb}","c0{}"]"#, "11".repeat(32))),
        ),
        &output_json(ordinary, "v0_p2wpkh"),
    ));
    let taproot_reason = post_quantum_reason(&taproot, "testnet4").expect("taproot spend");
    assert_eq!(taproot_reason.sentence, "Spends a PQSB lock.");
    assert_eq!(
        taproot_reason.faq,
        Some("what-is-a-post-quantum-output"),
        "testnet4 is Bitcoin, so the FAQ fragment stays"
    );
    assert!(
        !taproot_reason.sentence.contains(SEGWIT_NOTE),
        "v1_p2tr is not a SegWit-once-spent note"
    );

    let ordinary_tx = parse_tx(&tx_json(
        "ordinary",
        &vin_json(&output_json(ordinary, "v0_p2wpkh"), "", None),
        &output_json(ordinary, "v0_p2wpkh"),
    ));
    assert_eq!(post_quantum_reason(&ordinary_tx, "mainnet"), None);
}
