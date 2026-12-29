//! Web HTML paint of Angular ChannelCloseBoxComponent `should create`.
//!
//! Selectors come from `splora_frontend_shared::all_rules` for
//! `channel-close-box.component.scss`. Availability comes from
//! `splora_frontend_shared::route_availability`. Close-box numbers come
//! from `splora_frontend_shared::parse_lightning_channel_close_box` on
//! recorded Angular close-box JSON (shared `lnd_channel_close_box.json`).
//! This module does not invent a starting balance, closing fee, or node
//! alias, and it does not invent an LND.

use splora_frontend_shared::LightningChannelCloseBox;

const SOURCE_PATH: &str =
    "app/lightning/channel/channel-close-box/channel-close-box.component.scss";
const ROUTE: &str = "/lightning/channel/close";

/// HTML Lightning channel close box. Selectors, availability, and
/// close-box numbers are shared.
#[derive(Clone, Debug, PartialEq)]
pub struct LightningChannelCloseBoxPaint {
    /// Angular `should create` after the HTML is built.
    pub created: bool,
    /// Shared `route_availability` for `/lightning/channel/close`.
    pub availability: &'static str,
    /// Shared catalog path for `channel-close-box.component.scss`.
    pub source_path: &'static str,
    /// Shared selector paths, one per line.
    pub selectors: String,
    /// Shared `parse_lightning_channel_close_box` result for the recorded body.
    pub parsed: LightningChannelCloseBox,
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

fn range_line(min: u64, max: u64) -> String {
    if min == max {
        min.to_string()
    } else {
        format!("{min} - {max}")
    }
}

fn field_lines(parsed: &LightningChannelCloseBox) -> Vec<String> {
    let mut lines = Vec::new();
    if parsed.show_starting_balance {
        lines.push("Starting balance".to_string());
        lines.push(parsed.left.alias.clone().unwrap_or_else(|| "?".to_string()));
        lines.push(
            parsed
                .right
                .alias
                .clone()
                .unwrap_or_else(|| "?".to_string()),
        );
        lines.push(range_line(
            parsed.min_starting_balance,
            parsed.max_starting_balance,
        ));
    }
    if parsed.show_closing_balance {
        lines.push("Closing balance".to_string());
        lines.push(range_line(
            parsed.min_closing_balance,
            parsed.max_closing_balance,
        ));
    }
    lines.push(parsed.channel.capacity.to_string());
    lines.push(parsed.channel.closing_fee.to_string());
    lines
}

/// HTML for parsed close-box fields. Catalog selectors stay on the paint
/// struct. This painter is cold page HTML.
#[optimize(size)]
fn close_box_html(
    parsed: &LightningChannelCloseBox,
    availability: &str,
    lines: &[String],
) -> String {
    let mut out = String::new();
    out.push_str(r#"<section id="lightning-channel-close-box" class="box" data-availability=""#);
    out.push_str(&html_escape(availability));
    out.push_str(r#"">"#);
    if parsed.show_starting_balance {
        let left = html_escape(parsed.left.alias.as_deref().unwrap_or("?"));
        let right = html_escape(parsed.right.alias.as_deref().unwrap_or("?"));
        out.push_str(r#"<div class="starting-balance"><h5>Starting balance</h5>"#);
        out.push_str(r#"<div class="nodes"><h5 class="alias">"#);
        out.push_str(&left);
        out.push_str(r#"</h5><h5 class="alias">"#);
        out.push_str(&right);
        out.push_str(
            r#"</h5></div><div class="balances"><div class="balance left"><span class="value">"#,
        );
        out.push_str(&html_escape(&range_line(
            parsed.min_starting_balance,
            parsed.max_starting_balance,
        )));
        out.push_str("</span></div></div></div>");
    }
    if parsed.show_closing_balance {
        out.push_str(r#"<div class="closing-balance"><h5>Closing balance</h5>"#);
        out.push_str(r#"<div class="balances"><div class="balance left"><span class="value">"#);
        out.push_str(&html_escape(&range_line(
            parsed.min_closing_balance,
            parsed.max_closing_balance,
        )));
        out.push_str("</span></div></div></div>");
    }
    out.push_str(r#"<div class="channel-close-box-rows">"#);
    for line in lines {
        out.push_str("<div>");
        out.push_str(&html_escape(line));
        out.push_str("</div>");
    }
    out.push_str("</div></section>");
    out
}

/// Paint the Lightning channel close box as HTML through shared parse types.
///
/// `body` is recorded Angular close-box JSON from shared tests.
#[optimize(size)]
pub fn paint_lightning_channel_close_box(body: &str) -> LightningChannelCloseBoxPaint {
    let parsed = splora_frontend_shared::parse_lightning_channel_close_box(body)
        .expect("recorded Lightning channel close box JSON");
    let availability = splora_frontend_shared::route_availability(ROUTE);
    let selectors = catalog_selectors();
    let lines = field_lines(&parsed);
    let laid = lines.join("\n");
    let markup = close_box_html(&parsed, availability, &lines);
    LightningChannelCloseBoxPaint {
        created: true,
        availability,
        source_path: SOURCE_PATH,
        selectors: selectors.join("\n"),
        parsed,
        laid,
        markup,
    }
}
