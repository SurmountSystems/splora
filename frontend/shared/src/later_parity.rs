//! One pub function per Angular later / Lightning row.
//!
//! Web and native call these. Asserts live here so those crates do not
//! duplicate the Cypress contracts. JSON bodies are recorded fixtures
//! under `tests/fixtures/`. BASE_MODULE skip rows check indexer routes,
//! not a fake parse.

use crate::calculator::{DesktopCalculator, MobileCalculator};
use crate::fiat::FiatCode;
use crate::path_list;
use crate::route_availability;

const STATISTICS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/statistics.json"
));
const PRICES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/prices.json"
));
const MINING_POOL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/mining_pool.json"
));
const HASHRATE_POOLS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/hashrate_pools.json"
));
const RBF_01: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/rbf_01.json"
));
const RBF_02: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/rbf_02.json"
));
const LND_GRAPH: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/lnd_graph.json"
));
const LND_CHANNEL_BOX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/lnd_channel_box.json"
));
const LND_CHANNEL_CLOSE_BOX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/lnd_channel_close_box.json"
));

/// `GET /api/v1/mining/hashrate/:interval` sample. No recorded fixture.
const NETWORK_HASHRATE: &str = r#"{
  "hashrates": [{ "timestamp": 1700000000, "avgHashrate": 4.5e20 }],
  "difficulty": [{ "time": 1700000000, "difficulty": 7.2e13, "height": 820000, "adjustment": 1.02 }],
  "currentHashrate": 5.0e20,
  "currentDifficulty": 7.3e13
}"#;

const GRAPH_POOLS: &str = "/graphs/mining/pools";
const GRAPH_DOMINANCE: &str = "/graphs/mining/pools-dominance";
const GRAPH_HASHRATE_DIFFICULTY: &str = "/graphs/mining/hashrate-difficulty";
const GRAPH_FEE_RATES: &str = "/graphs/mining/block-fee-rates";
const GRAPH_FEES: &str = "/graphs/mining/block-fees";
const GRAPH_REWARDS: &str = "/graphs/mining/block-rewards";
const GRAPH_SIZES: &str = "/graphs/mining/block-sizes-weights";

const RBF_DETAILS_TXID: &str = "8913ec7ba0ede285dbd120e46f6d61a28f2903c10814a6f6c4f97d0edf3e1f46";
const RBF_DESKTOP_TXID: &str = "21518a98d1aa9df524865d2f88c578499f524eb1d0c4d3e70312ab863508692f";
const RBF_DESKTOP_REPLACEMENT: &str =
    "f81a08699b62b2070ad8fe0f2a076f8bea0386a2fdcd8124caee42cbc564a0d5";

fn assert_base_module_skip(network: &str) {
    let routes = path_list();
    for route in &routes {
        assert!(
            !route.pattern.contains("BASE_MODULE"),
            "{network}: indexer pattern must not mention BASE_MODULE: {}",
            route.pattern
        );
        assert_ne!(
            route_availability(route.pattern),
            "not-served",
            "{network}: registered route {} must not be not-served",
            route.pattern
        );
    }
    if network != "mempool" {
        let prefix = format!("/{network}");
        for route in &routes {
            assert!(
                !route.pattern.starts_with(&prefix),
                "{network}: indexer must not register a network-prefixed route {}",
                route.pattern
            );
        }
    }
}

fn assert_statistics_series() {
    let stats = crate::parse_statistics(STATISTICS).expect("statistics fixture");
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].added, 1_700_000_000);
    assert_eq!(stats[0].count, 42_000.0);
    assert_eq!(stats[0].vbytes_per_second, 12.5);
    assert_eq!(stats[0].total_fee, 123_456_789.0);
    assert_eq!(stats[0].mempool_byte_weight, 80_000_000.0);
    assert_eq!(stats[0].min_fee, Some(1.2));
    assert_eq!(stats[0].vsizes.len(), 38);
    assert_eq!(stats[0].vsizes[0], 1_200.0);
    assert_eq!(stats[0].vsizes[37], 5.0);
    assert_eq!(stats[1].added, 1_700_003_600);
    assert_eq!(stats[1].count, 40_100.0);
    assert_eq!(stats[1].vbytes_per_second, 11.1);
    assert_eq!(stats[1].total_fee, 118_000_000.0);
    assert_eq!(stats[1].mempool_byte_weight, 76_000_000.0);
    assert_eq!(stats[1].min_fee, Some(1.1));
    assert_eq!(stats[1].vsizes.len(), 38);
    assert_eq!(route_availability("/api/v1/statistics"), "served");
}

