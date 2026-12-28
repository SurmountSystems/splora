//! Native GPUI paint of the mobile replace-by-fee alert on transaction details.
//!
//! Alert text comes from `splora_frontend_shared::mobile_rbf_replacement_alert`.
//! Replacement trees come from `splora_frontend_shared::parse_rbf` on recorded
//! JSON. The window is opened headless and closed before this function returns.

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

/// Painted mobile details alert from recorded RBF JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct MobileRbfDetailsPaint {
    /// Shared `parse_rbf` on the recorded body.
    pub trees: Vec<RbfTree>,
    /// Shared `mobile_rbf_replacement_alert` for the first tree txid.
    pub alert: String,
    /// Alert text as laid out in the window.
    pub laid: String,
    /// Shared `route_availability` for GET `/api/v1/tx/<txid>/rbf`.
    pub availability: &'static str,
    /// Height in pixels of the laid-out alert row.
    pub row_heights: Vec<f32>,
}

struct MobileRbfDetailsView {
    text: String,
    laid: Rc<RefCell<Option<String>>>,
    slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
}

impl Render for MobileRbfDetailsView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let laid = self.text.clone();
        let text_slot = self.laid.clone();
        let bounds_slot = self.slot.clone();
        div()
            .id("mobile-rbf-details")
            .w(px(WINDOW_WIDTH))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("mobile-rbf-details-row")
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
            cx.new(|_| MobileRbfDetailsView {
                text: painted,
                laid: laid_view,
                slot: slot_view,
            })
        });
        crate::open_headless::await_open_then_quit(
            cx,
            opened,
            "headless mobile rbf details window",
        );
    });
    let bounds = slot
        .borrow()
        .expect("mobile rbf details bounds were not laid out");
    let laid_text = laid
        .borrow()
        .clone()
        .expect("mobile rbf details text was not laid out");
    (laid_text, vec![bounds.size.height.as_f32()])
}

/// Paint the mobile replace-by-fee details alert through one headless window.
///
/// Opens with `show: false` and quits before returning. The alert text stays
/// in `splora_frontend_shared::mobile_rbf_replacement_alert`.
#[optimize(speed)]
pub fn paint_mobile_rbf_replacement_alert(
    replacement_txid: Option<&str>,
    confirmed: bool,
) -> String {
    let text = splora_frontend_shared::mobile_rbf_replacement_alert(replacement_txid, confirmed);
    let _ = paint_alert_text(text.clone());
    text
}

/// Paint recorded RBF JSON through the mobile details alert.
///
/// `body` is a recorded `rbf_page/rbf_*.json` fixture. The replacement
/// txid is the first `parse_rbf` tree.
#[optimize(speed)]
pub fn paint_mobile_rbf_details(body: &str, confirmed: bool) -> MobileRbfDetailsPaint {
    let trees = splora_frontend_shared::parse_rbf(body).expect("recorded RBF JSON");
    let replacement_txid = trees.first().map(|tree| tree.tx.txid.as_str());
    let alert = splora_frontend_shared::mobile_rbf_replacement_alert(replacement_txid, confirmed);
    let (laid, row_heights) = paint_alert_text(alert.clone());
    let availability = match replacement_txid {
        Some(txid) => splora_frontend_shared::route_availability(&format!("/api/v1/tx/{txid}/rbf")),
        None => splora_frontend_shared::route_availability("/api/v1/replacements"),
    };
    MobileRbfDetailsPaint {
        trees,
        alert,
        laid,
        availability,
        row_heights,
    }
}
