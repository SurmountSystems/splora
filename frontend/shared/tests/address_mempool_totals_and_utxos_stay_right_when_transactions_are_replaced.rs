//! Address mempool totals and UTXOs stay right when transactions are replaced.
//!
//! Upstream `a87c4134ea1c208d8fa3d71c2d101758977a8503`: drop a removed
//! mempool transaction from the totals even when it is not in the loaded
//! list, and apply script-pubkey removals before additions so an RBF
//! replacement does not restore a spent input.

use splora_frontend_shared::wire::{AddressStats, Transaction, TxStatus, Utxo};

const ADDRESS: &str = "bc1qreplace";
const CONFIRMED_COIN: &str = "confirmed-coin";
const ORIG: &str = "orig-tx";
const RBF: &str = "rbf-tx";
const ELSEWHERE: &str = "bc1qelsewhere";

fn output_json(address: &str, value: u64) -> String {
    format!(
        r#"{{"scriptpubkey":"0014aa","scriptpubkey_asm":"OP_0","scriptpubkey_type":"v0_p2wpkh","scriptpubkey_address":"{address}","value":{value}}}"#
    )
}

fn vin_json(txid: &str, vout: u32, prevout: &str) -> String {
    format!(
        r#"{{"txid":"{txid}","vout":{vout},"prevout":{prevout},"scriptsig":"","scriptsig_asm":"","is_coinbase":false,"sequence":4294967295}}"#
    )
}

fn mempool_tx_json(txid: &str, vin: &str, vout: &str, fee: u64) -> String {
    format!(
        r#"{{"txid":"{txid}","version":2,"locktime":0,"vin":[{vin}],"vout":[{vout}],"size":180,"weight":720,"sigops":1,"fee":{fee},"status":{{"confirmed":false}}}}"#
    )
}

fn confirmed_prevout() -> String {
    output_json(ADDRESS, 100_000)
}

fn orig_tx() -> Transaction {
    let vin = vin_json(CONFIRMED_COIN, 0, &confirmed_prevout());
    let vout = format!(
        "{},{}",
        output_json(ADDRESS, 90_000),
        output_json(ELSEWHERE, 9_000)
    );
    serde_json::from_str(&mempool_tx_json(ORIG, &vin, &vout, 1_000)).unwrap()
}

fn rbf_tx() -> Transaction {
    let vin = vin_json(CONFIRMED_COIN, 0, &confirmed_prevout());
    let vout = format!(
        "{},{}",
        output_json(ADDRESS, 80_000),
        output_json(ELSEWHERE, 18_000)
    );
    serde_json::from_str(&mempool_tx_json(RBF, &vin, &vout, 2_000)).unwrap()
}

fn stats_with_orig_in_mempool() -> AddressStats {
    serde_json::from_str(&format!(
        r#"{{
            "address":"{ADDRESS}",
            "chain_stats":{{
                "tx_count":1,
                "funded_txo_count":1,
                "spent_txo_count":0,
                "funded_txo_sum":100000,
                "spent_txo_sum":0
            }},
            "mempool_stats":{{
                "tx_count":1,
                "funded_txo_count":1,
                "spent_txo_count":1,
                "funded_txo_sum":90000,
                "spent_txo_sum":100000
            }}
        }}"#
    ))
    .unwrap()
}

fn orig_change_utxo() -> Utxo {
    serde_json::from_str(
        r#"{"txid":"orig-tx","vout":0,"status":{"confirmed":false},"value":90000}"#,
    )
    .unwrap()
}

fn outpoint(utxo: &Utxo) -> (&str, u32, Option<u64>) {
    (utxo.txid.as_str(), utxo.vout, utxo.value)
}

fn has_outpoint(utxos: &[Utxo], txid: &str, vout: u32) -> bool {
    utxos
        .iter()
        .any(|utxo| utxo.txid == txid && utxo.vout == vout)
}

fn assert_mempool_matches_replacement(stats: &AddressStats) {
    let mempool = &stats.mempool_stats;
    assert_eq!(mempool.tx_count, 1);
    assert_eq!(mempool.funded_txo_count, 1);
    assert_eq!(mempool.spent_txo_count, 1);
    assert_eq!(mempool.funded_txo_sum, Some(80_000));
    assert_eq!(mempool.spent_txo_sum, Some(100_000));
    assert_eq!(stats.chain_stats.tx_count, 1);
    assert_eq!(stats.chain_stats.funded_txo_sum, Some(100_000));
}

#[test]
fn address_mempool_totals_and_utxos_stay_right_when_transactions_are_replaced() {
    let orig = orig_tx();
    let replacement = rbf_tx();
    let stats = stats_with_orig_in_mempool();
    let utxos = vec![orig_change_utxo()];

    let (after, utxos_after, loaded_after) = stats.after_mempool_replacements(
        &utxos,
        std::slice::from_ref(&orig),
        std::slice::from_ref(&orig),
        std::slice::from_ref(&replacement),
    );
    assert_mempool_matches_replacement(&after);
    assert_eq!(loaded_after.len(), 1);
    assert_eq!(loaded_after[0].txid, RBF);
    assert!(
        !has_outpoint(&utxos_after, CONFIRMED_COIN, 0),
        "RBF still spends the confirmed coin; removals first must not restore it"
    );
    assert!(
        !has_outpoint(&utxos_after, ORIG, 0),
        "replaced change must leave the UTXO set"
    );
    assert_eq!(utxos_after.len(), 1);
    assert_eq!(outpoint(&utxos_after[0]), (RBF, 0, Some(80_000)));
    assert_eq!(
        utxos_after[0].status,
        TxStatus {
            confirmed: false,
            block_height: None,
            block_hash: None,
            block_time: None,
        }
    );

    let (totals_only, utxos_unloaded, loaded_unloaded) = stats.after_mempool_replacements(
        &utxos,
        &[],
        std::slice::from_ref(&orig),
        std::slice::from_ref(&replacement),
    );
    assert_mempool_matches_replacement(&totals_only);
    assert_eq!(loaded_unloaded.len(), 1);
    assert_eq!(loaded_unloaded[0].txid, RBF);
    assert!(
        !has_outpoint(&utxos_unloaded, CONFIRMED_COIN, 0),
        "a spent input must not come back when the original is absent from the list"
    );
}