fn assert_pool_stat() {
    let pool = crate::parse_pool(MINING_POOL).expect("mining_pool fixture");
    assert_eq!(pool.pool.slug, "foundryusa");
    assert_eq!(pool.pool.name, "Foundry USA");
    assert_eq!(pool.block_count.all, 51_234);
    assert_eq!(pool.block_count.hours_24, 42);
    assert_eq!(pool.block_count.week_1, 280);
    assert_eq!(pool.block_share.all, 0.31);
    assert!(pool.reported_hashrate.is_none());
    assert_eq!(pool.total_reward, 62_500_000_000);
    assert_eq!(route_availability("/v1/mining"), "served");
}

fn assert_pools_screen_active() {
    let view = crate::pools_screen_after_pools_control();
    assert!(
        view.pools_screen_active,
        "after #btn-pools is clicked, the pools screen is the active view"
    );
    assert_pool_stat();
}

fn assert_graphs_screen_active() {
    let view = crate::after_graphs_button_loads_the_graphs_screen();
    assert!(
        view.graphs_screen_active,
        "after #btn-graphs is clicked, the graphs screen is the active view"
    );
    assert_eq!(view.button_id, "btn-graphs");
    assert_eq!(view.route, "/graphs");
    assert_statistics_series();
}

fn assert_hashrate_pools() {
    let rows = crate::parse_hashrate(HASHRATE_POOLS).expect("hashrate_pools fixture");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].timestamp, 1_700_000_000);
    assert_eq!(rows[0].pool_name, "Foundry USA");
    assert_eq!(rows[0].share, 0.31);
    assert_eq!(rows[0].avg_hashrate, 1.1e20);
    assert_eq!(rows[1].pool_name, "AntPool");
    assert_eq!(rows[1].share, 0.22);
    assert_eq!(rows[1].avg_hashrate, 8.4e19);
    assert_eq!(rows[2].timestamp, 1_700_086_400);
    assert_eq!(rows[2].pool_name, "Foundry USA");
    assert_eq!(rows[2].share, 0.32);
    assert_eq!(rows[2].avg_hashrate, 1.15e20);
    assert!(
        rows[0].share > rows[1].share,
        "Foundry ranks above AntPool: {} vs {}",
        rows[0].share,
        rows[1].share
    );
    assert_eq!(route_availability("/v1/mining"), "served");
}

fn assert_prices() {
    let prices = crate::parse_prices(PRICES).expect("prices fixture");
    assert_eq!(prices.time, 1_703_252_411);
    assert_eq!(prices.usd, 43_753.0);
    assert_eq!(prices.eur, 40_545.0);
    assert_eq!(prices.gbp, 37_528.0);
    assert_eq!(prices.cad, 58_123.0);
    assert_eq!(prices.chf, 37_438.0);
    assert_eq!(prices.aud, 64_499.0);
    assert_eq!(prices.jpy, 6_218_915.0);
    assert_eq!(route_availability("/v1/prices"), "served");
}

fn assert_rbf_01() -> Vec<crate::RbfTree> {
    let trees = crate::parse_rbf(RBF_01).expect("rbf_01");
    assert_eq!(trees.len(), 1);
    assert_eq!(
        trees[0].tx.txid,
        "f4bae4f626036250fd00d68490e572f65f66417452003a0f4c4d76f17a9fde68"
    );
    assert_eq!(trees[0].tx.fee, 1185);
    assert_eq!(trees[0].tx.vsize, 223.0);
    assert_eq!(trees[0].tx.value, 41_729);
    assert_eq!(trees[0].tx.rbf, Some(true));
    assert!(trees[0].mined);
    assert!(trees[0].full_rbf);
    assert_eq!(trees[0].replaces.len(), 1);
    assert_eq!(
        trees[0].replaces[0].tx.txid,
        "12945412dfc455e0ed6049dc2ee8737756c8d9e2d9a2eb26f366cd5019a0369f"
    );
    assert_eq!(trees[0].replaces[0].tx.fee, 504);
    assert_eq!(trees[0].replaces[0].interval, Some(1096));
    trees
}

