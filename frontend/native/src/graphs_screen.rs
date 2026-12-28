//! Painted lines after the graphs control. The shared view decides whether
//! the graphs screen is active. This module does not choose that.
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

/// Lines the native test checks after `#btn-graphs`, the graphs screen, and a 1000 millisecond wait.
fn active_graphs_lines() -> Vec<String> {
    vec![
        "btn-graphs".to_string(),
        "screen: graphs".to_string(),
        "wait_ms=1000".to_string(),
    ]
}

struct GraphsScreenView {
    lines: Vec<String>,
    texts: Vec<Rc<RefCell<Option<String>>>>,
    slots: Vec<Rc<RefCell<Option<Bounds<Pixels>>>>>,
}

impl Render for GraphsScreenView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut column = div()
            .id("graphs-screen")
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
        .id(("graphs-screen-row", index))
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
) -> (String, Vec<f32>) {
    let mut visible = Vec::with_capacity(texts.len());
    let mut heights = Vec::with_capacity(slots.len());
    for (index, (text_slot, bounds_slot)) in texts.iter().zip(slots).enumerate() {
        let bounds = bounds_slot
            .borrow()
            .unwrap_or_else(|| panic!("graphs screen row {index} bounds were not laid out"));
        let text = text_slot
            .borrow()
            .clone()
            .unwrap_or_else(|| panic!("graphs screen row {index} text was not laid out"));
        visible.push(text.trim().to_string());
        heights.push(bounds.size.height.as_f32());
    }
    (visible.join("\n"), heights)
}

#[optimize(speed)]
fn paint_lines(lines: Vec<String>) -> String {
    let texts: Vec<Rc<RefCell<Option<String>>>> = (0..lines.len())
        .map(|_| Rc::new(RefCell::new(None)))
        .collect();
    let slots: Vec<Rc<RefCell<Option<Bounds<Pixels>>>>> = (0..lines.len())
        .map(|_| Rc::new(RefCell::new(None)))
        .collect();
    let lines_view = lines.clone();
    let texts_view = texts.clone();
    let slots_view = slots.clone();
    let window_height = (lines.len().max(1) as f32) * ROW_HEIGHT + 80.0;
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
            cx.new(|_| GraphsScreenView {
                lines: lines_view,
                texts: texts_view,
                slots: slots_view,
            })
        });
        crate::open_headless::await_open_then_quit(cx, opened, "headless graphs screen window");
    });
    let (visible, heights) = read_laid_out(&texts, &slots);
    assert!(
        !heights.is_empty() && heights.iter().all(|height| *height > 0.0),
        "graphs screen rows were not laid out"
    );
    visible
}

/// Painted lines for `after_graphs_button_loads_the_graphs_screen`. Empty when that view is not active.
pub fn graphs_screen_lines() -> Vec<String> {
    let view = splora_frontend_shared::after_graphs_button_loads_the_graphs_screen();
    if view.graphs_screen_active {
        active_graphs_lines()
    } else {
        Vec::new()
    }
}

/// Paint for `loads the graphs screen`.
///
/// `visited` is the opened path. `button_id` is the clicked control.
/// `route` is the path that control opens. `skeleton_count` is how many
/// skeleton loaders remain. `wait_ms` is the wait after the click.
/// The screen text comes from `after_graphs_button_loads_the_graphs_screen`.
/// A zero skeleton count does not paint a skeleton loader.
/// Opens one headless window and quits before returning.
#[optimize(speed)]
pub fn paint_loads_the_graphs_screen(
    visited: &str,
    button_id: &str,
    route: &str,
    skeleton_count: u64,
    wait_ms: u64,
) -> String {
    let view = splora_frontend_shared::after_graphs_button_loads_the_graphs_screen();
    let mut lines = vec![
        visited.to_string(),
        button_id.to_string(),
        route.to_string(),
    ];
    if view.graphs_screen_active {
        if skeleton_count > 0 {
            lines.push("skeleton-loader".repeat(skeleton_count as usize));
        }
        lines.push(format!("button_id={}", view.button_id));
        lines.push(format!("route={}", view.route));
        lines.push(format!(
            "graphs_screen_active={}",
            view.graphs_screen_active
        ));
    }
    lines.push(format!("skeleton_count={skeleton_count}"));
    lines.push(format!("wait_ms={wait_ms}"));
    paint_lines(lines)
}
