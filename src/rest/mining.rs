//! Mining REST handlers (Mempool-shaped JSON).
//!
//! Wired later via `mod mining;` in `src/rest.rs`. Path is after `/api` strip
//! (`/v1/mining/...`). This module is a child of `rest`, so it uses `super::`
//! for `HttpError` / `json_response`.

use crate::config::Config;
use crate::http_types::HttpResponse;
use crate::new_index::Query;
use hyper::StatusCode;
use serde_json::{Value, json};
use std::collections::HashMap;
use url::form_urlencoded;

use super::{HttpError, TTL_SHORT, json_response};

use crate::util::pool;

/// Dispatch a mining GET. Path segments are after `/api` (so `v1`, `mining`, ...).
pub fn handle(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: &Query,
    config: &Config,
) -> Result<HttpResponse, HttpError> {
    let value = route(
        method,
        path_segments,
        query_string,
        Some(query),
        Some(config),
    )?;
    json_response(value, TTL_SHORT)
}

/// True when the stripped path is `/v1/mining/...` (optional `/api` prefix).
pub fn is_mining_path(path_segments: &[&str]) -> bool {
    let path = match path_segments {
        ["api", rest @ ..] => rest,
        other => other,
    };
    path.first() == Some(&"v1") && path.get(1) == Some(&"mining")
}

/// JSON routing used by [`handle`] and by unit tests (no live `Query` required).
pub fn route(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: Option<&Query>,
    config: Option<&Config>,
) -> Result<Value, HttpError> {
    if method != "GET" {
        return Err(HttpError(
            StatusCode::METHOD_NOT_ALLOWED,
            "Invalid method".to_string(),
        ));
    }
    let path_segments = match path_segments {
        ["api", rest @ ..] => rest,
        other => other,
    };
    let params = parse_query(query_string);
    match path_segments {
        ["v1", "mining", "pools"] => Ok(Value::Array(pool::catalog_json())),
        ["v1", "mining", "pools", interval] => pools_stats(Some(*interval), query, config),
        ["v1", "mining", "pool", slug] => pool_detail(slug, query, config),
        ["v1", "mining", "pool", slug, "hashrate"] => pool_hashrate(slug),
        ["v1", "mining", "pool", slug, "blocks"] => pool_blocks(slug, None, query, config),
        ["v1", "mining", "pool", slug, "blocks", extra] => {
            pool_blocks(slug, Some(*extra), query, config)
        }
        ["v1", "mining", "hashrate"] => network_hashrate(None),
        ["v1", "mining", "hashrate", "pools"] => hashrate_pools(None),
        ["v1", "mining", "hashrate", "pools", interval] => hashrate_pools(Some(*interval)),
        ["v1", "mining", "hashrate", interval] => network_hashrate(Some(*interval)),
        ["v1", "mining", "difficulty-adjustments"] => difficulty_adjustments(None),
        ["v1", "mining", "difficulty-adjustments", interval] => {
            difficulty_adjustments(Some(*interval))
        }
        ["v1", "mining", "blocks", "fees"] => blocks_fees(None, &params),
        ["v1", "mining", "blocks", "fees", interval] => blocks_fees(Some(*interval), &params),
        ["v1", "mining", "blocks", "rewards"] => blocks_rewards(None),
        ["v1", "mining", "blocks", "rewards", interval] => blocks_rewards(Some(*interval)),
        ["v1", "mining", "blocks", "fee-rates"] => blocks_fee_rates(None),
        ["v1", "mining", "blocks", "fee-rates", interval] => blocks_fee_rates(Some(*interval)),
        ["v1", "mining", "blocks", "sizes-weights"] => blocks_sizes_weights(None),
        ["v1", "mining", "blocks", "sizes-weights", interval] => {
            blocks_sizes_weights(Some(*interval))
        }
        ["v1", "mining", "blocks", "predictions"] => Ok(Value::Array(vec![])),
        ["v1", "mining", "blocks", "predictions", _interval] => Ok(Value::Array(vec![])),
        ["v1", "mining", "blocks", "audit", "scores"] => Ok(Value::Array(vec![])),
        ["v1", "mining", "blocks", "audit", "scores", _from] => Ok(Value::Array(vec![])),
        ["v1", "mining", "blocks", "audit", "score", _hash] => Ok(json!({
            "hash": _hash,
            "matchRate": Value::Null,
        })),
        ["v1", "mining", "reward-stats"] => reward_stats(None),
        ["v1", "mining", "reward-stats", extra] => reward_stats(Some(*extra)),
        ["v1", "mining", "blocks", "timestamp", ts] => blocks_timestamp(ts, query),
        _ => Err(HttpError::not_found(format!(
            "endpoint does not exist /{}",
            path_segments.join("/")
        ))),
    }
}

