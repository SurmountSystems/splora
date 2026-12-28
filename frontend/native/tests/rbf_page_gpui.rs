//! GPUI paint of the RBF replacements page.
//!
//! Cypress `RBF page gets updated over websockets` opening: no replacements,
//! tree length 0, GET `/api/v1/replacements` and GET `/api/v1/fullrbf/replacements`.
//! Recorded fixtures go through `parse_rbf` / `parse_rbf_list` / `parse_rbf_latest`.

use splora_frontend_shared::{parse_rbf, parse_rbf_latest, parse_rbf_list};

const RBF_01: &str = include_str!("../../shared/tests/fixtures/rbf_01.json");
const RBF_02: &str = include_str!("../../shared/tests/fixtures/rbf_02.json");
const EMPTY_LIST: &str = "[]";

#[test]
fn rbf_page_initial_paints_through_shared() {
    let painted = splora_native::paint_rbf_page_initial();
    let shared = splora_frontend_shared::rbf_page_initial();
    assert_eq!(
        painted.shows_no_replacements, shared.shows_no_replacements,
        "opening RBF page shows the no-replacements sentence"
    );
    assert_eq!(
        painted.replacement_tree_len, shared.replacement_tree_len,
        "opening RBF page tree length is the shared tree length"
    );
    assert_eq!(
        painted.requests, shared.requests,
        "opening RBF page requests equal the shared replacement GETs"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_page.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "RBF page must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::rbf_page_initial"),
        "RBF page must call shared rbf_page_initial: {path:?}"
    );
}

#[test]
fn rbf_page_paints_recorded_json_trees() {
    let list = parse_rbf_list(EMPTY_LIST).expect("opening GET list");
    let first = parse_rbf(RBF_01).expect("rbf_01");
    let first_latest = parse_rbf_latest(RBF_01).expect("rbf_01 rbfLatest");
    let painted = splora_native::paint_rbf_page_trees(EMPTY_LIST, RBF_01);
    assert_eq!(painted.list, list);
    assert_eq!(painted.trees, first);
    assert_eq!(painted.latest, first_latest);
    assert!(
        painted.laid.contains(&first[0].tx.txid),
        "rbf_01 paint must show the parsed tree txid"
    );

    let second = parse_rbf(RBF_02).expect("rbf_02");
    let painted_02 = splora_native::paint_rbf_page_trees(EMPTY_LIST, RBF_02);
    assert_eq!(painted_02.trees, second);
    assert_eq!(
        painted_02.latest,
        parse_rbf_latest(RBF_02).expect("rbf_02 rbfLatest")
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_page.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("splora_frontend_shared::parse_rbf("),
        "RBF page must call shared parse_rbf: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_rbf_list("),
        "RBF page must call shared parse_rbf_list: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_rbf_latest("),
        "RBF page must call shared parse_rbf_latest: {path:?}"
    );
}
