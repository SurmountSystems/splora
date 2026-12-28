//! Parser for RBF replacement trees.
//!
//! Opening GETs (`/api/v1/replacements`, `/api/v1/fullrbf/replacements`) are
//! JSON arrays of trees. Websocket bodies wrap the same trees in `rbfLatest`.
//! Tree count is `len()`, not a fixed number. This is not the opening empty
//! page in `rbf_page`.

use serde::Deserialize;

use crate::parse::ParseError;

/// One transaction on an RBF tree node.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RbfTransaction {
    pub txid: String,
    pub fee: u64,
    pub vsize: f64,
    pub value: u64,
    pub rate: f64,
    pub time: u64,
    #[serde(default)]
    pub rbf: Option<bool>,
    #[serde(default, rename = "fullRbf")]
    pub full_rbf: Option<bool>,
    #[serde(default)]
    pub mined: Option<bool>,
}

/// One replacement tree. `replaces` is recursive.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RbfTree {
    pub tx: RbfTransaction,
    pub time: u64,
    #[serde(default)]
    pub interval: Option<u64>,
    #[serde(default)]
    pub mined: bool,
    #[serde(rename = "fullRbf")]
    pub full_rbf: bool,
    pub replaces: Vec<RbfTree>,
    #[serde(default, rename = "replacedBy")]
    pub replaced_by: Option<RbfTransaction>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RbfPayload {
    List(Vec<RbfTree>),
    Socket {
        #[serde(rename = "rbfLatest")]
        rbf_latest: Vec<RbfTree>,
    },
}

/// GET list or websocket `{ "rbfLatest": [ ... ] }`.
pub fn parse_rbf(body: &str) -> Result<Vec<RbfTree>, ParseError> {
    match serde_json::from_str(body)? {
        RbfPayload::List(trees) => Ok(trees),
        RbfPayload::Socket { rbf_latest } => Ok(rbf_latest),
    }
}

/// `GET /api/v1/replacements` and `GET /api/v1/fullrbf/replacements`.
pub fn parse_rbf_list(body: &str) -> Result<Vec<RbfTree>, ParseError> {
    Ok(serde_json::from_str(body)?)
}

/// Websocket `{ "rbfLatest": [ ... ] }`.
pub fn parse_rbf_latest(body: &str) -> Result<Vec<RbfTree>, ParseError> {
    #[derive(Deserialize)]
    struct Payload {
        #[serde(rename = "rbfLatest")]
        rbf_latest: Vec<RbfTree>,
    }
    let payload: Payload = serde_json::from_str(body)?;
    Ok(payload.rbf_latest)
}

/// Websocket `txReplaced` / `rbfTransaction` object. Returns the txid only.
///
/// Keys match `frontend/web/src/desktop_rbf.rs` `replacement_txid` and Angular
/// `WebsocketResponse.txReplaced` / `rbfTransaction`. This is not an RBF tree.
pub fn parse_rbf_replaced_txid(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    rbf_socket_txid(&value)
}

/// First non-empty `txid` under `txReplaced`, then `rbfTransaction`.
pub fn rbf_socket_txid(value: &serde_json::Value) -> Option<String> {
    for key in ["txReplaced", "rbfTransaction"] {
        let Some(txid) = value
            .get(key)
            .and_then(|entry| entry.get("txid"))
            .and_then(serde_json::Value::as_str)
        else {
            continue;
        };
        if !txid.is_empty() {
            return Some(txid.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: &str = r#"{
  "tx": {
    "txid": "aaa",
    "fee": 1000,
    "vsize": 140,
    "value": 50000,
    "rate": 7.14,
    "time": 1700000000,
    "rbf": true,
    "fullRbf": false
  },
  "time": 1700000000,
  "mined": false,
  "fullRbf": false,
  "replaces": []
}"#;

    #[test]
    fn parse_rbf_get_list() {
        let body = format!("[{TREE}]");
        let trees = parse_rbf(&body).expect("rbf list");
        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0].tx.txid, "aaa");
        assert!(!trees[0].full_rbf);
    }

    #[test]
    fn parse_rbf_socket_latest() {
        let body = format!(r#"{{"rbfLatest":[{TREE}]}}"#);
        let trees = parse_rbf(&body).expect("rbfLatest");
        assert_eq!(trees.len(), 1);
        let latest = parse_rbf_latest(&body).expect("parse_rbf_latest");
        assert_eq!(latest[0].tx.txid, "aaa");
    }

    #[test]
    fn parse_rbf_cypress_fixtures() {
        let rbf_01 = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/rbf_01.json"
        ));
        let trees_01 = parse_rbf(rbf_01).expect("rbf_01 fixture");
        assert_eq!(trees_01.len(), 1);
        assert_eq!(
            trees_01[0].tx.txid,
            "f4bae4f626036250fd00d68490e572f65f66417452003a0f4c4d76f17a9fde68"
        );
        assert!(trees_01[0].mined);
        assert!(trees_01[0].full_rbf);

        let rbf_02 = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/rbf_02.json"
        ));
        let trees_02 = parse_rbf(rbf_02).expect("rbf_02 fixture");
        assert_eq!(trees_02.len(), 2);
        assert_eq!(
            trees_02[0].tx.txid,
            "d313b479acfbae719afb488a078e0fe0e052a67b9f65f73f7c75d3d95fd36acc"
        );
        assert_eq!(trees_02[0].tx.vsize, 167.25);
    }

    #[test]
    fn parse_rbf_replaced_txid_from_cypress_fixture() {
        let body = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/rbf_tx_replaced.json"
        ));
        assert_eq!(
            parse_rbf_replaced_txid(body).as_deref(),
            Some("8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46")
        );
        let value: serde_json::Value = serde_json::from_str(body).expect("fixture json");
        assert_eq!(
            rbf_socket_txid(&value).as_deref(),
            Some("8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46")
        );
    }

    #[test]
    fn parse_rbf_replaced_txid_rbf_transaction_key() {
        let body = r#"{"rbfTransaction":{"txid":"8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46"}}"#;
        assert_eq!(
            parse_rbf_replaced_txid(body).as_deref(),
            Some("8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46")
        );
    }

    #[test]
    fn parse_rbf_replaced_txid_skips_empty_and_trees() {
        assert_eq!(
            parse_rbf_replaced_txid(r#"{"txReplaced":{"txid":""}}"#),
            None
        );
        assert_eq!(
            parse_rbf_replaced_txid(
                r#"{"txReplaced":{"txid":""},"rbfTransaction":{"txid":"abc"}}"#
            )
            .as_deref(),
            Some("abc")
        );
        let rbf_01 = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/rbf_01.json"
        ));
        assert_eq!(parse_rbf_replaced_txid(rbf_01), None);
        assert_eq!(parse_rbf_replaced_txid("not json"), None);
    }
}
