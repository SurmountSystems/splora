//! GET `/v1/replacements`, `/v1/fullrbf/replacements`, `/v1/tx/:txid/rbf`
//! after `/api` strip. Does not match `GET /tx/:txid`.
//!
//! Trees come from `Mempool::rbf_graph()` (`recent_roots`, `replaces`,
//! `replaced_by`). Empty graph is `[]`. Unknown txid is `NotFound`.

use crate::chain::Txid;
use crate::config::Config;
use crate::new_index::{Query, RbfGraph, RbfTxInfo};
use hyper::StatusCode;
use serde::Serialize;
use std::str::FromStr;

use super::{HttpError, HttpResponse, TTL_SHORT, json_response};

/// One transaction on an RBF tree node (Mempool `RbfTransaction`).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RbfTransaction {
    pub txid: String,
    pub fee: u64,
    pub vsize: f64,
    pub value: u64,
    pub rate: f64,
    pub time: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rbf: Option<bool>,
    #[serde(rename = "fullRbf", skip_serializing_if = "Option::is_none")]
    pub full_rbf: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mined: Option<bool>,
}

/// Replacement tree (Mempool `RbfTree`). `replaces` is recursive.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RbfTree {
    pub tx: RbfTransaction,
    pub time: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval: Option<u64>,
    pub mined: bool,
    #[serde(rename = "fullRbf")]
    pub full_rbf: bool,
    pub replaces: Vec<RbfTree>,
    #[serde(rename = "replacedBy", skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<RbfTransaction>,
}

/// GET `/v1/tx/:txid/rbf` body (Mempool `getRbfHistory`).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TxRbfHistory {
    pub replacements: Option<RbfTree>,
    pub replaces: Option<Vec<String>>,
}

/// Stripped (and optional unstripped `/api`) RBF routes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RbfRoute {
    Replacements {
        only_full_rbf: bool,
        after: Option<String>,
    },
    TxRbf {
        txid: String,
    },
}

/// Outcome of GET `/v1/tx/:txid/rbf` before HTTP mapping.
#[derive(Debug, Clone, PartialEq)]
pub enum TxRbfOutcome {
    Empty(Box<TxRbfHistory>),
    NotFound,
    BadTxid,
}

/// Dispatch GET RBF paths. Path segments are after `/api` strip.
pub fn handle(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: &Query,
    config: &Config,
) -> Result<HttpResponse, HttpError> {
    let _ = (query_string, config);
    handle_with_query(method, path_segments, Some(query))
}

/// GET `/v1/replacements`.
#[cfg(test)]
pub fn handle_replacements(query: Option<&Query>) -> Result<HttpResponse, HttpError> {
    json_response(replacement_trees_from_query(query, false, None), TTL_SHORT)
}

/// GET `/v1/fullrbf/replacements`.
#[cfg(test)]
pub fn handle_fullrbf_replacements(query: Option<&Query>) -> Result<HttpResponse, HttpError> {
    json_response(replacement_trees_from_query(query, true, None), TTL_SHORT)
}

/// GET `/v1/tx/:txid/rbf`.
pub fn handle_tx_rbf(txid: &str, query: Option<&Query>) -> Result<HttpResponse, HttpError> {
    match tx_rbf(txid, query) {
        TxRbfOutcome::Empty(history) => json_response(history, TTL_SHORT),
        TxRbfOutcome::NotFound => Err(HttpError::not_found("RBF tree not found".to_string())),
        TxRbfOutcome::BadTxid => Err(HttpError::from("Invalid hex hash".to_string())),
    }
}

/// `None` for `GET /tx/:txid` and other non-RBF paths.
pub fn rbf_route(path_segments: &[&str]) -> Option<RbfRoute> {
    let path = strip_api_prefix(path_segments);
    match path {
        ["v1", "replacements"] => Some(RbfRoute::Replacements {
            only_full_rbf: false,
            after: None,
        }),
        ["v1", "replacements", after] => Some(RbfRoute::Replacements {
            only_full_rbf: false,
            after: nonempty(after),
        }),
        ["v1", "fullrbf", "replacements"] => Some(RbfRoute::Replacements {
            only_full_rbf: true,
            after: None,
        }),
        ["v1", "fullrbf", "replacements", after] => Some(RbfRoute::Replacements {
            only_full_rbf: true,
            after: nonempty(after),
        }),
        ["v1", "tx", txid, "rbf"] => Some(RbfRoute::TxRbf {
            txid: (*txid).to_string(),
        }),
        _ => None,
    }
}

/// Empty graph with no `Query`: `[]`.
pub fn replacement_trees(_only_full_rbf: bool) -> Vec<RbfTree> {
    Vec::new()
}

/// Unknown txid: `NotFound`. Invalid hex: `BadTxid`.
pub fn tx_rbf(txid: &str, query: Option<&Query>) -> TxRbfOutcome {
    if Txid::from_str(txid).is_err() {
        return TxRbfOutcome::BadTxid;
    }
    match rbf_history_from_query(query, txid) {
        Some(history) => TxRbfOutcome::Empty(Box::new(history)),
        None => TxRbfOutcome::NotFound,
    }
}