fn parse_query(query_string: &str) -> HashMap<String, String> {
    if query_string.is_empty() {
        return HashMap::new();
    }
    form_urlencoded::parse(query_string.as_bytes())
        .into_owned()
        .collect()
}

fn interval_block_window(interval: Option<&str>) -> usize {
    match interval {
        Some("24h") | Some("1d") => 144,
        Some("3d") => 432,
        Some("1w") => 1008,
        Some("1m") => 4320,
        Some("3m") => 12_960,
        Some("6m") => 25_920,
        Some("1y") => 52_560,
        Some("2y") => 105_120,
        Some("3y") => 157_680,
        Some("4y") => 210_240,
        _ => 2016,
    }
}

fn scan_pool_counts(query: &Query, window: usize) -> HashMap<u32, u32> {
    let chain = query.chain();
    let tip = chain.best_height();
    let start = tip.saturating_sub(window.saturating_sub(1));
    let mut counts = HashMap::new();
    for height in start..=tip {
        let Some(hash) = chain.hash_by_height(height) else {
            continue;
        };
        let Some(meta) = chain.get_block_meta(&hash) else {
            continue;
        };
        if let Some(ref p) = meta.pool {
            *counts.entry(p.id).or_insert(0) += 1;
        }
    }
    counts
}

fn pools_stats(
    interval: Option<&str>,
    query: Option<&Query>,
    config: Option<&Config>,
) -> Result<Value, HttpError> {
    let _ = config;
    let window = interval_block_window(interval);
    let counts = query
        .map(|q| scan_pool_counts(q, window))
        .unwrap_or_default();
    let mut pools: Vec<Value> = Vec::new();
    let mut rank = 1u32;
    let mut block_count = 0u32;
    let mut ranked: Vec<&pool::PoolDef> = pool::POOLS.iter().collect();
    ranked.sort_by(|a, b| {
        counts
            .get(&b.id)
            .unwrap_or(&0)
            .cmp(counts.get(&a.id).unwrap_or(&0))
            .then_with(|| a.id.cmp(&b.id))
    });
    for p in ranked {
        let n = *counts.get(&p.id).unwrap_or(&0);
        if n == 0 {
            continue;
        }
        block_count += n;
        pools.push(json!({
            "poolId": p.id,
            "name": p.name,
            "link": p.link,
            "blockCount": n,
            "rank": rank,
            "emptyBlocks": 0,
            "slug": p.slug,
            "avgMatchRate": Value::Null,
            "avgFeeDelta": Value::Null,
            "poolUniqueId": p.id,
        }));
        rank += 1;
    }
    Ok(json!({
        "pools": pools,
        "blockCount": block_count,
        "lastEstimatedHashrate": 0.0_f64,
        "lastEstimatedHashrate3d": 0.0_f64,
        "lastEstimatedHashrate1w": 0.0_f64,
    }))
}

