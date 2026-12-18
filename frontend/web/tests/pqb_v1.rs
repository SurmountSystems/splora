//! PQB v1 lock on its script hash page.
//!
//! Cypress `highlights the input and output of a PQB lock on its script hash
//! page`: scripthash `94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe`,
//! label `PQB v1` in `.address-table app-address-labels`, no `.qrSpan`, one
//! highlight on `[data-cy="tx-0"] .table-tx-vin`, one highlight on
//! `[data-cy="tx-1"] .table-tx-vout`, and the lock transaction page links a
//! vout to `/scripthash/<hash>`. Classification is from `scriptpubkey` hex.

use splora_web::{address_highlight_markup, transaction_row_markup};

const SCRIPT_HASH: &str = "94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe";
const LOCK_TX: &str = "7bad128d9968b6256977061ea896b838fd2564a51d1dd6ecc9c95bc4c0d66788";
const SCRIPT: &str = include_str!("pqb_v1_script.hex");
const OTHER_SCRIPT: &str = "0014aa";
const OTHER_ADDRESS: &str = "bc1qother000000000000000000000000000000";

fn script() -> &'static str {
    SCRIPT.trim()
}

fn vin(script_hex: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{script_hex}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"multisig","value":1}},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":1}}"#
    )
}

fn vin_address(address: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{OTHER_SCRIPT}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","scriptpubkey_address":"{address}","value":1}},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":1}}"#
    )
}

fn vout(script_hex: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{script_hex}","scriptpubkey_asm":"OP_DEPTH","scriptpubkey_type":"multisig","value":2}}"#
    )
}

fn vout_address(address: &str) -> String {
    format!(
        r#"{{"scriptpubkey":"{OTHER_SCRIPT}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","scriptpubkey_address":"{address}","value":2}}"#
    )
}

fn tx(txid: &str, vins: &str, vouts: &str) -> String {
    format!(
        r#"{{"txid":"{txid}","version":2,"locktime":0,"vin":[{vins}],"vout":[{vouts}],"size":10,"weight":40,"sigops":0,"fee":1,"status":{{"confirmed":true,"block_height":2}}}}"#
    )
}

fn txs(items: &[&str]) -> String {
    format!("[{}]", items.join(","))
}

fn tx_section(markup: &str, index: usize) -> String {
    let needle = format!("data-cy=\"tx-{index}\"");
    let start = markup
        .find(&needle)
        .unwrap_or_else(|| panic!("missing {needle} in {markup}"));
    let rest = &markup[start..];
    let next = rest[needle.len()..]
        .find("data-cy=\"tx-")
        .map(|offset| needle.len() + offset)
        .unwrap_or(rest.len());
    rest[..next].to_string()
}

fn table_section(section: &str, class: &str) -> String {
    let needle = format!("<table class=\"{class}\">");
    let start = section
        .find(&needle)
        .unwrap_or_else(|| panic!("missing {class} in {section}"));
    let rest = &section[start..];
    let end = rest.find("</table>").expect("table is not closed");
    rest[..end].to_string()
}

fn highlight_count(section: &str) -> usize {
    section.matches("<span class=\"highlight\">").count()
}

fn views_address_page() -> &'static str {
    let src = include_str!("../src/views.rs");
    let marker = "fn AddressPage(";
    let start = src
        .find(marker)
        .expect("AddressPage is missing from views.rs");
    let after_name = &src[start..];
    let brace_rel = after_name.find('{').expect("AddressPage has no body");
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
    panic!("AddressPage body is not closed");
}

fn lock_history() -> String {
    let spend = tx("spendtx", &vin(script()), &vout_address(OTHER_ADDRESS));
    let lock = tx(LOCK_TX, &vin_address(OTHER_ADDRESS), &vout(script()));
    txs(&[&spend, &lock])
}

#[test]
fn highlights_the_input_and_output_of_a_pqb_lock_on_its_script_hash_page() {
    assert_eq!(
        SCRIPT_HASH,
        "94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe"
    );
    assert!(
        SCRIPT_HASH.starts_with("94ff13a6"),
        "scripthash prefix was replaced: {SCRIPT_HASH}"
    );
    assert_eq!(
        script().len(),
        9392,
        "PQB v1 script hex length was replaced"
    );

    let markup = address_highlight_markup(SCRIPT_HASH, &lock_history());
    assert!(
        markup.contains("<table class=\"address-table\">"),
        "address-table is missing: {markup}"
    );
    assert!(
        markup.contains("<app-address-labels"),
        "app-address-labels is missing: {markup}"
    );
    assert!(
        markup.contains("PQB v1"),
        "PQB v1 label is missing: {markup}"
    );
    assert!(
        !markup.contains("qrSpan"),
        "scripthash page painted a QR: {markup}"
    );
    assert!(
        !markup.contains(script()),
        "scriptpubkey hex leaked onto the scripthash page"
    );

    let vin_table = table_section(&tx_section(&markup, 0), "table-tx-vin");
    let vout_spend = table_section(&tx_section(&markup, 0), "table-tx-vout");
    assert_eq!(highlight_count(&vin_table), 1, "{vin_table}");
    assert_eq!(highlight_count(&vout_spend), 0, "{vout_spend}");

    let lock_section = tx_section(&markup, 1);
    let vin_lock = table_section(&lock_section, "table-tx-vin");
    let vout_table = table_section(&lock_section, "table-tx-vout");
    assert_eq!(highlight_count(&vin_lock), 0, "{vin_lock}");
    assert_eq!(highlight_count(&vout_table), 1, "{vout_table}");

    let lock_tx =
        transaction_row_markup(&tx(LOCK_TX, &vin_address(OTHER_ADDRESS), &vout(script())));
    assert!(
        lock_tx.contains(&format!("href=\"/scripthash/{SCRIPT_HASH}\"")),
        "transaction page does not link the PQB vout: {lock_tx}"
    );
    assert!(
        !lock_tx.contains(script()),
        "scriptpubkey hex leaked onto the transaction page"
    );
    assert!(
        !lock_tx.contains("qrSpan"),
        "transaction page painted a QR: {lock_tx}"
    );

    let page = views_address_page();
    assert!(
        page.contains("address_highlight_markup("),
        "AddressPage does not highlight the route id"
    );
    assert!(
        page.contains("Script hash"),
        "AddressPage does not title a scripthash route Script hash: {page}"
    );
    assert!(!page.contains("qrSpan"), "AddressPage painted a QR: {page}");
}
