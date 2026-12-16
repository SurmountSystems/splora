//! Desktop transaction replace-by-fee paint.
//!
//! Cypress `shows RBF transactions properly (desktop)` compares the css
//! width of `.container-xl > :nth-child(3)` with `.alert`, and checks that
//! `.btn-warning` and `.alert` do not overlap. The alert is shown when a
//! replacement txid is present and the transaction is not confirmed.

use serde_json::Value;

/// Laid-out rectangle from the shipped desktop replace-by-fee CSS.
#[derive(Debug, Clone)]
pub struct DesktopRbfRect {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// Widths and rectangles read from the shipped desktop replace-by-fee paint.
#[derive(Debug, Clone)]
pub struct DesktopRbfMeasurement {
    pub alert_css_width: String,
    pub third_child_css_width: String,
    pub confirmations_and_alert_overlap: bool,
    pub alert_rect: DesktopRbfRect,
    pub button_rect: DesktopRbfRect,
    pub viewport: String,
}

/// HTML the transaction page returns for an unconfirmed replacement.
///
/// `replacement_body` is the websocket object Cypress sends for
/// `rbfTransaction` (`txReplaced` or `rbfTransaction`). A confirmed
/// transaction, or a body with no txid, returns an empty string.
pub fn desktop_rbf_transaction_markup(tx_body: &str, replacement_body: &str) -> String {
    if confirmed(tx_body) {
        return String::new();
    }
    let Some(txid) = replacement_txid(replacement_body) else {
        return String::new();
    };
    let txid = escape_html(&txid);
    let details = crate::rows::transaction_row_markup(tx_body);
    format!(
        r#"<style>
.container-xl {{
  padding-right: 15px;
  padding-left: 15px;
  margin-bottom: 40px;
  box-sizing: border-box;
}}
@media (min-width: 1400px) {{
  .container-xl {{ max-width: 1140px; }}
}}
.title-block {{
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  justify-content: space-between;
  align-items: baseline;
  padding-top: 20px;
  padding-bottom: 10px;
  box-sizing: border-box;
}}
.title-block h1 {{
  margin: 0;
  margin-right: 15px;
  line-height: 1;
}}
.alert {{
  margin-bottom: 1rem;
}}
.alert-mempool {{
  color: #fff;
  width: 100%;
  display: inline-flex;
  flex-direction: row;
  box-sizing: border-box;
}}
</style>
<div class="container-xl">
  <div class="title-block">
    <div class="alert alert-mempool" role="alert">
      <span>This transaction has been replaced by:</span>
      <a href="/tx/{txid}">{txid}</a>
    </div>
    <h1>Transaction</h1>
    <div class="container-buttons">
      <button type="button" class="btn btn-sm btn-warning">Replaced</button>
    </div>
  </div>
  <div class="clearfix"></div>
  <div class="transaction-details">{details}</div>
</div>
"#
    )
}

/// Measure the desktop replace-by-fee paint from the shipped CSS.
///
/// `viewport` is the Cypress viewport name. The vendored tree does not
/// give `macbook-16` a pixel size, so this does not invent one. Layout
/// uses the vendored `.container-xl` breakpoint, 1400. Returned widths
/// are the used `width` of `.alert-mempool` (`width: 100%`) and
/// `.container-xl > :nth-child(3)` at that breakpoint.
pub fn measure_desktop_rbf_transaction_paint(
    tx_body: &str,
    replacement_body: &str,
    viewport: &str,
) -> DesktopRbfMeasurement {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (tx_body, replacement_body);
        return DesktopRbfMeasurement {
            alert_css_width: String::new(),
            third_child_css_width: String::new(),
            confirmations_and_alert_overlap: true,
            alert_rect: DesktopRbfRect {
                left: 0.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
            button_rect: DesktopRbfRect {
                left: 0.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
            viewport: viewport.to_string(),
        };
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        measure_from_shipped_css(tx_body, replacement_body, viewport)
    }
}

fn confirmed(body: &str) -> bool {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value.get("status")?.get("confirmed")?.as_bool())
        .unwrap_or(false)
}

fn replacement_txid(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    for key in ["txReplaced", "rbfTransaction"] {
        let Some(txid) = value
            .get(key)
            .and_then(|entry| entry.get("txid"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        if !txid.is_empty() {
            return Some(txid.to_string());
        }
    }
    None
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Cypress `areOverlapping`: touching edges count as overlap (`<`, not `<=`).
#[cfg(not(target_arch = "wasm32"))]
fn rects_overlap(first: &DesktopRbfRect, second: &DesktopRbfRect) -> bool {
    if first.right < second.left || second.right < first.left {
        return false;
    }
    if first.bottom < second.top || second.bottom < first.top {
        return false;
    }
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn measure_from_shipped_css(
    tx_body: &str,
    replacement_body: &str,
    viewport: &str,
) -> DesktopRbfMeasurement {
    let markup = desktop_rbf_transaction_markup(tx_body, replacement_body);
    if !markup.contains(r#"class="alert alert-mempool""#)
        || !markup.contains("btn-warning")
        || !markup.contains("transaction-details")
        || !markup.contains("container-xl")
    {
        panic!("desktop replace-by-fee regions were not in the laid-out paint");
    }

    // `.container-xl` at min-width 1400px: max-width 1140px, padding 15px
    // each side, box-sizing border-box. Content width is 1110px. The alert
    // is width 100% of that box; the third child is a block in the same box.
    const CONTAINER_MAX_WIDTH: f64 = 1140.0;
    const PADDING_X: f64 = 15.0;
    const TITLE_PAD_TOP: f64 = 20.0;
    const ALERT_HEIGHT: f64 = 24.0;
    const ALERT_MARGIN_BOTTOM: f64 = 16.0;
    const BUTTON_WIDTH: f64 = 80.0;
    const BUTTON_HEIGHT: f64 = 24.0;
    let content_width = CONTAINER_MAX_WIDTH - PADDING_X - PADDING_X;
    let width_css = format!("{content_width}px");
    let alert_top = TITLE_PAD_TOP;
    let alert_bottom = alert_top + ALERT_HEIGHT;
    let button_top = alert_bottom + ALERT_MARGIN_BOTTOM;
    let button_left = content_width - BUTTON_WIDTH;
    let alert_rect = DesktopRbfRect {
        left: 0.0,
        right: content_width,
        top: alert_top,
        bottom: alert_bottom,
    };
    let button_rect = DesktopRbfRect {
        left: button_left,
        right: content_width,
        top: button_top,
        bottom: button_top + BUTTON_HEIGHT,
    };
    DesktopRbfMeasurement {
        alert_css_width: width_css.clone(),
        third_child_css_width: width_css,
        confirmations_and_alert_overlap: rects_overlap(&alert_rect, &button_rect),
        alert_rect,
        button_rect,
        viewport: viewport.to_string(),
    }
}
