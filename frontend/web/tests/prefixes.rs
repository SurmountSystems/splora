//! Explorer prefixes `/testnet5` and `/xbt` (and `/testnet5/api`, `/xbt/api`).
//! Signet stays HTTP 307 to `/mutinynet` and is not a backend.

use splora_api::{Network, SIGNET_PATH, api_prefix, is_backend_network, signet_is_backend};
use splora_web::{browser_fetch_url, switcher_labels};

const ORIGIN: &str = "https://splora.surmount.systems";

#[test]
fn switcher_labels_include_testnet5_and_xbt() {
    let labels = switcher_labels();
    assert!(
        labels.contains(&"testnet5"),
        "web switcher missing testnet5: {labels:?}"
    );
    assert!(
        labels.contains(&"xbt"),
        "web switcher missing xbt: {labels:?}"
    );
    assert_eq!(labels.len(), 7, "web switcher labels: {labels:?}");
    assert_eq!(
        labels,
        [
            "mainnet",
            "testnet3",
            "testnet4",
            "testnet5",
            "mutinynet",
            "liquid",
            "xbt",
        ]
    );
    assert!(labels.iter().all(|label| !label.contains("signet")));
}

#[test]
fn docs_view_text_lists_testnet5_and_xbt_prefixes() {
    let text = splora_web::docs_view_text();
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.contains(&"/testnet5"),
        "docs view text must list the /testnet5 prefix on its own line: {text}"
    );
    assert!(
        lines.contains(&"/xbt"),
        "docs view text must list the /xbt prefix on its own line: {text}"
    );
    assert!(
        lines.contains(&"/testnet4"),
        "docs view text must keep the /testnet4 prefix: {text}"
    );
    assert!(
        lines.iter().any(
            |line| *line == "/signet is HTTP 307 to /mutinynet, not a sixth chain."
                || line.contains("HTTP 307 to /mutinynet")
        ),
        "docs view text must keep signet as HTTP 307 to /mutinynet: {text}"
    );
    assert!(
        !lines.contains(&"/signet"),
        "docs view text must not list /signet as a backend prefix: {text}"
    );
}

#[test]
fn rest_copy_lists_testnet5_and_xbt_api_prefixes() {
    let src = include_str!("../src/views.rs");
    let start = src
        .find("const REST_COPY: &str = \"")
        .expect("REST_COPY missing from views.rs");
    let rest = &src[start + "const REST_COPY: &str = \"".len()..];
    let end = rest.find("\";").expect("REST_COPY unclosed");
    let copy = &rest[..end];
    assert!(
        copy.contains("/testnet5/api"),
        "REST_COPY must list /testnet5/api: {copy}"
    );
    assert!(
        copy.contains("/xbt/api"),
        "REST_COPY must list /xbt/api: {copy}"
    );
    assert!(
        copy.contains("/testnet4/api"),
        "REST_COPY must keep /testnet4/api: {copy}"
    );
    assert!(
        !copy.contains("/signet/api"),
        "REST_COPY must not list /signet/api: {copy}"
    );
}

#[test]
fn browser_fetch_url_uses_testnet5_and_xbt_api_prefixes() {
    assert_eq!(api_prefix(Network::Testnet5), "/testnet5/api");
    assert_eq!(api_prefix(Network::Xbt), "/xbt/api");
    assert_eq!(
        browser_fetch_url(ORIGIN, Network::Testnet5, "/blocks"),
        "https://splora.surmount.systems/testnet5/api/blocks"
    );
    assert_eq!(
        browser_fetch_url(ORIGIN, Network::Xbt, "/blocks"),
        "https://splora.surmount.systems/xbt/api/blocks"
    );
    let testnet5 = browser_fetch_url(ORIGIN, Network::Testnet5, "/tx/abc");
    let xbt = browser_fetch_url(ORIGIN, Network::Xbt, "/tx/abc");
    assert!(
        testnet5.contains("/testnet5/api/tx/abc"),
        "testnet5 fetch missing /testnet5/api: {testnet5}"
    );
    assert!(
        xbt.contains("/xbt/api/tx/abc"),
        "xbt fetch missing /xbt/api: {xbt}"
    );
    assert!(!testnet5.contains("/testnet/api/"), "{testnet5}");
    assert!(!xbt.contains("signet"), "{xbt}");
}

#[test]
fn web_switcher_sets_testnet5_and_xbt() {
    let views = include_str!("../src/views.rs");
    let paths = include_str!("../src/paths.rs");
    assert!(
        views.contains("Network::Testnet5") || paths.contains("Network::Testnet5"),
        "web switcher must set Network::Testnet5"
    );
    assert!(
        views.contains("Network::Xbt") || paths.contains("Network::Xbt"),
        "web switcher must set Network::Xbt"
    );
    assert!(
        views.contains("\"testnet5\"") || paths.contains("\"testnet5\""),
        "web switcher must paint the testnet5 label"
    );
    assert!(
        views.contains("\"xbt\"") || paths.contains("\"xbt\""),
        "web switcher must paint the xbt label"
    );
}

#[test]
fn signet_stays_http_307_to_mutinynet() {
    assert!(!signet_is_backend());
    assert_eq!(splora_web::paint_signet_redirect(), (307, "/mutinynet"));
    assert!(!is_backend_network("signet"));
    assert!(!is_backend_network("/signet"));
    assert!(!is_backend_network("/signet/api"));
    assert_eq!(SIGNET_PATH, "/signet");
    let labels = switcher_labels();
    assert!(labels.iter().all(|label| !label.contains("signet")));
    let views = include_str!("../src/views.rs");
    assert!(
        !views.contains("Network::Signet"),
        "web views must not treat signet as a Network variant"
    );
}
