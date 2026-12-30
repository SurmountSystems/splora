//! One named integration test per Angular later / Lightning row.
//!
//! Asserts live in `splora_frontend_shared` pub functions so web and native
//! can call the same contracts.

#[test]
fn graphs_page() {
    splora_frontend_shared::later_graphs_page();
}

#[test]
fn graphs_page_mobile() {
    splora_frontend_shared::graphs_page_mobile();
}

#[test]
fn liquid_base_module_skip() {
    splora_frontend_shared::liquid_base_module_skip();
}

#[test]
fn liquidtestnet_base_module_skip() {
    splora_frontend_shared::liquidtestnet_base_module_skip();
}

#[test]
fn calculator_fiat_price_display() {
    splora_frontend_shared::calculator_fiat_price_display();
}

#[test]
fn calculator_is_usable_on_desktop() {
    let result = splora_frontend_shared::calculator_is_usable_on_desktop("macbook-16", "1");
    assert!(result.bitcoin_visible);
    assert!(result.value.contains('1'));
    let prices = splora_frontend_shared::parse_prices(include_str!("fixtures/prices.json"))
        .expect("prices fixture");
    assert_eq!(prices.usd, 43_753.0);
    assert_eq!(prices.jpy, 6_218_915.0);
    assert_eq!(prices.time, 1_703_252_411);
}

#[test]
fn calculator_is_usable_on_mobile() {
    let result = splora_frontend_shared::calculator_is_usable_on_mobile("iphone-6");
    assert!(result.bitcoin_visible);
    assert!(result.fiat_visible);
    assert!(result.satoshis_visible);
    let prices = splora_frontend_shared::parse_prices(include_str!("fixtures/prices.json"))
        .expect("prices fixture");
    assert_eq!(prices.usd, 43_753.0);
    assert_eq!(prices.eur, 40_545.0);
}

#[test]
fn calculator_base_module_skip() {
    splora_frontend_shared::calculator_base_module_skip();
}

#[test]
fn fiat_base_module_skip() {
    splora_frontend_shared::fiat_base_module_skip();
}

#[test]
fn dashboard_drop_websocket_reconnect() {
    splora_frontend_shared::dashboard_drop_websocket_reconnect();
}

#[test]
fn pools_screen() {
    splora_frontend_shared::later_pools_screen();
}

#[test]
fn graphs_screen() {
    splora_frontend_shared::later_graphs_screen();
}

#[test]
fn graphs_page_check_buttons_mobile() {
    splora_frontend_shared::graphs_page_check_buttons_mobile();
}

#[test]
fn graphs_page_check_buttons_tablet() {
    splora_frontend_shared::graphs_page_check_buttons_tablet();
}

#[test]
fn graphs_page_check_buttons_desktop() {
    splora_frontend_shared::graphs_page_check_buttons_desktop();
}

#[test]
fn rbf_page() {
    splora_frontend_shared::later_rbf_page();
}

#[test]
fn rbf_mobile_details() {
    splora_frontend_shared::later_rbf_mobile_details();
}

#[test]
fn rbf_mobile_tracker() {
    splora_frontend_shared::later_rbf_mobile_tracker();
}

#[test]
fn rbf_desktop() {
    splora_frontend_shared::rbf_desktop();
}

#[test]
fn mainnet_base_module_skip() {
    splora_frontend_shared::mainnet_base_module_skip();
}

#[test]
fn mining_pool_from_dashboard() {
    splora_frontend_shared::mining_pool_from_dashboard();
}

#[test]
fn mining_pool_from_blocks() {
    splora_frontend_shared::mining_pool_from_blocks();
}

#[test]
fn mempool_blocks() {
    splora_frontend_shared::later_mempool_blocks();
}

#[test]
fn mined_blocks() {
    splora_frontend_shared::later_mined_blocks();
}

#[test]
fn reward_stats() {
    splora_frontend_shared::later_reward_stats();
}

#[test]
fn difficulty_adjustment() {
    splora_frontend_shared::later_difficulty_adjustment();
}

#[test]
fn latest_blocks_first() {
    splora_frontend_shared::latest_blocks_first();
}

#[test]
fn pools_pie_chart() {
    splora_frontend_shared::later_pools_pie_chart();
}

#[test]
fn hashrate_graph_widget() {
    splora_frontend_shared::hashrate_graph_widget();
}

#[test]
fn latest_blocks_second() {
    splora_frontend_shared::latest_blocks_second();
}

#[test]
fn latest_adjustments() {
    splora_frontend_shared::later_latest_adjustments();
}

#[test]
fn mining_graph_pools_ranking() {
    splora_frontend_shared::mining_graph_pools_ranking();
}

#[test]
fn mining_graph_pools_dominance() {
    splora_frontend_shared::mining_graph_pools_dominance();
}

#[test]
fn mining_graph_hashrate_and_difficulty() {
    splora_frontend_shared::mining_graph_hashrate_and_difficulty();
}

#[test]
fn mining_graph_block_fee_rates() {
    splora_frontend_shared::mining_graph_block_fee_rates();
}

#[test]
fn mining_graph_block_fees() {
    splora_frontend_shared::mining_graph_block_fees();
}

#[test]
fn mining_graph_block_rewards() {
    splora_frontend_shared::mining_graph_block_rewards();
}

#[test]
fn mining_graph_block_sizes_and_weights() {
    splora_frontend_shared::mining_graph_block_sizes_and_weights();
}

#[test]
fn mining_base_module_skip() {
    splora_frontend_shared::mining_base_module_skip();
}

#[test]
fn signet_pools_screen() {
    splora_frontend_shared::signet_pools_screen();
}

#[test]
fn signet_graphs_screen() {
    splora_frontend_shared::signet_graphs_screen();
}

#[test]
fn signet_base_module_skip() {
    splora_frontend_shared::signet_base_module_skip();
}

#[test]
fn testnet4_pools_screen() {
    splora_frontend_shared::testnet4_pools_screen();
}

#[test]
fn testnet4_graphs_screen() {
    splora_frontend_shared::testnet4_graphs_screen();
}

#[test]
fn testnet4_base_module_skip() {
    splora_frontend_shared::testnet4_base_module_skip();
}

#[test]
fn testnet5_pools_screen() {
    splora_frontend_shared::testnet5_pools_screen();
}

#[test]
fn testnet5_graphs_screen() {
    splora_frontend_shared::testnet5_graphs_screen();
}

#[test]
fn testnet5_base_module_skip() {
    splora_frontend_shared::testnet5_base_module_skip();
}

#[test]
fn xbt_pools_screen() {
    splora_frontend_shared::xbt_pools_screen();
}

#[test]
fn xbt_graphs_screen() {
    splora_frontend_shared::xbt_graphs_screen();
}

#[test]
fn xbt_base_module_skip() {
    splora_frontend_shared::xbt_base_module_skip();
}

#[test]
fn lightning_channel_box() {
    splora_frontend_shared::lightning_channel_box();
}

#[test]
fn lightning_channel_close_box() {
    splora_frontend_shared::lightning_channel_close_box();
}

#[test]
fn pagination_5_pages_desktop() {
    splora_frontend_shared::pagination_5_pages_desktop();
}

#[test]
fn pagination_3_pages_mobile() {
    splora_frontend_shared::pagination_3_pages_mobile();
}
