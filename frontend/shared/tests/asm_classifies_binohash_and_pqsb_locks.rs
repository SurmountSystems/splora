//! ASM classifies Binohash and PQSB locks.
//!
//! Mempool `c2928f1c356a30f362c10d31b0db8bf93320288a`: frontend classifies
//! Binohash and PQSB and labels their ASM sections. FAQ copy is docs. This
//! test is the explorer-visible scheme and ASM labels.

use splora_frontend_shared::{PostQuantumScheme, asm_lock_markers, post_quantum_scheme};

const DUMMY_PUSH: &str = "09300602010102010101";

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

/// Binohash PoC: DEPTH `<1B>` EQUALVERIFY, dummy pool, 8× HASH160 EQUALVERIFY,
/// SIZE `<1B>` EQUALVERIFY, OP_2 CHECKMULTISIG.
fn binohash_script() -> String {
    format!("74010a88{}{}82013a8852ae", dummy_pool(), "a988".repeat(8))
}

/// PQSB round: OVER OP_3 PICK CHECKSIGVERIFY OP_3 PICK SIZE 0x3a EQUALVERIFY
/// OVER CHECKSIGVERIFY CODESEPARATOR CHECKSIGVERIFY CHECKSIGVERIFY, then a
/// compressed pubkey and CHECKSIG.
fn pqsb_script() -> String {
    format!(
        "785379ad537982013a8878adabadad21{}ac",
        format!("02{}", "11".repeat(32))
    )
}

#[test]
fn asm_classifies_binohash_and_pqsb_locks() {
    let binohash = binohash_script();
    let pqsb = pqsb_script();
    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    assert_eq!(
        post_quantum_scheme(&binohash),
        Some(PostQuantumScheme::Binohash),
        "Binohash PoC must classify as Binohash"
    );
    let binohash_markers = asm_lock_markers(&binohash);
    assert!(
        binohash_markers
            .iter()
            .any(|(index, label)| *index == 0 && label == "Depth guard"),
        "Binohash ASM must label the depth guard: {binohash_markers:?}"
    );
    assert!(
        binohash_markers
            .iter()
            .any(|(_, label)| label == "Nonce pool"),
        "Binohash ASM must label the nonce pool: {binohash_markers:?}"
    );

    assert_eq!(
        post_quantum_scheme(&pqsb),
        Some(PostQuantumScheme::Pqsb),
        "PQSB round lock must classify as PQSB"
    );
    let pqsb_markers = asm_lock_markers(&pqsb);
    assert!(
        pqsb_markers.iter().any(|(_, label)| label == "Position 1"),
        "PQSB ASM must label the first position: {pqsb_markers:?}"
    );
    assert!(
        pqsb_markers
            .iter()
            .any(|(_, label)| label == "Ordinary key check"),
        "PQSB ASM must label the ordinary key check: {pqsb_markers:?}"
    );

    assert_eq!(post_quantum_scheme(ordinary), None);
    assert!(asm_lock_markers(ordinary).is_empty());
}
