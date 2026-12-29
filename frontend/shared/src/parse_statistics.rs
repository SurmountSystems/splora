//! Parser for `GET /api/v1/statistics/:interval`.
//!
//! Angular `OptimizedMempoolStats`: `added`, `count`, `vbytes_per_second`,
//! `total_fee`, `mempool_byte_weight`, `vsizes`. The backend also sends
//! `min_fee`. `vsizes` is 38 numbers (or 37 on old rows).

use serde::Deserialize;

use crate::parse::ParseError;

/// One mempool-statistics sample.
///
/// Frontend `OptimizedMempoolStats` plus backend `min_fee`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MempoolStats {
    /// `UNIX_TIMESTAMP(added)` from the statistics query.
    pub added: u64,
    pub count: f64,
    pub vbytes_per_second: f64,
    pub total_fee: f64,
    pub mempool_byte_weight: f64,
    #[serde(default)]
    pub min_fee: Option<f64>,
    pub vsizes: Vec<f64>,
}

/// `GET /api/v1/statistics/:interval`.
pub fn parse_statistics(body: &str) -> Result<Vec<MempoolStats>, ParseError> {
    Ok(serde_json::from_str(body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_statistics_sample() {
        let stats = parse_statistics(
            r#"[{
  "added": 1700000000,
  "count": 42000,
  "vbytes_per_second": 12.5,
  "total_fee": 123456789,
  "mempool_byte_weight": 80000000,
  "min_fee": 1.2,
  "vsizes": [10, 20, 30]
}]"#,
        )
        .expect("statistics sample");
        assert_eq!(stats[0].added, 1_700_000_000);
        assert_eq!(stats[0].count, 42_000.0);
        assert_eq!(stats[0].vsizes.len(), 3);
        assert_eq!(stats[0].min_fee, Some(1.2));
    }

    #[test]
    fn parse_statistics_fixture() {
        let body = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/statistics.json"
        ));
        let stats = parse_statistics(body).expect("statistics fixture");
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].added, 1_700_000_000);
        assert_eq!(stats[0].vsizes.len(), 38);
        assert_eq!(stats[1].count, 40_100.0);
    }
}
