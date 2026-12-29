//! Hashrate page HTML from the shared hashrate-graph host.

use crate::shows_the_hashrate_graph::paint_shows_the_hashrate_graph;

/// Host for the shared hashrate graph. Not a hashrate figure.
pub fn hashrate_page_markup() -> String {
    format!(
        r#"<section data-cy="{}">hashrate</section>"#,
        paint_shows_the_hashrate_graph()
    )
}
