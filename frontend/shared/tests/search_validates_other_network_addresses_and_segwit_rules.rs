//! Search validates other-network addresses and BIP-350 segwit encoding.
//!
//! Mempool `c5bede3`: a `tb1` string is not a mainnet address, so Go to is
//! hidden and other-network rows are testnet4, testnet, and signet. Witness
//! v0 must be bech32 with a 20- or 32-byte program; v1+ must be bech32m.

use splora_frontend_shared::search_address_match;

#[test]
fn search_validates_other_network_addresses_and_segwit_rules() {
    const MAINNET_V0: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
    const MAINNET_V1: &str = "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0";
    const TESTNET_V0: &str = "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7";
    const V1_AS_BECH32: &str = "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd";
    const V0_AS_BECH32M: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kemeawh";

    let on_mainnet = search_address_match(TESTNET_V0, "mainnet");
    assert!(!on_mainnet.matches_address_shape);
    assert!(!on_mainnet.address_valid);
    assert!(!on_mainnet.offers_go_to);
    assert_eq!(on_mainnet.other_networks, ["testnet4", "testnet", "signet"]);

    let on_testnet = search_address_match(TESTNET_V0, "testnet");
    assert!(on_testnet.matches_address_shape);
    assert!(on_testnet.address_valid);
    assert!(on_testnet.offers_go_to);
    assert_eq!(on_testnet.other_networks, ["testnet4", "signet"]);

    let v0 = search_address_match(MAINNET_V0, "mainnet");
    assert!(v0.address_valid);
    assert!(v0.offers_go_to);

    let v1 = search_address_match(MAINNET_V1, "mainnet");
    assert!(v1.address_valid);
    assert!(v1.offers_go_to);

    let v1_as_bech32 = search_address_match(V1_AS_BECH32, "mainnet");
    assert!(v1_as_bech32.matches_address_shape);
    assert!(!v1_as_bech32.address_valid);
    assert!(!v1_as_bech32.offers_go_to);

    let v0_as_bech32m = search_address_match(V0_AS_BECH32M, "mainnet");
    assert!(v0_as_bech32m.matches_address_shape);
    assert!(!v0_as_bech32m.address_valid);
    assert!(!v0_as_bech32m.offers_go_to);
}
