//! Mempool-shaped `GET /v1/statistics/:window` after `/api` strip.
//!
//! Wired later via `mod statistics;` in `src/rest.rs`. Known windows match
//! Angular `api.service.ts` graphs. This daemon has no MariaDB statistics
//! history; one sample is built from the live mempool plus recent indexed
//! blocks. An empty array is valid.

use crate::config::Config;
use crate::new_index::Query;
use hyper::StatusCode;
use serde::Serialize;

use super::{HttpError, HttpResponse, json_response};

/// Angular graph windows (`list2HStatistics$` through `listAllTimeStatistics$`).
#[cfg(test)]
const WINDOWS: &[&str] = &[
    "2h", "24h", "1w", "1m", "3m", "6m", "1y", "2y", "3y", "4y", "all",
];

/// Backend `vsizes` length (38 fee buckets; old rows had 37).
const VSIZE_SLOTS: usize = 38;

/// How many tip blocks to fold into `vbytes_per_second` (cheap; no history store).
const RECENT_BLOCKS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    TwoHours,
    Day,
    Week,
    Month,
    ThreeMonths,
    SixMonths,
    Year,
    TwoYears,
    ThreeYears,
    FourYears,
    All,
}

/// Angular `OptimizedMempoolStats` plus backend `min_fee`.
#[derive(Debug, Clone, Serialize)]
struct MempoolStatsSample {
    added: u64,
    count: f64,
    vbytes_per_second: f64,
    total_fee: f64,
    mempool_byte_weight: f64,
    min_fee: f64,
    vsizes: Vec<f64>,
}

/// Dispatch GET `/v1/statistics/:window`. Path segments are after `/api`.
pub fn handle(
    method: &str,
    path_segments: &[&str],
    query_string: &str,
    query: &Query,
    config: &Config,
) -> Result<HttpResponse, HttpError> {
    let _ = (query_string, config);
    if !method.eq_ignore_ascii_case("GET") {
        return Err(HttpError(
            StatusCode::METHOD_NOT_ALLOWED,
            format!("{method} not allowed on /v1/statistics"),
        ));
    }
    let window = window_from_path(path_segments)?;
    respond(Some(query), window)
}

fn window_from_path<'a>(path_segments: &'a [&str]) -> Result<&'a str, HttpError> {
    match path_segments {
        ["v1", "statistics", window] | ["api", "v1", "statistics", window] => Ok(*window),
        _ => Err(HttpError::not_found(format!(
            "endpoint does not exist /{}",
            path_segments.join("/")
        ))),
    }
}

fn parse_window(window: &str) -> Result<Window, HttpError> {
    match window {
        "2h" => Ok(Window::TwoHours),
        "24h" => Ok(Window::Day),
        "1w" => Ok(Window::Week),
        "1m" => Ok(Window::Month),
        "3m" => Ok(Window::ThreeMonths),
        "6m" => Ok(Window::SixMonths),
        "1y" => Ok(Window::Year),
        "2y" => Ok(Window::TwoYears),
        "3y" => Ok(Window::ThreeYears),
        "4y" => Ok(Window::FourYears),
        "all" => Ok(Window::All),
        _ => Err(HttpError::not_found(format!(
            "unknown statistics window {window}"
        ))),
    }
}

fn ttl_for(window: Window) -> u32 {
    match window {
        Window::TwoHours => 30,
        Window::Day => 60,
        _ => 300,
    }
}

fn respond(query: Option<&Query>, window: &str) -> Result<HttpResponse, HttpError> {
    let samples = samples_for(query, window)?;
    json_response(samples, ttl_for(parse_window(window)?))
}

fn samples_for(query: Option<&Query>, window: &str) -> Result<Vec<MempoolStatsSample>, HttpError> {
    let _parsed = parse_window(window)?;
    Ok(match query {
        Some(query) => samples_from_query(query),
        None => Vec::new(),
    })
}

