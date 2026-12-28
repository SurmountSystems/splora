//! Lightning page HTML from shared route availability and channel-box paints.
//!
//! Channel-box numbers come from shared parse on recorded Angular JSON.
//! This page does not invent a second parser.

use crate::lightning_channel_box::paint_lightning_channel_box;
use crate::lightning_channel_close_box::paint_lightning_channel_close_box;
use crate::local_pages::lightning_page_text;

const CHANNEL_BOX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../shared/tests/fixtures/lnd_channel_box.json"
));
const CHANNEL_CLOSE_BOX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../shared/tests/fixtures/lnd_channel_close_box.json"
));

/// Shared `/lightning` availability shell plus recorded channel-box paints.
pub fn lightning_page_markup() -> String {
    let box_paint = paint_lightning_channel_box(CHANNEL_BOX);
    let close_paint = paint_lightning_channel_close_box(CHANNEL_CLOSE_BOX);
    format!(
        r#"<section class="lightning">{}{}{}</section>"#,
        lightning_page_text(),
        box_paint.markup,
        close_paint.markup,
    )
}