fn handle_with_query(
    method: &str,
    path_segments: &[&str],
    query: Option<&Query>,
) -> Result<HttpResponse, HttpError> {
    if !method.eq_ignore_ascii_case("GET") {
        return Err(HttpError(
            StatusCode::METHOD_NOT_ALLOWED,
            format!("{method} not allowed on RBF routes"),
        ));
    }
    match rbf_route(path_segments) {
        Some(RbfRoute::Replacements {
            only_full_rbf,
            after,
        }) => json_response(
            replacement_trees_from_query(query, only_full_rbf, after.as_deref()),
            TTL_SHORT,
        ),
        Some(RbfRoute::TxRbf { txid }) => handle_tx_rbf(&txid, query),
        None => Err(HttpError::not_found(format!(
            "endpoint does not exist /{}",
            path_segments.join("/")
        ))),
    }
}

fn replacement_trees_from_query(
    query: Option<&Query>,
    only_full_rbf: bool,
    after: Option<&str>,
) -> Vec<RbfTree> {
    let Some(query) = query else {
        return replacement_trees(only_full_rbf);
    };
    let after = after.and_then(|s| Txid::from_str(s).ok());
    let mempool = query.mempool();
    trees_from_graph(mempool.rbf_graph(), only_full_rbf, after.as_ref())
}

fn rbf_history_from_query(query: Option<&Query>, txid: &str) -> Option<TxRbfHistory> {
    let query = query?;
    let txid = Txid::from_str(txid).ok()?;
    let mempool = query.mempool();
    history_from_graph(mempool.rbf_graph(), &txid)
}

fn trees_from_graph(graph: &RbfGraph, only_full_rbf: bool, after: Option<&Txid>) -> Vec<RbfTree> {
    graph
        .recent_roots(only_full_rbf, after)
        .into_iter()
        .filter_map(|root| tree_from_graph(graph, &root, None, 0))
        .collect()
}

fn history_from_graph(graph: &RbfGraph, txid: &Txid) -> Option<TxRbfHistory> {
    if !graph.contains(txid) {
        return None;
    }
    let root = graph.root_of(txid)?;
    Some(TxRbfHistory {
        replacements: tree_from_graph(graph, &root, None, 0),
        replaces: graph
            .replaces(txid)
            .map(|ids| ids.iter().map(ToString::to_string).collect()),
    })
}

fn tree_from_graph(
    graph: &RbfGraph,
    txid: &Txid,
    parent_time: Option<u64>,
    depth: u32,
) -> Option<RbfTree> {
    if depth > 1024 {
        return None;
    }
    let info = graph.tx(txid)?;
    let replaces = graph
        .replaces(txid)
        .unwrap_or(&[])
        .iter()
        .filter_map(|child| tree_from_graph(graph, child, Some(info.time), depth + 1))
        .collect();
    let interval = parent_time.and_then(|pt| {
        let delta = pt.saturating_sub(info.time);
        (delta > 0).then_some(delta)
    });
    Some(RbfTree {
        tx: rbf_tx_from_info(info),
        time: info.time,
        interval,
        mined: info.mined,
        full_rbf: info.full_rbf,
        replaces,
        replaced_by: graph
            .replaced_by(txid)
            .and_then(|id| graph.tx(&id))
            .map(rbf_tx_from_info),
    })
}

fn rbf_tx_from_info(info: &RbfTxInfo) -> RbfTransaction {
    RbfTransaction {
        txid: info.txid.to_string(),
        fee: info.fee,
        vsize: info.vsize,
        value: info.value,
        rate: info.rate,
        time: info.time,
        rbf: Some(info.rbf),
        full_rbf: Some(info.full_rbf),
        mined: info.mined.then_some(true),
    }
}

#[cfg(test)]
fn empty_tx_rbf() -> TxRbfHistory {
    TxRbfHistory {
        replacements: None,
        replaces: None,
    }
}

