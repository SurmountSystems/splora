//! Mainnet RBF replacements page.
//!
//! Cypress `ref/mempool/frontend/cypress/e2e/mainnet/mainnet.spec.ts`
//! describe `RBF transactions`, it `RBF page gets updated over websockets`,
//! intercepts `/api/v1/replacements` and `/api/v1/fullrbf/replacements` as
//! empty arrays, then visits `/rbf`. It expects `.no-replacements` and
//! `.tree` length 0. After socket fixture `rbf_page/rbf_01.json` the tree
//! length is 1. After `rbf_page/rbf_02.json` the tree length is 2.
//! The empty state sentence is the text inside `.no-replacements`.
//! The tree length is the line `tree count N`.
//! Named paint tests call `parse_rbf` / `parse_rbf_list` / `parse_rbf_latest`
//! on the recorded shared fixtures.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use splora_api::{Network, api_root};
use splora_frontend_shared::{parse_rbf, parse_rbf_latest, parse_rbf_list};
use splora_native::{
    ClientError, ClientRequest, ExplorerClient, ExplorerGet, ExplorerPost, Screen, ScreenHost,
    paint_rbf_page_trees,
};

const NO_REPLACEMENTS: &str = "There are no replacements in the mempool yet!";
const RBF_01: &str =
    include_str!("../../../ref/mempool/frontend/cypress/fixtures/rbf_page/rbf_01.json");
const RBF_02: &str =
    include_str!("../../../ref/mempool/frontend/cypress/fixtures/rbf_page/rbf_02.json");
const SHARED_RBF_01: &str = include_str!("../../shared/tests/fixtures/rbf_01.json");
const SHARED_RBF_02: &str = include_str!("../../shared/tests/fixtures/rbf_02.json");
const EMPTY_LIST: &str = "[]";

#[derive(Clone)]
struct Rec {
    network: Network,
    gets: Rc<RefCell<Vec<String>>>,
    bodies: Rc<BTreeMap<String, String>>,
}

impl Rec {
    fn new(network: Network, bodies: BTreeMap<String, String>) -> Self {
        Self {
            network,
            gets: Rc::new(RefCell::new(Vec::new())),
            bodies: Rc::new(bodies),
        }
    }

    fn gets(&self) -> Vec<String> {
        self.gets.borrow().clone()
    }
}

fn indexer_path(network: Network, url: &str) -> String {
    let root = api_root(network);
    url.strip_prefix(&root).unwrap_or(url).to_string()
}

impl ExplorerGet for Rec {
    fn get_text(&self, url: &str) -> Result<String, ClientError> {
        let path = indexer_path(self.network, url);
        self.gets.borrow_mut().push(path.clone());
        self.bodies
            .get(&path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {path}")))
    }

    fn get_request(&self, request: &ClientRequest) -> Result<String, ClientError> {
        assert_eq!(request.method, "GET");
        let path = request.path.clone();
        self.gets.borrow_mut().push(path.clone());
        self.bodies
            .get(&path)
            .cloned()
            .ok_or_else(|| ClientError::Http(format!("missing {path}")))
    }
}

impl ExplorerPost for Rec {
    fn post_text(&self, request: &ClientRequest) -> Result<String, ClientError> {
        Err(ClientError::Http(format!("missing {}", request.path)))
    }
}

fn host_with(bodies: BTreeMap<String, String>) -> (ScreenHost<Rec>, Rec) {
    let rec = Rec::new(Network::Mainnet, bodies);
    let host = ScreenHost::new(ExplorerClient::new(Network::Mainnet, rec.clone()));
    (host, rec)
}

fn empty_replacement_bodies() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("/api/v1/replacements".to_string(), "[]".to_string()),
        ("/api/v1/fullrbf/replacements".to_string(), "[]".to_string()),
        ("/v1/replacements".to_string(), "[]".to_string()),
        ("/v1/fullrbf/replacements".to_string(), "[]".to_string()),
    ])
}

fn canonical_replacement(path: &str) -> Option<&'static str> {
    if path.ends_with("/fullrbf/replacements") {
        Some("/api/v1/fullrbf/replacements")
    } else if path.ends_with("/replacements") {
        Some("/api/v1/replacements")
    } else {
        None
    }
}

fn replacement_gets(rec: &Rec) -> String {
    let mut paths: Vec<&str> = rec
        .gets()
        .iter()
        .filter_map(|path| canonical_replacement(path))
        .collect();
    paths.sort();
    paths.dedup();
    paths.join(",")
}

fn tree_count_line(text: &str) -> &str {
    text.lines()
        .find(|line| line.starts_with("tree count "))
        .map(|line| line.trim_start_matches("tree count "))
        .unwrap_or("missing")
}

fn open_rbf(host: &mut ScreenHost<Rec>) {
    if let Some(screen) = Screen::from_link("rbf") {
        let opened = host.activate(screen);
        assert!(opened.is_ok(), "open /rbf: {opened:?}");
    }
}

