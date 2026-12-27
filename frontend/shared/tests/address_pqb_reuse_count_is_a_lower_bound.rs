//! Electrum PQB reuse count is a lower bound until the page is fully loaded.
//!
//! Mempool `344d868cb79bb7cf71e3ea615d2bdc941e6bfb5b`: the address alert says
//! "at least" while Electrum history is still paging in.

use splora_frontend_shared::pqb_reuse_warning;

const PQB_V1: &str = include_str!("../../native/tests/pqb_v1_script.hex");

#[test]
fn address_pqb_reuse_count_is_a_lower_bound() {
    let pqb_v1 = PQB_V1.trim();
    let loading = pqb_reuse_warning(pqb_v1, 2, true, false).expect("Electrum lower bound");
    assert_eq!(loading.count, 2);
    assert!(loading.is_lower_bound);
    assert!(
        loading
            .text()
            .starts_with("This PQB lock was paid at least 2 times."),
        "unfinished Electrum history must say at least: {}",
        loading.text()
    );

    let loaded_electrum = pqb_reuse_warning(pqb_v1, 2, true, true).expect("loaded Electrum");
    assert!(!loaded_electrum.is_lower_bound);
    assert!(
        loaded_electrum
            .text()
            .starts_with("This PQB lock was paid 2 times.")
    );
    assert!(!loaded_electrum.text().contains("at least"));

    let esplora = pqb_reuse_warning(pqb_v1, 2, false, false).expect("Esplora is exact");
    assert!(!esplora.is_lower_bound);
    assert!(!esplora.text().contains("at least"));
}
