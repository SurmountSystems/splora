//! Native GPUI paint of the mobile replace-by-fee alert on the transaction tracker.
//!
//! Alert text comes from `splora_frontend_shared::mobile_rbf_tracker_alert`.
//! Replacement trees come from `parse_rbf_latest` on recorded websocket JSON.
//! The window is opened headless and closed before this function returns.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, Window, WindowBounds, WindowOptions, canvas, div,
    point, prelude::*, px, size,
};
use gpui_platform::headless;
use splora_frontend_shared::RbfTree;

/// Width of the painted alert row, in pixels.
const ROW_WIDTH: f32 = 720.0;
/// Height of the painted alert row, in pixels.
const ROW_HEIGHT: f32 = 24.0;
/// Headless window width.
const WINDOW_WIDTH: f32 = 800.0;

/// Painted mobile tracker alert from recorded websocket RBF JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct MobileRbfTrackerPaint {
    /// Shared `parse_rbf_latest` on the recorded body.
    pub latest: Vec<RbfTree>,
    /// Shared `parse_rbf` on the same body.
    pub trees: Vec<RbfTree>,
    /// Shared `mobile_rbf_tracker_alert` for the first tree txid.
    pub alert: String,
    /// Alert text as laid out in the window.
    pub laid: String,
    /// Height in pixels of the laid-out alert row.
    pub row_heights: Vec<f32>,
}

struct MobileRbfTrackerView {
    text: String,
    laid: Rc<RefCell<Option<String>>>,
    slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
}

impl Render for MobileRbfTrackerView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let laid = self.text.clone();
        let text_slot = self.laid.clone();
        let bounds_slot = self.slot.clone();
        div()
            .id("mobile-rbf-tracker")
            .w(px(WINDOW_WIDTH))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("mobile-rbf-tracker-row")
                    .relative()
                    .flex_shrink_0()
                    .w(px(ROW_WIDTH))
                    .h(px(ROW_HEIGHT))
                    .child(self.text.clone())
                    .child(text_and_bounds_probe(laid, text_slot, bounds_slot)),
            )
    }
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

#[optimize(speed)]
fn paint_alert_text(text: String) -> (String, Vec<f32>) {
    let laid = Rc::new(RefCell::new(None));
    let slot = Rc::new(RefCell::new(None));
    let laid_view = laid.clone();
    let slot_view = slot.clone();
    let painted = text.clone();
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
            cx.new(|_| MobileRbfTrackerView {
                text: painted,
                laid: laid_view,
                slot: slot_view,
            })
        });
        crate::open_headless::await_open_then_quit(
            cx,
            opened,
            "headless mobile rbf tracker window",
        );
    });
    let bounds = slot
        .borrow()
        .expect("mobile rbf tracker bounds were not laid out");
    let laid_text = laid
        .borrow()
        .clone()
        .expect("mobile rbf tracker text was not laid out");
    (laid_text, vec![bounds.size.height.as_f32()])
}

/// Paint the mobile replace-by-fee tracker alert through one headless window.
///
/// Opens with `show: false` and quits before returning. The alert text stays
/// in `splora_frontend_shared::mobile_rbf_tracker_alert`.
#[optimize(speed)]
pub fn paint_mobile_rbf_tracker_alert(replacement_txid: Option<&str>, replaced: bool) -> String {
    let text = splora_frontend_shared::mobile_rbf_tracker_alert(replacement_txid, replaced);
    let _ = paint_alert_text(text.clone());
    text
}

/// Paint recorded websocket RBF JSON through the mobile tracker alert.
///
/// `body` is a recorded `rbf_page/rbf_*.json` fixture. The replacement
/// txid is the first `parse_rbf_latest` tree.
#[optimize(speed)]
pub fn paint_mobile_rbf_tracker(body: &str, replaced: bool) -> MobileRbfTrackerPaint {
    let latest = splora_frontend_shared::parse_rbf_latest(body).expect("websocket rbfLatest JSON");
    let trees = splora_frontend_shared::parse_rbf(body).expect("recorded RBF JSON");
    let replacement_txid = latest.first().map(|tree| tree.tx.txid.as_str());
    let alert = splora_frontend_shared::mobile_rbf_tracker_alert(replacement_txid, replaced);
    let (laid, row_heights) = paint_alert_text(alert.clone());
    MobileRbfTrackerPaint {
        latest,
        trees,
        alert,
        laid,
        row_heights,
    }
}
