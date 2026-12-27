//! Witness "Show all" from Shared `ShowFullWitness`.
//!
//! Mempool `b7630df3e15896c9cc47d8b0f5031fbd63107411`, merged
//! `36a563f26b83bad3b99728adee976a57a674fcf2`. Opening details does not
//! pre-allocate. Truncated items paint Show all.

use splora_frontend_shared::ShowFullWitness;
use splora_web::{opening_tx_details_witness_flags, witness_show_all_markup};

const SCRIPT: &str = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn vin(witness: &str) -> String {
    format!(
        r#"{{"txid":"prev","vout":0,"prevout":{{"scriptpubkey":"{SCRIPT}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295,"witness":[{witness}]}}"#
    )
}

fn tx(witness: &str) -> String {
    format!(
        r#"{{"txid":"aa","version":2,"locktime":0,"vin":[{}],"vout":[{{"scriptpubkey":"{SCRIPT}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","value":1}}],"size":180,"weight":720,"sigops":1,"fee":1,"status":{{"confirmed":false}}}}"#,
        vin(witness)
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

#[test]
fn opening_details_does_not_preallocate_witness_flags() {
    let flags = opening_tx_details_witness_flags();
    assert!(flags.is_empty());
    assert_eq!(
        flags.allocated_vins(),
        0,
        "opening details must not pre-build a nested object per input"
    );
    assert!(!flags.is_full(0, 0));
    assert_eq!(flags.allocated_vins(), 0);
}

#[test]
fn long_witness_paints_show_all_when_collapsed() {
    let item = "ab".repeat(501);
    assert!(item.len() > 1000);
    let flags = ShowFullWitness::new();
    let markup = witness_show_all_markup(&tx(&format!("\"{item}\"")), &flags);
    assert!(
        markup.contains("Show all"),
        "truncated witness must paint Show all: {markup}"
    );
    assert!(!markup.contains("Show less"), "{markup}");
    assert!(markup.contains(&item[..1000]), "{markup}");
    assert!(
        !markup.contains(&item),
        "collapsed paint leaked the full item"
    );
    assert!(markup.contains("..."), "{markup}");
}

#[test]
fn toggled_witness_paints_show_less() {
    let item = "cd".repeat(501);
    let mut flags = ShowFullWitness::new();
    flags.toggle(0, 0);
    let markup = witness_show_all_markup(&tx(&format!("\"{item}\"")), &flags);
    assert!(
        markup.contains("Show less"),
        "expanded witness must paint Show less: {markup}"
    );
    assert!(!markup.contains("Show all"), "{markup}");
    assert!(
        markup.contains(&item),
        "expanded paint dropped the full item"
    );
}

#[test]
fn short_witness_omits_show_all() {
    let markup = witness_show_all_markup(&tx("\"cafebabe\""), &ShowFullWitness::new());
    assert!(markup.is_empty(), "{markup}");
}

#[test]
fn transaction_page_paints_shared_show_full_witness() {
    let page = transaction_page();
    assert!(
        page.contains("witness_show_all_markup("),
        "TransactionPage does not paint witness Show all: {page}"
    );
    assert!(
        page.contains("opening_tx_details_witness_flags("),
        "TransactionPage must open details with an empty ShowFullWitness map: {page}"
    );
}