fn assert_rbf_02() -> Vec<crate::RbfTree> {
    let trees = crate::parse_rbf(RBF_02).expect("rbf_02");
    assert_eq!(trees.len(), 2);
    assert_eq!(
        trees[0].tx.txid,
        "d313b479acfbae719afb488a078e0fe0e052a67b9f65f73f7c75d3d95fd36acc"
    );
    assert_eq!(trees[0].tx.fee, 672);
    assert_eq!(trees[0].tx.vsize, 167.25);
    assert_eq!(trees[0].tx.value, 29_996_328);
    assert_eq!(trees[0].replaces.len(), 1);
    assert_eq!(
        trees[0].replaces[0].tx.txid,
        "eb5aa786cabda307cc9642cfb9c41a3b405ac20a391eefbe54be7930bea61865"
    );
    assert_eq!(trees[0].replaces[0].tx.fee, 336);
    assert_eq!(trees[0].replaces[0].interval, Some(941));
    assert_eq!(
        trees[1].tx.txid,
        "f4bae4f626036250fd00d68490e572f65f66417452003a0f4c4d76f17a9fde68"
    );
    assert!(trees[1].mined);
    assert!(trees[1].full_rbf);
    let latest = crate::parse_rbf_latest(RBF_02).expect("rbfLatest");
    assert_eq!(latest.len(), 2);
    assert_eq!(latest[0].tx.txid, trees[0].tx.txid);
    assert_eq!(latest[1].tx.txid, trees[1].tx.txid);
    trees
}

fn assert_network_hashrate() {
    let network = crate::parse_network_hashrate(NETWORK_HASHRATE).expect("network hashrate");
    assert_eq!(network.hashrates.len(), 1);
    assert_eq!(network.hashrates[0].timestamp, 1_700_000_000);
    assert_eq!(network.hashrates[0].avg_hashrate, 4.5e20);
    assert_eq!(network.difficulty.len(), 1);
    assert_eq!(network.difficulty[0].time, 1_700_000_000);
    assert_eq!(network.difficulty[0].height, 820_000);
    assert_eq!(network.difficulty[0].difficulty, 7.2e13);
    assert_eq!(network.difficulty[0].adjustment, 1.02);
    assert_eq!(network.current_hashrate, 5.0e20);
    assert_eq!(network.current_difficulty, 7.3e13);
}

fn assert_latest_blocks_host() {
    let host = crate::shows_the_latest_blocks();
    assert_eq!(host, "latest-blocks");
    assert_pool_stat();
    assert_hashrate_pools();
}

fn assert_mining_graph(route: &str) {
    assert!(
        route.starts_with("/graphs/mining/"),
        "mining graph route, got {route}"
    );
    assert_hashrate_pools();
    let page = crate::loads_the_graphs_page();
    assert_eq!(page.skeleton_loader_count, 0);
}

/// Liquid `loads the graphs page`. Spec: liquid.spec.ts.
pub fn later_graphs_page() {
    let loaded = crate::loads_the_graphs_page();
    assert_eq!(loaded.button_id, "btn-graphs");
    assert_eq!(loaded.route, "/graphs");
    assert_eq!(loaded.skeleton_loader_count, 0);
    assert_eq!(
        crate::graphs_empty_child_redirect::graphs_empty_child_redirects_to_mempool(),
        "mempool"
    );
    assert_statistics_series();
}

/// Liquid `loads the graphs page - mobile`. Viewport iphone-6, no `.tv-only`.
pub fn graphs_page_mobile() {
    let phone = crate::loads_the_graphs_page_mobile("iphone-6");
    assert!(
        !phone.tv_only_exists,
        "cy.get('.tv-only').should('not.exist') at iphone-6"
    );
    assert_statistics_series();
}

/// Liquid BASE_MODULE skip. No indexer route for that network.
pub fn liquid_base_module_skip() {
    assert_base_module_skip("liquid");
}

/// Liquid testnet BASE_MODULE skip (later table extra row).
pub fn liquidtestnet_base_module_skip() {
    assert_base_module_skip("liquidtestnet");
}

/// Calculator `shows fiat price display and bitcoin visual`.
pub fn calculator_fiat_price_display() {
    let form = crate::loaded_calculator(FiatCode::Usd);
    assert_eq!(form.price_updated_label, "Fiat price last updated");
    assert_eq!(form.bitcoin_visual, "\u{20BF}");
    assert!(!form.fiat_text.is_empty());
    assert!(!form.waiting_for_price);
    assert_eq!(crate::displays_usd_price_with_dollar_symbol(), "$");
    assert_prices();
}

/// Calculator `calculator is usable on desktop`. Same signature as `calculator.rs`.
pub fn calculator_is_usable_on_desktop(viewport: &str, typed: &str) -> DesktopCalculator {
    let result = crate::calculator::calculator_is_usable_on_desktop(viewport, typed);
    if viewport == "macbook-16" {
        assert!(
            result.bitcoin_visible,
            "bitcoin input visible at macbook-16"
        );
        assert!(result.value.contains(typed), "typed value includes {typed}");
    }
    assert_prices();
    let form = crate::loaded_calculator(FiatCode::Usd);
    assert!(!form.waiting_for_price);
    assert!(form.inputs_present());
    if !typed.is_empty() {
        let filled = crate::enter_btc(&form, typed);
        assert!(
            filled.btc.contains(typed),
            "desktop BTC input holds {typed}, got {}",
            filled.btc
        );
    }
    result
}

