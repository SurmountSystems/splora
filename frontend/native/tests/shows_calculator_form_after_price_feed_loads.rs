//! Cypress title: shows calculator form after price feed loads.
//!
//! Spec: ref/mempool/frontend/cypress/e2e/mainnet/calculator.spec.ts
//! lines 209-212. The loaded calculator form does not contain
//! `Waiting for price feed...`, and the bitcoin input is visible.
//! This test calls `paint_shows_calculator_form_after_price_feed_loads`.
//! That paint opens one headless window with `show: false` and quits
//! before it returns. Text and bitcoin visibility come from
//! `splora_frontend_shared::shows_calculator_form_after_price_feed_loads`.
//! Quotes come from `splora_frontend_shared::parse_prices` on recorded
//! `prices.json`. This test does not invent a price, a block hash, a fee,
//! or the heading `1 transaction`. It does not call a keypress paint.

const PRICES: &str = include_str!("../../shared/tests/fixtures/prices.json");

#[test]
fn shows_calculator_form_after_price_feed_loads() {
    let parsed = splora_frontend_shared::parse_prices(PRICES).expect("recorded prices.json");
    let painted = splora_native::paint_shows_calculator_form_after_price_feed_loads(PRICES);
    let shared = splora_frontend_shared::shows_calculator_form_after_price_feed_loads();
    assert!(
        !painted.text.contains("Waiting for price feed..."),
        "cy.contains('Waiting for price feed...').should('not.exist'), got {}",
        painted.text
    );
    assert!(
        painted.bitcoin_visible,
        "input[formControlName=\"bitcoin\"] is visible"
    );
    assert_eq!(
        painted.text, shared.text,
        "painted text equals the shared form text"
    );
    assert_eq!(
        painted.bitcoin_visible, shared.bitcoin_visible,
        "painted bitcoin visibility equals the shared flag"
    );
    assert_eq!(
        painted.parsed, parsed,
        "calculator form paint uses shared parse_prices"
    );
    assert_eq!(parsed.time, 1_703_252_411);
    assert_eq!(parsed.usd, 43_753.0);
    assert_eq!(parsed.jpy, 6_218_915.0);
    assert_eq!(
        splora_frontend_shared::route_availability("/v1/prices"),
        "served"
    );
    assert!(
        painted.form_row.contains("formControlName=\"bitcoin\""),
        "the laid-out form includes the bitcoin input: {}",
        painted.form_row
    );
    assert!(
        !painted.form_row.contains("Waiting for price feed..."),
        "the laid-out form does not contain the waiting sentence: {}",
        painted.form_row
    );
    assert!(
        painted.form_row.contains(&format!("USD {}", parsed.usd)),
        "the laid-out form includes the parsed USD quote: {}",
        painted.form_row
    );
    assert!(
        painted.form_row.contains(&format!("JPY {}", parsed.jpy)),
        "the laid-out form includes the parsed JPY quote: {}",
        painted.form_row
    );
    assert!(
        painted.form_row.contains(&format!("time {}", parsed.time)),
        "the laid-out form includes the parsed price time: {}",
        painted.form_row
    );
    let rows = painted.form_row.lines().count();
    assert_eq!(
        painted.row_heights.len(),
        rows,
        "each laid-out line needs a row height, row {:?} heights {:?}",
        painted.form_row,
        painted.row_heights
    );
    assert!(
        !painted.row_heights.is_empty() && painted.row_heights.iter().all(|height| *height > 0.0),
        "row heights come from laid-out bounds and must be positive, heights {:?}",
        painted.row_heights
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/shows_calculator_form_after_price_feed_loads.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "calculator form must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::shows_calculator_form_after_price_feed_loads"),
        "calculator form must call shared: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_prices"),
        "calculator form must parse recorded prices JSON: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "calculator form must mark hot GPUI paint with optimize(speed): {path:?}"
    );
}
