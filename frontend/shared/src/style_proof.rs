//! Leptos stylesheet text from the catalogued rules.
//!
//! GPUI paint lives in `splora-native`. This module does not name gpui types.

use crate::style_rule::StyleRule;

/// Stylesheet text the page `<style>` element emits. Not an element style attribute.
pub fn leptos_stylesheet_css() -> String {
    stylesheet_css(&crate::all_rules())
}

fn stylesheet_css(rules: &[&StyleRule]) -> String {
    let mut css = String::new();
    for rule in rules {
        let block = emitted_leptos_block(rule);
        if block.trim().is_empty() {
            continue;
        }
        if !css.is_empty() {
            css.push('\n');
        }
        css.push_str(&block);
    }
    css
}

/// The stored `leptos_css` text. An empty string stays empty. Properties are
/// not copied in to hide that.
fn emitted_leptos_block(rule: &StyleRule) -> String {
    rule.leptos_css.trim().to_string()
}
