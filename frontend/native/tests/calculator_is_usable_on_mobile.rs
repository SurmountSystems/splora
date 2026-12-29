//! Cypress it() title: calculator is usable on mobile.
//!
//! Spec: `ref/mempool/frontend/cypress/e2e/mainnet/calculator.spec.ts`.
//! Viewport iphone-6. Bitcoin, fiat, and satoshis inputs are visible.
//! The paint opens one headless window. Visibility comes from
//! `splora_frontend_shared::calculator_is_usable_on_mobile`. Quotes come
//! from `splora_frontend_shared::parse_prices` on recorded `prices.json`.

const PRICES: &str = include_str!("../../shared/tests/fixtures/prices.json");

#[test]
fn calculator_is_usable_on_mobile() {
    let parsed = splora_frontend_shared::parse_prices(PRICES).expect("recorded prices.json");
    let painted = splora_native::paint_calculator_is_usable_on_mobile("iphone-6", PRICES);
    let shared = splora_frontend_shared::calculator_is_usable_on_mobile("iphone-6");
    assert!(painted.bitcoin_visible);
    assert!(painted.fiat_visible);
    assert!(painted.satoshis_visible);
    assert_eq!(painted.bitcoin_visible, shared.bitcoin_visible);
    assert_eq!(painted.fiat_visible, shared.fiat_visible);
    assert_eq!(painted.satoshis_visible, shared.satoshis_visible);
    assert_eq!(
        painted.parsed, parsed,
        "mobile calculator paint uses shared parse_prices"
    );
    assert_eq!(parsed.time, 1_703_252_411);
    assert_eq!(parsed.usd, 43_753.0);
    assert_eq!(parsed.jpy, 6_218_915.0);
    assert_eq!(
        splora_frontend_shared::route_availability("/v1/prices"),
        "served"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/calculator_is_usable_on_mobile.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "mobile calculator must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::calculator_is_usable_on_mobile"),
        "mobile calculator must call shared: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_prices"),
        "mobile calculator must parse recorded prices JSON: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "mobile calculator must mark hot GPUI paint with optimize(speed): {path:?}"
    );
}
