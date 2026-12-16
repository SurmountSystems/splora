//! Enter still navigates to `/address/{typed}` when the checksum is invalid.
//!
//! Mempool `9394dd5` (2026-11-16) removed `isValidAddress` from `search()`, so
//! Enter navigates to `/address/{typed}` on an invalid checksum. Go to stays
//! hidden (`425a51a`): `matchesAddress` is still the regex plus checksum.

use splora_frontend_shared::search_address_match;

#[test]
fn search_keeps_enter_navigation_for_invalid_addresses() {
    const INVALID_BECH32: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5";
    const VALID_BECH32: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
    const INVALID_BASE58: &str = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb";

    let invalid_bech32 = search_address_match(INVALID_BECH32, "mainnet");
    assert!(invalid_bech32.matches_address_shape);
    assert!(!invalid_bech32.address_valid);
    assert!(!invalid_bech32.offers_go_to);
    assert_eq!(
        invalid_bech32.enter_path.as_deref(),
        Some("/address/bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5")
    );

    let valid_bech32 = search_address_match(VALID_BECH32, "mainnet");
    assert!(valid_bech32.offers_go_to);
    assert_eq!(
        valid_bech32.enter_path.as_deref(),
        Some("/address/bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4")
    );

    let invalid_base58 = search_address_match(INVALID_BASE58, "mainnet");
    assert!(!invalid_base58.offers_go_to);
    assert_eq!(
        invalid_base58.enter_path.as_deref(),
        Some("/address/1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb")
    );
}
