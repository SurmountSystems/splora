//! GET `/v1/prices` and GET `/v1/historical-price` (paths after `/api` strip).
//!
//! Wired later via `mod prices;` in `src/rest.rs` plus thin `handle_request`
//! arms. This module does not read `Config`: `--prices-url` is not a field
//! yet. Pass `prices_url: Option<&str>` from the wiring L3 after that flag
//! exists (`config.prices_url.as_deref()`).
//!
//! Default off. When `prices_url` is `None` or blank, both routes return
//! HTTP 404 with empty JSON `{}`. They do not panic. When set, the caller
//! supplies a fetch function; unit tests inject recorded JSON bytes and
//! must not hit the network.
//!
//! History is a `PriceHistoryStore`. The RocksDB helper lives in
//! `src/new_index/price_history.rs`. PostgreSQL is not used.

use crate::http_types::{HttpResponse, full_body};
use crate::new_index::price_history::{self, PriceKv};
use hyper::{Response, StatusCode};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
#[cfg(test)]
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::form_urlencoded;

/// Main Mempool price fields (no extra conversion API key).
#[cfg(test)]
pub const MAIN_CURRENCIES: [&str; 7] = ["USD", "EUR", "GBP", "CAD", "CHF", "AUD", "JPY"];

/// JSON object returned by GET `/v1/prices`.
///
/// Whole-number amounts serialize as JSON integers so `Value::as_i64()`
/// matches Mempool's recorded `/v1/prices` shape (`43753`, not `43753.0`).
#[allow(non_snake_case)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApiPrice {
    #[serde(default)]
    pub time: u64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub USD: f64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub EUR: f64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub GBP: f64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub CAD: f64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub CHF: f64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub AUD: f64,
    #[serde(default = "missing_price", serialize_with = "serialize_price_amount")]
    pub JPY: f64,
}

fn missing_price() -> f64 {
    -1.0
}

fn whole_i64(value: f64) -> Option<i64> {
    if !value.is_finite() {
        return None;
    }
    let truncated = value.trunc();
    if truncated != value {
        return None;
    }
    let n = truncated as i64;
    if n as f64 == truncated { Some(n) } else { None }
}

fn serialize_price_amount<S>(value: &f64, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match whole_i64(*value) {
        Some(n) => serializer.serialize_i64(n),
        None => serializer.serialize_f64(*value),
    }
}

fn price_amount_json(value: f64) -> Value {
    match whole_i64(value) {
        Some(n) => json!(n),
        None => json!(value),
    }
}

/// Fiat FX vs USD on GET `/v1/historical-price`.
#[allow(non_snake_case)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExchangeRates {
    pub USDEUR: f64,
    pub USDGBP: f64,
    pub USDCAD: f64,
    pub USDCHF: f64,
    pub USDAUD: f64,
    pub USDJPY: f64,
}

/// JSON object returned by GET `/v1/historical-price`.
#[allow(non_snake_case)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Conversion {
    pub prices: Vec<Value>,
    pub exchangeRates: ExchangeRates,
}

/// Status plus JSON bytes. Wiring converts with [`into_http_response`].
#[derive(Clone, Debug, PartialEq)]
pub struct PricesBody {
    pub status: u16,
    pub body: Vec<u8>,
}

/// In-memory or RocksDB-backed price rows. Not PostgreSQL.
pub trait PriceHistoryStore {
    fn put(&mut self, price: ApiPrice);
    fn latest(&self) -> Option<ApiPrice>;
    fn nearest_at_or_before(&self, timestamp: u64) -> Option<ApiPrice>;
    fn all_newest_first(&self) -> Vec<ApiPrice>;
}

/// Sorted in-memory history for unit tests (recorded JSON, no live network).
#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub struct MemoryPriceHistory {
    by_time: BTreeMap<u64, ApiPrice>,
}

/// RocksDB-backed history (`Store::open` sibling dir `prices`). Not PostgreSQL.
pub struct DbPriceHistory<'a, K: PriceKv> {
    db: &'a K,
}

impl<'a, K: PriceKv> DbPriceHistory<'a, K> {
    pub fn new(db: &'a K) -> Self {
        Self { db }
    }
}

fn load_stored_price(bytes: &[u8]) -> Option<ApiPrice> {
    parse_prices_json(bytes).ok()
}

