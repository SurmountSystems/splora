//! Search form hides Go to when an address checksum is invalid.
//!
//! Mempool `425a51a`: the dropdown Go to is `matchesAddress`, which is the
//! address regex plus `isValidAddress` (checksum). An invalid checksum still
//! matches the regex.

use splora_frontend_shared::search_address_match;

#[test]
fn search_hides_go_to_for_invalid_address_checksums() {
    const VALID_BECH32: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
    const INVALID_BECH32: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5";
    const VALID_BASE58: &str = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa";
    const INVALID_BASE58: &str = "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb";

    let valid_bech32 = search_address_match(VALID_BECH32, "mainnet");
    assert!(valid_bech32.address_valid);
    assert!(valid_bech32.offers_go_to);

    let invalid_bech32 = search_address_match(INVALID_BECH32, "mainnet");
    assert!(invalid_bech32.matches_address_shape);
    assert!(!invalid_bech32.address_valid);
    assert!(
        !invalid_bech32.offers_go_to,
        "invalid bech32 checksum must not offer Go to"
    );

    let valid_base58 = search_address_match(VALID_BASE58, "mainnet");
    assert!(valid_base58.address_valid);
    assert!(valid_base58.offers_go_to);

    let invalid_base58 = search_address_match(INVALID_BASE58, "mainnet");
    assert!(invalid_base58.matches_address_shape);
    assert!(!invalid_base58.address_valid);
    assert!(
        !invalid_base58.offers_go_to,
        "invalid base58 checksum must not offer Go to"
    );
}
