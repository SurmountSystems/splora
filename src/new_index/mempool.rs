#[cfg(not(feature = "liquid"))]
use bitcoin::hashes::Hash;
use itertools::Itertools;

#[cfg(not(feature = "liquid"))]
use bitcoin::consensus::encode::serialize;
#[cfg(feature = "liquid")]
use elements::{AssetId, encode::serialize};

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::iter::FromIterator;
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::chain::{Network, OutPoint, Transaction, TxOut, Txid, TxidCompat, deserialize};
use crate::config::Config;
use crate::daemon::Daemon;
use crate::errors::*;
use crate::metrics::{GaugeVec, HistogramOpts, HistogramVec, MetricOpts, Metrics};
use crate::new_index::{
    ChainQuery, FundingInfo, ScriptStats, SpendingInfo, SpendingInput, TxHistoryInfo, Utxo,
    compute_script_hash, schema::FullHash,
};
use crate::util::fees::{TxFeeInfo, make_fee_histogram};
use crate::util::{Bytes, extract_tx_prevouts, full_hash, has_prevout, is_spendable};

#[cfg(feature = "liquid")]
use crate::elements::asset;

/// Fee, size, and flags for one tx in a replacement graph. REST maps this to JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct RbfTxInfo {
    pub txid: Txid,
    pub fee: u64,
    pub vsize: f64,
    pub value: u64,
    pub rate: f64,
    pub time: u64,
    pub rbf: bool,
    pub full_rbf: bool,
    pub mined: bool,
}

/// Replacement edges recorded when a mempool tx is replaced.
#[derive(Debug, Default, Clone)]
pub struct RbfGraph {
    infos: HashMap<Txid, RbfTxInfo>,
    replaced_by: HashMap<Txid, Txid>,
    replaces: HashMap<Txid, Vec<Txid>>,
    /// Replacer txids, oldest first.
    order: Vec<Txid>,
}

impl RbfGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn contains(&self, txid: &Txid) -> bool {
        self.infos.contains_key(txid)
    }

    pub fn tx(&self, txid: &Txid) -> Option<&RbfTxInfo> {
        self.infos.get(txid)
    }

    pub fn replaced_by(&self, txid: &Txid) -> Option<Txid> {
        self.replaced_by.get(txid).copied()
    }

    pub fn replaces(&self, txid: &Txid) -> Option<&[Txid]> {
        self.replaces.get(txid).map(|ids| ids.as_slice())
    }

    pub fn root_of(&self, txid: &Txid) -> Option<Txid> {
        if !self.infos.contains_key(txid) {
            return None;
        }
        let mut cur = *txid;
        for _ in 0..1024 {
            match self.replaced_by.get(&cur) {
                Some(next) if *next != cur => cur = *next,
                _ => break,
            }
        }
        Some(cur)
    }

    /// Current tree roots, newest first. `after` skips that root and older.
    pub fn recent_roots(&self, only_full_rbf: bool, after: Option<&Txid>) -> Vec<Txid> {
        const LIMIT: usize = 25;
        let after_root = after.and_then(|txid| self.root_of(txid));
        let mut ready = after_root.is_none();
        let mut used = HashSet::new();
        let mut trees = Vec::new();
        for replacer in self.order.iter().rev() {
            let Some(root) = self.root_of(replacer) else {
                continue;
            };
            if Some(root) == after_root {
                ready = true;
                continue;
            }
            if !ready || !used.insert(root) {
                continue;
            }
            if only_full_rbf && !self.tree_is_full_rbf(&root) {
                continue;
            }
            trees.push(root);
            if trees.len() >= LIMIT {
                break;
            }
        }
        trees
    }

    /// Record that `replaced_by` took the place of `replaced` (shared inputs).
    pub fn record(&mut self, replaced: Vec<RbfTxInfo>, mut replaced_by: RbfTxInfo) {
        if replaced.is_empty() {
            return;
        }
        if self.replaces.contains_key(&replaced_by.txid) {
            return;
        }
        if !replaced
            .iter()
            .any(|tx| !self.replaced_by.contains_key(&tx.txid))
        {
            return;
        }
        replaced_by.full_rbf = replaced.iter().any(|tx| !tx.rbf);
        let new_id = replaced_by.txid;
        self.infos.insert(new_id, replaced_by);
        let mut child_ids = Vec::new();
        for tx in replaced {
            if self.replaced_by.contains_key(&tx.txid) {
                continue;
            }
            self.replaced_by.insert(tx.txid, new_id);
            child_ids.push(tx.txid);
            self.infos.entry(tx.txid).or_insert(tx);
        }
        if child_ids.is_empty() {
            self.infos.remove(&new_id);
            return;
        }
        self.replaces.insert(new_id, child_ids);
        self.order.push(new_id);
    }

    fn tree_is_full_rbf(&self, root: &Txid) -> bool {
        self.tree_is_full_rbf_bounded(root, 0)
    }

    fn tree_is_full_rbf_bounded(&self, root: &Txid, depth: u32) -> bool {
        const MAX_DEPTH: u32 = 1024;
        if depth > MAX_DEPTH {
            return false;
        }
        if self.tx(root).is_some_and(|tx| tx.full_rbf) {
            return true;
        }
        self.replaces(root).is_some_and(|children| {
            children.iter().any(|child| {
                self.tx(child).is_some_and(|tx| !tx.rbf)
                    || self.tree_is_full_rbf_bounded(child, depth + 1)
            })
        })
    }
}