impl<K: PriceKv> PriceHistoryStore for DbPriceHistory<'_, K> {
    fn put(&mut self, price: ApiPrice) {
        if let Ok(json) = serde_json::to_vec(&price) {
            let _ = price_history::put_price(self.db, price.time, &json);
        }
    }

    fn latest(&self) -> Option<ApiPrice> {
        price_history::latest_price(self.db)
            .ok()
            .flatten()
            .and_then(|(_t, bytes)| load_stored_price(&bytes))
    }

    fn nearest_at_or_before(&self, timestamp: u64) -> Option<ApiPrice> {
        price_history::nearest_at_or_before(self.db, timestamp)
            .ok()
            .flatten()
            .and_then(|(_t, bytes)| load_stored_price(&bytes))
    }

    fn all_newest_first(&self) -> Vec<ApiPrice> {
        price_history::all_prices(self.db)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_t, bytes)| load_stored_price(&bytes))
            .collect()
    }
}

#[cfg(test)]
impl PriceHistoryStore for MemoryPriceHistory {
    fn put(&mut self, price: ApiPrice) {
        self.by_time.insert(price.time, price);
    }

    fn latest(&self) -> Option<ApiPrice> {
        self.by_time.values().next_back().cloned()
    }

    fn nearest_at_or_before(&self, timestamp: u64) -> Option<ApiPrice> {
        self.by_time
            .range(..=timestamp)
            .next_back()
            .map(|(_, p)| p.clone())
    }

    fn all_newest_first(&self) -> Vec<ApiPrice> {
        self.by_time.values().rev().cloned().collect()
    }
}

/// `true` when `--prices-url` is set to a non-blank value.
#[cfg(test)]
pub fn prices_url_enabled(prices_url: Option<&str>) -> bool {
    enabled_url(prices_url).is_some()
}

/// Dispatch GET `/v1/prices` and GET `/v1/historical-price`.
///
/// `fetch` is only called when the URL is enabled. Tests pass a closure that
/// returns recorded JSON and panics if invoked on the unset path.
pub fn handle(
    method: &str,
    path_segments: &[&str],
    query_string: Option<&str>,
    prices_url: Option<&str>,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    history: &mut dyn PriceHistoryStore,
) -> PricesBody {
    if !method.eq_ignore_ascii_case("GET") {
        return json_status(405, json!({ "error": "method not allowed" }));
    }
    match path_segments {
        ["v1", "prices"] | ["api", "v1", "prices"] => {
            get_current_prices(prices_url, fetch, history)
        }
        ["v1", "historical-price"] | ["api", "v1", "historical-price"] => {
            get_historical_price(prices_url, query_string.unwrap_or(""), fetch, history)
        }
        _ => json_status(404, json!({ "error": "endpoint does not exist" })),
    }
}

/// GET `/v1/prices`.
pub fn get_current_prices(
    prices_url: Option<&str>,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    history: &mut dyn PriceHistoryStore,
) -> PricesBody {
    let Some(url) = enabled_url(prices_url) else {
        return empty_404();
    };
    match fetch_and_store(url, fetch, history) {
        Ok(price) => json_status(200, price),
        Err(err) => json_status(502, json!({ "error": err })),
    }
}

/// GET `/v1/historical-price?timestamp=&currency=`.
pub fn get_historical_price(
    prices_url: Option<&str>,
    query_string: &str,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    history: &mut dyn PriceHistoryStore,
) -> PricesBody {
    let Some(url) = enabled_url(prices_url) else {
        return empty_404();
    };
    let parsed = match parse_historical_query(query_string) {
        Ok(q) => q,
        Err(err) => return json_status(400, json!({ "error": err })),
    };
    if history.latest().is_none()
        && let Err(err) = fetch_and_store(url, fetch, history)
    {
        return json_status(502, json!({ "error": err }));
    }
    let rows = match parsed.timestamp {
        Some(ts) => history
            .nearest_at_or_before(ts)
            .into_iter()
            .collect::<Vec<_>>(),
        None => history.all_newest_first(),
    };
    let latest = history.latest().unwrap_or_else(empty_price);
    let exchange = exchange_rates(&latest);
    if let Some(ref code) = parsed.currency {
        if currency_value(&latest, code).is_none() {
            return json_status(
                200,
                Conversion {
                    prices: Vec::new(),
                    exchangeRates: exchange,
                },
            );
        }
        let prices = rows
            .into_iter()
            .map(|p| filter_currency_row(&p, code))
            .collect();
        return json_status(
            200,
            Conversion {
                prices,
                exchangeRates: exchange,
            },
        );
    }
    let prices = rows
        .into_iter()
        .filter_map(|p| serde_json::to_value(p).ok())
        .collect();
    json_status(
        200,
        Conversion {
            prices,
            exchangeRates: exchange,
        },
    )
}