fn pool_detail(
    slug: &str,
    query: Option<&Query>,
    config: Option<&Config>,
) -> Result<Value, HttpError> {
    let _ = config;
    let Some(p) = pool::pool_by_slug(slug) else {
        return Err(HttpError::not_found(format!(
            "This mining pool does not exist: {slug}"
        )));
    };
    let counts = query
        .map(|q| scan_pool_counts(q, interval_block_window(Some("all"))))
        .unwrap_or_default();
    let n = *counts.get(&p.id).unwrap_or(&0);
    let total: u32 = counts.values().sum();
    let share = if total == 0 {
        0.0
    } else {
        f64::from(n) / f64::from(total)
    };
    Ok(json!({
        "pool": {
            "id": p.id,
            "unique_id": p.id,
            "name": p.name,
            "link": p.link,
            "slug": p.slug,
        },
        "blockCount": { "all": n, "24h": 0, "1w": 0 },
        "blockShare": { "all": share, "24h": 0.0, "1w": 0.0 },
        "estimatedHashrate": 0.0_f64,
        "reportedHashrate": Value::Null,
        "avgBlockHealth": Value::Null,
        "totalReward": 0,
    }))
}

fn pool_hashrate(slug: &str) -> Result<Value, HttpError> {
    if pool::pool_by_slug(slug).is_none() {
        return Err(HttpError::not_found(format!(
            "This mining pool does not exist: {slug}"
        )));
    }
    Ok(Value::Array(vec![]))
}

fn pool_blocks(
    slug: &str,
    _from_height: Option<&str>,
    query: Option<&Query>,
    config: Option<&Config>,
) -> Result<Value, HttpError> {
    let _ = (query, config);
    if pool::pool_by_slug(slug).is_none() {
        return Err(HttpError::not_found(format!(
            "This mining pool does not exist: {slug}"
        )));
    }
    Ok(Value::Array(vec![]))
}

fn network_hashrate(_interval: Option<&str>) -> Result<Value, HttpError> {
    Ok(json!({
        "hashrates": Value::Array(vec![]),
        "difficulty": Value::Array(vec![]),
        "currentHashrate": 0.0_f64,
        "currentDifficulty": 0.0_f64,
    }))
}

fn hashrate_pools(_interval: Option<&str>) -> Result<Value, HttpError> {
    Ok(Value::Array(vec![]))
}

fn difficulty_adjustments(_interval: Option<&str>) -> Result<Value, HttpError> {
    Ok(Value::Array(vec![]))
}

fn blocks_fees(
    _interval: Option<&str>,
    params: &HashMap<String, String>,
) -> Result<Value, HttpError> {
    if let (Some(from), Some(to)) = (params.get("from"), params.get("to")) {
        let from_n: i64 = from
            .parse()
            .map_err(|_| HttpError(StatusCode::BAD_REQUEST, "from must be an integer".into()))?;
        let to_n: i64 = to
            .parse()
            .map_err(|_| HttpError(StatusCode::BAD_REQUEST, "to must be an integer".into()))?;
        if from_n > to_n {
            return Err(HttpError(
                StatusCode::BAD_REQUEST,
                "from must be lesser than to".into(),
            ));
        }
    }
    Ok(Value::Array(vec![]))
}

fn blocks_rewards(_interval: Option<&str>) -> Result<Value, HttpError> {
    Ok(Value::Array(vec![]))
}

fn blocks_fee_rates(_interval: Option<&str>) -> Result<Value, HttpError> {
    Ok(Value::Array(vec![]))
}

fn blocks_sizes_weights(_interval: Option<&str>) -> Result<Value, HttpError> {
    Ok(json!({
        "sizes": Value::Array(vec![]),
        "weights": Value::Array(vec![]),
    }))
}