struct PendingRbf {
    info: RbfTxInfo,
    conflict_ids: Vec<Txid>,
    conflict_removed: Vec<RbfTxInfo>,
}

fn tx_signals_rbf(tx: &Transaction) -> bool {
    tx.input
        .iter()
        .any(|txin| txin.sequence.to_consensus_u32() < 0xfffffffe)
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn rbf_info_from_fee(
    txid: Txid,
    feeinfo: &TxFeeInfo,
    value: u64,
    time: u64,
    rbf: bool,
) -> RbfTxInfo {
    let vsize = f64::from(feeinfo.vsize);
    RbfTxInfo {
        txid,
        fee: feeinfo.fee,
        vsize,
        value,
        rate: if vsize > 0.0 {
            feeinfo.fee as f64 / vsize
        } else {
            0.0
        },
        time,
        rbf,
        full_rbf: false,
        mined: false,
    }
}

pub struct Mempool {
    chain: Arc<ChainQuery>,
    config: Arc<Config>,
    txstore: BTreeMap<Txid, Transaction>,
    feeinfo: HashMap<Txid, TxFeeInfo>,
    history: HashMap<FullHash, Vec<TxHistoryInfo>>, // ScriptHash -> {history_entries}
    edges: HashMap<OutPoint, (Txid, u32)>,          // OutPoint -> (spending_txid, spending_vin)
    recent: VecDeque<TxOverview>,                   // The N most recent txs to enter the mempool
    backlog_stats: (BacklogStats, Instant),
    rbf: RbfGraph,
    /// Spends of txs dropped in this update cycle, keyed by the spent outpoint.
    recent_removed: HashMap<OutPoint, RbfTxInfo>,
    seen_at: HashMap<Txid, u64>,
    tx_value: HashMap<Txid, u64>,

    // monitoring
    latency: HistogramVec, // mempool requests latency
    delta: HistogramVec,   // # of added/removed txs
    count: GaugeVec,       // current state of the mempool

    // elements only
    #[cfg(feature = "liquid")]
    pub asset_history: HashMap<AssetId, Vec<TxHistoryInfo>>,
    #[cfg(feature = "liquid")]
    pub asset_issuance: HashMap<AssetId, asset::AssetRow>,
}

// A simplified transaction view used for the list of most recent transactions
#[derive(Serialize)]
pub struct TxOverview {
    txid: Txid,
    fee: u64,
    vsize: u32,
    #[cfg(not(feature = "liquid"))]
    value: u64,
}

impl Mempool {
    pub fn new(chain: Arc<ChainQuery>, metrics: &Metrics, config: Arc<Config>) -> Self {
        Mempool {
            chain,
            txstore: BTreeMap::new(),
            feeinfo: HashMap::new(),
            history: HashMap::new(),
            edges: HashMap::new(),
            recent: VecDeque::with_capacity(config.mempool_recent_txs_size),
            rbf: RbfGraph::new(),
            recent_removed: HashMap::new(),
            seen_at: HashMap::new(),
            tx_value: HashMap::new(),
            backlog_stats: (
                BacklogStats::default(),
                Instant::now() - Duration::from_secs(config.mempool_backlog_stats_ttl),
            ),
            latency: metrics.histogram_vec(
                HistogramOpts::new("mempool_latency", "Mempool requests latency (in seconds)"),
                &["part"],
            ),
            delta: metrics.histogram_vec(
                HistogramOpts::new("mempool_delta", "# of transactions added/removed"),
                &["type"],
            ),
            count: metrics.gauge_vec(
                MetricOpts::new("mempool_count", "# of elements currently at the mempool"),
                &["type"],
            ),

            #[cfg(feature = "liquid")]
            asset_history: HashMap::new(),
            #[cfg(feature = "liquid")]
            asset_issuance: HashMap::new(),
            config,
        }
    }

    pub fn network(&self) -> Network {
        self.config.network_type
    }

    pub fn lookup_txn(&self, txid: &Txid) -> Option<Transaction> {
        self.txstore.get(txid).cloned()
    }

    pub fn lookup_raw_txn(&self, txid: &Txid) -> Option<Bytes> {
        self.txstore.get(txid).map(serialize)
    }

    pub fn lookup_spend(&self, outpoint: &OutPoint) -> Option<SpendingInput> {
        self.edges.get(outpoint).map(|(txid, vin)| SpendingInput {
            txid: *txid,
            vin: *vin,
            confirmed: None,
        })
    }

    pub fn has_spend(&self, outpoint: &OutPoint) -> bool {
        self.edges.contains_key(outpoint)
    }

    pub fn get_tx_fee(&self, txid: &Txid) -> Option<u64> {
        Some(self.feeinfo.get(txid)?.fee)
    }

    pub fn has_unconfirmed_parents(&self, txid: &Txid) -> bool {
        let tx = match self.txstore.get(txid) {
            Some(tx) => tx,
            None => return false,
        };
        tx.input
            .iter()
            .any(|txin| self.txstore.contains_key(&txin.previous_output.txid))
    }

    pub fn history(
        &self,
        scripthash: &[u8],
        last_seen_txid: Option<&Txid>,
        limit: usize,
    ) -> Vec<Transaction> {
        let _timer = self.latency.with_label_values(&["history"]).start_timer();
        self.history
            .get(scripthash)
            .map_or_else(std::vec::Vec::new, |entries| {
                self._history(entries, last_seen_txid, limit)
            })
    }

    pub fn history_txids_iter<'a>(&'a self, scripthash: &[u8]) -> impl Iterator<Item = Txid> + 'a {
        self.history
            .get(scripthash)
            .into_iter()
            .flat_map(|v| v.iter().map(|e| e.get_txid()).unique())
    }

    fn _history(
        &self,
        entries: &[TxHistoryInfo],
        last_seen_txid: Option<&Txid>,
        limit: usize,
    ) -> Vec<Transaction> {
        entries
            .iter()
            .map(|e| e.get_txid())
            .unique()
            // TODO seek directly to last seen tx without reading earlier rows
            .skip_while(|txid| {
                // skip until we reach the last_seen_txid
                last_seen_txid.is_some_and(|last_seen_txid| last_seen_txid != txid)
            })
            .skip(match last_seen_txid {
                Some(_) => 1, // skip the last_seen_txid itself
                None => 0,
            })
            .take(limit)
            .map(|txid| self.txstore.get(&txid).expect("missing mempool tx"))
            .cloned()
            .collect()
    }

    pub fn history_group(
        &self,
        scripthashes: &[[u8; 32]],
        last_seen_txid: Option<&Txid>,
        limit: usize,
    ) -> Vec<Transaction> {
        let _timer = self
            .latency
            .with_label_values(&["history_group"])
            .start_timer();
        scripthashes
            .iter()
            .filter_map(|scripthash| self.history.get(&scripthash[..]))
            .flat_map(|entries| entries.iter())
            .map(|e| e.get_txid())
            .unique()
            // TODO seek directly to last seen tx without reading earlier rows
            .skip_while(|txid| {
                // skip until we reach the last_seen_txid
                last_seen_txid.is_some_and(|last_seen_txid| last_seen_txid != txid)
            })
            .skip(match last_seen_txid {
                Some(_) => 1, // skip the last_seen_txid itself
                None => 0,
            })
            .take(limit)
            .map(|txid| self.txstore.get(&txid).expect("missing mempool tx"))
            .cloned()
            .collect()
    }

    pub fn history_txids_iter_group<'a>(
        &'a self,
        scripthashes: &'a [[u8; 32]],
    ) -> impl Iterator<Item = Txid> + 'a {
        scripthashes
            .iter()
            .filter_map(move |scripthash| self.history.get(&scripthash[..]))
            .flat_map(|entries| entries.iter())
            .map(|entry| entry.get_txid())
            .unique()
    }

    pub fn history_txids(&self, scripthash: &[u8], limit: usize) -> Vec<Txid> {
        let _timer = self
            .latency
            .with_label_values(&["history_txids"])
            .start_timer();
        match self.history.get(scripthash) {
            None => vec![],
            Some(entries) => entries
                .iter()
                .map(|e| e.get_txid())
                .unique()
                .take(limit)
                .collect(),
        }
    }

    pub fn utxo(&self, scripthash: &[u8]) -> Vec<Utxo> {
        let _timer = self.latency.with_label_values(&["utxo"]).start_timer();
        let entries = match self.history.get(scripthash) {
            None => return vec![],
            Some(entries) => entries,
        };

        entries
            .iter()
            .filter_map(|entry| match entry {
                TxHistoryInfo::Funding(info) => {
                    // Liquid requires some additional information from the txo that's not available in the TxHistoryInfo index.
                    #[cfg(feature = "liquid")]
                    let txo = self.lookup_txo(&entry.get_funded_outpoint())?;

                    Some(Utxo {
                        txid: deserialize(&info.txid).expect("invalid txid"),
                        vout: info.vout,
                        value: info.value,
                        confirmed: None,

                        #[cfg(feature = "liquid")]
                        asset: txo.asset,
                        #[cfg(feature = "liquid")]
                        nonce: txo.nonce,
                        #[cfg(feature = "liquid")]
                        witness: txo.witness,
                    })
                }
                TxHistoryInfo::Spending(_) => None,
                #[cfg(feature = "liquid")]
                TxHistoryInfo::Issuing(_)
                | TxHistoryInfo::Burning(_)
                | TxHistoryInfo::Pegin(_)
                | TxHistoryInfo::Pegout(_) => unreachable!(),
            })
            .filter(|utxo| !self.has_spend(&OutPoint::from(utxo)))
            .collect()
    }

    // @XXX avoid code duplication with ChainQuery::stats()?
    pub fn stats(&self, scripthash: &[u8]) -> ScriptStats {
        let _timer = self.latency.with_label_values(&["stats"]).start_timer();
        let mut stats = ScriptStats::default();
        let mut seen_txids = HashSet::new();

        let entries = match self.history.get(scripthash) {
            None => return stats,
            Some(entries) => entries,
        };

        for entry in entries {
            if seen_txids.insert(entry.get_txid()) {
                stats.tx_count += 1;
            }

            match entry {
                #[cfg(not(feature = "liquid"))]
                TxHistoryInfo::Funding(info) => {
                    stats.funded_txo_count += 1;
                    stats.funded_txo_sum += info.value;
                }

                #[cfg(not(feature = "liquid"))]
                TxHistoryInfo::Spending(info) => {
                    stats.spent_txo_count += 1;
                    stats.spent_txo_sum += info.value;
                }

                // Elements
                #[cfg(feature = "liquid")]
                TxHistoryInfo::Funding(_) => {
                    stats.funded_txo_count += 1;
                }
                #[cfg(feature = "liquid")]
                TxHistoryInfo::Spending(_) => {
                    stats.spent_txo_count += 1;
                }
                #[cfg(feature = "liquid")]
                TxHistoryInfo::Issuing(_)
                | TxHistoryInfo::Burning(_)
                | TxHistoryInfo::Pegin(_)
                | TxHistoryInfo::Pegout(_) => unreachable!(),
            };
        }

        stats
    }

    // Get all txids in the mempool
    pub fn txids(&self) -> Vec<&Txid> {
        let _timer = self.latency.with_label_values(&["txids"]).start_timer();
        self.txstore.keys().collect()
    }

    // Get n txids after the given txid in the mempool
    pub fn txids_page(&self, n: usize, start: Option<Txid>) -> Vec<&Txid> {
        let _timer = self
            .latency
            .with_label_values(&["txids_page"])
            .start_timer();
        let start_bound = match start {
            Some(txid) => Excluded(txid),
            None => Unbounded,
        };

        self.txstore
            .range((start_bound, Unbounded))
            .take(n)
            .map(|(k, _v)| k)
            .collect()
    }

    // Get all txs in the mempool
    pub fn txs(&self) -> Vec<Transaction> {
        let _timer = self.latency.with_label_values(&["txs"]).start_timer();
        self.txstore.values().cloned().collect()
    }

    // Get n txs after the given txid in the mempool
    pub fn txs_page(&self, n: usize, start: Option<Txid>) -> Vec<Transaction> {
        let _timer = self.latency.with_label_values(&["txs_page"]).start_timer();
        let mut page = Vec::with_capacity(n);
        let start_bound = match start {
            Some(txid) => Excluded(txid),
            None => Unbounded,
        };

        self.txstore
            .range((start_bound, Unbounded))
            .take(n)
            .for_each(|(_, value)| {
                page.push(value.clone());
            });

        page
    }

    // Get an overview of the most recent transactions
    pub fn recent_txs_overview(&self) -> Vec<&TxOverview> {
        // We don't bother ever deleting elements from the recent list.
        // It may contain outdated txs that are no longer in the mempool,
        // until they get pushed out by newer transactions.
        self.recent.iter().collect()
    }

    pub fn backlog_stats(&self) -> &BacklogStats {
        &self.backlog_stats.0
    }

    pub fn unique_txids(&self) -> HashSet<Txid> {
        HashSet::from_iter(self.txstore.keys().cloned())
    }

    pub fn rbf_graph(&self) -> &RbfGraph {
        &self.rbf
    }

    fn rbf_tx_info(&self, txid: Txid) -> Option<RbfTxInfo> {
        if let Some(info) = self.rbf.tx(&txid) {
            return Some(info.clone());
        }
        let tx = self.txstore.get(&txid)?;
        let feeinfo = self.feeinfo.get(&txid)?;
        let value = self.tx_value.get(&txid).copied().unwrap_or(0);
        let time = self.seen_at.get(&txid).copied().unwrap_or(0);
        Some(rbf_info_from_fee(
            txid,
            feeinfo,
            value,
            time,
            tx_signals_rbf(tx),
        ))
    }

    fn pending_rbf(
        &self,
        txid: Txid,
        tx: &Transaction,
        feeinfo: &TxFeeInfo,
        value: u64,
        time: u64,
    ) -> Option<PendingRbf> {
        let mut seen = HashSet::new();
        let mut conflict_ids = Vec::new();
        let mut conflict_removed = Vec::new();
        for txi in tx.input.iter().filter(|txi| has_prevout(txi)) {
            let outpoint = txi.previous_output;
            if let Some((conflict_id, _)) = self.edges.get(&outpoint)
                && *conflict_id != txid
                && seen.insert(*conflict_id)
            {
                conflict_ids.push(*conflict_id);
                if let Some(info) = self.rbf_tx_info(*conflict_id) {
                    conflict_removed.push(info);
                }
            }
            if let Some(info) = self.recent_removed.get(&outpoint)
                && info.txid != txid
                && seen.insert(info.txid)
            {
                conflict_ids.push(info.txid);
                conflict_removed.push(info.clone());
            }
        }
        if conflict_removed.is_empty() {
            return None;
        }
        Some(PendingRbf {
            info: rbf_info_from_fee(txid, feeinfo, value, time, tx_signals_rbf(tx)),
            conflict_ids,
            conflict_removed,
        })
    }

    pub fn update(mempool: &RwLock<Mempool>, daemon: &Daemon) -> Result<()> {
        // 1. Start the metrics timer and get the current mempool txids
        // [LOCK] Takes read lock for whole scope.
        let (_timer, old_txids) = {
            let mempool = mempool.read().unwrap();
            (
                mempool.latency.with_label_values(&["update"]).start_timer(),
                mempool.unique_txids(),
            )
        };

        // 2. Get all the mempool txids from the RPC.
        // [LOCK] No lock taken. Wait for RPC request. Get lists of remove/add txes.
        let all_txids = daemon
            .getmempooltxids()
            .chain_err(|| "failed to update mempool from daemon")?;
        let txids_to_remove: HashSet<&Txid> = old_txids.difference(&all_txids).collect();
        let txids_to_add: Vec<&Txid> = all_txids.difference(&old_txids).collect();

        // 3. Remove missing transactions. Even if we are unable to download new transactions from
        // the daemon, we still want to remove the transactions that are no longer in the mempool.
        // [LOCK] Write lock is released at the end of the call to remove().
        mempool.write().unwrap().remove(txids_to_remove);

        // 4. Download the new transactions from the daemon's mempool
        // [LOCK] No lock taken, waiting for RPC response.
        let txs_to_add = daemon
            .gettransactions(&txids_to_add)
            .chain_err(|| format!("failed to get {} transactions", txids_to_add.len()))?;

        // 4. Update local mempool to match daemon's state
        // [LOCK] Takes Write lock for whole scope.
        {
            let mut mempool = mempool.write().unwrap();
            // Add new transactions
            if txs_to_add.len() > mempool.add(txs_to_add) {
                debug!("Mempool update added less transactions than expected");
            }

            mempool
                .count
                .with_label_values(&["txs"])
                .set(mempool.txstore.len() as f64);

            // Update cached backlog stats (if expired)
            if mempool.backlog_stats.1.elapsed()
                > Duration::from_secs(mempool.config.mempool_backlog_stats_ttl)
            {
                let _timer = mempool
                    .latency
                    .with_label_values(&["update_backlog_stats"])
                    .start_timer();
                mempool.backlog_stats = (BacklogStats::new(&mempool.feeinfo), Instant::now());
            }

            Ok(())
        }
    }

    pub fn add_by_txid(&mut self, daemon: &Daemon, txid: &Txid) -> Result<()> {
        if !self.txstore.contains_key(txid)
            && let Ok(tx) = daemon.getmempooltx(txid)
            && self.add(vec![tx]) == 0
        {
            return Err(
                format!("Unable to add {txid} to mempool likely due to missing parents.").into(),
            );
        }
        Ok(())
    }

    /// Add transactions to the mempool.
    ///
    /// The return value is the number of transactions processed.
    #[must_use = "Must deal with [[input vec's length]] > [[result]]."]
    fn add(&mut self, txs: Vec<Transaction>) -> usize {
        self.delta
            .with_label_values(&["add"])
            .observe(txs.len() as f64);
        let _timer = self.latency.with_label_values(&["add"]).start_timer();
        let txlen = txs.len();
        if txlen == 0 {
            return 0;
        }
        debug!("Adding {} transactions to Mempool", txlen);

        let mut txids = Vec::with_capacity(txs.len());
        // Phase 1: add to txstore
        for tx in txs {
            let txid = tx.get_txid();
            // Only push if it doesn't already exist.
            // This is important now that update doesn't lock during
            // the entire function body.
            if self.txstore.insert(txid, tx).is_none() {
                txids.push(txid);
            }
        }

        // Phase 2: index history and spend edges (some txos can be missing)
        let txos = self.lookup_txos(&self.get_prevouts(&txids));

        // Count how many transactions were actually processed.
        let mut processed_count = 0;

        // Phase 3: Iterate over the transactions and do the following:
        // 1. Find all of the TxOuts of each input parent using `txos`
        // 2. If any parent wasn't found, skip parsing this transaction
        // 3. Insert TxFeeInfo into info.
        // 4. Push TxOverview into recent tx queue.
        // 5. Create the Spend and Fund TxHistory structs for inputs + outputs
        // 6. Insert all TxHistory into history.
        // 7. Insert the tx edges into edges (HashMap of (Outpoint, (Txid, vin)))
        // 8. (Liquid only) Parse assets of tx.
        for txid in txids {
            let tx = self.txstore.get(&txid).expect("missing tx from txstore");

            let prevouts = match extract_tx_prevouts(tx, &txos) {
                Ok(v) => v,
                Err(e) => {
                    warn!("Skipping tx {txid} missing parent error: {e}");
                    continue;
                }
            };
            let txid_bytes = full_hash(txid.as_byte_array());

            // Get feeinfo for caching and recent tx overview
            let feeinfo = TxFeeInfo::new(tx, &prevouts, self.config.network_type);

            #[cfg(not(feature = "liquid"))]
            let value: u64 = prevouts
                .values()
                .map(|prevout| prevout.value.to_sat())
                .sum();
            #[cfg(feature = "liquid")]
            let value: u64 = 0;
            let time = *self.seen_at.entry(txid).or_insert_with(unix_secs);
            self.tx_value.insert(txid, value);
            if let Some(pending) = self.pending_rbf(txid, tx, &feeinfo, value, time)
                && !pending.conflict_ids.is_empty()
            {
                for txi in tx.input.iter().filter(|txi| has_prevout(txi)) {
                    self.recent_removed.remove(&txi.previous_output);
                }
                self.rbf.record(pending.conflict_removed, pending.info);
            }

            // recent is a capped VecDeque: newest at the front, oldest dropped from the back.
            push_front_capped(
                &mut self.recent,
                self.config.mempool_recent_txs_size,
                TxOverview {
                    txid,
                    fee: feeinfo.fee,
                    vsize: feeinfo.vsize,
                    #[cfg(not(feature = "liquid"))]
                    value,
                },
            );

            self.feeinfo.insert(txid, feeinfo);

            // An iterator over (ScriptHash, TxHistoryInfo)
            let spending = prevouts.into_iter().map(|(input_index, prevout)| {
                let txi = tx.input.get(input_index as usize).unwrap();
                #[cfg(not(feature = "liquid"))]
                let value = prevout.value.to_sat();
                #[cfg(feature = "liquid")]
                let value = prevout.value;
                (
                    compute_script_hash(&prevout.script_pubkey),
                    TxHistoryInfo::Spending(SpendingInfo {
                        txid: txid_bytes,
                        vin: input_index,
                        prev_txid: full_hash(txi.previous_output.txid.as_byte_array()),
                        prev_vout: txi.previous_output.vout,
                        value,
                    }),
                )
            });

            let config = &self.config;

            // An iterator over (ScriptHash, TxHistoryInfo)
            let funding = tx
                .output
                .iter()
                .enumerate()
                .filter(|(_, txo)| is_spendable(txo) || config.index_unspendables)
                .map(|(index, txo)| {
                    #[cfg(not(feature = "liquid"))]
                    let value = txo.value.to_sat();
                    #[cfg(feature = "liquid")]
                    let value = txo.value;
                    (
                        compute_script_hash(&txo.script_pubkey),
                        TxHistoryInfo::Funding(FundingInfo {
                            txid: txid_bytes,
                            vout: index as u32,
                            value,
                        }),
                    )
                });

            // Index funding/spending history entries and spend edges
            for (scripthash, entry) in funding.chain(spending) {
                self.history.entry(scripthash).or_default().push(entry);
            }
            for (i, txi) in tx.input.iter().enumerate() {
                self.edges.insert(txi.previous_output, (txid, i as u32));
            }

            // Index issued assets & native asset pegins/pegouts/burns
            #[cfg(feature = "liquid")]
            asset::index_mempool_tx_assets(
                tx,
                self.config.network_type,
                self.config.parent_network,
                &mut self.asset_history,
                &mut self.asset_issuance,
            );

            processed_count += 1;
        }

        processed_count
    }

    /// Returns None if the lookup fails (mempool transaction RBF-ed etc.)
    pub fn lookup_txo(&self, outpoint: &OutPoint) -> Option<TxOut> {
        let mut outpoints = BTreeSet::new();
        outpoints.insert(*outpoint);
        // This can possibly be None now
        self.lookup_txos(&outpoints).remove(outpoint)
    }

    /// For a given set of OutPoints, return a HashMap<OutPoint, TxOut>
    ///
    /// Not all OutPoints from mempool transactions are guaranteed to be there.
    /// Ensure you deal with the None case in your logic.
    pub fn lookup_txos(&self, outpoints: &BTreeSet<OutPoint>) -> HashMap<OutPoint, TxOut> {
        let _timer = self
            .latency
            .with_label_values(&["lookup_txos"])
            .start_timer();

        let confirmed_txos = self.chain.lookup_avail_txos(outpoints);

        let mempool_txos = outpoints
            .iter()
            .filter(|outpoint| !confirmed_txos.contains_key(outpoint))
            .flat_map(|outpoint| {
                self.txstore
                    .get(&outpoint.txid)
                    .and_then(|tx| tx.output.get(outpoint.vout as usize).cloned())
                    .map(|txout| (*outpoint, txout))
                    .or_else(|| {
                        warn!("missing outpoint {:?}", outpoint);
                        None
                    })
            })
            .collect::<HashMap<OutPoint, TxOut>>();

        let mut txos = confirmed_txos;
        txos.extend(mempool_txos);
        txos
    }

    fn get_prevouts(&self, txids: &[Txid]) -> BTreeSet<OutPoint> {
        let _timer = self
            .latency
            .with_label_values(&["get_prevouts"])
            .start_timer();

        txids
            .iter()
            .map(|txid| self.txstore.get(txid).expect("missing mempool tx"))
            .flat_map(|tx| {
                tx.input
                    .iter()
                    .filter(|txin| has_prevout(txin))
                    .map(|txin| txin.previous_output)
            })
            .collect()
    }

    fn remove(&mut self, to_remove: HashSet<&Txid>) {
        self.delta
            .with_label_values(&["remove"])
            .observe(to_remove.len() as f64);
        let _timer = self.latency.with_label_values(&["remove"]).start_timer();

        // A later add() in this update cycle matches replacements by shared inputs.
        self.recent_removed.clear();
        let mut stash: Vec<(OutPoint, RbfTxInfo)> = Vec::new();
        for txid in &to_remove {
            if let Some(info) = self.rbf_tx_info(**txid)
                && let Some(tx) = self.txstore.get(*txid)
            {
                for txi in tx.input.iter().filter(|txi| has_prevout(txi)) {
                    stash.push((txi.previous_output, info.clone()));
                }
            }
        }
        for (outpoint, info) in stash {
            self.recent_removed.insert(outpoint, info);
        }

        for txid in &to_remove {
            self.txstore
                .remove(*txid)
                .unwrap_or_else(|| panic!("missing mempool tx {}", txid));

            self.feeinfo.remove(*txid).or_else(|| {
                warn!("missing mempool tx feeinfo {}", txid);
                None
            });
            self.seen_at.remove(*txid);
            self.tx_value.remove(*txid);
        }

        // TODO: make it more efficient (currently it takes O(|mempool|) time)
        self.history.retain(|_scripthash, entries| {
            entries.retain(|entry| !to_remove.contains(&entry.get_txid()));
            !entries.is_empty()
        });

        #[cfg(feature = "liquid")]
        asset::remove_mempool_tx_assets(
            &to_remove,
            &mut self.asset_history,
            &mut self.asset_issuance,
        );

        self.edges
            .retain(|_outpoint, (txid, _vin)| !to_remove.contains(txid));
    }

    #[cfg(feature = "liquid")]
    pub fn asset_history(&self, asset_id: &AssetId, limit: usize) -> Vec<Transaction> {
        let _timer = self
            .latency
            .with_label_values(&["asset_history"])
            .start_timer();
        self.asset_history
            .get(asset_id)
            .map_or_else(std::vec::Vec::new, |entries| {
                self._history(entries, None, limit)
            })
    }
}

