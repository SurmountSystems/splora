//! Cypress: highlights the input and output of a PQB lock on its script hash page.
//!
//! `ref/mempool/frontend/cypress/e2e/mainnet/mainnet.spec.ts` visits
//! `/scripthash/94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe`,
//! paints label `PQB v1`, has no `.qrSpan`, highlights one vin on tx-0 and one
//! vout on tx-1, then opens `/tx/7bad128d9968b6256977061ea896b838fd2564a51d1dd6ecc9c95bc4c0d66788`
//! and finds a vout link to that scripthash.
//!
//! Named asserts drive `ScreenHost` / `screens.rs`, not a parallel painter.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use splora_api::{Network, api_root};
use splora_native::{
    ClientError, ClientRequest, ExplorerClient, ExplorerGet, ExplorerPost, ScreenHost,
};

const CYPRESS_IT: &str = "highlights the input and output of a PQB lock on its script hash page";
const SCRIPT_HASH: &str = "94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe";
const CREATE_TX: &str = "7bad128d9968b6256977061ea896b838fd2564a51d1dd6ecc9c95bc4c0d66788";
const SPEND_TX: &str = "0b2b0ea10d58adf4e35e6010ad345d53ff0c40b75ef0c9b5d6082223b1611757";
const LABEL: &str = "PQB v1";

#[derive(Clone)]
struct Rec {
    network: Network,
    gets: Rc<RefCell<Vec<String>>>,
    posts: Rc<RefCell<Vec<(String, String)>>>,
    bodies: Rc<BTreeMap<String, String>>,
}

impl Rec {
    fn new(network: Network, bodies: BTreeMap<String, String>) -> Self {
        Self {
            network,
            gets: Rc::new(RefCell::new(Vec::new())),
            posts: Rc::new(RefCell::new(Vec::new())),
            bodies: Rc::new(bodies),
        }
    }

    fn gets(&self) -> Vec<String> {
        self.gets.borrow().clone()
    }
}

fn indexer_path(network: Network, url: &str) -> String {
    let root = api_root(network);
    url.strip_prefix(&root).unwrap_or(url).to_string()
}

