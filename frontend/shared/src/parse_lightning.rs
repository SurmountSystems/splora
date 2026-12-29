//! Parsers for LND REST Lightning JSON and Angular channel boxes.
//!
//! Graph and channel bodies are LND REST (`/v1/graph`, `/v1/graph/edge/:chan_id`),
//! not gRPC. `lnd-api.ts` converts REST `features` maps into arrays; this
//! parser keeps the REST map. Channel box / close box bodies are the Angular
//! `INode` / close-box inputs, not LND REST.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::parse::ParseError;

/// LND REST `GET /v1/graph`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningGraph {
    #[serde(default)]
    pub nodes: Vec<LightningNode>,
    #[serde(default)]
    pub edges: Vec<LightningChannel>,
}

/// One node on LND REST `/v1/graph`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningNode {
    #[serde(default)]
    pub last_update: Option<u64>,
    pub pub_key: String,
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub addresses: Vec<LightningAddress>,
    #[serde(default)]
    pub color: String,
    /// REST shape: feature bit as object key. Not the post-`lnd-api.ts` array.
    #[serde(default)]
    pub features: BTreeMap<String, LightningFeature>,
}

/// LND REST node address (`network` + `addr`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningAddress {
    pub network: String,
    pub addr: String,
}

/// LND REST feature value. The bit is the map key on the node.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningFeature {
    pub name: String,
    pub is_required: bool,
    pub is_known: bool,
}

/// LND REST channel / graph edge.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningChannel {
    pub channel_id: String,
    pub chan_point: String,
    #[serde(default)]
    pub last_update: Option<u64>,
    pub node1_pub: String,
    pub node2_pub: String,
    /// LND REST encodes int64 capacity as a string.
    pub capacity: String,
    #[serde(default)]
    pub node1_policy: Option<LightningRoutingPolicy>,
    #[serde(default)]
    pub node2_policy: Option<LightningRoutingPolicy>,
}

/// LND REST routing policy. int64 fields are strings.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningRoutingPolicy {
    #[serde(default)]
    pub time_lock_delta: u32,
    #[serde(default)]
    pub min_htlc: Option<String>,
    #[serde(default)]
    pub fee_base_msat: Option<String>,
    #[serde(default)]
    pub fee_rate_milli_msat: Option<String>,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub max_htlc_msat: Option<String>,
    #[serde(default)]
    pub last_update: Option<u64>,
}

/// Angular channel-box `INode` fields used by `channel-box.component.html`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningChannelBox {
    #[serde(default)]
    pub alias: Option<String>,
    pub public_key: String,
    pub channels: u64,
    pub capacity: u64,
    #[serde(default)]
    pub fee_rate: Option<f64>,
    #[serde(default)]
    pub base_fee_mtokens: Option<u64>,
    #[serde(default)]
    pub min_htlc_mtokens: Option<u64>,
    #[serde(default)]
    pub max_htlc_mtokens: Option<u64>,
    #[serde(default)]
    pub cltv_delta: Option<u64>,
}

/// Close-box channel plus left/right nodes, matching Angular `@Input`s.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningChannelCloseBoxInput {
    pub channel: LightningCloseChannel,
    pub left: LightningCloseNode,
    pub right: LightningCloseNode,
}

/// Close-box channel inputs from `channel-close-box.component.ts`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningCloseChannel {
    pub capacity: u64,
    #[serde(default)]
    pub funding_ratio: Option<f64>,
    #[serde(default)]
    pub closing_fee: u64,
    #[serde(default)]
    pub single_funded: bool,
}

/// Close-box node inputs. Extra `INode` keys are ignored.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LightningCloseNode {
    #[serde(default)]
    pub alias: Option<String>,
    #[serde(default)]
    pub public_key: Option<String>,
    #[serde(default)]
    pub funding_balance: Option<u64>,
    #[serde(default)]
    pub closing_balance: Option<u64>,
}

/// Close-box inputs plus the Angular `ngOnChanges` display numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct LightningChannelCloseBox {
    pub channel: LightningCloseChannel,
    pub left: LightningCloseNode,
    pub right: LightningCloseNode,
    pub show_starting_balance: bool,
    pub show_closing_balance: bool,
    pub min_starting_balance: u64,
    pub max_starting_balance: u64,
    pub min_closing_balance: u64,
    pub max_closing_balance: u64,
}

/// LND REST `GET /v1/graph`.
pub fn parse_lightning_graph(body: &str) -> Result<LightningGraph, ParseError> {
    Ok(serde_json::from_str(body)?)
}

/// LND REST `GET /v1/graph/edge/:chan_id`.
pub fn parse_lightning_channel(body: &str) -> Result<LightningChannel, ParseError> {
    Ok(serde_json::from_str(body)?)
}

/// Angular channel-box `INode` JSON.
pub fn parse_lightning_channel_box(body: &str) -> Result<LightningChannelBox, ParseError> {
    Ok(serde_json::from_str(body)?)
}

/// Angular close-box JSON, with `ngOnChanges` clamps applied.
pub fn parse_lightning_channel_close_box(
    body: &str,
) -> Result<LightningChannelCloseBox, ParseError> {
    let input: LightningChannelCloseBoxInput = serde_json::from_str(body)?;
    Ok(close_box_from_input(input))
}

