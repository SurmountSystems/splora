//! Native GPUI paint of Angular ChannelBoxComponent `should create`.
//!
//! Selectors come from `splora_frontend_shared::all_rules` for
//! `channel-box.component.scss`. Availability comes from
//! `splora_frontend_shared::route_availability`. Node fields come from
//! `splora_frontend_shared::parse_lightning_channel_box` on recorded
//! Angular `INode` JSON (shared `lnd_channel_box.json`). This module does
//! not invent a public key, alias, fee rate, or capacity, and it does not
//! invent an LND.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, Pixels, Render, Window, WindowBounds, WindowOptions, canvas, div,
    point, prelude::*, px, size,
};
use gpui_platform::headless;
use splora_frontend_shared::LightningChannelBox;

const SOURCE_PATH: &str = "app/lightning/channel/channel-box/channel-box.component.scss";
const ROUTE: &str = "/lightning/channel";
const ROW_WIDTH: f32 = 720.0;
const ROW_HEIGHT: f32 = 24.0;
const WINDOW_WIDTH: f32 = 800.0;

/// Laid-out Lightning channel box. Selectors, availability, and node fields
/// are shared.
#[derive(Clone, Debug, PartialEq)]
pub struct LightningChannelBoxPaint {
    /// Angular `should create` after the headless window opens.
    pub created: bool,
    /// Shared `route_availability` for `/lightning/channel`.
    pub availability: &'static str,
    /// Shared catalog path for `channel-box.component.scss`.
    pub source_path: &'static str,
    /// Shared selector paths, one per line.
    pub selectors: String,
    /// Height in pixels of each laid-out selector and field row.
    pub row_heights: Vec<f32>,
    /// Shared `parse_lightning_channel_box` result for the recorded body.
    pub parsed: LightningChannelBox,
    /// Parsed field lines and catalog selectors as laid out in the window.
    pub laid: String,
}

struct ChannelBoxView {
    lines: Vec<String>,
    texts: Vec<Rc<RefCell<Option<String>>>>,
    slots: Vec<Rc<RefCell<Option<Bounds<Pixels>>>>>,
}

impl Render for ChannelBoxView {
    #[optimize(speed)]
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut column = div()
            .id("lightning-channel-box")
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
        .id(("lightning-channel-box-row", index))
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
        let bounds = bounds_slot.borrow().unwrap_or_else(|| {
            panic!("lightning channel box row {index} bounds were not laid out")
        });
        let text = text_slot
            .borrow()
            .clone()
            .unwrap_or_else(|| panic!("lightning channel box row {index} text was not laid out"));
        visible.push(text.trim().to_string());
        heights.push(bounds.size.height.as_f32());
    }
    (visible.join("\n"), heights)
}

#[optimize(speed)]
fn field_lines(parsed: &LightningChannelBox) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(parsed.alias.clone().unwrap_or_else(|| "?".to_string()));
    lines.push(parsed.public_key.clone());
    lines.push(format!("{} channels", parsed.channels));
    lines.push(parsed.capacity.to_string());
    if let Some(fee_rate) = parsed.fee_rate {
        lines.push(format!("Fee rate {fee_rate} ppm"));
    }
    if let Some(base_fee) = parsed.base_fee_mtokens {
        lines.push(format!("Base fee {base_fee}"));
    }
    if let Some(min_htlc) = parsed.min_htlc_mtokens {
        lines.push(format!("Min HTLC {min_htlc}"));
    }
    if let Some(max_htlc) = parsed.max_htlc_mtokens {
        lines.push(format!("Max HTLC {max_htlc}"));
    }
    if let Some(cltv) = parsed.cltv_delta {
        lines.push(format!("{cltv} blocks"));
    }
    lines
}

/// Paint the Lightning channel box through one headless GPUI window.
///
/// `body` is recorded Angular `INode` JSON from shared tests. Opens with
/// `show: false`, draws parsed fields then one row per shared catalog
/// selector, and quits before returning.
#[optimize(speed)]
pub fn paint_lightning_channel_box(body: &str) -> LightningChannelBoxPaint {
    let parsed = splora_frontend_shared::parse_lightning_channel_box(body)
        .expect("recorded Lightning channel box JSON");
    let availability = splora_frontend_shared::route_availability(ROUTE);
    let rules = splora_frontend_shared::all_rules();
    let mut selectors: Vec<String> = rules
        .iter()
        .filter(|rule| rule.source_path == SOURCE_PATH)
        .map(|rule| rule.selector_path.to_string())
        .collect();
    if selectors.is_empty() {
        selectors.push(SOURCE_PATH.to_string());
    }
    let mut lines = field_lines(&parsed);
    lines.extend(selectors.iter().cloned());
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
            cx.new(|_| ChannelBoxView {
                lines: lines_view,
                texts: texts_view,
                slots: slots_view,
            })
        });
        crate::open_headless::await_open_then_quit(
            cx,
            opened,
            "headless lightning channel box window",
        );
    });
    let (laid, row_heights) = read_laid_out(&texts, &slots);
    LightningChannelBoxPaint {
        created: true,
        availability,
        source_path: SOURCE_PATH,
        selectors: selectors.join("\n"),
        row_heights,
        parsed,
        laid,
    }
}