impl ExplorerGet for Rec {
    fn get_text(&self, url: &str) -> Result<String, ClientError> {
        let path = indexer_path(self.network, url);
        self.gets.borrow_mut().push(path.clone());
        self.bodies
            .get(&path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {path}")))
    }

    fn get_request(&self, request: &ClientRequest) -> Result<String, ClientError> {
        assert_eq!(request.method, "GET");
        self.gets.borrow_mut().push(request.path.clone());
        self.bodies
            .get(&request.path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {}", request.path)))
    }
}

impl ExplorerPost for Rec {
    fn post_text(&self, request: &ClientRequest) -> Result<String, ClientError> {
        assert_eq!(request.method, "POST");
        self.posts
            .borrow_mut()
            .push((request.path.clone(), request.body.clone()));
        self.bodies
            .get(&request.path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {}", request.path)))
    }
}

fn host_with(bodies: BTreeMap<String, String>) -> (ScreenHost<Rec>, Rec) {
    let rec = Rec::new(Network::Mainnet, bodies);
    let host = ScreenHost::new(ExplorerClient::new(Network::Mainnet, rec.clone()));
    (host, rec)
}

fn production_screen() -> &'static str {
    let src = include_str!("../src/screens.rs");
    src.split("#[cfg(test)]\nmod tests {")
        .next()
        .expect("screens tests module")
}

fn pqb_script_hex() -> &'static str {
    include_str!("pqb_v1_script.hex").trim()
}

fn output(script: &str, script_type: &str, address: Option<&str>, value: u64) -> String {
    let address_field = match address {
        Some(address) => format!(r#","scriptpubkey_address":"{address}""#),
        None => String::new(),
    };
    format!(
        r#"{{"scriptpubkey":"{script}","scriptpubkey_asm":"OP_0","scriptpubkey_type":"{script_type}"{address_field},"value":{value}}}"#
    )
}

fn spend(txid: &str, prevout: &str) -> String {
    format!(
        r#"{{"txid":"{txid}","vout":0,"prevout":{prevout},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295}}"#
    )
}

fn tx_body(txid: &str, vin: &str, vout: &str) -> String {
    format!(
        r#"{{"txid":"{txid}","version":1,"locktime":0,"vin":[{vin}],"vout":[{vout}],"size":10,"weight":40,"sigops":0,"fee":1,"status":{{"confirmed":true}}}}"#
    )
}

fn scripthash_stats() -> String {
    format!(
        r#"{{"scripthash":"{SCRIPT_HASH}","chain_stats":{{"tx_count":2,"funded_txo_count":1,"spent_txo_count":1,"funded_txo_sum":1,"spent_txo_sum":1}},"mempool_stats":{{"tx_count":0,"funded_txo_count":0,"spent_txo_count":0,"funded_txo_sum":0,"spent_txo_sum":0}}}}"#
    )
}

fn cypress_txs() -> String {
    let script = pqb_script_hex();
    let pqb_out = output(script, "unknown", None, 1);
    let change = output("0014aa", "v0_p2wpkh", Some("bc1qchange"), 1);
    let source = output("0014bb", "v0_p2wpkh", Some("bc1qsource"), 2);
    let spend_tx = tx_body(SPEND_TX, &spend(CREATE_TX, &pqb_out), &change);
    let create_tx = tx_body(CREATE_TX, &spend("prevcreate", &source), &pqb_out);
    format!("[{spend_tx},{create_tx}]")
}

fn count_line(text: &str, line: &str) -> usize {
    text.lines().filter(|row| *row == line).count()
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|row| row == line)
}

fn assert_plain_scripthash_paths(paths: &[String]) {
    for path in paths {
        assert!(!path.contains('?'), "{CYPRESS_IT}: query string {path}");
        assert!(!path.contains('#'), "{CYPRESS_IT}: fragment {path}");
        assert!(
            !path.starts_with("/address/"),
            "{CYPRESS_IT}: address path {path}"
        );
    }
    assert!(
        paths
            .iter()
            .any(|path| path == &format!("/scripthash/{SCRIPT_HASH}")),
        "{CYPRESS_IT}: GET /scripthash/{SCRIPT_HASH} missing from {paths:?}"
    );
}

fn pqb_bodies() -> BTreeMap<String, String> {
    let txs = cypress_txs();
    BTreeMap::from([
        (format!("/scripthash/{SCRIPT_HASH}"), scripthash_stats()),
        (format!("/scripthash/{SCRIPT_HASH}/txs"), txs.clone()),
        (format!("/scripthash/{SCRIPT_HASH}/utxo"), "[]".to_string()),
        (format!("/tx/{CREATE_TX}"), {
            let script = pqb_script_hex();
            let pqb_out = output(script, "unknown", None, 1);
            let source = output("0014bb", "v0_p2wpkh", Some("bc1qsource"), 2);
            tx_body(CREATE_TX, &spend("prevcreate", &source), &pqb_out)
        }),
    ])
}

#[test]
fn highlights_the_input_and_output_of_a_pqb_lock_on_its_script_hash_page() {
    assert_eq!(pqb_script_hex().len(), 9392, "{CYPRESS_IT}: fixture length");
    let screen = production_screen();
    assert!(
        screen.contains("is_pqb_v1_script"),
        "{CYPRESS_IT}: screens.rs does not call is_pqb_v1_script"
    );
    assert!(
        !screen.contains("fn is_pqb_v1_script"),
        "{CYPRESS_IT}: screens.rs still defines is_pqb_v1_script"
    );

    let (mut host, rec) = host_with(pqb_bodies());
    host.open_address(SCRIPT_HASH)
        .unwrap_or_else(|err| panic!("{CYPRESS_IT}: scripthash did not open: {err}"));
    let paths = rec.gets();
    assert_plain_scripthash_paths(&paths);

    let text = host.rendered();
    assert!(
        has_line(&text, "Script hash"),
        "{CYPRESS_IT}: Script hash heading missing: {text}"
    );
    assert!(
        !has_line(&text, "Address"),
        "{CYPRESS_IT}: Address heading on a scripthash page: {text}"
    );
    assert!(
        has_line(&text, LABEL),
        "{CYPRESS_IT}: cy.get('.address-table app-address-labels') should contain {LABEL}: {text}"
    );
    assert_eq!(
        count_line(&text, LABEL),
        1,
        "{CYPRESS_IT}: PQB v1 was not painted once: {text}"
    );
    assert!(
        !text.contains("qrSpan")
            && !text.contains("qr-code")
            && !text.contains("qrcode")
            && !has_line(&text, "QR"),
        "{CYPRESS_IT}: cy.get('.qrSpan').should('not.exist'): {text}"
    );
    assert_eq!(
        count_line(&text, &format!("highlight input {SCRIPT_HASH}")),
        1,
        "{CYPRESS_IT}: cy.get('[data-cy=\"tx-0\"] .table-tx-vin .highlight') length 1: {text}"
    );
    assert_eq!(
        count_line(&text, &format!("highlight output {SCRIPT_HASH}")),
        1,
        "{CYPRESS_IT}: cy.get('[data-cy=\"tx-1\"] .table-tx-vout .highlight') length 1: {text}"
    );

    host.open_transaction(CREATE_TX)
        .unwrap_or_else(|err| panic!("{CYPRESS_IT}: create tx did not open: {err}"));
    let tx_text = host.rendered();
    let href = format!("/scripthash/{SCRIPT_HASH}");
    assert!(
        tx_text.lines().any(|line| line.contains(&href)),
        "{CYPRESS_IT}: cy.get('.table-tx-vout a[href$=\"{href}\"]') missing: {tx_text}"
    );
}
