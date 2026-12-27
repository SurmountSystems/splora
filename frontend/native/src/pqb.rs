//! Native glue for PQB v1 lock classification. Delegates to Shared.
//!
//! Angular `isPqbV1Script` in `script.utils.ts`: a 4,696-byte script whose
//! sha256, with every 20-byte push zeroed, matches the PQB v1 masked hash.
//! `scriptHash` is the plain sha256 of the script bytes.

/// Esplora/Electrum script hash: sha256 of the script bytes, lowercase hex.
pub fn script_hash_hex(script_hex: &str) -> Option<String> {
    splora_frontend_shared::script_hash_hex(script_hex)
}

/// `isPqbV1Script`: 4,696-byte script whose masked sha256 is the PQB v1 hash.
pub fn is_pqb_v1_script(script_hex: &str) -> bool {
    splora_frontend_shared::is_pqb_v1_script(script_hex)
}

#[cfg(test)]
mod tests {
    use super::{is_pqb_v1_script, script_hash_hex};

    const CYPRESS_HASH: &str = "94ff13a690e817e765afdce95739ed280166b924c229ddc654df8d98c6cc64fe";

    #[test]
    fn cypress_script_is_pqb_v1_and_hashes_to_the_scripthash() {
        let hex = include_str!("../tests/pqb_v1_script.hex").trim();
        assert_eq!(hex.len(), 9392);
        assert!(is_pqb_v1_script(hex));
        assert_eq!(script_hash_hex(hex).as_deref(), Some(CYPRESS_HASH));
        assert!(!is_pqb_v1_script("0014aa"));
    }
}
