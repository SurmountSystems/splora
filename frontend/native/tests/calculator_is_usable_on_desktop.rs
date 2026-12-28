//! Cypress it() title: calculator is usable on desktop.
//!
//! Spec: `ref/mempool/frontend/cypress/e2e/mainnet/calculator.spec.ts`
//! lines 193-198. Viewport macbook-16. The bitcoin input is visible.
//! Typed text `1`. The field value includes `1`. Local UI. Endpoint none.
//! The paint opens one headless window. Values come from
//! `splora_frontend_shared::calculator_is_usable_on_desktop`. Quotes come
//! from `splora_frontend_shared::parse_prices` on recorded `prices.json`.

const PRICES: &str = include_str!("../../shared/tests/fixtures/prices.json");

#[test]
fn calculator_is_usable_on_desktop() {
    let parsed = splora_frontend_shared::parse_prices(PRICES).expect("recorded prices.json");
    let painted = splora_native::paint_calculator_is_usable_on_desktop("macbook-16", "1", PRICES);
    let shared = splora_frontend_shared::calculator_is_usable_on_desktop("macbook-16", "1");
    assert!(
        painted.bitcoin_visible,
        "the bitcoin input is visible on macbook-16"
    );
    assert!(painted.value.contains("1"), "the bitcoin value includes 1");
    assert_eq!(
        painted.bitcoin_visible, shared.bitcoin_visible,
        "painted desktop bitcoin visibility equals the shared desktop calculator"
    );
    assert_eq!(
        painted.value, shared.value,
        "painted desktop value equals the shared desktop calculator"
    );
    assert_eq!(
        painted.parsed, parsed,
        "desktop calculator paint uses shared parse_prices"
    );
    assert_eq!(parsed.time, 1_703_252_411);
    assert_eq!(parsed.usd, 43_753.0);
    assert_eq!(parsed.jpy, 6_218_915.0);
    assert_eq!(
        splora_frontend_shared::route_availability("/v1/prices"),
        "served"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/calculator_is_usable_on_desktop.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "desktop calculator must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::calculator_is_usable_on_desktop"),
        "desktop calculator must call shared: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_prices"),
        "desktop calculator must parse recorded prices JSON: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "desktop calculator must mark hot GPUI paint with optimize(speed): {path:?}"
    );
}
