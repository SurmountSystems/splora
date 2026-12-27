//! Liquid script-hash previews are guarded.
//!
//! Mempool `94484e3391e1fb455d59e6a6e2f483fc1693ed71`: a Liquid script-hash
//! preview does not show a QR, does not treat the hash as a confidential
//! address, and omits Bitcoin-only FAQ links.

use splora_frontend_shared::script_hash_preview;

#[test]
fn liquid_script_hash_preview_is_guarded() {
    let liquid = script_hash_preview("liquid", true);
    assert_eq!(liquid.title, "Script hash");
    assert!(
        !liquid.show_qr,
        "Liquid script-hash preview must not show a QR"
    );
    assert!(
        !liquid.validate_confidential_address,
        "Liquid script-hash preview must not validate the hash as a confidential address"
    );
    assert_eq!(
        liquid.faq, None,
        "Liquid omits Bitcoin-only post-quantum FAQ links"
    );

    let liquid_testnet = script_hash_preview("liquidtestnet", true);
    assert_eq!(liquid_testnet.title, "Script hash");
    assert!(!liquid_testnet.show_qr);
    assert!(!liquid_testnet.validate_confidential_address);
    assert_eq!(liquid_testnet.faq, None);

    let bitcoin_script_hash = script_hash_preview("mainnet", true);
    assert_eq!(bitcoin_script_hash.title, "Script hash");
    assert!(!bitcoin_script_hash.show_qr);
    assert!(!bitcoin_script_hash.validate_confidential_address);
    assert_eq!(
        bitcoin_script_hash.faq,
        Some("what-is-a-post-quantum-output")
    );

    let liquid_address = script_hash_preview("liquid", false);
    assert_eq!(liquid_address.title, "Address");
    assert!(liquid_address.show_qr);
    assert!(liquid_address.validate_confidential_address);
    assert_eq!(liquid_address.faq, None);
}
