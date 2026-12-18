//! PQB reuse warning only on PQB v1 locks.
//!
//! Mempool `8e89c2dc482cb8ece3e6ec185a7ec441bb837895`: the address-page
//! warning is gated on `isPqbV1Script`. Other scripts, including non-v1 PQB,
//! do not show it.

use splora_frontend_shared::{is_pqb_v1_script, pqb_reuse_warning};

const DUMMY_PUSH: &str = "09300602010102010101";
const PQB_V1: &str = include_str!("../../native/tests/pqb_v1_script.hex");

fn dummy_pool() -> String {
    DUMMY_PUSH.repeat(50)
}

fn pqb_script() -> String {
    format!("74013c88{}{}a800ac52ae", dummy_pool(), "a788".repeat(8))
}

fn qsb_script() -> String {
    let pubkey_push = format!("2102{}", "11".repeat(32));
    format!(
        "{}78ada77cad{}{}a800ac52ae",
        pubkey_push,
        dummy_pool(),
        "a988".repeat(8)
    )
}

#[test]
fn address_shows_pqb_reuse_warning_only_on_pqb_v1() {
    let pqb_v1 = PQB_V1.trim();
    assert!(is_pqb_v1_script(pqb_v1));
    let warning = pqb_reuse_warning(pqb_v1, 2, false, true).expect("PQB v1 reuse warning");
    assert_eq!(warning.count, 2);
    assert!(!warning.is_lower_bound);
    assert!(
        warning
            .text()
            .starts_with("This PQB lock was paid 2 times.")
    );
    assert!(warning.text().contains("one-time"));
    assert_eq!(pqb_reuse_warning(pqb_v1, 1, false, true), None);

    let pqb = pqb_script();
    assert!(!is_pqb_v1_script(&pqb));
    assert_eq!(pqb_reuse_warning(&pqb, 5, false, true), None);

    let qsb = qsb_script();
    assert!(!is_pqb_v1_script(&qsb));
    assert_eq!(pqb_reuse_warning(&qsb, 5, false, true), None);

    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert!(!is_pqb_v1_script(ordinary));
    assert_eq!(pqb_reuse_warning(ordinary, 5, false, true), None);
}