/// Calculator `calculator is usable on mobile`. Same signature as `calculator.rs`.
pub fn calculator_is_usable_on_mobile(viewport: &str) -> MobileCalculator {
    let result = crate::calculator::calculator_is_usable_on_mobile(viewport);
    if viewport == "iphone-6" {
        assert!(result.bitcoin_visible, "bitcoin input visible at iphone-6");
        assert!(result.fiat_visible, "fiat input visible at iphone-6");
        assert!(
            result.satoshis_visible,
            "satoshis input visible at iphone-6"
        );
    }
    assert_prices();
    let form = crate::loaded_calculator(FiatCode::Usd);
    assert!(!form.waiting_for_price);
    assert!(form.inputs_present());
    assert!(!form.fiat.is_empty());
    assert!(!form.btc.is_empty());
    assert!(!form.sats.is_empty());
    result
}

/// Calculator BASE_MODULE skip.
pub fn calculator_base_module_skip() {
    assert_base_module_skip("mempool");
}

/// Fiat-currency-formatting BASE_MODULE skip.
pub fn fiat_base_module_skip() {
    assert_base_module_skip("mempool");
}

/// Mainnet `loads dashboard, drop websocket and reconnect`.
///
/// `GET /api/v1/ws` is the NIP-98 gate. It is not the Mempool dashboard
/// socket, and it is not served as that websocket route.
pub fn dashboard_drop_websocket_reconnect() {
    let routes = path_list();
    assert!(routes.iter().all(|route| route.pattern != "/"));
    assert!(routes.iter().all(|route| route.pattern != "/api/v1/ws"));
    assert_eq!(route_availability("/api/v1/ws"), "not-checked");
    assert_ne!(route_availability("/api/v1/ws"), "served");
}

/// Mainnet `loads the pools screen`.
pub fn later_pools_screen() {
    assert_pools_screen_active();
}

/// Mainnet `loads the graphs screen`.
pub fn later_graphs_screen() {
    assert_graphs_screen_active();
}

/// Mainnet graphs `check buttons - mobile`.
pub fn graphs_page_check_buttons_mobile() {
    let result = crate::check_buttons_mobile("iphone-6");
    assert!(result.small_buttons_second_child_visible);
    assert!(result.dropdown_fees_visible);
    assert!(result.btn_group_visible);
    assert_statistics_series();
}

/// Mainnet graphs `check buttons - tablet`.
pub fn graphs_page_check_buttons_tablet() {
    let result = crate::check_buttons_tablet("ipad-2");
    assert!(result.small_buttons_second_child_visible);
    assert!(result.dropdown_fees_visible);
    assert!(result.btn_group_visible);
    assert_statistics_series();
}

/// Mainnet graphs `check buttons - desktop`.
pub fn graphs_page_check_buttons_desktop() {
    let result = crate::check_buttons_desktop("macbook-16");
    assert!(result.small_buttons_second_child_visible);
    assert!(result.dropdown_fees_visible);
    assert!(result.btn_group_visible);
    assert_statistics_series();
}

/// Mainnet `RBF page gets updated over websockets`.
pub fn later_rbf_page() {
    let opening = crate::rbf_page_initial();
    assert!(opening.shows_no_replacements);
    assert_eq!(opening.replacement_tree_len, Some(0));
    assert_eq!(
        opening.requests.as_slice(),
        [
            "GET /api/v1/replacements",
            "GET /api/v1/fullrbf/replacements"
        ]
    );
    let first = assert_rbf_01();
    assert_eq!(
        first[0].tx.txid,
        "f4bae4f626036250fd00d68490e572f65f66417452003a0f4c4d76f17a9fde68"
    );
    let second = assert_rbf_02();
    assert_eq!(second.len(), 2);
    let trees = crate::rbf_socket_trees(RBF_02).expect("socket trees");
    assert_eq!(trees.tree_len, 2);
    assert_eq!(route_availability("/api/v1/replacements"), "served");
    assert_eq!(route_availability("/api/v1/fullrbf/replacements"), "served");
}