fn strip_api_prefix<'a>(path_segments: &'a [&'a str]) -> &'a [&'a str] {
    match path_segments {
        ["api", rest @ ..] => rest,
        other => other,
    }
}

fn nonempty(s: &str) -> Option<String> {
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::StatusCode;
    use serde_json::json;

    fn dispatch(path: &[&str]) -> Result<HttpResponse, HttpError> {
        handle_with_query("GET", path, None)
    }

    fn sample_info(hex: &str, rbf: bool, time: u64) -> RbfTxInfo {
        RbfTxInfo {
            txid: Txid::from_str(hex).expect("txid hex"),
            fee: 1000,
            vsize: 140.0,
            value: 50_000,
            rate: 1000.0 / 140.0,
            time,
            rbf,
            full_rbf: false,
            mined: false,
        }
    }

    #[test]
    fn replacements_empty_list_json() {
        assert_eq!(
            serde_json::to_value(replacement_trees(false)).unwrap(),
            json!([])
        );
        assert_eq!(
            serde_json::to_value(replacement_trees(true)).unwrap(),
            json!([])
        );
        let resp = dispatch(&["v1", "replacements"]).expect("replacements");
        assert_eq!(resp.status(), StatusCode::OK);
        let resp = handle_replacements(None).expect("handle replacements");
        assert_eq!(resp.status(), StatusCode::OK);
        let resp = dispatch(&["v1", "fullrbf", "replacements"]).expect("fullrbf");
        assert_eq!(resp.status(), StatusCode::OK);
        let resp = handle_fullrbf_replacements(None).expect("handle fullrbf");
        assert_eq!(resp.status(), StatusCode::OK);
        let resp = dispatch(&["v1", "replacements", ""]).expect("trailing slash");
        assert_eq!(resp.status(), StatusCode::OK);
        let empty = serde_json::to_value(empty_tx_rbf()).unwrap();
        assert_eq!(empty["replacements"], serde_json::Value::Null);
        assert_eq!(empty["replaces"], serde_json::Value::Null);
    }

    #[test]
    fn recorded_graph_lists_nonempty_replacement_tree() {
        let mut graph = RbfGraph::new();
        let old = sample_info(&"1".repeat(64), false, 100);
        let new = sample_info(&"2".repeat(64), true, 200);
        graph.record(vec![old.clone()], new.clone());
        let trees = trees_from_graph(&graph, false, None);
        assert!(!trees.is_empty(), "recorded replacement must list a tree");
        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0].tx.txid, new.txid.to_string());
        assert_eq!(trees[0].replaces.len(), 1);
        assert_eq!(trees[0].replaces[0].tx.txid, old.txid.to_string());
        assert!(trees[0].full_rbf);
        let full = trees_from_graph(&graph, true, None);
        assert_eq!(full.len(), 1);
        let history = history_from_graph(&graph, &new.txid).expect("replacer history");
        assert!(history.replacements.is_some());
        assert_eq!(
            history.replaces.as_deref(),
            Some([old.txid.to_string()].as_slice())
        );
        assert!(history_from_graph(&graph, &old.txid).is_some());
    }

    #[test]
    fn tx_rbf_unknown_txid_is_not_found() {
        let txid = "0".repeat(64);
        assert!(matches!(tx_rbf(&txid, None), TxRbfOutcome::NotFound));
        let err = handle_tx_rbf(&txid, None).expect_err("unknown txid");
        assert_eq!(err.0, StatusCode::NOT_FOUND);
        let graph = RbfGraph::new();
        let id = Txid::from_str(&txid).expect("txid hex");
        assert!(history_from_graph(&graph, &id).is_none());
        let other = sample_info(&"3".repeat(64), true, 1);
        let mut graph = RbfGraph::new();
        graph.record(vec![sample_info(&"4".repeat(64), true, 1)], other.clone());
        assert!(history_from_graph(&graph, &id).is_none());
    }

    #[test]
    fn tx_rbf_unknown_txid_not_found_or_empty_tree() {
        let txid = "0".repeat(64);
        match tx_rbf(&txid, None) {
            TxRbfOutcome::NotFound => {}
            TxRbfOutcome::Empty(history) => {
                assert!(history.replacements.is_none());
                assert!(history.replaces.is_none());
                let value = serde_json::to_value(&history).unwrap();
                assert_eq!(value["replacements"], serde_json::Value::Null);
                assert_eq!(value["replaces"], serde_json::Value::Null);
            }
            TxRbfOutcome::BadTxid => panic!("64 hex zeros is a valid txid"),
        }
        match dispatch(&["v1", "tx", txid.as_str(), "rbf"]) {
            Ok(resp) => {
                assert_eq!(resp.status(), StatusCode::OK);
            }
            Err(err) => assert_eq!(err.0, StatusCode::NOT_FOUND),
        }
        let err = handle_tx_rbf("not-a-txid", None).expect_err("bad txid");
        assert_eq!(err.0, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn rbf_path_routing_does_not_collide_with_get_tx() {
        let txid = "0".repeat(64);
        assert!(matches!(
            rbf_route(&["v1", "replacements"]),
            Some(RbfRoute::Replacements {
                only_full_rbf: false,
                ..
            })
        ));
        assert!(matches!(
            rbf_route(&["v1", "fullrbf", "replacements"]),
            Some(RbfRoute::Replacements {
                only_full_rbf: true,
                ..
            })
        ));
        assert!(matches!(
            rbf_route(&["v1", "tx", txid.as_str(), "rbf"]),
            Some(RbfRoute::TxRbf { .. })
        ));
        assert!(matches!(
            rbf_route(&["api", "v1", "tx", txid.as_str(), "rbf"]),
            Some(RbfRoute::TxRbf { .. })
        ));
        assert_eq!(rbf_route(&["tx", txid.as_str()]), None);
        assert_eq!(rbf_route(&["tx", txid.as_str(), "rbf"]), None);
        assert_eq!(rbf_route(&["tx", txid.as_str(), "hex"]), None);
        assert_eq!(rbf_route(&["v1", "tx", txid.as_str()]), None);
        let err = dispatch(&["tx", txid.as_str()]).unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
    }
}
