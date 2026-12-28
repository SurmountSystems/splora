//! Desktop `replacement_txid` uses shared RBF socket helpers.
//!
//! Shared `parse_rbf_replaced_txid` and `rbf_socket_txid` own the
//! `txReplaced` / `rbfTransaction` walk. The web wrapper must call those
//! helpers. A local `serde_json::Value` walk of those keys is the miss.

const CACHED_TX: &str =
    include_str!("../../../ref/mempool/frontend/cypress/fixtures/mainnet_tx_cached.json");
const REPLACEMENT_SOCKET: &str =
    include_str!("../../../ref/mempool/frontend/cypress/fixtures/mainnet_rbf.json");
const EXPECTED_TXID: &str = "8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46";

fn desktop_rbf_source() -> &'static str {
    include_str!("../src/desktop_rbf.rs")
}

/// Body inside the function braces, not the next function.
fn function_body<'a>(src: &'a str, name: &str) -> &'a str {
    let marker = format!("fn {name}(");
    let start = src
        .find(&marker)
        .unwrap_or_else(|| panic!("{name} is missing from desktop_rbf.rs"));
    let after_name = &src[start..];
    let brace_rel = after_name
        .find('{')
        .unwrap_or_else(|| panic!("{name} has no body"));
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
    panic!("{name} body is not closed");
}

/// Line and block comments drop out. String literals stay, so a comment
/// that merely names `txReplaced` does not count as the walk.
fn code_without_comments(src: &str) -> String {
    let mut out = String::new();
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for next in chars.by_ref() {
                if next == '\n' {
                    out.push('\n');
                    break;
                }
            }
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(next) = chars.next() {
                if next == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
            }
            continue;
        }
        if ch == '"' {
            out.push('"');
            while let Some(next) = chars.next() {
                out.push(next);
                if next == '\\' {
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    }
                    continue;
                }
                if next == '"' {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

#[test]
fn replacement_txid_calls_shared_parse_rbf_replaced_txid() {
    let from_body = splora_frontend_shared::parse_rbf_replaced_txid(REPLACEMENT_SOCKET);
    assert_eq!(from_body.as_deref(), Some(EXPECTED_TXID));

    let value: serde_json::Value =
        serde_json::from_str(REPLACEMENT_SOCKET).expect("replacement fixture json");
    assert_eq!(
        splora_frontend_shared::rbf_socket_txid(&value).as_deref(),
        Some(EXPECTED_TXID)
    );

    let rbf_key = r#"{"rbfTransaction":{"txid":"abc"}}"#;
    assert_eq!(
        splora_frontend_shared::parse_rbf_replaced_txid(rbf_key).as_deref(),
        Some("abc")
    );
    let rbf_value: serde_json::Value = serde_json::from_str(rbf_key).expect("rbfTransaction json");
    assert_eq!(
        splora_frontend_shared::rbf_socket_txid(&rbf_value).as_deref(),
        Some("abc")
    );

    let src = desktop_rbf_source();
    let wrapper = function_body(src, "replacement_txid");
    let code = code_without_comments(wrapper);
    assert!(
        code.contains("parse_rbf_replaced_txid("),
        "replacement_txid must call splora_frontend_shared::parse_rbf_replaced_txid: {wrapper}"
    );
    assert!(
        !code.contains("txReplaced") && !code.contains("rbfTransaction"),
        "replacement_txid still walks txReplaced / rbfTransaction: {wrapper}"
    );
    assert!(
        !code.contains("serde_json::Value") && !code.contains("serde_json::from_str"),
        "replacement_txid still parses a local Value: {wrapper}"
    );

    let confirmed = function_body(src, "confirmed");
    assert!(
        confirmed.contains("parse_tx("),
        "confirmed() must keep parse_tx: {confirmed}"
    );

    let markup = splora_web::desktop_rbf_transaction_markup(CACHED_TX, REPLACEMENT_SOCKET);
    assert!(markup.contains(EXPECTED_TXID), "{markup}");
    assert!(markup.contains("alert alert-mempool"), "{markup}");

    let rbf_markup = splora_web::desktop_rbf_transaction_markup(CACHED_TX, rbf_key);
    assert!(rbf_markup.contains("abc"), "{rbf_markup}");
    assert!(rbf_markup.contains("alert alert-mempool"), "{rbf_markup}");

    let empty =
        splora_web::desktop_rbf_transaction_markup(CACHED_TX, r#"{"txReplaced":{"txid":""}}"#);
    assert!(!empty.contains("alert alert-mempool"), "{empty}");
}