/// Convert a handler body into the crate HTTP response type.
pub fn into_http_response(body: PricesBody) -> HttpResponse {
    let status = StatusCode::from_u16(body.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .header("Cache-Control", "no-store")
        .body(full_body(body.body))
        .unwrap_or_else(|_| {
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .header("Content-Type", "application/json")
                .body(full_body("{}"))
                .expect("fallback prices response")
        })
}

/// Live GET of `prices_url`. Tests must not call this; they inject bytes.
///
/// `http://` uses a timed TCP GET. `https://` returns an error until a wiring
/// L3 adds a TLS HTTP client crate (this slice cannot edit `Cargo.toml`).
/// Credentials in the URL are rejected. No API key is added.
pub fn fetch_prices_bytes(url: &str) -> Result<Vec<u8>, String> {
    let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("prices_url must not contain credentials".to_string());
    }
    match parsed.scheme() {
        "http" => http_get_json(&parsed),
        "https" => Err(
            "https prices_url needs a TLS HTTP client (wiring L3: add hyper-rustls in Cargo.toml)"
                .to_string(),
        ),
        other => Err(format!("unsupported prices_url scheme {other}")),
    }
}

fn enabled_url(prices_url: Option<&str>) -> Option<&str> {
    match prices_url {
        Some(url) if !url.trim().is_empty() => Some(url.trim()),
        _ => None,
    }
}

fn fetch_and_store(
    url: &str,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    history: &mut dyn PriceHistoryStore,
) -> Result<ApiPrice, String> {
    let bytes = fetch(url)?;
    let mut price = parse_prices_json(&bytes)?;
    if price.time == 0 {
        price.time = now_unix();
    }
    history.put(price.clone());
    Ok(price)
}

/// Parse Mempool-shaped `/v1/prices` JSON. Unknown extra fields are ignored.
pub fn parse_prices_json(bytes: &[u8]) -> Result<ApiPrice, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("prices JSON: {e}"))
}

struct HistoricalQuery {
    timestamp: Option<u64>,
    currency: Option<String>,
}

fn parse_historical_query(query_string: &str) -> Result<HistoricalQuery, String> {
    let mut timestamp = None;
    let mut currency = None;
    for (key, value) in form_urlencoded::parse(query_string.as_bytes()) {
        match key.as_ref() {
            "timestamp" => {
                let raw = value.trim();
                if raw.is_empty() {
                    continue;
                }
                timestamp = Some(
                    raw.parse::<u64>()
                        .map_err(|_| "invalid timestamp".to_string())?,
                );
            }
            "currency" => {
                let code = value.trim().to_ascii_uppercase();
                if !code.is_empty() {
                    currency = Some(code);
                }
            }
            _ => {}
        }
    }
    Ok(HistoricalQuery {
        timestamp,
        currency,
    })
}

fn currency_value(price: &ApiPrice, code: &str) -> Option<f64> {
    match code {
        "USD" => Some(price.USD),
        "EUR" => Some(price.EUR),
        "GBP" => Some(price.GBP),
        "CAD" => Some(price.CAD),
        "CHF" => Some(price.CHF),
        "AUD" => Some(price.AUD),
        "JPY" => Some(price.JPY),
        _ => None,
    }
}

fn filter_currency_row(price: &ApiPrice, code: &str) -> Value {
    let mut row = serde_json::Map::new();
    row.insert("time".to_string(), json!(price.time));
    row.insert("USD".to_string(), price_amount_json(price.USD));
    if code != "USD"
        && let Some(v) = currency_value(price, code)
    {
        row.insert(code.to_string(), price_amount_json(v));
    }
    Value::Object(row)
}

fn exchange_rates(latest: &ApiPrice) -> ExchangeRates {
    ExchangeRates {
        USDEUR: compute_fx(latest.USD, latest.EUR),
        USDGBP: compute_fx(latest.USD, latest.GBP),
        USDCAD: compute_fx(latest.USD, latest.CAD),
        USDCHF: compute_fx(latest.USD, latest.CHF),
        USDAUD: compute_fx(latest.USD, latest.AUD),
        USDJPY: compute_fx(latest.USD, latest.JPY),
    }
}

