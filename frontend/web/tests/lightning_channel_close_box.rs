//! Web HTML paint of Angular ChannelCloseBoxComponent `should create`.
//!
//! Shared `parse_lightning_channel_close_box` reads recorded
//! `lnd_channel_close_box.json`. Web paints those fields. This is not a CSS
//! catalog dump and not an invented LND.

use splora_web::{lightning_page_markup, paint_lightning_channel_close_box};

const CHANNEL_CLOSE_BOX_FIXTURE: &str =
    include_str!("../../shared/tests/fixtures/lnd_channel_close_box.json");
const SOURCE_PATH: &str =
    "app/lightning/channel/channel-close-box/channel-close-box.component.scss";

#[test]
fn lightning_channel_close_box_should_create() {
    splora_frontend_shared::lightning_channel_close_box();
    let parsed =
        splora_frontend_shared::parse_lightning_channel_close_box(CHANNEL_CLOSE_BOX_FIXTURE)
            .expect("recorded lnd_channel_close_box.json");
    let painted = paint_lightning_channel_close_box(CHANNEL_CLOSE_BOX_FIXTURE);
    let availability = splora_frontend_shared::route_availability("/lightning/channel/close");
    let rules = splora_frontend_shared::all_rules();
    let selectors: Vec<&str> = rules
        .iter()
        .filter(|rule| rule.source_path == SOURCE_PATH)
        .map(|rule| rule.selector_path)
        .collect();

    assert!(
        painted.created,
        "ChannelCloseBoxComponent constructs: {painted:?}"
    );
    assert_eq!(
        painted.availability, availability,
        "close box availability comes from shared route_availability"
    );
    assert_eq!(painted.availability, "served");
    assert_eq!(
        painted.source_path, SOURCE_PATH,
        "close box source_path is the shared catalog path"
    );
    assert_eq!(
        painted.parsed, parsed,
        "close box paint uses shared parse_lightning_channel_close_box"
    );
    assert!(parsed.show_starting_balance);
    assert!(parsed.show_closing_balance);
    assert_eq!(parsed.min_starting_balance, 360_000);
    assert_eq!(parsed.max_starting_balance, 760_000);
    assert_eq!(parsed.min_closing_balance, 400_000);
    assert_eq!(parsed.max_closing_balance, 400_000);

    for haystack in [&painted.laid, &painted.markup] {
        assert!(
            haystack.contains("Starting balance"),
            "painted rows include starting balance: {haystack}"
        );
        assert!(
            haystack.contains("alice"),
            "painted rows include parsed left alias: {haystack}"
        );
        assert!(
            haystack.contains("bob"),
            "painted rows include parsed right alias: {haystack}"
        );
        assert!(
            haystack.contains("360000 - 760000"),
            "painted rows include parsed starting-balance range: {haystack}"
        );
        assert!(
            haystack.contains("Closing balance"),
            "painted rows include closing balance: {haystack}"
        );
        assert!(
            haystack.contains("400000"),
            "painted rows include parsed closing balance: {haystack}"
        );
        assert!(
            haystack.contains("1000000"),
            "painted rows include parsed capacity: {haystack}"
        );
        assert!(
            haystack.contains("330"),
            "painted rows include parsed closing fee: {haystack}"
        );
    }
    assert_ne!(
        painted.markup, painted.selectors,
        "close box markup must paint parsed fields, not only catalog selectors"
    );
    assert!(
        painted.markup.contains("starting-balance"),
        "close box markup uses the Angular starting-balance class: {}",
        painted.markup
    );

    for selector in &selectors {
        assert!(
            painted.selectors.contains(selector),
            "close box includes shared selector {selector}: {}",
            painted.selectors
        );
    }

    let page = lightning_page_markup();
    assert!(
        page.contains(&painted.markup),
        "LightningPage must show the channel close box paint: {page}"
    );

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lightning_channel_close_box.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("parse_lightning_channel_close_box"),
        "close box must paint through shared parse: {path:?}"
    );
    assert!(
        !product.contains("serde_json::from_str"),
        "close box must not invent a second parser: {path:?}"
    );

    let page_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lightning_page.rs");
    let page_product = std::fs::read_to_string(&page_src)
        .unwrap_or_else(|error| panic!("read {page_src:?}: {error}"));
    assert!(
        page_product.contains("paint_lightning_channel_close_box"),
        "LightningPage markup must call paint_lightning_channel_close_box: {page_src:?}"
    );
}
