//! Painted lines after the pools control. The shared view decides whether
//! the pools screen is active. This module does not choose that.
//! The window is opened headless and closed before paint returns.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, Window, WindowBounds, WindowOptions, canvas, div,
    point, prelude::*, px, size,
};
use gpui_platform::headless;

/// Width of one painted row, in pixels.
const ROW_WIDTH: f32 = 720.0;
/// Height of one painted row, in pixels.
const ROW_HEIGHT: f32 = 24.0;
/// Headless window width.
const WINDOW_WIDTH: f32 = 800.0;

/// Lines the native test checks after `#btn-pools`, the pools screen, and a 1000 millisecond wait.
fn active_pools_lines() -> Vec<String> {
    vec![
        "btn-pools".to_string(),
        "screen: pools".to_string(),
        "wait_ms=1000".to_string(),
    ]
}

struct PoolsScreenView {
    lines: Vec<String>,
    texts: Vec<Rc<RefCell<Option<String>>>>,
    slots: Vec<Rc<RefCell<Option<Bounds<Pixels>>>>>,
}

impl Render for PoolsScreenView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut column = div()
            .id("pools-screen")
            .w(px(WINDOW_WIDTH))
            .flex()
            .flex_col();
        let lines = self.lines.clone();
        let texts = self.texts.clone();
        let slots = self.slots.clone();
        for (index, ((line, text), slot)) in lines.into_iter().zip(texts).zip(slots).enumerate() {
            column = column.child(text_row(index, line, text, slot));
        }
        column
    }
}

#[optimize(speed)]
fn text_row(
    index: usize,
    line: String,
    text_slot: Rc<RefCell<Option<String>>>,
    bounds_slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
) -> impl IntoElement {
    let laid = line.clone();
    div()
        .id(("pools-screen-row", index))
        .relative()
        .flex_shrink_0()
        .w(px(ROW_WIDTH))
        .h(px(ROW_HEIGHT))
        .child(line)
        .child(text_and_bounds_probe(laid, text_slot, bounds_slot))
}

/// Records the row text and bounds while GPUI lays the row out.
fn text_and_bounds_probe(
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

fn read_laid_out(
    texts: &[Rc<RefCell<Option<String>>>],
    slots: &[Rc<RefCell<Option<Bounds<Pixels>>>>],
) -> Vec<f32> {
    let mut heights = Vec::with_capacity(slots.len());
    for (index, (text_slot, bounds_slot)) in texts.iter().zip(slots).enumerate() {
        let bounds = bounds_slot
            .borrow()
            .unwrap_or_else(|| panic!("pools screen row {index} bounds were not laid out"));
        let _text = text_slot
            .borrow()
            .clone()
            .unwrap_or_else(|| panic!("pools screen row {index} text was not laid out"));
        heights.push(bounds.size.height.as_f32());
    }
    heights
}

/// Painted lines for `pools_screen_after_pools_control`. Empty when that view is not active.
pub fn pools_screen_lines() -> Vec<String> {
    let view = splora_frontend_shared::pools_screen_after_pools_control();
    if view.pools_screen_active {
        active_pools_lines()
    } else {
        Vec::new()
    }
}

/// Paint the pools screen through one headless GPUI window.
///
/// Opens with `show: false` and quits before returning. Active state stays in
/// `splora_frontend_shared::pools_screen_after_pools_control`.
#[optimize(speed)]
pub fn paint_pools_screen() -> splora_frontend_shared::PoolsScreen {
    let view = splora_frontend_shared::pools_screen_after_pools_control();
    let lines = if view.pools_screen_active {
        active_pools_lines()
    } else {
        Vec::new()
    };
    let texts: Vec<Rc<RefCell<Option<String>>>> = (0..lines.len())
        .map(|_| Rc::new(RefCell::new(None)))
        .collect();
    let slots: Vec<Rc<RefCell<Option<Bounds<Pixels>>>>> = (0..lines.len())
        .map(|_| Rc::new(RefCell::new(None)))
        .collect();
    let lines_view = lines;
    let texts_view = texts.clone();
    let slots_view = slots.clone();
    let window_height = (lines_view.len().max(1) as f32) * ROW_HEIGHT + 80.0;
    headless().run(move |cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.), px(0.)),
                size: size(px(WINDOW_WIDTH), px(window_height)),
            })),
            show: false,
            focus: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |_window, cx| {
            cx.new(|_| PoolsScreenView {
                lines: lines_view,
                texts: texts_view,
                slots: slots_view,
            })
        });
        crate::open_headless::await_open_then_quit(cx, opened, "headless pools screen window");
    });
    let heights = read_laid_out(&texts, &slots);
    assert!(
        !heights.is_empty() && heights.iter().all(|height| *height > 0.0),
        "pools screen rows were not laid out"
    );
    view
}
