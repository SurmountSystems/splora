//! Desktop calculator bitcoin input at a named viewport.
//!
//! Values come from `splora_frontend_shared::calculator_is_usable_on_desktop`.
//! Quotes come from `splora_frontend_shared::parse_prices` on recorded
//! `GET /v1/prices` JSON. The window is opened headless and closed before
//! this function returns.

use gpui::{Context, IntoElement, Render, Window, WindowOptions, div, prelude::*};
use gpui_platform::headless;
use splora_frontend_shared::Prices;

/// Painted desktop calculator after one headless GPUI window.
#[derive(Clone, Debug, PartialEq)]
pub struct CalculatorIsUsableOnDesktopPaint {
    /// Whether the bitcoin input is visible at the named viewport.
    pub bitcoin_visible: bool,
    /// Typed bitcoin field text.
    pub value: String,
    /// Shared `parse_prices` result for the recorded body.
    pub parsed: Prices,
}

struct DesktopCalculatorView {
    value: String,
    usd: String,
    jpy: String,
    time: String,
}

impl Render for DesktopCalculatorView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("desktop-calculator")
            .flex()
            .flex_col()
            .child(div().id("bitcoin").child(self.value.clone()))
            .child(div().id("usd").child(self.usd.clone()))
            .child(div().id("jpy").child(self.jpy.clone()))
            .child(div().id("time").child(self.time.clone()))
    }
}

/// Paint the desktop calculator through one headless GPUI window.
///
/// Opens with `show: false` and quits before returning. Bitcoin visibility
/// and the typed field text stay in
/// `splora_frontend_shared::calculator_is_usable_on_desktop`. Quotes stay
/// in `splora_frontend_shared::parse_prices`.
#[optimize(speed)]
pub fn paint_calculator_is_usable_on_desktop(
    viewport: &str,
    typed: &str,
    body: &str,
) -> CalculatorIsUsableOnDesktopPaint {
    let parsed = splora_frontend_shared::parse_prices(body).expect("recorded prices JSON");
    let shown = splora_frontend_shared::calculator_is_usable_on_desktop(viewport, typed);
    let value = shown.value.clone();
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
            cx.new(|_| DesktopCalculatorView {
                value,
                usd,
                jpy,
                time,
            })
        });
        crate::open_headless::await_open_then_quit(
            cx,
            opened,
            "headless desktop calculator window",
        );
    });
    CalculatorIsUsableOnDesktopPaint {
        bitcoin_visible: shown.bitcoin_visible,
        value: shown.value,
        parsed,
    }
}