/// Mainnet `shows RBF transactions properly (mobile - details)`.
pub fn later_rbf_mobile_details() {
    let sentence = "This transaction has been replaced by:";
    let class_text = "alert alert-mempool";
    let unconfirmed = crate::mobile_rbf_replacement_alert(Some(RBF_DETAILS_TXID), false);
    assert!(unconfirmed.contains(sentence));
    assert!(unconfirmed.contains(class_text));
    assert!(unconfirmed.contains(RBF_DETAILS_TXID));
    let confirmed = crate::mobile_rbf_replacement_alert(Some(RBF_DETAILS_TXID), true);
    assert!(!confirmed.contains(sentence));
    let trees = assert_rbf_01();
    let from_fixture = crate::mobile_rbf_replacement_alert(Some(trees[0].tx.txid.as_str()), false);
    assert!(from_fixture.contains(trees[0].tx.txid.as_str()));
    assert!(from_fixture.contains(sentence));
    assert_eq!(
        route_availability(&format!("/api/v1/tx/{RBF_DETAILS_TXID}/rbf")),
        "served"
    );
    assert_eq!(
        route_availability(&format!("/api/v1/tx/{}/rbf", trees[0].tx.txid)),
        "served"
    );
}

/// Mainnet `shows RBF transactions properly (mobile - tracker)`.
pub fn later_rbf_mobile_tracker() {
    let replaced_class = "alert-replaced";
    let replaced_by = "This transaction has been replaced by:";
    let newer = "Your transaction has been replaced by a newer version!";
    let replaced = crate::mobile_rbf_tracker_alert(Some(RBF_DETAILS_TXID), true);
    assert!(replaced.contains(replaced_class));
    assert!(replaced.contains(replaced_by));
    assert!(replaced.contains(RBF_DETAILS_TXID));
    assert!(replaced.contains(newer));
    let not_replaced = crate::mobile_rbf_tracker_alert(Some(RBF_DETAILS_TXID), false);
    assert!(!not_replaced.contains(replaced_class));
    let trees = assert_rbf_02();
    let from_fixture = crate::mobile_rbf_tracker_alert(Some(trees[0].tx.txid.as_str()), true);
    assert!(from_fixture.contains(replaced_class));
    assert!(from_fixture.contains(trees[0].tx.txid.as_str()));
    assert!(from_fixture.contains(newer));
    assert_pool_stat();
}

/// Mainnet `shows RBF transactions properly (desktop)`.
pub fn rbf_desktop() {
    let trees = assert_rbf_01();
    let second = assert_rbf_02();
    assert_eq!(trees[0].tx.txid, second[1].tx.txid);
    assert_eq!(
        route_availability(&format!("/api/v1/tx/{RBF_DESKTOP_TXID}/rbf")),
        "served"
    );
    assert_eq!(
        route_availability(&format!("/api/v1/tx/{RBF_DESKTOP_REPLACEMENT}/rbf")),
        "served"
    );
    assert_eq!(
        route_availability(&format!("/api/v1/tx/{}/rbf", trees[0].tx.txid)),
        "served"
    );
    let alert = crate::mobile_rbf_replacement_alert(Some(RBF_DESKTOP_REPLACEMENT), false);
    assert!(alert.contains("alert alert-mempool"));
    assert!(alert.contains(RBF_DESKTOP_REPLACEMENT));
    let from_fixture = crate::mobile_rbf_replacement_alert(Some(trees[0].tx.txid.as_str()), false);
    assert!(from_fixture.contains(trees[0].tx.txid.as_str()));
}

/// Mainnet spec BASE_MODULE skip (later table extra row).
pub fn mainnet_base_module_skip() {
    assert_base_module_skip("mempool");
}

/// Mining `loads the mining pool page from the dashboard`.
pub fn mining_pool_from_dashboard() {
    assert_pool_stat();
    let pool = crate::parse_pool(MINING_POOL).expect("pool");
    assert!(
        pool.pool.slug.chars().all(|c| c.is_ascii_alphanumeric()),
        "cy.url().should('match', /\\/mining\\/pool\\/(\\w+)/), slug {}",
        pool.pool.slug
    );
}

/// Mining `loads the mining pool page from the blocks page`.
pub fn mining_pool_from_blocks() {
    assert_pool_stat();
    let pool = crate::parse_pool(MINING_POOL).expect("mining_pool fixture");
    let mined = crate::shows_the_mined_blocks(
        840_000,
        12,
        &[1_u64, 5, 8, 12, 40],
        250_000_000,
        1500,
        1_700_000_000 - 8 * 60,
        1_700_000_000,
        &pool.pool.name,
    );
    assert_eq!(mined[0], "840000");
    assert_eq!(mined[6], "Foundry USA");
    assert_eq!(mined[6], pool.pool.name);
}