#[derive(Serialize)]
pub struct BacklogStats {
    pub count: u32,
    pub vsize: u32,     // in virtual bytes (= weight/4)
    pub total_fee: u64, // in satoshis
    pub fee_histogram: Vec<(f32, u32)>,
}

impl BacklogStats {
    fn default() -> Self {
        BacklogStats {
            count: 0,
            vsize: 0,
            total_fee: 0,
            fee_histogram: vec![(0.0, 0)],
        }
    }

    fn new(feeinfo: &HashMap<Txid, TxFeeInfo>) -> Self {
        let (count, vsize, total_fee) = feeinfo
            .values()
            .fold((0, 0, 0), |(count, vsize, fee), feeinfo| {
                (count + 1, vsize + feeinfo.vsize, fee + feeinfo.fee)
            });

        BacklogStats {
            count,
            vsize,
            total_fee,
            fee_histogram: make_fee_histogram(feeinfo.values().collect()),
        }
    }
}

/// Newest at the front. When `cap` is exceeded, drop the oldest (back). Cap 0 stores nothing.
fn push_front_capped<T>(q: &mut VecDeque<T>, cap: usize, item: T) {
    if cap == 0 {
        return;
    }
    q.push_front(item);
    while q.len() > cap {
        q.pop_back();
    }
}

