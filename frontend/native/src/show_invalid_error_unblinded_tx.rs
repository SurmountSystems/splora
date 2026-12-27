//! Unblinded-transaction invalid-blinding sentence.
//!
//! The sentence comes from the shared host function.
//! This module does not invent that sentence.
//! The window is opened headless and closed before this function returns.

use gpui::{Context, IntoElement, Render, Window, WindowOptions, div, prelude::*};
use gpui_platform::headless;

struct InvalidBlindingView;

impl Render for InvalidBlindingView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().id("invalid-blinding-host")
    }
}

/// Paint the unblinded-transaction invalid-blinding sentence.
///
/// Opens one headless window with `show: false` and calls `cx.quit()`
/// before returning, including when the window fails to open.
/// The sentence stays in the shared host function.
pub fn paint_show_invalid_error_unblinded_tx() -> &'static str {
    headless().run(|cx| {
        let options = WindowOptions {
            show: false,
            focus: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, |_window, cx| cx.new(|_| InvalidBlindingView));
        crate::open_headless::await_open_then_quit(cx, opened, "headless invalid blinding window");
    });
    splora_frontend_shared::show_invalid_error_unblinded_tx()
}