/// Mining dashboard `shows the mempool blocks`.
pub fn later_mempool_blocks() {
    let wide = crate::shows_the_mempool_blocks(12, 1, 40, 250_000_000, 1500, 8);
    assert_eq!(wide[0], "~12 sat/vB");
    assert_eq!(wide[1], "1.00 - 40.0 sat/vB");
    assert_eq!(wide[2], "2.50 BTC");
    assert_eq!(wide[3], "1,500 transactions");
    assert_eq!(wide[4], "In ~8 minutes");
    assert_statistics_series();
    let stats = crate::parse_statistics(STATISTICS).expect("statistics fixture");
    let count = stats[0].count as u64;
    let total_fee = stats[0].total_fee as u64;
    let median = stats[0].min_fee.expect("min_fee") as u64;
    let from_stats = crate::shows_the_mempool_blocks(median, 1, 40, total_fee, count, 8);
    assert_eq!(from_stats[0], "~1 sat/vB");
    assert!(from_stats[2].contains("BTC"));
    assert_eq!(from_stats[3], "42,000 transactions");
}

/// Mining dashboard `shows the mined blocks`.
pub fn later_mined_blocks() {
    assert_pool_stat();
    let pool = crate::parse_pool(MINING_POOL).expect("mining_pool fixture");
    let fee_range = [1_u64, 5, 8, 12, 40];
    let clock = 1_700_000_000_u64;
    let lines = crate::shows_the_mined_blocks(
        840_000,
        12,
        &fee_range,
        250_000_000,
        1500,
        clock - 8 * 60,
        clock,
        &pool.pool.name,
    );
    assert_eq!(lines[0], "840000");
    assert_eq!(lines[1], "~12 sat/vB");
    assert_eq!(lines[2], "5.00 - 40.0 sat/vB");
    assert_eq!(lines[3], "2.50 BTC");
    assert_eq!(lines[4], "1,500 transactions");
    assert_eq!(lines[5], "8 minutes ago");
    assert_eq!(lines[6], "Foundry USA");
    assert_eq!(pool.pool.slug, "foundryusa");
    assert_eq!(pool.total_reward, 62_500_000_000);
}

/// Mining dashboard `shows the reward stats for the last 144 blocks`.
pub fn later_reward_stats() {
    let title = crate::shows_the_reward_stats_for_the_last_144_blocks();
    assert_eq!(title, "Reward stats");
    assert_pool_stat();
    let pool = crate::parse_pool(MINING_POOL).expect("mining_pool fixture");
    assert_eq!(pool.total_reward, 62_500_000_000);
    assert_eq!(pool.block_count.hours_24, 42);
}

/// Mining dashboard `shows the difficulty adjustment stats`.
pub fn later_difficulty_adjustment() {
    let host = crate::shows_the_difficulty_adjustment_stats();
    assert_eq!(host, "difficulty-adjustment");
    assert_network_hashrate();
}

/// Mining dashboard first `shows the latest blocks`.
pub fn latest_blocks_first() {
    assert_latest_blocks_host();
}

/// Mining dashboard `shows the pools pie chart`.
pub fn later_pools_pie_chart() {
    let host = crate::shows_the_pools_pie_chart();
    assert_eq!(host, "pool-distribution");
    assert_hashrate_pools();
}

/// Mining dashboard `shows the hashrate graph`.
pub fn hashrate_graph_widget() {
    let host = crate::shows_the_hashrate_graph();
    assert_eq!(host, "hashrate-graph");
    assert_hashrate_pools();
}

/// Mining dashboard second `shows the latest blocks`.
pub fn latest_blocks_second() {
    assert_latest_blocks_host();
}

/// Mining dashboard `shows the latest adjustments`.
pub fn later_latest_adjustments() {
    let host = crate::latest_adjustments::shows_the_latest_adjustments();
    assert_eq!(host, "difficulty-adjustments-table");
    assert_network_hashrate();
}

/// Mining graphs `pools ranking / loads the graph`.
pub fn mining_graph_pools_ranking() {
    assert_mining_graph(GRAPH_POOLS);
    let rows = crate::parse_hashrate(HASHRATE_POOLS).expect("hashrate_pools fixture");
    assert_eq!(rows[0].pool_name, "Foundry USA");
    assert_eq!(rows[0].share, 0.31);
    assert_eq!(rows[1].pool_name, "AntPool");
    assert_eq!(rows[1].share, 0.22);
    assert!(rows[0].share > rows[1].share);
    assert_eq!(rows[0].avg_hashrate, 1.1e20);
}