#[cfg(test)]
mod tests {
    use super::push_front_capped;
    use std::collections::VecDeque;

    #[test]
    fn recent_queue_evicts_oldest_when_over_cap() {
        let mut q = VecDeque::new();
        push_front_capped(&mut q, 2, 1);
        push_front_capped(&mut q, 2, 2);
        push_front_capped(&mut q, 2, 3);
        assert_eq!(q.iter().copied().collect::<Vec<_>>(), vec![3, 2]);
    }

    #[test]
    fn recent_queue_cap_zero_stores_nothing() {
        let mut q = VecDeque::new();
        push_front_capped(&mut q, 0, 1);
        assert!(q.is_empty());
    }

    #[test]
    fn rbf_graph_tree_is_full_rbf_terminates_on_cycle() {
        use super::{RbfGraph, RbfTxInfo};
        use crate::chain::Txid;
        use std::str::FromStr;

        let a = Txid::from_str(&"1".repeat(64)).unwrap();
        let b = Txid::from_str(&"2".repeat(64)).unwrap();
        let mut graph = RbfGraph::new();
        let mk = |txid| RbfTxInfo {
            txid,
            fee: 1000,
            vsize: 140.0,
            value: 50_000,
            rate: 7.0,
            time: 1,
            rbf: true,
            full_rbf: false,
            mined: false,
        };
        graph.infos.insert(a, mk(a));
        graph.infos.insert(b, mk(b));
        graph.replaces.insert(a, vec![b]);
        graph.replaces.insert(b, vec![a]);
        assert!(!graph.tree_is_full_rbf(&a));
    }

