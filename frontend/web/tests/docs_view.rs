#[test]
fn docs_view_text_contains_blocks_and_tx() {
    let text = splora_web::docs_view_text();
    assert!(text.contains("/blocks"), "docs view text must list /blocks");
    assert!(text.contains("/tx/"), "docs view text must list /tx/");
    assert!(
        text.contains("/testnet4"),
        "docs view text must list the /testnet4 prefix"
    );
    assert!(
        text.contains("/testnet"),
        "docs view text must list the /testnet prefix"
    );
    assert!(
        text.contains("/mutinynet"),
        "docs view text must list the /mutinynet prefix"
    );
    assert!(
        text.contains("/liquid"),
        "docs view text must list the /liquid prefix"
    );
    assert!(
        text.contains("/signet"),
        "docs view text must mention /signet"
    );
    assert!(
        text.contains("307"),
        "docs view text must say /signet is HTTP 307"
    );
    assert!(
        text.contains("HTTP 307"),
        "docs view text must say HTTP 307 to /mutinynet"
    );
    let source = include_str!("../src/views.rs");
    assert!(
        text.contains("/blocks")
            && text.contains("/tx/")
            && text.contains("/signet is HTTP 307")
            && source.contains(r#"href="/docs""#),
        "docs body must contain /blocks, /tx/, and the signet 307 together with href=\"/docs\""
    );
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
        lines.contains(&"/testnet"),
        "docs view text must keep the /testnet prefix: {text}"
    );
    assert!(
        lines.contains(&"/testnet4"),
        "docs view text must keep the /testnet4 prefix: {text}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("HTTP 307 to /mutinynet")),
        "docs view text must keep signet as HTTP 307 to /mutinynet: {text}"
    );
    assert!(
        !text.contains("not a sixth chain"),
        "docs must not call signet a sixth chain; Network::ALL has seven indexer prefixes: {text}"
    );
    assert!(
        !lines.contains(&"/signet"),
        "docs view text must not list /signet as a backend prefix: {text}"
    );
}

#[test]
fn view_source_contains_docs_href() {
    let source = include_str!("../src/views.rs");
    assert!(
        source.contains(r#"href="/docs""#),
        "view source must contain href=\"/docs\""
    );
}
