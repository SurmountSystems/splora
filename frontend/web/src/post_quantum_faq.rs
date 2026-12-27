//! Post-Quantum Goggles badge FAQ link from Shared `post_quantum_reason`.
//!
//! Mempool `003297493af87a0e11e2d5d525d8012f91a5f6a8`, merged
//! `9d3485d6613fc4d0b394f4276488acf5f39bcd31`. Classification stays in Shared.
//! This module only paints. Liquid omits the FAQ href.

use splora_frontend_shared::post_quantum_reason;

use crate::models::parse_transaction_json;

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

/// Badge plus `/docs/faq` fragment when Shared returns a Bitcoin FAQ.
#[optimize(size)]
pub fn post_quantum_faq_markup(body: &str, network: &str) -> String {
    let Ok(tx) = parse_transaction_json(body) else {
        return String::new();
    };
    let Some(reason) = post_quantum_reason(&tx, network) else {
        return String::new();
    };
    let sentence = html_escape(&reason.sentence);
    let badge = "<span class=\"badge bg-primary filter-tag me-1\">Post-Quantum</span>";
    let mut out = match reason.faq {
        Some(fragment) => format!(
            "<a href=\"/docs/faq#{fragment}\" title=\"{sentence}\" aria-description=\"{sentence}\">{badge}</a>"
        ),
        None => {
            format!("<span title=\"{sentence}\" aria-description=\"{sentence}\">{badge}</span>")
        }
    };
    out.push('\n');
    out.push_str(&reason.sentence);
    out.push('\n');
    out
}
