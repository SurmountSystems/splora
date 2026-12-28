//! Cypress it() title: check buttons - mobile.
//!
//! Spec: ref/mempool/frontend/cypress/e2e/mainnet/mainnet.spec.ts
//! lines 455-462. Viewport `iphone-6`. The paint opens one headless window.
//! Values come from `splora_frontend_shared::check_buttons_mobile`.

#[test]
fn check_buttons_mobile() {
    let painted = splora_native::paint_check_buttons_mobile("iphone-6");
    let shared = splora_frontend_shared::check_buttons_mobile("iphone-6");
    assert_eq!(
        painted.small_buttons_second_child_visible,
        shared.small_buttons_second_child_visible
    );
    assert_eq!(painted.dropdown_fees_visible, shared.dropdown_fees_visible);
    assert_eq!(painted.btn_group_visible, shared.btn_group_visible);
    assert!(painted.small_buttons_second_child_visible);
    assert!(painted.dropdown_fees_visible);
    assert!(painted.btn_group_visible);

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check_buttons_mobile.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "mobile check buttons must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("crate::open_headless::await_open_then_quit"),
        "mobile check buttons must open through open_headless: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "mobile check buttons must mark hot GPUI paint with optimize(speed): {path:?}"
    );
    assert!(
        product.contains("canvas("),
        "mobile check buttons must lay out through GPUI canvas: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::check_buttons_mobile"),
        "mobile check buttons must call shared: {path:?}"
    );

    let body = include_str!("../../shared/tests/fixtures/hashrate_pools.json");
    let rows = splora_frontend_shared::parse_hashrate(body).expect("hashrate_pools fixture");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].pool_name, "Foundry USA");
    assert_eq!(rows[1].pool_name, "AntPool");
}