/// Mining graphs `pools dominance / loads the graph`.
pub fn mining_graph_pools_dominance() {
    assert_mining_graph(GRAPH_DOMINANCE);
    let rows = crate::parse_hashrate(HASHRATE_POOLS).expect("hashrate");
    let foundry_share = rows
        .iter()
        .find(|row| row.pool_name == "Foundry USA")
        .map(|row| row.share)
        .expect("Foundry share");
    assert_eq!(foundry_share, 0.31);
    let ant_share = rows
        .iter()
        .find(|row| row.pool_name == "AntPool")
        .map(|row| row.share)
        .expect("AntPool share");
    assert_eq!(ant_share, 0.22);
    assert_eq!(rows[2].pool_name, "Foundry USA");
    assert_eq!(rows[2].share, 0.32);
}

/// Mining graphs `hashrate & difficulty / loads the graph`.
pub fn mining_graph_hashrate_and_difficulty() {
    assert_mining_graph(GRAPH_HASHRATE_DIFFICULTY);
    assert_network_hashrate();
}

/// Mining graphs `block fee rates / loads the graph`.
pub fn mining_graph_block_fee_rates() {
    assert_mining_graph(GRAPH_FEE_RATES);
    assert_statistics_series();
    let stats = crate::parse_statistics(STATISTICS).expect("statistics fixture");
    assert_eq!(stats[0].min_fee, Some(1.2));
    assert_eq!(stats[0].vsizes.len(), 38);
    assert_eq!(stats[0].vsizes[0], 1_200.0);
    assert_eq!(stats[0].vsizes[37], 5.0);
}

/// Mining graphs `block fees / loads the graph`.
pub fn mining_graph_block_fees() {
    assert_mining_graph(GRAPH_FEES);
    assert_statistics_series();
    let stats = crate::parse_statistics(STATISTICS).expect("statistics fixture");
    assert_eq!(stats[0].total_fee, 123_456_789.0);
    assert_eq!(stats[1].total_fee, 118_000_000.0);
}

/// Mining graphs `block rewards / loads the graph`.
pub fn mining_graph_block_rewards() {
    assert_mining_graph(GRAPH_REWARDS);
    assert_pool_stat();
    let pool = crate::parse_pool(MINING_POOL).expect("mining_pool fixture");
    assert_eq!(pool.total_reward, 62_500_000_000);
}

/// Mining graphs `block sizes and weights / loads the graph`.
pub fn mining_graph_block_sizes_and_weights() {
    assert_mining_graph(GRAPH_SIZES);
    assert_statistics_series();
    let stats = crate::parse_statistics(STATISTICS).expect("statistics fixture");
    assert_eq!(stats[0].mempool_byte_weight, 80_000_000.0);
    assert_eq!(stats[1].mempool_byte_weight, 76_000_000.0);
}

/// Mining spec BASE_MODULE skip.
pub fn mining_base_module_skip() {
    assert_base_module_skip("mempool");
}

/// Signet `loads the pools screen`.
pub fn signet_pools_screen() {
    assert_pools_screen_active();
}

/// Signet `loads the graphs screen`.
pub fn signet_graphs_screen() {
    assert_graphs_screen_active();
}

/// Signet BASE_MODULE skip.
pub fn signet_base_module_skip() {
    assert_base_module_skip("signet");
}

/// Testnet4 `loads the pools screen`.
pub fn testnet4_pools_screen() {
    assert_pools_screen_active();
}

/// Testnet4 `loads the graphs screen`.
pub fn testnet4_graphs_screen() {
    assert_graphs_screen_active();
}

/// Testnet4 BASE_MODULE skip.
pub fn testnet4_base_module_skip() {
    assert_base_module_skip("testnet4");
}

/// Default painted switcher. Direct `/testnet5` and `/xbt` URLs still parse.
pub const DEFAULT_SWITCHER: [&str; 5] = ["mainnet", "testnet", "testnet4", "signet", "liquid"];

/// URL routing includes opt-in testnet5 and xbt. Signet is not a backend.
pub const ALL_URL_NETWORKS: [&str; 7] = [
    "mainnet",
    "testnet",
    "testnet4",
    "testnet5",
    "mutinynet",
    "liquid",
    "xbt",
];

