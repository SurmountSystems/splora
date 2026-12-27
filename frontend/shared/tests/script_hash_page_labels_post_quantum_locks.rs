//! Script-hash page labels post-quantum locks.
//!
//! Mempool `35c92d48d5ed5f0923fba373574f1ebc31b78e48`: add a script-hash page
//! for post-quantum locks. Scripthash twins already exist. The page title is
//! Script hash, the path is `/scripthash/<hash>`, and the lock label is PQB
//! or QSB.

use splora_frontend_shared::{
    is_pqb_v1_script, script_hash_hex, script_hash_page, scripthash_path,
};

const DUMMY_PUSH: &str = "09300602010102010101";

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
fn script_hash_page_labels_post_quantum_locks() {
    let pqb = pqb_script();
    let qsb = qsb_script();
    let ordinary = "0014aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    assert!(!is_pqb_v1_script(&pqb));
    let pqb_hash = script_hash_hex(&pqb).expect("PQB script hashes");
    assert_eq!(pqb_hash.len(), 64);
    assert!(pqb_hash.bytes().all(|byte| byte.is_ascii_hexdigit()));

    let pqb_page = script_hash_page(&pqb).expect("PQB script-hash page");
    assert_eq!(pqb_page.title, "Script hash");
    assert_eq!(pqb_page.hash, pqb_hash);
    assert_eq!(pqb_page.path, scripthash_path(&pqb_hash));
    assert_eq!(pqb_page.path, format!("/scripthash/{pqb_hash}"));
    assert_eq!(pqb_page.lock_label, Some("PQB"));

    let qsb_hash = script_hash_hex(&qsb).expect("QSB script hashes");
    let qsb_page = script_hash_page(&qsb).expect("QSB script-hash page");
    assert_eq!(qsb_page.title, "Script hash");
    assert_eq!(qsb_page.hash, qsb_hash);
    assert_eq!(qsb_page.path, scripthash_path(&qsb_hash));
    assert_eq!(qsb_page.lock_label, Some("QSB"));

    let ordinary_page = script_hash_page(ordinary).expect("ordinary scripts still hash");
    assert_eq!(ordinary_page.title, "Script hash");
    assert_eq!(ordinary_page.lock_label, None);
}
