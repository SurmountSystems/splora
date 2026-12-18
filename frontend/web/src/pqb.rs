//! PQB v1 lock classification from `scriptpubkey` hex.
//!
//! Classification is Shared crate-root `is_pqb_v1_script` and `script_hash_hex`.
//! This module keeps the scripthash page probe used by web row paint.

pub use splora_frontend_shared::{is_pqb_v1_script, script_hash_hex};

pub fn is_scripthash_page(id: &str) -> bool {
    let id = id.trim();
    id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}
