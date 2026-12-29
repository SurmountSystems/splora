//! Named Core 32.2 JSON-RPC contract tests. Recorded fixtures, no live network.

use super::{
    classify_daemon_http_status, estimatesmartfee_sat_per_vbyte, map_proxied_rpc_error,
    parse_blockchain_info, parse_mempool_info, parse_network_info, parse_submitpackage_result,
    recv_status_line,
};
use crate::errors::ErrorKind;
use serde_json::Value;
use std::collections::HashMap;

fn fixture(name: &str) -> Value {
    let body = match name {
        "getblockchaininfo" => include_str!("../tests/fixtures/core-32.2-getblockchaininfo.json"),
        "getnetworkinfo" => include_str!("../tests/fixtures/core-32.2-getnetworkinfo.json"),
        "getmempoolinfo" => include_str!("../tests/fixtures/core-32.2-getmempoolinfo.json"),
        "estimatesmartfee" => include_str!("../tests/fixtures/core-32.2-estimatesmartfee.json"),
        "submitpackage" => include_str!("../tests/fixtures/core-32.2-submitpackage.json"),
        other => panic!("unknown Core 32.2 fixture {other}"),
    };
    serde_json::from_str(body).unwrap_or_else(|e| panic!("{name} fixture: {e}"))
}

#[test]
fn core_32_2_getblockchaininfo_parses() {
    let info = parse_blockchain_info(fixture("getblockchaininfo")).expect("blockchain info");
    assert_eq!(info.blocks, 925014);
    assert_eq!(info.headers, 925014);
    assert!(!info.pruned);
    assert_eq!(info.initialblockdownload, Some(false));
    assert!(
        (info.verificationprogress - 0.99999).abs() < 0.0001,
        "verificationprogress {}",
        info.verificationprogress
    );
}

#[test]
fn core_32_2_getnetworkinfo_parses() {
    let info = parse_network_info(fixture("getnetworkinfo")).expect("network info");
    assert_eq!(info.version, 320200);
    assert_eq!(info.subversion, "/Satoshi:32.2.0/");
    assert!(
        info.version >= 16_00_00,
        "32.2 still satisfies the 0.16+ floor {}",
        info.version
    );
    assert!(info.relayfee > 0.0);
}

#[test]
fn core_32_2_getmempoolinfo_loaded_parses() {
    let info = parse_mempool_info(fixture("getmempoolinfo")).expect("mempool info");
    assert!(info.loaded);
}

#[test]
fn core_32_2_estimatesmartfee_parses() {
    let reply = fixture("estimatesmartfee");
    let sat_per_vbyte = estimatesmartfee_sat_per_vbyte(&reply).expect("feerate");
    // 0.00001000 BTC/kvB * 100_000 = 1 sat/vB.
    assert!((sat_per_vbyte - 1.0).abs() < f64::EPSILON);
}

#[test]
fn core_32_2_submitpackage_parses() {
    let result = parse_submitpackage_result(fixture("submitpackage")).expect("submitpackage");
    assert_eq!(result.package_msg, "success");
    let wtxid = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let tx = result
        .tx_results
        .get(wtxid)
        .expect("tx-results keyed by wtxid");
    assert_eq!(
        tx.txid,
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
    );
    assert_eq!(tx.vsize, Some(141));
    let fees = tx.fees.as_ref().expect("fees");
    assert!((fees.base - 0.00000141).abs() < 1e-12);
    assert_eq!(
        result.replaced_transactions.as_deref(),
        Some(&[] as &[String])
    );
}

/// Core 32 `-rpcallowip` rejects a peer by closing the TCP connection (EOF),
/// not HTTP 403. Proxied REST maps that transport failure to DaemonUnavailable
/// (HTTP 504).
#[test]
fn core_32_2_rpcallowip_disconnect_maps_to_transport_error() {
    let eof = recv_status_line(None).expect_err("EOF is a disconnect");
    match eof.kind() {
        ErrorKind::Connection(msg) => {
            assert!(
                msg.contains("disconnected from daemon while receiving"),
                "unexpected connection message {msg}"
            );
        }
        other => panic!("EOF must be Connection, got {other:?}"),
    }

    let proxied = map_proxied_rpc_error("getblockchaininfo", eof);
    match proxied.kind() {
        ErrorKind::DaemonUnavailable(msg) => {
            assert!(
                msg.contains("getblockchaininfo failed"),
                "unexpected unavailable message {msg}"
            );
        }
        other => panic!("proxied EOF must be DaemonUnavailable (HTTP 504), got {other:?}"),
    }

    // Core 32 does not answer HTTP 403 on a rejected peer. A 403 body is not
    // occupancy (503) and not a missing daemon (504).
    let forbidden =
        classify_daemon_http_status("HTTP/1.1 403 Forbidden", String::new(), &HashMap::new())
            .expect_err("403 is not a successful RPC body");
    match forbidden.kind() {
        ErrorKind::DaemonUnavailable(_) => {
            panic!("HTTP 403 must not map to DaemonUnavailable / HTTP 504")
        }
        ErrorKind::DaemonBusy(_) => panic!("HTTP 403 must not map to DaemonBusy / HTTP 503"),
        ErrorKind::Connection(_) => panic!("HTTP 403 is not a connection drop"),
        _ => {}
    }
}
