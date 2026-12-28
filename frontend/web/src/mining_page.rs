//! Mining page HTML from shared pools and mining-dashboard host tokens.

use crate::pools_screen::pools_screen_markup;
use crate::shows_the_difficulty_adjustment_stats::paint_shows_the_difficulty_adjustment_stats;
use crate::shows_the_latest_adjustments::paint_shows_the_latest_adjustments;
use crate::shows_the_latest_blocks::paint_shows_the_latest_blocks;
use crate::shows_the_pools_pie_chart::paint_shows_the_pools_pie_chart;
use crate::shows_the_reward_stats_for_the_last_144_blocks::paint_shows_the_reward_stats_for_the_last_144_blocks;

/// Pools control to `/mining` plus the shared mining-dashboard hosts.
pub fn mining_page_markup() -> String {
    format!(
        r#"{}<div data-cy="{}"></div><div data-cy="{}"></div><div data-cy="{}"></div><span>{}</span><div data-cy="{}"></div>"#,
        pools_screen_markup(),
        paint_shows_the_pools_pie_chart(),
        paint_shows_the_latest_blocks(),
        paint_shows_the_latest_adjustments(),
        paint_shows_the_reward_stats_for_the_last_144_blocks(),
        paint_shows_the_difficulty_adjustment_stats(),
    )
}
