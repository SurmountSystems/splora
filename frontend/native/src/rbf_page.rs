//! Opening RBF replacements page through GPUI.
//!
//! Opening values come from `splora_frontend_shared::rbf_page_initial`.
//! GET lists use `parse_rbf_list`. Socket bodies use `parse_rbf` and
//! `parse_rbf_latest`. This module does not invent a replacement txid.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, Window, WindowBounds, WindowOptions, canvas, div,
    point, prelude::*, px, size,
};
use gpui_platform::headless;
use splora_frontend_shared::RbfTree;

/// Width of one painted row, in pixels.
const ROW_WIDTH: f32 = 720.0;
/// Height of one painted row, in pixels.
const ROW_HEIGHT: f32 = 24.0;
/// Headless window width.
const WINDOW_WIDTH: f32 = 800.0;
const REPLACEMENTS_ROUTE: &str = "/api/v1/replacements";

/// Painted RBF trees from recorded GET list JSON and websocket JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct RbfPageTreesPaint {
    /// Shared `parse_rbf_list` on the GET replacements body.
    pub list: Vec<RbfTree>,
    /// Shared `parse_rbf_latest` on the websocket body.
    pub latest: Vec<RbfTree>,
    /// Shared `parse_rbf` on the websocket body.
    pub trees: Vec<RbfTree>,
    /// Shared `route_availability` for GET `/api/v1/replacements`.
    pub availability: &'static str,
    /// Tree count and txids as laid out in the window.
    pub laid: String,
    /// Height in pixels of each laid-out row.
    pub row_heights: Vec<f32>,
}

struct RbfPageView {
    lines: Vec<String>,
    texts: Vec<Rc<RefCell<Option<String>>>>,
    slots: Vec<Rc<RefCell<Option<Bounds<Pixels>>>>>,
}

impl Render for RbfPageView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut column = div().id("rbf-page").w(px(WINDOW_WIDTH)).flex().flex_col();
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
        .id(("rbf-page-row", index))
        .relative()
        .flex_shrink_0()
        .w(px(ROW_WIDTH))
        .h(px(ROW_HEIGHT))
        .child(line)
        .child(text_and_bounds_probe(laid, text_slot, bounds_slot))
}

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
            .unwrap_or_else(|| panic!("rbf page row {index} bounds were not laid out"));
        let text = text_slot
            .borrow()
            .clone()
            .unwrap_or_else(|| panic!("rbf page row {index} text was not laid out"));
        visible.push(text.trim().to_string());
        heights.push(bounds.size.height.as_f32());
    }
    (visible.join("\n"), heights)
}

#[optimize(speed)]
fn tree_lines(trees: &[RbfTree]) -> Vec<String> {
    let mut lines = vec![format!("tree count {}", trees.len())];
    for tree in trees {
        push_tree_txid(&mut lines, tree);
    }
    lines
}

fn push_tree_txid(lines: &mut Vec<String>, tree: &RbfTree) {
    lines.push(tree.tx.txid.clone());
    for child in &tree.replaces {
        push_tree_txid(lines, child);
    }
}

fn paint_lines(lines: Vec<String>) -> (String, Vec<f32>) {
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
            cx.new(|_| RbfPageView {
                lines: lines_view,
                texts: texts_view,
                slots: slots_view,
            })
        });
        crate::open_headless::await_open_then_quit(cx, opened, "headless rbf page window");
    });
    let (laid, heights) = read_laid_out(&texts, &slots);
    assert!(
        !heights.is_empty() && heights.iter().all(|height| *height > 0.0),
        "rbf page rows were not laid out"
    );
    (laid, heights)
}

/// Paint the opening RBF page through one headless GPUI window.
///
/// Opens with `show: false` and quits before returning. No-replacements,
/// tree length, and replacement GETs stay in
/// `splora_frontend_shared::rbf_page_initial`.
#[optimize(speed)]
pub fn paint_rbf_page_initial() -> splora_frontend_shared::RbfPageInitial {
    let page = splora_frontend_shared::rbf_page_initial();
    let mut lines = Vec::new();
    if page.shows_no_replacements {
        lines.push("no-replacements".to_string());
    }
    if let Some(tree_len) = page.replacement_tree_len {
        lines.push(format!("tree count {tree_len}"));
    }
    for request in &page.requests {
        lines.push((*request).to_string());
    }
    let _ = paint_lines(lines);
    page
}

/// Paint recorded GET list JSON and websocket `rbfLatest` JSON.
///
/// `list_body` is the Cypress opening intercept (`[]`). `socket_body` is a
/// recorded `rbf_page/rbf_*.json` fixture. Tree txids come from
/// `parse_rbf` / `parse_rbf_list` / `parse_rbf_latest`.
#[optimize(speed)]
pub fn paint_rbf_page_trees(list_body: &str, socket_body: &str) -> RbfPageTreesPaint {
    let list = splora_frontend_shared::parse_rbf_list(list_body).expect("GET replacements JSON");
    let latest =
        splora_frontend_shared::parse_rbf_latest(socket_body).expect("websocket rbfLatest JSON");
    let trees = splora_frontend_shared::parse_rbf(socket_body).expect("recorded RBF JSON");
    let painted = if trees.is_empty() { &list } else { &trees };
    let lines = tree_lines(painted);
    let (laid, row_heights) = paint_lines(lines);
    RbfPageTreesPaint {
        list,
        latest,
        trees,
        availability: splora_frontend_shared::route_availability(REPLACEMENTS_ROUTE),
        laid,
        row_heights,
    }
}