/// Direct `/testnet5` URLs still parse. They are not a default painted
/// switcher network.
pub fn testnet5_opt_in_url_is_not_a_painted_switcher_network() {
    assert!(
        !DEFAULT_SWITCHER.contains(&"testnet5"),
        "testnet5 is not a default painted switcher network"
    );
    assert!(
        ALL_URL_NETWORKS.contains(&"testnet5"),
        "direct /testnet5 URLs still parse"
    );
    assert_base_module_skip("testnet5");
    let hit = crate::search_address_match(
        "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
        "testnet5",
    );
    assert!(
        hit.matches_address_shape,
        "direct /testnet5 URLs still parse tb addresses"
    );
    assert!(hit.address_valid);
    assert!(hit.offers_go_to);
}

/// Direct `/xbt` URLs still parse. They are not a default painted
/// switcher network.
pub fn xbt_opt_in_url_is_not_a_painted_switcher_network() {
    assert!(
        !DEFAULT_SWITCHER.contains(&"xbt"),
        "xbt is not a default painted switcher network"
    );
    assert!(
        ALL_URL_NETWORKS.contains(&"xbt"),
        "direct /xbt URLs still parse"
    );
    assert_base_module_skip("xbt");
    let hit = crate::search_address_match("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4", "xbt");
    assert!(
        hit.matches_address_shape,
        "direct /xbt URLs still parse bc addresses"
    );
    assert!(hit.address_valid);
    assert!(hit.offers_go_to);
}

/// ChannelBoxComponent `should create`. LND REST graph plus channel-box INode.
pub fn lightning_channel_box() {
    let graph = crate::parse_lightning_graph(LND_GRAPH).expect("lnd_graph");
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.nodes[0].alias, "alice");
    assert_eq!(graph.nodes[1].alias, "bob");
    assert_eq!(graph.edges[0].capacity, "1000000");
    assert_eq!(graph.edges[0].channel_id, "761234567890123456");
    assert_eq!(graph.nodes[0].features["0"].name, "data-loss-protect");
    let box_node = crate::parse_lightning_channel_box(LND_CHANNEL_BOX).expect("channel box");
    assert_eq!(box_node.alias.as_deref(), Some("alice"));
    assert_eq!(
        box_node.public_key,
        "02aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    );
    assert_eq!(box_node.channels, 12);
    assert_eq!(box_node.capacity, 5_000_000);
    assert_eq!(box_node.base_fee_mtokens, Some(1000));
    assert_eq!(box_node.fee_rate, Some(1.0));
    assert_eq!(box_node.min_htlc_mtokens, Some(1000));
    assert_eq!(box_node.cltv_delta, Some(40));
    assert_eq!(route_availability("/lightning"), "served");
    assert_eq!(
        route_availability("/api/v1/lightning/statistics/latest"),
        "served"
    );
}

/// ChannelCloseBoxComponent `should create`. Angular close-box inputs.
pub fn lightning_channel_close_box() {
    let close = crate::parse_lightning_channel_close_box(LND_CHANNEL_CLOSE_BOX).expect("close box");
    assert!(close.show_starting_balance);
    assert!(close.show_closing_balance);
    assert_eq!(close.channel.capacity, 1_000_000);
    assert_eq!(close.channel.closing_fee, 330);
    assert!(!close.channel.single_funded);
    assert_eq!(close.min_starting_balance, 360_000);
    assert_eq!(close.max_starting_balance, 760_000);
    assert_eq!(close.min_closing_balance, 400_000);
    assert_eq!(close.max_closing_balance, 400_000);
    assert_eq!(close.channel.funding_ratio, Some(0.6));
    assert_eq!(close.left.alias.as_deref(), Some("alice"));
    assert_eq!(close.right.alias.as_deref(), Some("bob"));
    assert_eq!(close.left.funding_balance, Some(600_000));
    assert_eq!(close.right.funding_balance, Some(400_000));
    assert_eq!(route_availability("/lightning"), "served");
}

/// Mainnet `shows blocks pagination with 5 pages (desktop)`. Later in the doc.
pub fn pagination_5_pages_desktop() {
    let desktop = crate::shows_blocks_pagination_with_5_pages_desktop(760, 125);
    assert_eq!(desktop.max_size, 5);
    assert_eq!(desktop.page_count, 5);
    assert_eq!(
        desktop.first_pagination_children, 9,
        "five page numbers plus four buttons"
    );
}

/// Mainnet `shows blocks pagination with 3 pages (mobile)`. Later in the doc.
pub fn pagination_3_pages_mobile() {
    let phone = crate::shows_blocks_pagination_with_5_pages_desktop(669, 125);
    assert_eq!(phone.max_size, 3);
    assert_eq!(phone.page_count, 5);
    assert_eq!(
        phone.first_pagination_children, 7,
        "three page numbers plus four buttons"
    );
}
