//! Cypress it() title: loads the graphs page - mobile.
//!
//! Spec: ref/mempool/frontend/cypress/e2e/liquidtestnet/liquidtestnet.spec.ts
//! lines 60-65. Viewport iphone-6. `.tv-only` does not exist.
//! The paint opens one headless window. Values come from
//! `splora_frontend_shared::loads_the_graphs_page_mobile`.

#[test]
fn loads_the_graphs_page_mobile() {
    let painted = splora_native::paint_loads_the_graphs_page_mobile("iphone-6");
    let shared = splora_frontend_shared::loads_the_graphs_page_mobile("iphone-6");
    assert!(!painted.tv_only_exists);
    assert_eq!(painted, shared);

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/loads_the_graphs_page_mobile.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "graphs page mobile must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("crate::open_headless::await_open_then_quit"),
        "graphs page mobile must open through open_headless: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "graphs page mobile must mark hot GPUI paint with optimize(speed): {path:?}"
    );
    assert!(
        product.contains("canvas("),
        "graphs page mobile must lay out through GPUI canvas: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::loads_the_graphs_page_mobile"),
        "graphs page mobile must call shared: {path:?}"
    );

    let body = include_str!("../../shared/tests/fixtures/statistics.json");
    let stats = splora_frontend_shared::parse_statistics(body).expect("statistics fixture");
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].added, 1_700_000_000);
    assert_eq!(stats[0].vsizes.len(), 38);
    assert_eq!(stats[1].count, 40_100.0);
}