fn compute_fx(usd: f64, other: f64) -> f64 {
    if usd <= 0.05 {
        0.0
    } else {
        (other.max(0.0) / usd * 100.0).round() / 100.0
    }
}

fn empty_price() -> ApiPrice {
    ApiPrice {
        time: 0,
        USD: -1.0,
        EUR: -1.0,
        GBP: -1.0,
        CAD: -1.0,
        CHF: -1.0,
        AUD: -1.0,
        JPY: -1.0,
    }
}

fn empty_404() -> PricesBody {
    PricesBody {
        status: 404,
        body: b"{}".to_vec(),
    }
}

fn json_status(status: u16, value: impl Serialize) -> PricesBody {
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
    PricesBody { status, body }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn http_get_json(url: &url::Url) -> Result<Vec<u8>, String> {
    let host = url.host_str().ok_or("prices_url missing host")?;
    let port = url.port_or_known_default().unwrap_or(80);
    let mut path = url.path().to_string();
    if path.is_empty() {
        path = "/".to_string();
    }
    if let Some(q) = url.query() {
        path.push('?');
        path.push_str(q);
    }
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "prices_url did not resolve".to_string())?;
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    split_http_body(&buf)
}

fn split_http_body(raw: &[u8]) -> Result<Vec<u8>, String> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("prices HTTP response missing header terminator")?;
    let headers = std::str::from_utf8(&raw[..sep]).map_err(|e| e.to_string())?;
    let mut lines = headers.split("\r\n");
    let status = lines.next().unwrap_or("");
    let code = status
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);
    if !(200..300).contains(&code) {
        return Err(format!("prices HTTP status {code}"));
    }
    Ok(raw[sep + 4..].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded Mempool GET `/v1/prices` shape from api-docs-data.ts.
    const PRICES_FIXTURE: &[u8] = br#"{
  "time": 1703252411,
  "USD": 43753,
  "EUR": 40545,
  "GBP": 37528,
  "CAD": 58123,
  "CHF": 37438,
  "AUD": 64499,
  "JPY": 6218915
}"#;

    /// Recorded GET `/v1/historical-price` row used to seed history.
    const HISTORICAL_ROW: &[u8] = br#"{
  "time": 1499904000,
  "USD": 2254.9,
  "EUR": 1964,
  "GBP": -1,
  "CAD": -1,
  "CHF": -1,
  "AUD": -1,
  "JPY": -1
}"#;

    fn no_network(_: &str) -> Result<Vec<u8>, String> {
        panic!("unit tests must not hit the network");
    }

    fn recorded(_url: &str) -> Result<Vec<u8>, String> {
        Ok(PRICES_FIXTURE.to_vec())
    }

    fn body_json(body: &PricesBody) -> Value {
        serde_json::from_slice(&body.body).expect("json body")
    }

    #[test]
    fn unset_prices_url_returns_404() {
        let mut history = MemoryPriceHistory::default();
        let r = get_current_prices(None, &no_network, &mut history);
        assert_eq!(r.status, 404);
        assert_eq!(r.body, b"{}");
        assert!(history.latest().is_none());
    }

    #[test]
    fn blank_prices_url_returns_404() {
        let mut history = MemoryPriceHistory::default();
        let r = handle(
            "GET",
            &["v1", "prices"],
            None,
            Some("  "),
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 404);
        assert_eq!(r.body, b"{}");
    }

    #[test]
    fn unset_historical_price_returns_404() {
        let mut history = MemoryPriceHistory::default();
        let r = get_historical_price(
            None,
            "timestamp=1500000000&currency=EUR",
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 404);
        assert_eq!(r.body, b"{}");
    }

    #[test]
    fn recorded_json_shape_for_v1_prices_has_usd_and_usual_mempool_fields() {
        let mut history = MemoryPriceHistory::default();
        let r = get_current_prices(
            Some("http://prices.test/v1/prices"),
            &recorded,
            &mut history,
        );
        assert_eq!(r.status, 200);
        let v = body_json(&r);
        assert_eq!(v["time"].as_u64(), Some(1703252411));
        assert_eq!(v["USD"].as_i64(), Some(43753));
        assert_eq!(v["EUR"].as_i64(), Some(40545));
        assert_eq!(v["GBP"].as_i64(), Some(37528));
        assert_eq!(v["CAD"].as_i64(), Some(58123));
        assert_eq!(v["CHF"].as_i64(), Some(37438));
        assert_eq!(v["AUD"].as_i64(), Some(64499));
        assert_eq!(v["JPY"].as_i64(), Some(6218915));
        for field in MAIN_CURRENCIES {
            assert!(v.get(field).is_some(), "missing {field}");
        }
        let stored = history.latest().expect("stored in history");
        assert_eq!(stored.USD, 43753.0);
    }

    #[test]
    fn historical_price_query_params_timestamp_and_currency() {
        let mut history = MemoryPriceHistory::default();
        let row = parse_prices_json(HISTORICAL_ROW).unwrap();
        history.put(row);
        let current = parse_prices_json(PRICES_FIXTURE).unwrap();
        history.put(current);

        let r = get_historical_price(
            Some("http://prices.test/v1/prices"),
            "timestamp=1500000000&currency=EUR",
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 200);
        let v = body_json(&r);
        let prices = v["prices"].as_array().expect("prices array");
        assert_eq!(prices.len(), 1);
        assert_eq!(prices[0]["time"].as_u64(), Some(1499904000));
        assert_eq!(prices[0]["USD"].as_f64(), Some(2254.9));
        assert_eq!(prices[0]["EUR"].as_f64(), Some(1964.0));
        assert!(prices[0].get("JPY").is_none());
        let fx = v["exchangeRates"].as_object().expect("exchangeRates");
        for key in ["USDEUR", "USDGBP", "USDCAD", "USDCHF", "USDAUD", "USDJPY"] {
            assert!(fx.get(key).is_some(), "missing {key}");
        }
    }

    #[test]
    fn historical_price_reads_rocksdb_not_a_fresh_memory_store() {
        let dir = tempfile::tempdir().expect("tempdir");
        let rocks = crate::new_index::price_history::RocksPriceHistory::open(dir.path())
            .expect("open prices rocksdb");
        {
            let mut history = DbPriceHistory::new(rocks.as_kv());
            history.put(parse_prices_json(HISTORICAL_ROW).unwrap());
            history.put(parse_prices_json(PRICES_FIXTURE).unwrap());
        }
        let mut history = DbPriceHistory::new(rocks.as_kv());
        let r = get_historical_price(
            Some("http://prices.test/v1/prices"),
            "timestamp=1500000000&currency=EUR",
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 200);
        let v = body_json(&r);
        let prices = v["prices"].as_array().expect("prices array");
        assert_eq!(prices.len(), 1);
        assert_eq!(prices[0]["time"].as_u64(), Some(1499904000));
        assert_eq!(prices[0]["USD"].as_f64(), Some(2254.9));
        assert_eq!(prices[0]["EUR"].as_f64(), Some(1964.0));
    }

    #[test]
    fn historical_price_invalid_timestamp_is_400() {
        let mut history = MemoryPriceHistory::default();
        let r = get_historical_price(
            Some("http://prices.test/v1/prices"),
            "timestamp=not-a-unix-time",
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 400);
        assert_eq!(body_json(&r)["error"], "invalid timestamp");
    }

    #[test]
    fn handle_get_v1_prices_unset_is_404() {
        let mut history = MemoryPriceHistory::default();
        let r = handle(
            "GET",
            &["v1", "prices"],
            None,
            None,
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 404);
    }

    #[test]
    fn handle_post_is_405() {
        let mut history = MemoryPriceHistory::default();
        let r = handle(
            "POST",
            &["v1", "prices"],
            None,
            Some("http://prices.test/v1/prices"),
            &no_network,
            &mut history,
        );
        assert_eq!(r.status, 405);
    }

    #[test]
    fn into_http_response_sets_json_and_404() {
        let http = into_http_response(empty_404());
        assert_eq!(http.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            http.headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok()),
            Some("application/json")
        );
    }

    #[test]
    fn fetch_rejects_credentials_and_does_not_invent_an_api_key() {
        let err = fetch_prices_bytes("http://user:secret@example.test/v1/prices").unwrap_err();
        assert!(err.contains("credentials"), "{err}");
        let src = include_str!("prices.rs");
        let needles = [
            format!("{}-api-key", "x"),
            format!("api{}=", "key"),
            format!("api_{}=", "key"),
        ];
        for needle in needles {
            assert!(!src.contains(&needle), "{needle}");
        }
    }

    #[test]
    fn prices_url_enabled_default_off() {
        assert!(!prices_url_enabled(None));
        assert!(!prices_url_enabled(Some("")));
        assert!(prices_url_enabled(Some("http://prices.test/v1/prices")));
    }
}