fn close_box_from_input(input: LightningChannelCloseBoxInput) -> LightningChannelCloseBox {
    let channel = &input.channel;
    let left = &input.left;
    let right = &input.right;
    let show_starting_balance = (js_truthy_u64(left.funding_balance)
        || js_truthy_u64(right.funding_balance))
        && js_truthy_f64(channel.funding_ratio);
    let show_closing_balance =
        js_truthy_u64(left.closing_balance) || js_truthy_u64(right.closing_balance);

    let (min_starting_balance, max_starting_balance) = if channel.single_funded {
        if js_truthy_u64(left.funding_balance) {
            (channel.capacity, channel.capacity)
        } else {
            (0, 0)
        }
    } else {
        let ratio = channel.funding_ratio.unwrap_or(0.0);
        let left_fund = left.funding_balance.unwrap_or(0) as f64;
        let right_fund = right.funding_balance.unwrap_or(0) as f64;
        (
            clamp_round(channel.capacity, left_fund * ratio),
            clamp_round(
                channel.capacity,
                channel.capacity as f64 - (right_fund * ratio),
            ),
        )
    };

    let closing_capacity = channel.capacity.saturating_sub(channel.closing_fee);
    let min_closing_balance =
        clamp_round(closing_capacity, left.closing_balance.unwrap_or(0) as f64);
    let mut max_closing_balance = clamp_round(
        closing_capacity,
        closing_capacity as f64 - right.closing_balance.unwrap_or(0) as f64,
    );
    let delta = min_closing_balance.abs_diff(max_closing_balance);
    if delta <= 660 {
        max_closing_balance = min_closing_balance;
    }

    LightningChannelCloseBox {
        channel: input.channel,
        left: input.left,
        right: input.right,
        show_starting_balance,
        show_closing_balance,
        min_starting_balance,
        max_starting_balance,
        min_closing_balance,
        max_closing_balance,
    }
}

fn js_truthy_u64(value: Option<u64>) -> bool {
    value.is_some_and(|n| n != 0)
}

fn js_truthy_f64(value: Option<f64>) -> bool {
    value.is_some_and(|n| n != 0.0 && n.is_finite())
}

/// Angular `clampRound`: `Math.max(0, Math.min(max, Math.round(value)))`.
/// The `min` argument in the TypeScript helper is unused.
fn clamp_round(max: u64, value: f64) -> u64 {
    let rounded = value.round().max(0.0);
    let as_u = if !rounded.is_finite() || rounded >= u64::MAX as f64 {
        u64::MAX
    } else {
        rounded as u64
    };
    as_u.min(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lnd_rest_graph_features_map() {
        let graph = parse_lightning_graph(
            r##"{
  "nodes": [{
    "last_update": 1700000000,
    "pub_key": "02aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "alias": "alice",
    "addresses": [{ "network": "tcp", "addr": "1.2.3.4:9735" }],
    "color": "#3399ff",
    "features": {
      "0": { "name": "data-loss-protect", "is_required": true, "is_known": true }
    }
  }],
  "edges": []
}"##,
        )
        .expect("graph sample");
        assert_eq!(graph.nodes[0].alias, "alice");
        assert_eq!(graph.nodes[0].features["0"].name, "data-loss-protect");
    }

    #[test]
    fn parse_channel_close_box_clamps() {
        let close = parse_lightning_channel_close_box(
            r#"{
  "channel": {
    "capacity": 1000000,
    "funding_ratio": 0.6,
    "closing_fee": 330,
    "single_funded": false
  },
  "left": { "alias": "left", "funding_balance": 600000, "closing_balance": 400000 },
  "right": { "alias": "right", "funding_balance": 400000, "closing_balance": 599670 }
}"#,
        )
        .expect("close box");
        assert!(close.show_starting_balance);
        assert!(close.show_closing_balance);
        assert_eq!(close.min_starting_balance, 360_000);
        assert_eq!(close.max_starting_balance, 760_000);
        assert_eq!(close.min_closing_balance, 400_000);
        assert_eq!(close.max_closing_balance, 400_000);
    }

    #[test]
    fn parse_lightning_fixtures() {
        let graph = parse_lightning_graph(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/lnd_graph.json"
        )))
        .expect("lnd_graph fixture");
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].capacity, "1000000");

        let channel = parse_lightning_channel(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/lnd_channel.json"
        )))
        .expect("lnd_channel fixture");
        assert_eq!(channel.channel_id, "761234567890123456");

        let box_node = parse_lightning_channel_box(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/lnd_channel_box.json"
        )))
        .expect("lnd_channel_box fixture");
        assert_eq!(box_node.alias.as_deref(), Some("alice"));
        assert_eq!(box_node.base_fee_mtokens, Some(1000));

        let close = parse_lightning_channel_close_box(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/lnd_channel_close_box.json"
        )))
        .expect("lnd_channel_close_box fixture");
        assert!(close.show_starting_balance);
        assert_eq!(close.min_starting_balance, 360_000);
        assert_eq!(close.max_starting_balance, 760_000);
    }
}
