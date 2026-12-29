//! Graphs screen after the testnet4 dashboard skeleton is gone.
//!
//! Cypress: it "loads the graphs screen" in
//! `ref/mempool/frontend/cypress/e2e/testnet4/testnet4.spec.ts` lines 55-61.
//! Visit `/testnet4`, wait until the skeleton is gone, click `#btn-graphs`,
//! and wait 1000 milliseconds.
//! Paint for the open is `painted_shell_text` after `Screen::Dashboard` activate.
//! The graphs screen paint opens one headless window and calls
//! `splora_frontend_shared::after_graphs_button_loads_the_graphs_screen`.

use std::collections::BTreeMap;

use splora_api::{Network, api_root};
use splora_native::{
    ClientError, ClientRequest, ExplorerClient, ExplorerGet, ExplorerPost, NpubPopupModel, Screen,
    ScreenHost, painted_shell_text,
};

#[derive(Clone)]
struct Rec {
    network: Network,
    bodies: BTreeMap<String, String>,
}

impl Rec {
    fn new(network: Network, bodies: BTreeMap<String, String>) -> Self {
        Self { network, bodies }
    }
}

fn indexer_path(network: Network, url: &str) -> String {
    let root = api_root(network);
    url.strip_prefix(&root).unwrap_or(url).to_string()
}

impl ExplorerGet for Rec {
    fn get_text(&self, url: &str) -> Result<String, ClientError> {
        let path = indexer_path(self.network, url);
        self.bodies
            .get(&path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {path}")))
    }

    fn get_request(&self, request: &ClientRequest) -> Result<String, ClientError> {
        assert_eq!(request.method, "GET");
        self.bodies
            .get(&request.path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {}", request.path)))
    }
}

impl ExplorerPost for Rec {
    fn post_text(&self, request: &ClientRequest) -> Result<String, ClientError> {
        Err(ClientError::Http(format!("missing {}", request.path)))
    }
}

fn host_with(network: Network, bodies: BTreeMap<String, String>) -> ScreenHost<Rec> {
    let rec = Rec::new(network, bodies);
    ScreenHost::new(ExplorerClient::new(network, rec))
}

fn painted(host: &ScreenHost<Rec>) -> String {
    let popup = NpubPopupModel::new("npub1restofindexer").expect("npub");
    painted_shell_text(host, &popup)
}

#[test]
fn loads_the_graphs_screen() {
    let mut host = host_with(Network::Testnet4, BTreeMap::new());
    let _opened = host.activate(Screen::Dashboard);
    let opened = painted(&host);
    let root = host.root();
    assert!(
        root.contains("/testnet4"),
        "painted shell did not open /testnet4: {root}\n{opened}"
    );
    assert!(
        opened.contains("skeleton_visible=false"),
        "painted shell still shows the skeleton after /testnet4\n{opened}"
    );
    assert!(
        !opened.contains("skeleton-loader"),
        "skeleton-loader remains in the painted shell after /testnet4\n{opened}"
    );

    let shared = splora_frontend_shared::after_graphs_button_loads_the_graphs_screen();
    assert!(shared.graphs_screen_active);
    assert_eq!(shared.button_id, "btn-graphs");
    assert_eq!(shared.route, "/graphs");

    let painted_screen: String = splora_native::paint_loads_the_graphs_screen(
        "/testnet4",
        "#btn-graphs",
        "/graphs",
        0,
        1000,
    );
    assert!(
        painted_screen.contains("#btn-graphs") && painted_screen.contains("/graphs"),
        "graphs screen paint must include the clicked control and route: {painted_screen:?}"
    );

    let lines: Vec<String> = splora_native::graphs_screen_lines();
    let text = painted(&host);
    for line in ["btn-graphs", "screen: graphs", "wait_ms=1000"] {
        assert!(
            lines.iter().any(|got| got == line),
            "graphs_screen_lines is missing {line}: {lines:?}"
        );
        assert!(
            text.contains(line),
            "activating the graphs control did not show {line} in the painted shell text\n{text}"
        );
    }

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/graphs_screen.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("headless().run"),
        "graphs screen must paint through GPUI: {path:?}"
    );
    assert!(
        product.contains("crate::open_headless::await_open_then_quit"),
        "graphs screen must open through open_headless: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "graphs screen must mark hot GPUI paint with optimize(speed): {path:?}"
    );
    assert!(
        product.contains("canvas("),
        "graphs screen must lay out through GPUI canvas: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::after_graphs_button_loads_the_graphs_screen"),
        "graphs screen must call shared after_graphs_button_loads_the_graphs_screen: {path:?}"
    );

    let body = include_str!("../../shared/tests/fixtures/statistics.json");
    let stats = splora_frontend_shared::parse_statistics(body).expect("statistics fixture");
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].added, 1_700_000_000);
    assert_eq!(stats[0].vsizes.len(), 38);
    assert_eq!(stats[1].count, 40_100.0);
}