fn samples_from_query(query: &Query) -> Vec<MempoolStatsSample> {
    let (count, vsize, total_fee, histogram) = {
        let mempool = query.mempool();
        let stats = mempool.backlog_stats();
        (
            stats.count,
            stats.vsize,
            stats.total_fee,
            stats.fee_histogram.clone(),
        )
    };
    let vbytes_per_second = vbytes_per_second_from_blocks(query);
    vec![sample_from_backlog(
        unix_now(),
        count,
        vsize,
        total_fee,
        vbytes_per_second,
        &histogram,
    )]
}

fn vbytes_per_second_from_blocks(query: &Query) -> f64 {
    let chain = query.chain();
    let tip = chain.best_height();
    let start = tip.saturating_sub(RECENT_BLOCKS.saturating_sub(1));
    let mut weight = 0u64;
    let mut t_min = u32::MAX;
    let mut t_max = 0u32;
    let mut saw = false;
    for height in start..=tip {
        let Some(header) = chain.header_by_height(height) else {
            continue;
        };
        let t = header.header().time;
        saw = true;
        t_min = t_min.min(t);
        t_max = t_max.max(t);
        if let Some(meta) = chain.get_block_meta(header.hash()) {
            weight = weight.saturating_add(u64::from(meta.weight));
        }
    }
    if !saw || t_max <= t_min {
        return 0.0;
    }
    let vbytes = (weight / 4) as f64;
    let dt = f64::from(t_max - t_min);
    if dt <= 0.0 { 0.0 } else { vbytes / dt }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sample_from_backlog(
    added: u64,
    count: u32,
    vsize: u32,
    total_fee: u64,
    vbytes_per_second: f64,
    histogram: &[(f32, u32)],
) -> MempoolStatsSample {
    let mut vsizes = vec![0.0_f64; VSIZE_SLOTS];
    for (i, (_, bin_vsize)) in histogram.iter().take(VSIZE_SLOTS).enumerate() {
        vsizes[i] = f64::from(*bin_vsize);
    }
    let min_fee = histogram
        .last()
        .map(|(rate, _)| f64::from(*rate))
        .unwrap_or(0.0);
    MempoolStatsSample {
        added,
        count: f64::from(count),
        vbytes_per_second,
        total_fee: total_fee as f64,
        mempool_byte_weight: f64::from(vsize) * 4.0,
        min_fee,
        vsizes,
    }
}

#[cfg(test)]
fn dispatch(path_segments: &[&str]) -> Result<HttpResponse, HttpError> {
    let window = window_from_path(path_segments)?;
    respond(None, window)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::StatusCode;

    #[test]
    fn known_windows_return_json_array() {
        for window in WINDOWS {
            let path = ["v1", "statistics", *window];
            let resp = dispatch(&path).unwrap_or_else(|err| panic!("{window}: {err:?}"));
            assert_eq!(resp.status(), StatusCode::OK, "{window}");
            let samples = samples_for(None, window).expect(window);
            let value = serde_json::to_value(&samples).expect("json");
            assert!(value.is_array(), "{window}");
        }
    }

    #[test]
    fn unknown_window_404() {
        let err = dispatch(&["v1", "statistics", "not-a-window"]).expect_err("404");
        assert_eq!(err.0, StatusCode::NOT_FOUND);
        let err = parse_window("nope").expect_err("404");
        assert_eq!(err.0, StatusCode::NOT_FOUND);
    }

    #[test]
    fn liquid_cfg_compiles() {
        let resp = dispatch(&["v1", "statistics", "all"]).expect("all");
        assert_eq!(resp.status(), StatusCode::OK);
        let sample = sample_from_backlog(0, 0, 0, 0, 0.0, &[]);
        assert_eq!(sample.vsizes.len(), VSIZE_SLOTS);
        let _ = ttl_for(Window::All);
        #[cfg(feature = "liquid")]
        {
            let _ = WINDOWS;
        }
    }
}
