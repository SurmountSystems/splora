//! Mobile calculator bitcoin, fiat, and satoshis inputs at a named viewport.
//!
//! Visibility comes from `splora_frontend_shared::calculator_is_usable_on_mobile`.
//! Quotes come from `splora_frontend_shared::parse_prices` on recorded
//! `GET /v1/prices` JSON. The window is opened headless and closed before
//! this function returns.

use gpui::{Context, IntoElement, Render, Window, WindowOptions, div, prelude::*};
use gpui_platform::headless;
use splora_frontend_shared::Prices;

/// Painted mobile calculator after one headless GPUI window.
#[derive(Clone, Debug, PartialEq)]
pub struct CalculatorIsUsableOnMobilePaint {
    /// Whether the bitcoin input is visible at the named viewport.
    pub bitcoin_visible: bool,
    /// Whether the fiat input is visible at the named viewport.
    pub fiat_visible: bool,
    /// Whether the satoshis input is visible at the named viewport.
    pub satoshis_visible: bool,
    /// Shared `parse_prices` result for the recorded body.
    pub parsed: Prices,
}

struct MobileCalculatorView {
    bitcoin_visible: bool,
    fiat_visible: bool,
    satoshis_visible: bool,
    usd: String,
    jpy: String,
    time: String,
}

impl Render for MobileCalculatorView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("mobile-calculator")
            .flex()
            .flex_col()
            .child(div().id("bitcoin").child(self.bitcoin_visible.to_string()))
            .child(div().id("fiat").child(self.fiat_visible.to_string()))
            .child(
                div()
                    .id("satoshis")
                    .child(self.satoshis_visible.to_string()),
            )
            .child(div().id("usd").child(self.usd.clone()))
            .child(div().id("jpy").child(self.jpy.clone()))
            .child(div().id("time").child(self.time.clone()))
    }
}

/// Paint the mobile calculator through one headless GPUI window.
///
/// Opens with `show: false` and quits before returning. Bitcoin, fiat, and
/// satoshis visibility stay in
/// `splora_frontend_shared::calculator_is_usable_on_mobile`. Quotes stay
/// in `splora_frontend_shared::parse_prices`.
#[optimize(speed)]
pub fn paint_calculator_is_usable_on_mobile(
    viewport: &str,
    body: &str,
) -> CalculatorIsUsableOnMobilePaint {
    let parsed = splora_frontend_shared::parse_prices(body).expect("recorded prices JSON");
    let shown = splora_frontend_shared::calculator_is_usable_on_mobile(viewport);
    let bitcoin_visible = shown.bitcoin_visible;
    let fiat_visible = shown.fiat_visible;
    let satoshis_visible = shown.satoshis_visible;
    let usd = format!("USD {}", parsed.usd);
    let jpy = format!("JPY {}", parsed.jpy);
    let time = format!("time {}", parsed.time);
    headless().run(move |cx| {
        let options = WindowOptions {
            show: false,
            focus: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |_window, cx| {
            cx.new(|_| MobileCalculatorView {
                bitcoin_visible,
                fiat_visible,
                satoshis_visible,
                usd,
                jpy,
                time,
            })
        });
        crate::open_headless::await_open_then_quit(cx, opened, "headless mobile calculator window");
    });
    CalculatorIsUsableOnMobilePaint {
        bitcoin_visible: shown.bitcoin_visible,
        fiat_visible: shown.fiat_visible,
        satoshis_visible: shown.satoshis_visible,
        parsed,
    }
}
