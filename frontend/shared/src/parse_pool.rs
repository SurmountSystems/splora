//! Parser for `GET /api/v1/mining/pool/:slug`.
//!
//! Angular `$getPoolStat`. Body keys: `pool`, `blockCount`, `blockShare`,
//! `estimatedHashrate`, `reportedHashrate` (always null), `avgBlockHealth`,
//! `totalReward`. `pool` is the `SELECT * FROM pools` row; `regexes` and
//! `addresses` may be JSON strings or parsed arrays.

use serde::Deserialize;

use crate::parse::ParseError;

/// `GET /api/v1/mining/pool/:slug`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PoolStat {
    pub pool: PoolTag,
    #[serde(rename = "blockCount")]
    pub block_count: PoolWindowCounts,
    #[serde(rename = "blockShare")]
    pub block_share: PoolWindowShares,
    #[serde(rename = "estimatedHashrate")]
    pub estimated_hashrate: f64,
    /// Always JSON `null` from `$getPoolStat`.
    #[serde(default, rename = "reportedHashrate")]
    pub reported_hashrate: Option<f64>,
    #[serde(default, rename = "avgBlockHealth")]
    pub avg_block_health: Option<f64>,
    #[serde(rename = "totalReward")]
    pub total_reward: u64,
}

/// Mining-pool row from `PoolsRepository.$getPool`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PoolTag {
    pub id: i64,
    #[serde(alias = "uniqueId")]
    pub unique_id: i64,
    pub name: String,
    #[serde(default)]
    pub link: String,
    /// JSON string from MySQL, or a parsed array after `$getPool(..., true)`.
    #[serde(default)]
    pub regexes: serde_json::Value,
    /// JSON string from MySQL, or a parsed array after `$getPool(..., true)`.
    #[serde(default)]
    pub addresses: serde_json::Value,
    #[serde(default)]
    pub slug: String,
}

/// Block counts for all-time, 24h, and 1w windows.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PoolWindowCounts {
    pub all: u64,
    #[serde(rename = "24h")]
    pub hours_24: u64,
    #[serde(rename = "1w")]
    pub week_1: u64,
}

/// Block-share fractions for all-time, 24h, and 1w windows.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PoolWindowShares {
    pub all: f64,
    #[serde(rename = "24h")]
    pub hours_24: f64,
    #[serde(rename = "1w")]
    pub week_1: f64,
}

/// `GET /api/v1/mining/pool/:slug`.
pub fn parse_pool(body: &str) -> Result<PoolStat, ParseError> {
    Ok(serde_json::from_str(body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pool_stat_sample() {
        let stat = parse_pool(
            r#"{
  "pool": {
    "id": 1,
    "unique_id": 90,
    "name": "Foundry USA",
    "link": "https://foundrydigital.com/",
    "regexes": ["Foundry USA"],
    "addresses": ["1F2ocymxj"],
    "slug": "foundryusa"
  },
  "blockCount": { "all": 100, "24h": 12, "1w": 40 },
  "blockShare": { "all": 0.31, "24h": 0.28, "1w": 0.30 },
  "estimatedHashrate": 1.2e20,
  "reportedHashrate": null,
  "avgBlockHealth": 0.99,
  "totalReward": 62500000000
}"#,
        )
        .expect("pool sample");
        assert_eq!(stat.pool.slug, "foundryusa");
        assert_eq!(stat.block_count.hours_24, 12);
        assert_eq!(stat.reported_hashrate, None);
        assert_eq!(stat.total_reward, 62_500_000_000);
    }

    #[test]
    fn parse_pool_fixture() {
        let body = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/mining_pool.json"
        ));
        let stat = parse_pool(body).expect("mining_pool fixture");
        assert_eq!(stat.pool.slug, "foundryusa");
        assert_eq!(stat.block_count.all, 51_234);
        assert_eq!(stat.reported_hashrate, None);
    }
}
