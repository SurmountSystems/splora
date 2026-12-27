//! Tip gate: indexer health from indexed height/hash versus chain tip.

/// Networks whose lag threshold is two blocks.
pub const BITCOIN_TEST_NETWORK: &str = "bitcoin-test";

/// Default liquid lag threshold in blocks.
pub const DEFAULT_LIQUID_LAG_THRESHOLD: u64 = 30;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HealthStatus {
    pub network: String,
    pub indexed_height: u64,
    pub indexed_hash: String,
    pub chain_height: u64,
    pub chain_hash: String,
    pub initial_sync: bool,
    pub last_progress_unix: u64,
}

impl HealthStatus {
    pub fn lag(&self) -> u64 {
        self.chain_height.saturating_sub(self.indexed_height)
    }

    pub fn hashes_match(&self) -> bool {
        self.indexed_hash == self.chain_hash
    }

    /// False while initial_sync, when lag exceeds the network threshold, or
    /// when indexed_hash != chain_hash at that height (reorg).
    pub fn healthy(&self, liquid_lag_threshold: u64) -> bool {
        if self.initial_sync {
            return false;
        }
        if !self.hashes_match() {
            return false;
        }
        let max_lag = if self.network == BITCOIN_TEST_NETWORK {
            2
        } else {
            liquid_lag_threshold
        };
        self.lag() <= max_lag
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caught_up() -> HealthStatus {
        HealthStatus {
            network: BITCOIN_TEST_NETWORK.to_string(),
            indexed_height: 100,
            indexed_hash: "aa".into(),
            chain_height: 100,
            chain_hash: "aa".into(),
            initial_sync: false,
            last_progress_unix: 1,
        }
    }

    #[test]
    fn splora_tip_gate_blocks_lag_and_reorg() {
        let ok = caught_up();
        assert!(ok.healthy(DEFAULT_LIQUID_LAG_THRESHOLD));

        let mut lagging = caught_up();
        lagging.indexed_height = 97;
        assert!(!lagging.healthy(DEFAULT_LIQUID_LAG_THRESHOLD));

        let mut syncing = caught_up();
        syncing.initial_sync = true;
        assert!(!syncing.healthy(DEFAULT_LIQUID_LAG_THRESHOLD));

        let mut reorg = caught_up();
        reorg.indexed_hash = "bb".into();
        assert!(!reorg.healthy(DEFAULT_LIQUID_LAG_THRESHOLD));
    }
}
