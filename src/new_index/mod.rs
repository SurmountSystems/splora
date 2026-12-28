pub mod db;
mod fetch;
mod mempool;
pub mod precache;
pub mod price_history;
mod query;
pub mod schema;

use std::sync::LazyLock;

pub(crate) static THREAD_POOL: LazyLock<rayon::ThreadPool> = LazyLock::new(|| {
    rayon::ThreadPoolBuilder::new()
        .num_threads(0) // 0 = use number of logical CPUs
        .thread_name(|i| format!("electrs-worker-{}", i))
        .build()
        .expect("failed to create global rayon thread pool")
});

pub use self::db::{DB, DBRow};
pub use self::fetch::{BlockEntry, FetchFrom};
pub use self::mempool::{Mempool, RbfGraph, RbfTxInfo};
pub use self::query::Query;
pub use self::schema::{
    ChainQuery, FundingInfo, Indexer, ScriptStats, SpendingInfo, SpendingInput, Store,
    TxHistoryInfo, TxHistoryKey, TxHistoryRow, Utxo, compute_script_hash, parse_hash,
};
