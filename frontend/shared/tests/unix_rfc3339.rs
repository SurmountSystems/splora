//! RFC 3339 UTC from unix seconds uses jiff, not chrono.
//!
//! Unix epoch 0 is `1970-01-01T00:00:00Z`. Bitcoin genesis block time
//! 1231006505 is `2009-01-03T18:15:05Z`. Those instants are calendar
//! facts, not a copy of this function's output.

#[test]
fn unix_epoch_is_rfc3339_zulu() {
    let formatted = splora_frontend_shared::unix_rfc3339(0).expect("unix epoch is in range");
    assert!(formatted.starts_with("1970-01-01T00:00:00"), "{formatted}");
    assert!(formatted.ends_with('Z'), "{formatted}");
}

#[test]
fn bitcoin_genesis_time_is_rfc3339_zulu() {
    let formatted =
        splora_frontend_shared::unix_rfc3339(1_231_006_505).expect("genesis time is in range");
    assert!(formatted.starts_with("2009-01-03T18:15:05"), "{formatted}");
    assert!(formatted.ends_with('Z'), "{formatted}");
}
