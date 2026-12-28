//! Angular ChannelBoxComponent `should create`.
//!
//! Spec: `ref/mempool/frontend/src/app/lightning/channel/channel-box/channel-box.component.spec.ts`.
//! The native paint opens one headless window, parses recorded shared
//! `lnd_channel_box.json` through `parse_lightning_channel_box`, draws the
//! shared catalog selectors for `channel-box.component.scss`, and returns
//! the shared lightning-channel route availability. This test does not
//! invent a public key, alias, fee rate, or capacity. Shared
//! `lightning_channel_box` also parses recorded LND REST `/v1/graph` JSON.

const CHANNEL_BOX_FIXTURE: &str = include_str!("../../shared/tests/fixtures/lnd_channel_box.json");
const GRAPH_FIXTURE: &str = include_str!("../../shared/tests/fixtures/lnd_graph.json");

#[test]
fn lightning_channel_box_should_create() {
    splora_frontend_shared::lightning_channel_box();
    let graph = splora_frontend_shared::parse_lightning_graph(GRAPH_FIXTURE)
        .expect("recorded lnd_graph.json");
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.nodes[0].alias, "alice");
    assert_eq!(graph.edges[0].capacity, "1000000");
    let parsed = splora_frontend_shared::parse_lightning_channel_box(CHANNEL_BOX_FIXTURE)
        .expect("recorded lnd_channel_box.json");
    let painted = splora_native::paint_lightning_channel_box(CHANNEL_BOX_FIXTURE);
    let availability = splora_frontend_shared::route_availability("/lightning/channel");
    let rules = splora_frontend_shared::all_rules();
    let selectors: Vec<&str> = rules
        .iter()
        .filter(|rule| {
            rule.source_path == "app/lightning/channel/channel-box/channel-box.component.scss"
        })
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
        painted.source_path, "app/lightning/channel/channel-box/channel-box.component.scss",
        "channel box source_path is the shared catalog path"
    );
    assert_eq!(
        painted.parsed, parsed,
        "channel box paint uses shared parse_lightning_channel_box"
    );
    assert_eq!(parsed.alias.as_deref(), Some("alice"));
    assert_eq!(parsed.capacity, 5_000_000);
    assert_eq!(parsed.base_fee_mtokens, Some(1000));
    assert!(
        painted.laid.contains("alice"),
        "painted rows include parsed alias: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains(&parsed.public_key),
        "painted rows include parsed public key: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("12 channels"),
        "painted rows include parsed channel count: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("5000000"),
        "painted rows include parsed capacity: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("Fee rate 1 ppm"),
        "painted rows include parsed fee rate: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("Base fee 1000"),
        "painted rows include parsed base fee: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("Min HTLC 1000"),
        "painted rows include parsed min HTLC: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("Max HTLC 990000000"),
        "painted rows include parsed max HTLC: {}",
        painted.laid
    );
    assert!(
        painted.laid.contains("40 blocks"),
        "painted rows include parsed timelock delta: {}",
        painted.laid
    );
    for selector in &selectors {
        assert!(
            painted.selectors.contains(selector),
            "laid-out channel box includes shared selector {selector}: {}",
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
        "channel box row heights come from laid-out bounds, heights {:?}",
        painted.row_heights
    );

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lightning_channel_box.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "channel box must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::all_rules"),
        "channel box must call shared all_rules: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::route_availability"),
        "channel box must call shared route_availability: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_lightning_channel_box"),
        "channel box must call shared parse_lightning_channel_box: {path:?}"
    );
}
