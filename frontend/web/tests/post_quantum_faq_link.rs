//! Post-Quantum Goggles badge FAQ link from Shared `post_quantum_reason`.
//!
//! Mempool `003297493af87a0e11e2d5d525d8012f91a5f6a8`, merged
//! `9d3485d6613fc4d0b394f4276488acf5f39bcd31`. Web paints. Shared classifies.

use splora_web::post_quantum_faq_markup;

const DUMMY_PUSH: &str = "09300602010102010101";
const ORDINARY: &str = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const FAQ_HREF: &str = "/docs/faq#what-is-a-post-quantum-output";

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

fn output_json(script: &str, script_type: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"{script_type}","value":1}}"#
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

fn transaction_page() -> &'static str {
    let src = include_str!("../src/views.rs");
    let marker = "fn TransactionPage(";
    let start = src
        .find(marker)
        .expect("TransactionPage is missing from views.rs");
    let after_name = &src[start..];
    let brace_rel = after_name.find('{').expect("TransactionPage has no body");
    let body_start = start + brace_rel + 1;
    let mut depth = 1i32;
    for (offset, ch) in src[body_start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &src[body_start..body_start + offset];
                }
            }
            _ => {}
        }
    }
    panic!("TransactionPage body is not closed");
}

fn faq_page() -> &'static str {
    let src = include_str!("../src/views.rs");
    let marker = "fn FaqPage(";
    let start = src.find(marker).expect("FaqPage is missing from views.rs");
    let after_name = &src[start..];
    let brace_rel = after_name.find('{').expect("FaqPage has no body");
    let body_start = start + brace_rel + 1;
    let mut depth = 1i32;
    for (offset, ch) in src[body_start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &src[body_start..body_start + offset];
                }
            }
            _ => {}
        }
    }
    panic!("FaqPage body is not closed");
}

#[test]
fn bitcoin_create_paints_the_faq_href() {
    let body = tx_json(
        "create-qsb",
        &vin_json(&output_json(ORDINARY, "v0_p2wpkh")),
        &output_json(&qsb_script(), "nonstandard"),
    );
    let markup = post_quantum_faq_markup(&body, "mainnet");
    assert!(
        markup.contains(FAQ_HREF),
        "Bitcoin Post-Quantum badge must link the FAQ fragment: {markup}"
    );
    assert!(
        markup.contains("Creates a QSB lock."),
        "tooltip sentence missing: {markup}"
    );
    assert!(
        markup.contains("Post-Quantum"),
        "badge label missing: {markup}"
    );
}

#[test]
fn bitcoin_spend_paints_the_faq_href() {
    let body = tx_json(
        "spend-pqb",
        &vin_json(&output_json(&pqb_script(), "nonstandard")),
        &output_json(&qsb_script(), "nonstandard"),
    );
    let markup = post_quantum_faq_markup(&body, "testnet4");
    assert!(markup.contains(FAQ_HREF), "{markup}");
    assert!(markup.contains("Spends a PQB lock."), "{markup}");
}

#[test]
fn liquid_omits_the_faq_href() {
    let body = tx_json(
        "create-qsb",
        &vin_json(&output_json(ORDINARY, "v0_p2wpkh")),
        &output_json(&qsb_script(), "nonstandard"),
    );
    let markup = post_quantum_faq_markup(&body, "liquid");
    assert!(
        !markup.contains("/docs/faq"),
        "Liquid omits the Bitcoin FAQ fragment: {markup}"
    );
    assert!(markup.contains("Creates a QSB lock."), "{markup}");
    assert!(markup.contains("Post-Quantum"), "{markup}");
    let testnet = post_quantum_faq_markup(&body, "liquidtestnet");
    assert!(!testnet.contains("/docs/faq"), "{testnet}");
}

#[test]
fn ordinary_tx_omits_the_badge() {
    let body = tx_json(
        "ordinary",
        &vin_json(&output_json(ORDINARY, "v0_p2wpkh")),
        &output_json(ORDINARY, "v0_p2wpkh"),
    );
    let markup = post_quantum_faq_markup(&body, "mainnet");
    assert!(markup.is_empty(), "{markup}");
}

#[test]
fn transaction_page_paints_shared_post_quantum_reason() {
    let page = transaction_page();
    assert!(
        page.contains("post_quantum_faq_markup("),
        "TransactionPage does not paint the FAQ link: {page}"
    );
}

#[test]
fn faq_page_keeps_the_shared_fragment_id() {
    let page = faq_page();
    assert!(
        page.contains("POST_QUANTUM_FAQ_FRAGMENT"),
        "FaqPage dropped the Shared FAQ fragment id: {page}"
    );
    assert!(page.contains("FAQ_COPY"), "{page}");
}
