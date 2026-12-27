//! Post-quantum Goggles badge reason on transaction details.
//!
//! Mempool `003297493af87a0e11e2d5d525d8012f91a5f6a8`, merged
//! `9d3485d6613fc4d0b394f4276488acf5f39bcd31`: explain why a transaction is
//! tagged Post-Quantum. Bitcoin FAQ fragment is `what-is-a-post-quantum-output`.
//! This module is the shared labeling surface. It is not the explorer UI.

use crate::post_quantum::{
    extract_input_witness_script_hex, extract_last_push_hex, post_quantum_scheme,
};
use crate::wire::Transaction;

/// FAQ fragment on `/docs/faq` for a Bitcoin Post-Quantum badge.
pub const POST_QUANTUM_FAQ_FRAGMENT: &str = "what-is-a-post-quantum-output";
const SEGWIT_NOTE: &str = "SegWit locks are only recognized once they are spent.";

/// Tooltip and FAQ fragment for the Post-Quantum Goggles badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostQuantumReason {
    pub sentence: String,
    pub faq: Option<&'static str>,
}

/// Angular `getPostQuantumReason` plus the Bitcoin-only FAQ fragment.
///
/// Liquid and liquidtestnet omit the FAQ. The sentence still names spend or
/// create. Web and Native attach this only when the Goggles `post_quantum`
/// filter is present.
pub fn post_quantum_reason(tx: &Transaction, network: &str) -> Option<PostQuantumReason> {
    let sentence = reason_sentence(tx)?;
    let is_liquid = network == "liquid" || network == "liquidtestnet";
    Some(PostQuantumReason {
        sentence,
        faq: if is_liquid {
            None
        } else {
            Some(POST_QUANTUM_FAQ_FRAGMENT)
        },
    })
}

fn reason_sentence(tx: &Transaction) -> Option<String> {
    for input in &tx.vin {
        let prev_type = input
            .prevout
            .as_ref()
            .map(|output| output.script_pubkey_type.as_str());
        let bare_scheme = if prev_type != Some("op_return") {
            input
                .prevout
                .as_ref()
                .and_then(|prevout| post_quantum_scheme(&prevout.script_pubkey))
        } else {
            None
        };
        let witness_scheme = if bare_scheme.is_some() {
            None
        } else {
            extract_input_witness_script_hex(input).and_then(post_quantum_scheme)
        };
        let scheme = bare_scheme.or(witness_scheme).or_else(|| {
            if prev_type == Some("p2sh")
                && input.witness.as_ref().is_none_or(|stack| stack.is_empty())
            {
                extract_last_push_hex(&input.script_sig)
                    .as_deref()
                    .and_then(post_quantum_scheme)
            } else {
                None
            }
        });
        if let Some(scheme) = scheme {
            let reason = format!("Spends a {} lock.", scheme.label());
            let segwit = witness_scheme.is_some() && matches!(prev_type, Some("v0_p2wsh" | "p2sh"));
            return Some(if segwit {
                format!("{reason} {SEGWIT_NOTE}")
            } else {
                reason
            });
        }
    }
    for output in &tx.vout {
        if output.script_pubkey_type != "op_return"
            && let Some(scheme) = post_quantum_scheme(&output.script_pubkey)
        {
            return Some(format!("Creates a {} lock.", scheme.label()));
        }
    }
    None
}
