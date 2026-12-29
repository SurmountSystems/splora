//! Parsers for mining hashrate JSON.
//!
//! `GET /api/v1/mining/hashrate/pools/:interval` is an array of
//! `{ timestamp, avgHashrate, share, poolName }`.
//! `GET /api/v1/mining/hashrate/:interval` is `{ hashrates, difficulty,
//! currentHashrate, currentDifficulty }`.

use serde::Deserialize;

use crate::parse::ParseError;

/// One pool-hashrate sample from `$getPoolsHistoricalHashrate`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PoolHashrate {
    pub timestamp: u64,
    #[serde(rename = "avgHashrate")]
    pub avg_hashrate: f64,
    pub share: f64,
    #[serde(rename = "poolName")]
    pub pool_name: String,
}

/// One network-hashrate sample from `$getNetworkDailyHashrate`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NetworkHashratePoint {
    pub timestamp: u64,
    #[serde(rename = "avgHashrate")]
    pub avg_hashrate: f64,
}

/// One difficulty sample from `$getAdjustments`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NetworkDifficultyPoint {
    pub time: u64,
    pub height: u64,
    pub difficulty: f64,
    pub adjustment: f64,
}

/// `GET /api/v1/mining/hashrate/:interval`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NetworkHashrate {
    pub hashrates: Vec<NetworkHashratePoint>,
    pub difficulty: Vec<NetworkDifficultyPoint>,
    #[serde(rename = "currentHashrate")]
    pub current_hashrate: f64,
    #[serde(rename = "currentDifficulty")]
    pub current_difficulty: f64,
}

/// `GET /api/v1/mining/hashrate/pools/:interval`.
pub fn parse_hashrate(body: &str) -> Result<Vec<PoolHashrate>, ParseError> {
    Ok(serde_json::from_str(body)?)
}

/// `GET /api/v1/mining/hashrate/:interval`.
pub fn parse_network_hashrate(body: &str) -> Result<NetworkHashrate, ParseError> {
    Ok(serde_json::from_str(body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pools_hashrate_sample() {
        let rows = parse_hashrate(
            r#"[{
  "timestamp": 1700000000,
  "avgHashrate": 1.1e20,
  "share": 0.31,
  "poolName": "Foundry USA"
}]"#,
        )
        .expect("hashrate sample");
        assert_eq!(rows[0].pool_name, "Foundry USA");
        assert_eq!(rows[0].share, 0.31);
    }

    #[test]
    fn parse_network_hashrate_sample() {
        let network = parse_network_hashrate(
            r#"{
  "hashrates": [{ "timestamp": 1700000000, "avgHashrate": 4.5e20 }],
  "difficulty": [{ "time": 1700000000, "difficulty": 7.2e13, "height": 820000, "adjustment": 1.02 }],
  "currentHashrate": 5.0e20,
  "currentDifficulty": 7.3e13
}"#,
        )
        .expect("network hashrate sample");
        assert_eq!(network.hashrates[0].timestamp, 1_700_000_000);
        assert_eq!(network.difficulty[0].height, 820_000);
    }

    #[test]
    fn parse_hashrate_fixture() {
        let body = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/hashrate_pools.json"
        ));
        let rows = parse_hashrate(body).expect("hashrate_pools fixture");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].pool_name, "Foundry USA");
        assert_eq!(rows[1].pool_name, "AntPool");
    }
}
