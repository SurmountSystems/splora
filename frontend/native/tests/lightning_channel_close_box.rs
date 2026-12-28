//! Angular ChannelCloseBoxComponent `should create`.
//!
//! Spec: `ref/mempool/frontend/src/app/lightning/channel/channel-close-box/channel-close-box.component.spec.ts`.
//! The native paint opens one headless window, parses recorded shared
//! `lnd_channel_close_box.json` through `parse_lightning_channel_close_box`,
//! draws the shared catalog selectors for `channel-close-box.component.scss`,
//! and returns the shared lightning-channel close route availability. This
//! test does not invent a starting balance, closing fee, or node alias.
//! Shared `lightning_channel_close_box` uses the same recorded fixture.

const CHANNEL_CLOSE_BOX_FIXTURE: &str =
    include_str!("../../shared/tests/fixtures/lnd_channel_close_box.json");

#[test]
fn lightning_channel_close_box_should_create() {
    splora_frontend_shared::lightning_channel_close_box();
    let parsed =
        splora_frontend_shared::parse_lightning_channel_close_box(CHANNEL_CLOSE_BOX_FIXTURE)
            .expect("recorded lnd_channel_close_box.json");
    let painted = splora_native::paint_lightning_channel_close_box(CHANNEL_CLOSE_BOX_FIXTURE);
    let availability = splora_frontend_shared::route_availability("/lightning/channel/close");
    let rules = splora_frontend_shared::all_rules();
    let selectors: Vec<&str> = rules
        .iter()
        .filter(|rule| {
            rule.source_path
                == "app/lightning/channel/channel-close-box/channel-close-box.component.scss"
        })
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
        painted.source_path,
        "app/lightning/channel/channel-close-box/channel-close-box.component.scss",
        "close box source_path is the shared catalog path"
    );
    assert_eq!(
        painted.parsed, parsed,
        "close box paint uses shared parse_lightning_channel_close_box"
    );
    assert!(parsed.show_starting_balance);
    assert_eq!(parsed.min_starting_balance, 360_000);
    assert_eq!(parsed.max_starting_balance, 760_000);
    assert!(
        painted.laid.contains("Starting balance"),
        "painted rows include starting balance: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("alice"),
        "painted rows include parsed left alias: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("bob"),
        "painted rows include parsed right alias: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("360000 - 760000"),
        "painted rows include parsed starting-balance range: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("1000000"),
        "painted rows include parsed capacity: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("330"),
        "painted rows include parsed closing fee: {}",
        painted.laid
    );
    assert!(parsed.show_closing_balance);
    assert!(
        painted.laid.contains("Closing balance"),
        "painted rows include closing balance: {}",
        painted.laid
    );
    for selector in &selectors {
        assert!(
            painted.selectors.contains(selector),
            "laid-out close box includes shared selector {selector}: {}",
            painted.selectors
        );
        assert!(
            painted.laid.contains(selector),
            "painted rows include shared selector {selector}: {}",
            painted.laid
        );
    }
    assert!(
        !painted.row_heights.is_empty() && painted.row_heights.iter().all(|height| *height > 0.0),
        "close box row heights come from laid-out bounds, heights {:?}",
        painted.row_heights
    );

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lightning_channel_close_box.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "close box must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::all_rules"),
        "close box must call shared all_rules: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::route_availability"),
        "close box must call shared route_availability: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_lightning_channel_close_box"),
        "close box must call shared parse_lightning_channel_close_box: {path:?}"
    );
}
