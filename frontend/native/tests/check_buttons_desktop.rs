//! Cypress it() title: check buttons - desktop.
//!
//! Spec: ref/mempool/frontend/cypress/e2e/mainnet/mainnet.spec.ts
//! lines 473-480. Viewport `macbook-16`. The paint opens one headless window.
//! Values come from `splora_frontend_shared::check_buttons_desktop`.

#[test]
fn check_buttons_desktop() {
    let painted = splora_native::paint_check_buttons_desktop("macbook-16");
    let shared = splora_frontend_shared::check_buttons_desktop("macbook-16");
    assert_eq!(painted, shared);
    assert!(painted.small_buttons_second_child_visible);
    assert!(painted.dropdown_fees_visible);
    assert!(painted.btn_group_visible);

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check_buttons_desktop.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "desktop check buttons must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("crate::open_headless::await_open_then_quit"),
        "desktop check buttons must open through open_headless: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "desktop check buttons must mark hot GPUI paint with optimize(speed): {path:?}"
    );
    assert!(
        product.contains("canvas("),
        "desktop check buttons must lay out through GPUI canvas: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::check_buttons_desktop"),
        "desktop check buttons must call shared: {path:?}"
    );

    let body = include_str!("../../shared/tests/fixtures/hashrate_pools.json");
    let rows = splora_frontend_shared::parse_hashrate(body).expect("hashrate_pools fixture");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].pool_name, "Foundry USA");
    assert_eq!(rows[1].pool_name, "AntPool");
}
