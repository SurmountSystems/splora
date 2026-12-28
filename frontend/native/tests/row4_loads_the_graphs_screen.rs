//! Row 4. Cypress it() title: loads the graphs screen.
//!
//! The it() visits `/testnet4`, waits until
//! `Cypress.$('.skeleton-loader').length === 0`, clicks `#btn-graphs`,
//! and that control routes to `/graphs`.
//! Paint opens one headless window. Button id, route, and active flag come
//! from `splora_frontend_shared::after_graphs_button_loads_the_graphs_screen`.

const CYPRESS_IT: &str = "loads the graphs screen";

#[test]
fn row4_loads_the_graphs_screen() {
    let shared = splora_frontend_shared::after_graphs_button_loads_the_graphs_screen();
    assert!(shared.graphs_screen_active);
    assert_eq!(shared.button_id, "btn-graphs");
    assert_eq!(shared.route, "/graphs");

    let painted: String = splora_native::paint_loads_the_graphs_screen(
        "/testnet4",
        "#btn-graphs",
        "/graphs",
        0,
        1000,
    );
    assert!(
        painted.contains("#btn-graphs")
            && painted.contains("/graphs")
            && !painted.contains("skeleton-loader"),
        "{CYPRESS_IT}: cy.visit('/testnet4'); cy.get('#btn-graphs').click() routes to /graphs; Cypress.$('.skeleton-loader').length === 0; cy.wait(1000); got {painted:?}"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/graphs_screen.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "graphs screen must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("crate::open_headless::await_open_then_quit"),
        "graphs screen must open through open_headless: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "graphs screen must mark hot GPUI paint with optimize(speed): {path:?}"
    );
    assert!(
        product.contains("canvas("),
        "graphs screen must lay out through GPUI canvas: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::after_graphs_button_loads_the_graphs_screen"),
        "graphs screen must call shared after_graphs_button_loads_the_graphs_screen: {path:?}"
    );

    let body = include_str!("../../shared/tests/fixtures/statistics.json");
    let stats = splora_frontend_shared::parse_statistics(body).expect("statistics fixture");
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].added, 1_700_000_000);
    assert_eq!(stats[0].vsizes.len(), 38);
    assert_eq!(stats[1].count, 40_100.0);
}
