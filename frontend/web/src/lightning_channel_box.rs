//! Web HTML paint of Angular ChannelBoxComponent `should create`.
//!
//! Selectors come from `splora_frontend_shared::all_rules` for
//! `channel-box.component.scss`. Availability comes from
//! `splora_frontend_shared::route_availability`. Node fields come from
//! `splora_frontend_shared::parse_lightning_channel_box` on recorded
//! Angular `INode` JSON (shared `lnd_channel_box.json`). This module does
//! not invent a public key, alias, fee rate, or capacity, and it does not
//! invent an LND.

use splora_frontend_shared::LightningChannelBox;

const SOURCE_PATH: &str = "app/lightning/channel/channel-box/channel-box.component.scss";
const ROUTE: &str = "/lightning/channel";

/// HTML Lightning channel box. Selectors, availability, and node fields
/// are shared.
#[derive(Clone, Debug, PartialEq)]
pub struct LightningChannelBoxPaint {
    /// Angular `should create` after the HTML is built.
    pub created: bool,
    /// Shared `route_availability` for `/lightning/channel`.
    pub availability: &'static str,
    /// Shared catalog path for `channel-box.component.scss`.
    pub source_path: &'static str,
    /// Shared selector paths, one per line.
    pub selectors: String,
    /// Shared `parse_lightning_channel_box` result for the recorded body.
    pub parsed: LightningChannelBox,
    /// Parsed field lines, one per line.
    pub laid: String,
    /// HTML that paints those field lines.
    pub markup: String,
}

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

fn catalog_selectors() -> Vec<String> {
    let rules = splora_frontend_shared::all_rules();
    let mut selectors: Vec<String> = rules
        .iter()
        .filter(|rule| rule.source_path == SOURCE_PATH)
        .map(|rule| rule.selector_path.to_string())
        .collect();
    if selectors.is_empty() {
        selectors.push(SOURCE_PATH.to_string());
    }
    selectors
}

fn field_lines(parsed: &LightningChannelBox) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(parsed.alias.clone().unwrap_or_else(|| "?".to_string()));
    lines.push(parsed.public_key.clone());
    lines.push(format!("{} channels", parsed.channels));
    lines.push(parsed.capacity.to_string());
    if let Some(fee_rate) = parsed.fee_rate {
        lines.push(format!("Fee rate {fee_rate} ppm"));
    }
    if let Some(base_fee) = parsed.base_fee_mtokens {
        lines.push(format!("Base fee {base_fee}"));
    }
    if let Some(min_htlc) = parsed.min_htlc_mtokens {
        lines.push(format!("Min HTLC {min_htlc}"));
    }
    if let Some(max_htlc) = parsed.max_htlc_mtokens {
        lines.push(format!("Max HTLC {max_htlc}"));
    }
    if let Some(cltv) = parsed.cltv_delta {
        lines.push(format!("{cltv} blocks"));
    }
    lines
}

/// HTML for parsed channel-box fields. Catalog selectors stay on the paint
/// struct. This painter is cold page HTML.
#[optimize(size)]
fn channel_box_html(parsed: &LightningChannelBox, availability: &str, lines: &[String]) -> String {
    let alias = html_escape(parsed.alias.as_deref().unwrap_or("?"));
    let public_key = html_escape(&parsed.public_key);
    let mut out = String::new();
    out.push_str(r#"<section id="lightning-channel-box" class="box" data-availability=""#);
    out.push_str(&html_escape(availability));
    out.push_str(r#"">"#);
    out.push_str(r#"<div class="box-top"><div class="box-left"><h3 class="mb-0 text-truncate">"#);
    out.push_str(&alias);
    out.push_str(r#"</h3><a href="/lightning/node/"#);
    out.push_str(&public_key);
    out.push_str(r#"">"#);
    out.push_str(&public_key);
    out.push_str(r#"</a></div><div class="box-right"><div class="second-line">"#);
    out.push_str(&html_escape(&format!("{} channels", parsed.channels)));
    out.push_str(r#"</div><div class="second-line">"#);
    out.push_str(&parsed.capacity.to_string());
    out.push_str("</div></div></div>");
    out.push_str(r#"<div class="channel-box-rows">"#);
    for line in lines {
        out.push_str("<div>");
        out.push_str(&html_escape(line));
        out.push_str("</div>");
    }
    out.push_str("</div></section>");
    out
}

/// Paint the Lightning channel box as HTML through shared parse types.
///
/// `body` is recorded Angular `INode` JSON from shared tests.
#[optimize(size)]
pub fn paint_lightning_channel_box(body: &str) -> LightningChannelBoxPaint {
    let parsed = splora_frontend_shared::parse_lightning_channel_box(body)
        .expect("recorded Lightning channel box JSON");
    let availability = splora_frontend_shared::route_availability(ROUTE);
    let selectors = catalog_selectors();
    let lines = field_lines(&parsed);
    let laid = lines.join("\n");
    let markup = channel_box_html(&parsed, availability, &lines);
    LightningChannelBoxPaint {
        created: true,
        availability,
        source_path: SOURCE_PATH,
        selectors: selectors.join("\n"),
        parsed,
        laid,
        markup,
    }
}
