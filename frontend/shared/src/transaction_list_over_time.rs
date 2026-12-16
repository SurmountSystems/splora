//! Visible txids on the recent transaction list as later batches arrive.
//!
//! The first list is the ids from the first batch. The later list puts the
//! second batch ahead of the first, newest first. Anchor text is the txid
//! argument itself, so the leading characters of a new txid are in that
//! text. This module does not read a GET body.

/// Txids visible after the first batch, then after the later batch.
///
/// `first` and `second` are the two batches the list receives. Neither
/// list is a fixed prefix. Each id is copied from those arguments.
pub fn updates_the_transaction_list_over_time<'a>(
    first: &[&'a str; 6],
    second: &[&'a str; 6],
) -> (Vec<&'a str>, Vec<&'a str>) {
    let after_first: Vec<&'a str> = first.iter().copied().collect();
    let mut after_second = Vec::with_capacity(first.len() + second.len());
    after_second.extend(second.iter().copied());
    after_second.extend(first.iter().copied());
    (after_first, after_second)
}

/// Banner shown while `transactionsError` is set on the block-tx list.
const ERROR_LOADING_DATA: &str = "Error loading data.";

/// Block-page and transaction-list views after a failed request then a later success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredLists<'a> {
    pub block_error_after_failure: Option<&'static str>,
    pub block_txids_after_failure: Vec<&'a str>,
    pub block_error_after_recovery: Option<&'static str>,
    pub block_txids_after_recovery: Vec<&'a str>,
    pub tx_list_after_failed_outspends: Vec<&'a str>,
    pub later_txids_with_outspends: Vec<&'a str>,
}

/// Block-tx page: a new request clears `transactionsError` before the fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BlockTxState<'a> {
    txids: Vec<&'a str>,
    error_banner: Option<&'static str>,
}

impl<'a> BlockTxState<'a> {
    fn new() -> Self {
        Self {
            txids: Vec::new(),
            error_banner: None,
        }
    }

    /// `this.transactionsError = null` at the start of each page request.
    fn start_request(&mut self) {
        self.error_banner = None;
    }

    fn finish(&mut self, page: &[&'a str], ok: bool) {
        if ok {
            self.txids = page.to_vec();
        } else {
            self.error_banner = Some(ERROR_LOADING_DATA);
            self.txids = Vec::new();
        }
    }
}

/// Transaction list: failed outspends are caught inside the inner request.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TxList<'a> {
    txids: Vec<&'a str>,
    outspends_attached: Vec<bool>,
}

impl<'a> TxList<'a> {
    fn loaded(txids: &[&'a str]) -> Self {
        Self {
            txids: txids.to_vec(),
            outspends_attached: vec![false; txids.len()],
        }
    }

    fn append(&mut self, txids: &[&'a str]) {
        for id in txids {
            if self.txids.iter().any(|have| *have == *id) {
                continue;
            }
            self.txids.push(*id);
            self.outspends_attached.push(false);
        }
    }

    /// Inner `catchError(() => of({ txIds, outspends: [] }))`. A failed batch
    /// does not complete the outer merge, so a later batch still attaches.
    fn fetch_outspends(&mut self, batch: &[&'a str], ok: bool) {
        if !ok {
            return;
        }
        for id in batch {
            if let Some(index) = self.txids.iter().position(|have| *have == *id) {
                self.outspends_attached[index] = true;
            }
        }
    }

    fn txids_with_outspends(&self) -> Vec<&'a str> {
        self.txids
            .iter()
            .copied()
            .zip(self.outspends_attached.iter().copied())
            .filter_map(|(id, attached)| attached.then_some(id))
            .collect()
    }
}

/// Recover the block transaction page and the transaction list after a failed request.
///
/// `later_block_page` is the block-tx page that loads after the failed request.
/// `listed_txids` are already on the transaction list when `/txs/outspends` fails.
/// `later_txids` arrive after that failure.
pub fn block_and_transaction_lists_recover_after_a_failed_request<'a>(
    later_block_page: &[&'a str],
    listed_txids: &[&'a str],
    later_txids: &[&'a str],
) -> RecoveredLists<'a> {
    let mut block = BlockTxState::new();
    block.start_request();
    block.finish(&[], false);
    let after_failure = block.clone();

    block.start_request();
    block.finish(later_block_page, true);

    let mut tx_list = TxList::loaded(listed_txids);
    tx_list.fetch_outspends(listed_txids, false);
    let tx_list_after_failed_outspends = tx_list.txids.clone();
    tx_list.append(later_txids);
    tx_list.fetch_outspends(later_txids, true);

    RecoveredLists {
        block_error_after_failure: after_failure.error_banner,
        block_txids_after_failure: after_failure.txids,
        block_error_after_recovery: block.error_banner,
        block_txids_after_recovery: block.txids,
        tx_list_after_failed_outspends,
        later_txids_with_outspends: tx_list.txids_with_outspends(),
    }
}
