//! Witness "Show all" from Shared `ShowFullWitness`.
//!
//! Mempool `b7630df3e15896c9cc47d8b0f5031fbd63107411`, merged
//! `36a563f26b83bad3b99728adee976a57a674fcf2`. Opening details does not
//! pre-allocate. Truncated items (length > 1000) paint Show all.

use splora_frontend_shared::ShowFullWitness;

use crate::models::parse_transaction_json;

const TRUNCATE_AT: usize = 1000;

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Opening tx details uses an empty map. It does not pre-fill vin keys.
/// `ShowFullWitness::new` is already tiny; `optimize(size)` does not help here.
pub fn opening_tx_details_witness_flags() -> ShowFullWitness {
    ShowFullWitness::new()
}

/// Truncated witness items paint `Show all`. Expanded items paint `Show less`.
#[optimize(size)]
pub fn witness_show_all_markup(body: &str, flags: &ShowFullWitness) -> String {
    let Ok(tx) = parse_transaction_json(body) else {
        return String::new();
    };
    let mut out = String::new();
    for (vin_index, input) in tx.vin.iter().enumerate() {
        let Some(stack) = input.witness.as_ref() else {
            continue;
        };
        for (witness_index, item) in stack.iter().enumerate() {
            if item.len() <= TRUNCATE_AT {
                continue;
            }
            let full = flags.is_full(vin_index, witness_index);
            let shown = if full {
                item.as_str()
            } else {
                &item[..TRUNCATE_AT]
            };
            let label = if full { "Show less" } else { "Show all" };
            out.push_str("<div class=\"btn-wrap\">");
            out.push_str(&html_escape(shown));
            if !full {
                out.push_str("...");
            }
            out.push_str("<label class=\"btn btn-sm btn-primary mt-2\">");
            out.push_str(label);
            out.push_str("</label></div>\n");
            out.push_str(label);
            out.push('\n');
        }
    }
    out
}
