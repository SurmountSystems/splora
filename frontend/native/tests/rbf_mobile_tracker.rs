//! Native paint of the mobile replace-by-fee alert on the transaction tracker.
//!
//! The alert text comes from `splora_native::paint_mobile_rbf_tracker_alert`,
//! which paints through GPUI and `splora_frontend_shared::mobile_rbf_tracker_alert`.

#[test]
fn paint_shows_rbf_transactions_properly_mobile_tracker() {
    let first = "8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46";
    let second = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let replaced_class = "alert-replaced";
    let replaced_by = "This transaction has been replaced by:";
    let newer = "Your transaction has been replaced by a newer version!";
    let mempool_alert = "alert alert-mempool";

    let replaced = splora_native::paint_mobile_rbf_tracker_alert(Some(first), true);
    assert!(replaced.contains(replaced_class), "{replaced}");
    assert!(replaced.contains(replaced_by), "{replaced}");
    assert!(replaced.contains(first), "{replaced}");
    assert!(replaced.contains(newer), "{replaced}");
    assert!(!replaced.contains(mempool_alert), "{replaced}");

    let other = splora_native::paint_mobile_rbf_tracker_alert(Some(second), true);
    assert!(other.contains(replaced_class), "{other}");
    assert!(other.contains(replaced_by), "{other}");
    assert!(other.contains(second), "{other}");
    assert!(other.contains(newer), "{other}");
    assert!(!other.contains(first), "{other}");
    assert!(!other.contains(mempool_alert), "{other}");

    let not_replaced = splora_native::paint_mobile_rbf_tracker_alert(Some(first), false);
    assert!(!not_replaced.contains(replaced_class), "{not_replaced}");
    assert!(!not_replaced.contains(replaced_by), "{not_replaced}");
    assert!(!not_replaced.contains(newer), "{not_replaced}");
    assert!(!not_replaced.contains(first), "{not_replaced}");

    let absent = splora_native::paint_mobile_rbf_tracker_alert(None, false);
    assert!(!absent.contains(replaced_class), "{absent}");
    assert!(!absent.contains(replaced_by), "{absent}");
    assert!(!absent.contains(newer), "{absent}");

    let shared = splora_frontend_shared::mobile_rbf_tracker_alert(Some(first), true);
    assert_eq!(
        replaced, shared,
        "mobile tracker alert equals the shared tracker alert"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_mobile_tracker.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "mobile RBF tracker must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::mobile_rbf_tracker_alert"),
        "mobile RBF tracker must call shared: {path:?}"
    );
}

const RBF_02: &str = include_str!("../../shared/tests/fixtures/rbf_02.json");

#[test]
fn rbf_mobile_tracker_paints_recorded_json() {
    splora_frontend_shared::later_rbf_mobile_tracker();
    let trees = splora_frontend_shared::parse_rbf(RBF_02).expect("rbf_02");
    let latest = splora_frontend_shared::parse_rbf_latest(RBF_02).expect("rbf_02 rbfLatest");
    assert_eq!(trees, latest);
    assert_eq!(trees.len(), 2);
    let painted = splora_native::paint_mobile_rbf_tracker(RBF_02, true);
    assert_eq!(painted.trees, trees);
    assert_eq!(painted.latest, latest);
    assert!(
        painted.alert.contains(&latest[0].tx.txid),
        "mobile tracker alert uses the parsed replacement txid: {}",
        painted.alert
    );
    assert_eq!(painted.laid, painted.alert);
    assert!(
        painted.row_heights.iter().all(|height| *height > 0.0),
        "mobile tracker alert was not laid out"
    );
    let not_replaced = splora_native::paint_mobile_rbf_tracker(RBF_02, false);
    assert!(
        not_replaced.alert.is_empty(),
        "tracker hides the alert when the tx was not replaced"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_mobile_tracker.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("splora_frontend_shared::parse_rbf_latest("),
        "mobile RBF tracker must call shared parse_rbf_latest: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "mobile RBF tracker hot paint must use optimize(speed): {path:?}"
    );
}