fn reward_stats(block_count: Option<&str>) -> Result<Value, HttpError> {
    if let Some(raw) = block_count {
        if raw.is_empty() || !raw.chars().all(|c| c.is_ascii_digit()) || raw.starts_with('0') {
            return Err(HttpError(
                StatusCode::BAD_REQUEST,
                "Parameter 'blockCount' must be a valid non-zero integer".into(),
            ));
        }
        let n: u32 = raw.parse().map_err(|_| {
            HttpError(
                StatusCode::BAD_REQUEST,
                "Parameter 'blockCount' must be a valid non-zero integer".into(),
            )
        })?;
        if n > 52_560 {
            return Err(HttpError(
                StatusCode::BAD_REQUEST,
                "Parameter 'blockCount' can be at most 52560 / ~1 year".into(),
            ));
        }
    }
    Ok(json!({
        "startBlock": 0,
        "endBlock": 0,
        "totalReward": 0,
        "totalFee": 0,
        "totalTx": 0,
    }))
}

fn blocks_timestamp(ts: &str, query: Option<&Query>) -> Result<Value, HttpError> {
    if ts.is_empty() || !ts.chars().all(|c| c.is_ascii_digit()) || ts.starts_with('0') {
        return Err(HttpError(
            StatusCode::BAD_REQUEST,
            "Invalid timestamp, value must be Unix seconds".into(),
        ));
    }
    let ts_n: u64 = ts.parse().map_err(|_| {
        HttpError(
            StatusCode::BAD_REQUEST,
            "Invalid timestamp, value must be Unix seconds".into(),
        )
    })?;
    if let Some(q) = query
        && let Some(height) = height_at_or_after(q, ts_n)
    {
        return Ok(json!(height));
    }
    Ok(json!(0))
}