    #[test]
    fn rbf_graph_tree_is_full_rbf_stops_at_depth_1024() {
        use super::{RbfGraph, RbfTxInfo};
        use crate::chain::Txid;
        use std::str::FromStr;

        fn mk(txid: Txid) -> RbfTxInfo {
            RbfTxInfo {
                txid,
                fee: 1000,
                vsize: 140.0,
                value: 50_000,
                rate: 7.0,
                time: 1,
                rbf: true,
                full_rbf: false,
                mined: false,
            }
        }

        fn txid_n(n: u32) -> Txid {
            Txid::from_str(&format!("{n:064x}")).expect("txid hex")
        }

        let mut graph = RbfGraph::new();
        for n in 0..=1025 {
            let id = txid_n(n);
            graph.infos.insert(id, mk(id));
        }
        for n in 0..1025 {
            graph.replaces.insert(txid_n(n), vec![txid_n(n + 1)]);
        }
        let root = txid_n(0);
        assert!(!graph.tree_is_full_rbf_bounded(&root, 1025));
        assert!(!graph.tree_is_full_rbf(&root));
    }

    #[test]
    fn rbf_graph_tree_is_full_rbf_misses_full_rbf_past_depth_1024() {
        use super::{RbfGraph, RbfTxInfo};
        use crate::chain::Txid;
        use std::str::FromStr;

        fn mk(txid: Txid, full_rbf: bool) -> RbfTxInfo {
            RbfTxInfo {
                txid,
                fee: 1000,
                vsize: 140.0,
                value: 50_000,
                rate: 7.0,
                time: 1,
                rbf: true,
                full_rbf,
                mined: false,
            }
        }

        fn txid_n(n: u32) -> Txid {
            Txid::from_str(&format!("{n:064x}")).expect("txid hex")
        }

        let mut graph = RbfGraph::new();
        for n in 0..=1025 {
            let id = txid_n(n);
            graph.infos.insert(id, mk(id, n == 1025));
        }
        for n in 0..1025 {
            graph.replaces.insert(txid_n(n), vec![txid_n(n + 1)]);
        }
        let root = txid_n(0);
        assert!(!graph.tree_is_full_rbf(&root));
        assert!(graph.tree_is_full_rbf(&txid_n(1)));
        assert!(graph.tx(&txid_n(1025)).is_some_and(|tx| tx.full_rbf));
    }
}