/// Cypress visits `/rbf`, then checks `.no-replacements` and `.tree` length.
fn initial_state(host: &ScreenHost<Rec>, rec: &Rec) -> String {
    let text = host.rendered();
    let no_replacements = text.lines().any(|line| line == NO_REPLACEMENTS);
    format!(
        "screen={} no_replacements={no_replacements} tree_count={} gets={}",
        host.screen.label(),
        tree_count_line(&text),
        replacement_gets(rec)
    )
}

fn tree_state(host: &ScreenHost<Rec>) -> String {
    format!(
        "screen={} tree_count={}",
        host.screen.label(),
        tree_count_line(&host.rendered())
    )
}

fn deliver_socket(host: &mut ScreenHost<Rec>, fixture: &str) {
    host.set_query(fixture);
    let refreshed = host.reload();
    assert!(
        refreshed.is_ok(),
        "reload after the rbf socket fixture: {refreshed:?}"
    );
}

#[test]
fn rbf_page_paints_recorded_json_trees() {
    splora_frontend_shared::later_rbf_page();

    let list = parse_rbf_list(EMPTY_LIST).expect("opening GET list");
    assert!(
        list.is_empty(),
        "Cypress opening intercept is an empty list"
    );

    let first = parse_rbf(SHARED_RBF_01).expect("rbf_01");
    let first_latest = parse_rbf_latest(SHARED_RBF_01).expect("rbf_01 rbfLatest");
    assert_eq!(first, first_latest);
    assert_eq!(first.len(), 1);
    assert_eq!(
        first[0].tx.txid,
        "f4bae4f626036250fd00d68490e572f65f66417452003a0f4c4d76f17a9fde68"
    );

    let painted_01 = paint_rbf_page_trees(EMPTY_LIST, SHARED_RBF_01);
    assert_eq!(painted_01.list, list);
    assert_eq!(painted_01.trees, first);
    assert_eq!(painted_01.latest, first_latest);
    assert_eq!(painted_01.availability, "served");
    assert!(
        painted_01.laid.contains(&first[0].tx.txid),
        "rbf_01 paint must show the parsed tree txid: {}",
        painted_01.laid
    );
    assert!(
        painted_01.laid.contains("tree count 1"),
        "rbf_01 paint must show parse_rbf length: {}",
        painted_01.laid
    );
    assert!(
        painted_01.row_heights.iter().all(|height| *height > 0.0),
        "rbf_01 rows were not laid out"
    );

    let second = parse_rbf(SHARED_RBF_02).expect("rbf_02");
    let second_latest = parse_rbf_latest(SHARED_RBF_02).expect("rbf_02 rbfLatest");
    assert_eq!(second, second_latest);
    assert_eq!(second.len(), 2);

    let painted_02 = paint_rbf_page_trees(EMPTY_LIST, SHARED_RBF_02);
    assert_eq!(painted_02.trees, second);
    assert_eq!(painted_02.latest, second_latest);
    assert!(
        painted_02.laid.contains("tree count 2"),
        "rbf_02 paint must show parse_rbf length: {}",
        painted_02.laid
    );
    for tree in &second {
        assert!(
            painted_02.laid.contains(&tree.tx.txid),
            "rbf_02 paint must show parsed tree {}: {}",
            tree.tx.txid,
            painted_02.laid
        );
    }

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rbf_page.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("splora_frontend_shared::parse_rbf("),
        "RBF page must call shared parse_rbf: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_rbf_list("),
        "RBF page must call shared parse_rbf_list: {path:?}"
    );
    assert!(
        product.contains("splora_frontend_shared::parse_rbf_latest("),
        "RBF page must call shared parse_rbf_latest: {path:?}"
    );
    assert!(
        product.contains("#[optimize(speed)]"),
        "RBF page hot paint must use optimize(speed): {path:?}"
    );
}

#[test]
fn rbf_page_gets_updated_over_websockets() {
    let opening = splora_frontend_shared::rbf_page_initial();
    assert!(
        opening.shows_no_replacements,
        "shared opening RBF page shows no replacements"
    );
    assert_eq!(
        opening.replacement_tree_len,
        Some(0),
        "shared opening RBF page tree length is 0"
    );
    assert_eq!(
        opening.requests.as_slice(),
        [
            "GET /api/v1/replacements",
            "GET /api/v1/fullrbf/replacements",
        ]
    );

    let (mut host, rec) = host_with(empty_replacement_bodies());
    open_rbf(&mut host);
    assert_eq!(
        initial_state(&host, &rec),
        "screen=rbf no_replacements=true tree_count=0 gets=/api/v1/fullrbf/replacements,/api/v1/replacements"
    );

    deliver_socket(&mut host, RBF_01);
    assert_eq!(tree_state(&host), "screen=rbf tree_count=1");

    deliver_socket(&mut host, RBF_02);
    assert_eq!(tree_state(&host), "screen=rbf tree_count=2");

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/screens.rs");
    let product =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    assert!(
        product.contains("rbf_page_initial("),
        "RbfScreen must call shared rbf_page_initial: {path:?}"
    );
    assert!(
        product.contains("rbf_socket_trees("),
        "RbfScreen must call shared rbf_socket_trees: {path:?}"
    );
}