fn height_at_or_after(query: &Query, ts: u64) -> Option<u32> {
    let chain = query.chain();
    let tip = chain.best_height();
    chain.header_by_height(0)?;
    let mut lo = 0usize;
    let mut hi = tip;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let time = chain
            .header_by_height(mid)
            .map(|h| h.header().time as u64)?;
        if time < ts {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Some(lo as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_of(r: Result<Value, HttpError>) -> u16 {
        match r {
            Ok(_) => 200,
            Err(e) => e.0.as_u16(),
        }
    }

    fn body(r: Result<Value, HttpError>) -> Value {
        r.expect("expected json ok")
    }

    #[test]
    fn unknown_mining_suffix_is_404() {
        let err = route(
            "GET",
            &["v1", "mining", "not-a-real-suffix"],
            "",
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
    }

    #[test]
    fn pools_list_is_catalog_array() {
        let v = body(route("GET", &["v1", "mining", "pools"], "", None, None));
        let arr = v.as_array().expect("catalog array");
        assert!(!arr.is_empty());
        assert!(arr[0].get("unique_id").is_some());
        assert!(arr[0].get("slug").is_some());
        assert!(arr[0].get("name").is_some());
    }

    #[test]
    fn pools_interval_shape() {
        let v = body(route(
            "GET",
            &["v1", "mining", "pools", "1w"],
            "",
            None,
            None,
        ));
        assert!(v.get("pools").unwrap().is_array());
        assert!(v.get("blockCount").is_some());
        assert!(v.get("lastEstimatedHashrate").is_some());
        assert!(v.get("lastEstimatedHashrate3d").is_some());
        assert!(v.get("lastEstimatedHashrate1w").is_some());
    }

    #[test]
    fn hashrate_status_and_shape() {
        let v = body(route("GET", &["v1", "mining", "hashrate"], "", None, None));
        assert!(v.get("hashrates").unwrap().is_array());
        assert!(v.get("difficulty").unwrap().is_array());
        assert!(v.get("currentHashrate").is_some());
        assert!(v.get("currentDifficulty").is_some());
    }

    #[test]
    fn hashrate_pools_is_array() {
        let v = body(route(
            "GET",
            &["v1", "mining", "hashrate", "pools"],
            "",
            None,
            None,
        ));
        assert!(v.is_array());
    }

    #[test]
    fn difficulty_adjustments_is_array() {
        let v = body(route(
            "GET",
            &["v1", "mining", "difficulty-adjustments"],
            "",
            None,
            None,
        ));
        assert!(v.is_array());
    }

    #[test]
    fn blocks_fees_rewards_fee_rates_are_arrays() {
        for path in [
            &["v1", "mining", "blocks", "fees"][..],
            &["v1", "mining", "blocks", "rewards"][..],
            &["v1", "mining", "blocks", "fee-rates"][..],
        ] {
            let v = body(route("GET", path, "", None, None));
            assert!(v.is_array(), "{path:?}");
        }
    }

    #[test]
    fn sizes_weights_object_shape() {
        let v = body(route(
            "GET",
            &["v1", "mining", "blocks", "sizes-weights"],
            "",
            None,
            None,
        ));
        assert!(v.get("sizes").unwrap().is_array());
        assert!(v.get("weights").unwrap().is_array());
    }

    #[test]
    fn reward_stats_shape() {
        let v = body(route(
            "GET",
            &["v1", "mining", "reward-stats", "144"],
            "",
            None,
            None,
        ));
        assert!(v.get("totalReward").is_some());
        assert!(v.get("totalFee").is_some());
        assert!(v.get("startBlock").is_some());
        assert!(v.get("endBlock").is_some());
    }

    #[test]
    fn reward_stats_rejects_zero() {
        assert_eq!(
            status_of(route(
                "GET",
                &["v1", "mining", "reward-stats", "0"],
                "",
                None,
                None
            )),
            400
        );
    }

    #[test]
    fn blocks_timestamp_status() {
        assert_eq!(
            status_of(route(
                "GET",
                &["v1", "mining", "blocks", "timestamp", "1234567890"],
                "",
                None,
                None
            )),
            200
        );
    }

    #[test]
    fn unknown_pool_slug_is_404() {
        let err = route(
            "GET",
            &["v1", "mining", "pool", "not-a-real-pool-slug"],
            "",
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
    }

    #[test]
    fn known_pool_slug_shape() {
        let slug = pool::known_slugs()
            .into_iter()
            .next()
            .expect("at least one pool");
        let v = body(route(
            "GET",
            &["v1", "mining", "pool", slug],
            "",
            None,
            None,
        ));
        assert_eq!(v["pool"]["slug"], slug);
        assert!(v.get("blockCount").is_some());
        assert!(v.get("blockShare").is_some());
        assert!(v.get("estimatedHashrate").is_some());
    }

    #[test]
    fn pool_hashrate_and_blocks_status() {
        let slug = pool::known_slugs().into_iter().next().unwrap();
        assert_eq!(
            status_of(route(
                "GET",
                &["v1", "mining", "pool", slug, "hashrate"],
                "",
                None,
                None
            )),
            200
        );
        let blocks = body(route(
            "GET",
            &["v1", "mining", "pool", slug, "blocks"],
            "",
            None,
            None,
        ));
        assert!(blocks.is_array());
    }

    #[test]
    fn coinbase_tag_matches_known_pool() {
        let found = pool::match_coinbase(b"/Foundry USA Pool #dropgold/");
        assert!(found.is_some());
        assert_eq!(found.unwrap().slug, "foundryusa");
    }

    #[test]
    fn unknown_coinbase_is_none() {
        assert!(pool::match_coinbase(b"just a random miner script").is_none());
    }

    #[test]
    fn non_get_is_method_not_allowed() {
        let err = route("POST", &["v1", "mining", "pools"], "", None, None).unwrap_err();
        assert_eq!(err.0, StatusCode::METHOD_NOT_ALLOWED);
    }

    #[test]
    fn is_mining_path_detects_v1_mining() {
        assert!(is_mining_path(&["v1", "mining", "pools"]));
        assert!(!is_mining_path(&["blocks"]));
    }

    #[test]
    fn fees_from_to_rejects_inverted_range() {
        assert_eq!(
            status_of(route(
                "GET",
                &["v1", "mining", "blocks", "fees"],
                "from=20&to=10",
                None,
                None
            )),
            400
        );
    }
}
