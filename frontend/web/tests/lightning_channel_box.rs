//! Web HTML paint of Angular ChannelBoxComponent `should create`.
//!
//! Shared `parse_lightning_channel_box` reads recorded `lnd_channel_box.json`.
//! Web paints those fields. This is not a CSS catalog dump, not a
//! transaction-input badge, and not an invented LND.

use splora_web::{lightning_page_markup, paint_lightning_channel_box};

const CHANNEL_BOX_FIXTURE: &str = include_str!("../../shared/tests/fixtures/lnd_channel_box.json");
const SOURCE_PATH: &str = "app/lightning/channel/channel-box/channel-box.component.scss";

#[test]
fn lightning_channel_box_should_create() {
    splora_frontend_shared::lightning_channel_box();
    let parsed = splora_frontend_shared::parse_lightning_channel_box(CHANNEL_BOX_FIXTURE)
        .expect("recorded lnd_channel_box.json");
    let painted = paint_lightning_channel_box(CHANNEL_BOX_FIXTURE);
    let availability = splora_frontend_shared::route_availability("/lightning/channel");
    let rules = splora_frontend_shared::all_rules();
    let selectors: Vec<&str> = rules
        .iter()
        .filter(|rule| rule.source_path == SOURCE_PATH)
        .map(|rule| rule.selector_path)
        .collect();

    assert!(
        painted.created,
        "ChannelBoxComponent constructs: {painted:?}"
    );
    assert_eq!(
        painted.availability, availability,
        "channel box availability comes from shared route_availability"
    );
    assert_eq!(painted.availability, "served");
    assert_eq!(
        painted.source_path, SOURCE_PATH,
        "channel box source_path is the shared catalog path"
    );
    assert_eq!(
        painted.parsed, parsed,
        "channel box paint uses shared parse_lightning_channel_box"
    );
    assert_eq!(parsed.alias.as_deref(), Some("alice"));
    assert_eq!(parsed.capacity, 5_000_000);
    assert_eq!(parsed.base_fee_mtokens, Some(1000));

    for haystack in [&painted.laid, &painted.markup] {
        assert!(
            haystack.contains("alice"),
            "painted rows include parsed alias: {haystack}"
        );
        assert!(
            haystack.contains(&parsed.public_key),
            "painted rows include parsed public key: {haystack}"
        );
        assert!(
            haystack.contains("12 channels"),
            "painted rows include parsed channel count: {haystack}"
        );
        assert!(
            haystack.contains("5000000"),
            "painted rows include parsed capacity: {haystack}"
        );
        assert!(
            haystack.contains("Fee rate 1 ppm"),
            "painted rows include parsed fee rate: {haystack}"
        );
        assert!(
            haystack.contains("Base fee 1000"),
            "painted rows include parsed base fee: {haystack}"
        );
        assert!(
            haystack.contains("Min HTLC 1000"),
            "painted rows include parsed min HTLC: {haystack}"
        );
        assert!(
            haystack.contains("Max HTLC 990000000"),
            "painted rows include parsed max HTLC: {haystack}"
        );
        assert!(
            haystack.contains("40 blocks"),
            "painted rows include parsed timelock delta: {haystack}"
        );
    }
    assert_ne!(
        painted.markup, painted.selectors,
        "channel box markup must paint parsed fields, not only catalog selectors"
    );
    assert!(
        painted.markup.contains("box-top"),
        "channel box markup uses the Angular box-top class: {}",
        painted.markup
    );

    for selector in &selectors {
        assert!(
            painted.selectors.contains(selector),
            "channel box includes shared selector {selector}: {}",
            painted.selectors
        );
    }

    let page = lightning_page_markup();
    assert!(
        page.contains(&painted.markup),
        "LightningPage must show the channel box paint: {page}"
    );

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lightning_channel_box.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("parse_lightning_channel_box"),
        "channel box must paint through shared parse: {path:?}"
    );
    assert!(
        !product.contains("serde_json::from_str"),
        "channel box must not invent a second parser: {path:?}"
    );

    let page_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lightning_page.rs");
    let page_product = std::fs::read_to_string(&page_src)
        .unwrap_or_else(|error| panic!("read {page_src:?}: {error}"));
    assert!(
        page_product.contains("paint_lightning_channel_box"),
        "LightningPage markup must call paint_lightning_channel_box: {page_src:?}"
    );
}
