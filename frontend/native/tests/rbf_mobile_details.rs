//! Native paint of the mobile replace-by-fee alert on transaction details.
//!
//! The alert text comes from `splora_native::paint_mobile_rbf_replacement_alert`,
//! which paints through GPUI and `splora_frontend_shared::mobile_rbf_replacement_alert`.

#[test]
fn paint_shows_rbf_transactions_properly_mobile_details() {
    let first = "8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46";
    let second = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let replaced = "This transaction has been replaced by:";

    let unconfirmed = splora_native::paint_mobile_rbf_replacement_alert(Some(first), false);
    assert!(unconfirmed.contains(replaced), "{unconfirmed}");
    assert!(unconfirmed.contains("alert alert-mempool"), "{unconfirmed}");
    assert!(unconfirmed.contains(first), "{unconfirmed}");

    let other = splora_native::paint_mobile_rbf_replacement_alert(Some(second), false);
    assert!(other.contains(replaced), "{other}");
    assert!(other.contains(second), "{other}");
    assert!(!other.contains(first), "{other}");

    let confirmed = splora_native::paint_mobile_rbf_replacement_alert(Some(first), true);
    assert!(!confirmed.contains(replaced), "{confirmed}");
    assert!(!confirmed.contains(first), "{confirmed}");

    let missing = splora_native::paint_mobile_rbf_replacement_alert(None, false);
    assert!(!missing.contains(replaced), "{missing}");

    let shared = splora_frontend_shared::mobile_rbf_replacement_alert(Some(first), false);
    assert_eq!(
        unconfirmed, shared,
        "mobile details alert equals the shared replacement alert"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_mobile_details.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "mobile RBF details must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::mobile_rbf_replacement_alert"),
        "mobile RBF details must call shared: {path:?}"
    );
}

const RBF_01: &str = include_str!("../../shared/tests/fixtures/rbf_01.json");

#[test]
fn rbf_mobile_details_paints_recorded_json() {
    splora_frontend_shared::later_rbf_mobile_details();
    let trees = splora_frontend_shared::parse_rbf(RBF_01).expect("rbf_01");
    assert_eq!(trees.len(), 1);
    let painted = splora_native::paint_mobile_rbf_details(RBF_01, false);
    assert_eq!(painted.trees, trees);
    assert_eq!(painted.availability, "served");
    assert!(
        painted.alert.contains(&trees[0].tx.txid),
        "mobile details alert uses the parsed replacement txid: {}",
        painted.alert
    );
    assert_eq!(painted.laid, painted.alert);
    assert!(
        painted.row_heights.iter().all(|height| *height > 0.0),
        "mobile details alert was not laid out"
    );
    let confirmed = splora_native::paint_mobile_rbf_details(RBF_01, true);
    assert!(
        confirmed.alert.is_empty(),
        "confirmed details hide the alert"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_mobile_details.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("splora_frontend_shared::parse_rbf("),
        "mobile RBF details must call shared parse_rbf: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "mobile RBF details hot paint must use optimize(speed): {path:?}"
    );
}
