//! Opening tx details does not preallocate witness expand flags.
//!
//! Mempool `b7630df3e15896c9cc47d8b0f5031fbd63107411`, merged
//! `36a563f26b83bad3b99728adee976a57a674fcf2`: click details only opens the
//! panel. Witness "Show all" uses `showFullWitness[vinIndex] ??= {}` then one
//! flag. The template reads `showFullWitness[vindex]?.[windex]`.

use splora_frontend_shared::ShowFullWitness;

#[test]
fn opening_tx_details_does_not_preallocate_witness_flags() {
    let mut flags = ShowFullWitness::new();
    assert!(flags.is_empty());
    assert_eq!(
        flags.allocated_vins(),
        0,
        "opening details must not pre-build a nested object per input"
    );
    for vin in 0..1_000 {
        for witness_index in 0..8 {
            assert!(
                !flags.is_full(vin, witness_index),
                "vin {vin} witness {witness_index} was pre-allocated"
            );
        }
    }
    assert_eq!(flags.allocated_vins(), 0);

    flags.toggle(0, 0);
    assert!(flags.is_full(0, 0));
    assert!(
        !flags.is_full(1, 0),
        "toggle must not allocate flags for other inputs"
    );
    assert!(!flags.is_full(0, 1));
    assert_eq!(flags.allocated_vins(), 1);

    flags.toggle(0, 0);
    assert!(!flags.is_full(0, 0));

    flags.toggle(7, 2);
    flags.clear();
    assert!(flags.is_empty());
    assert_eq!(flags.allocated_vins(), 0);
    assert!(!flags.is_full(7, 2));
}
