//! Local graphs page on a phone viewport.
//!
//! Whether `.tv-only` exists comes from
//! `splora_frontend_shared::loads_the_graphs_page_mobile`.
//! The window is opened headless and closed before this function returns.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, Window, WindowBounds, WindowOptions, canvas, div,
    point, prelude::*, px, size,
};
use gpui_platform::headless;

/// Width of the painted host row, in pixels.
const ROW_WIDTH: f32 = 720.0;
/// Height of the painted host row, in pixels.
const ROW_HEIGHT: f32 = 24.0;
/// Headless window width.
const WINDOW_WIDTH: f32 = 800.0;

struct GraphsPageMobileView {
    line: String,
    text: Rc<RefCell<Option<String>>>,
    slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
}

impl Render for GraphsPageMobileView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let line = self.line.clone();
        let text = self.text.clone();
        let slot = self.slot.clone();
        div()
            .id("graphs-page-mobile")
            .w(px(WINDOW_WIDTH))
            .flex()
            .flex_col()
            .child(host_row(line, text, slot))
    }
}

#[optimize(speed)]
fn host_row(
    line: String,
    text_slot: Rc<RefCell<Option<String>>>,
    bounds_slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
) -> impl IntoElement {
    let laid = line.clone();
    div()
        .id("graphs-page-mobile-row")
        .relative()
        .flex_shrink_0()
        .w(px(ROW_WIDTH))
        .h(px(ROW_HEIGHT))
        .child(line)
        .child(host_probe(laid, text_slot, bounds_slot))
}

/// Records the host text and bounds while GPUI lays the row out.
fn host_probe(
    line: String,
    text_slot: Rc<RefCell<Option<String>>>,
    bounds_slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
) -> impl IntoElement {
    canvas(
        move |bounds, _window, _app| {
            *bounds_slot.borrow_mut() = Some(bounds);
            *text_slot.borrow_mut() = Some(line.clone());
        },
        |_bounds, _recorded, _window, _app| {},
    )
    .absolute()
    .inset_0()
}

/// Paint the phone graphs page through one headless GPUI window.
///
/// Opens with `show: false` and quits before returning. `.tv-only` stays in
/// `splora_frontend_shared::loads_the_graphs_page_mobile`.
#[optimize(speed)]
pub fn paint_loads_the_graphs_page_mobile(viewport: &str) -> splora_frontend_shared::GraphsPhone {
    let shown = splora_frontend_shared::loads_the_graphs_page_mobile(viewport);
    let text = Rc::new(RefCell::new(None));
    let slot = Rc::new(RefCell::new(None));
    let line = shown.tv_only_exists.to_string();
    let text_view = text.clone();
    let slot_view = slot.clone();
    headless().run(move |cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.), px(0.)),
                size: size(px(WINDOW_WIDTH), px(ROW_HEIGHT + 80.0)),
            })),
            show: false,
            focus: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |_window, cx| {
            cx.new(|_| GraphsPageMobileView {
                line,
                text: text_view,
                slot: slot_view,
            })
        });
        crate::open_headless::await_open_then_quit(
            cx,
            opened,
            "headless graphs page mobile window",
        );
    });
    let laid = text
        .borrow()
        .clone()
        .unwrap_or_else(|| panic!("graphs page mobile text was not laid out"));
    let bounds = slot
        .borrow()
        .unwrap_or_else(|| panic!("graphs page mobile bounds were not laid out"));
    assert_eq!(
        laid.trim(),
        shown.tv_only_exists.to_string(),
        "laid-out graphs page mobile flag must match shared"
    );
    assert!(
        bounds.size.height.as_f32() > 0.0,
        "graphs page mobile row was not laid out"
    );
    shown
}
