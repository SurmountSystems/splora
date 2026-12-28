//! Parsers for `GET /v1/prices` and `GET /api/v1/historical-price`.
//!
//! Latest keys from the Mempool docs sample: `time`, `USD`, `EUR`, `GBP`,
//! `CAD`, `CHF`, `AUD`, `JPY`. Historical bodies are `prices` plus
//! `exchangeRates`.

use serde::Deserialize;

use crate::parse::ParseError;

/// Latest bitcoin price denominated in main currencies.
///
/// `GET /v1/prices` (curl `/api/v1/prices`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Prices {
    pub time: u64,
    #[serde(rename = "USD")]
    pub usd: f64,
    #[serde(rename = "EUR")]
    pub eur: f64,
    #[serde(rename = "GBP")]
    pub gbp: f64,
    #[serde(rename = "CAD")]
    pub cad: f64,
    #[serde(rename = "CHF")]
    pub chf: f64,
    #[serde(rename = "AUD")]
    pub aud: f64,
    #[serde(rename = "JPY")]
    pub jpy: f64,
}

/// One row in `GET /api/v1/historical-price` `prices`.
///
/// Currency keys are omitted when that quote is not in the response.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HistoricalPricePoint {
    pub time: u64,
    #[serde(default, rename = "USD")]
    pub usd: Option<f64>,
    #[serde(default, rename = "EUR")]
    pub eur: Option<f64>,
    #[serde(default, rename = "GBP")]
    pub gbp: Option<f64>,
    #[serde(default, rename = "CAD")]
    pub cad: Option<f64>,
    #[serde(default, rename = "CHF")]
    pub chf: Option<f64>,
    #[serde(default, rename = "AUD")]
    pub aud: Option<f64>,
    #[serde(default, rename = "JPY")]
    pub jpy: Option<f64>,
}

/// USD cross rates on a historical-price body.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExchangeRates {
    #[serde(rename = "USDEUR")]
    pub usd_eur: f64,
    #[serde(rename = "USDGBP")]
    pub usd_gbp: f64,
    #[serde(rename = "USDCAD")]
    pub usd_cad: f64,
    #[serde(rename = "USDCHF")]
    pub usd_chf: f64,
    #[serde(rename = "USDAUD")]
    pub usd_aud: f64,
    #[serde(rename = "USDJPY")]
    pub usd_jpy: f64,
}

/// `GET /api/v1/historical-price` when `--prices-url` is set.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HistoricalPrices {
    pub prices: Vec<HistoricalPricePoint>,
    #[serde(default, rename = "exchangeRates")]
    pub exchange_rates: Option<ExchangeRates>,
}

/// `GET /v1/prices`.
pub fn parse_prices(body: &str) -> Result<Prices, ParseError> {
    Ok(serde_json::from_str(body)?)
}

/// `GET /api/v1/historical-price`.
pub fn parse_historical_price(body: &str) -> Result<HistoricalPrices, ParseError> {
    Ok(serde_json::from_str(body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_prices_docs_sample() {
        let prices = parse_prices(
            r#"{
  "time": 1703252411,
  "USD": 43753,
  "EUR": 40545,
  "GBP": 37528,
  "CAD": 58123,
  "CHF": 37438,
  "AUD": 64499,
  "JPY": 6218915
}"#,
        )
        .expect("prices sample");
        assert_eq!(prices.time, 1_703_252_411);
        assert_eq!(prices.usd, 43_753.0);
        assert_eq!(prices.jpy, 6_218_915.0);
    }

    #[test]
    fn parse_historical_price_docs_sample() {
        let historical = parse_historical_price(
            r#"{
  "prices": [
    {
      "time": 1499904000,
      "EUR": 1964,
      "USD": 2254.9
    }
  ],
  "exchangeRates": {
    "USDEUR": 0.92,
    "USDGBP": 0.78,
    "USDCAD": 1.36,
    "USDCHF": 0.89,
    "USDAUD": 1.53,
    "USDJPY": 149.48
  }
}"#,
        )
        .expect("historical sample");
        assert_eq!(historical.prices[0].time, 1_499_904_000);
        assert_eq!(historical.prices[0].eur, Some(1964.0));
        assert_eq!(historical.prices[0].usd, Some(2254.9));
        let rates = historical.exchange_rates.expect("exchangeRates");
        assert_eq!(rates.usd_eur, 0.92);
    }

    #[test]
    fn parse_prices_fixture() {
        let body = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/prices.json"
        ));
        let prices = parse_prices(body).expect("prices fixture");
        assert_eq!(prices.time, 1_703_252_411);
        assert_eq!(prices.usd, 43_753.0);
    }

    #[test]
    fn parse_historical_price_fixture() {
        let body = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/historical_price.json"
        ));
        let historical = parse_historical_price(body).expect("historical_price fixture");
        assert_eq!(historical.prices[0].time, 1_499_904_000);
        assert_eq!(historical.prices[0].usd, Some(2254.9));
    }
}
