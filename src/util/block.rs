#[cfg(not(feature = "liquid"))]
use bitcoin::consensus::encode::{Decodable, deserialize, serialize};
#[cfg(not(feature = "liquid"))]
use bitcoin::hashes::Hash;
#[cfg(feature = "liquid")]
use elements::encode::serialize;

#[cfg(not(feature = "liquid"))]
use crate::chain::{Block, Network, Transaction};
use crate::chain::{BlockHash, BlockHeader};
use crate::errors::*;
use crate::new_index::BlockEntry;
#[cfg(not(feature = "liquid"))]
use crate::xbt_header::{
    XBT_EXTRA_BYTES, XBT_HEADER_LEN, XBT_VERSION_BIT, decode_header, header_hash,
};

use jiff::Timestamp;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeStruct, SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::iter::FromIterator;
use std::slice;

pub(crate) use crate::util::pool::BlockPool;

/// Extra 84 bytes after the 80-byte prefix of an XBT v2 header.
#[cfg(not(feature = "liquid"))]
pub type XbtExtra = [u8; XBT_EXTRA_BYTES];

/// Decode an 80-byte Bitcoin header, or an 80/164-byte XBT header.
#[cfg(not(feature = "liquid"))]
pub fn decode_indexed_header(
    network: Network,
    bytes: &[u8],
) -> Result<(BlockHeader, Option<XbtExtra>)> {
    if network != Network::Xbt {
        let header: BlockHeader = deserialize(bytes).chain_err(|| "failed to parse BlockHeader")?;
        return Ok((header, None));
    }
    let xbt = decode_header(bytes).map_err(|e| format!("xbt header decode: {e}"))?;
    let extra = if bytes.len() == XBT_HEADER_LEN {
        let mut extra = [0u8; XBT_EXTRA_BYTES];
        extra.copy_from_slice(&bytes[80..XBT_HEADER_LEN]);
        Some(extra)
    } else {
        None
    };
    let version = if xbt.header_v2 {
        bitcoin::block::Version::from_consensus(
            (xbt.version.to_consensus() as u32 | XBT_VERSION_BIT) as i32,
        )
    } else {
        xbt.version
    };
    Ok((
        BlockHeader {
            version,
            prev_blockhash: xbt.prev_blockhash,
            merkle_root: xbt.merkle_root,
            time: xbt.time,
            bits: xbt.bits,
            nonce: xbt.nonce,
        },
        extra,
    ))
}

/// Reconstruct on-wire header bytes (80 or 164) from a stored prefix + extra.
#[cfg(not(feature = "liquid"))]
pub fn wire_header_bytes(header: &BlockHeader, extra: Option<&XbtExtra>) -> Vec<u8> {
    let mut prefix = serialize(header);
    if let Some(extra) = extra {
        // decode_header stores logical time; the wire nTime may apply time_offset.
        const FLAG_USE_TIME_OFFSET: u8 = 4;
        if extra[30] & FLAG_USE_TIME_OFFSET != 0 {
            let time_offset = u32::from_le_bytes(extra[24..28].try_into().expect("time_offset"));
            let wire_time = header.time.wrapping_sub(time_offset);
            prefix[68..72].copy_from_slice(&wire_time.to_le_bytes());
        }
        prefix.extend_from_slice(extra);
    }
    prefix
}

/// Hash a header the way the chain does: SHA256d, or XBT BLAKE2b when extra is present.
#[cfg(not(feature = "liquid"))]
pub fn header_hash_with_extra(header: &BlockHeader, extra: Option<&XbtExtra>) -> BlockHash {
    match extra {
        None => header.block_hash(),
        Some(extra) => {
            let bytes = wire_header_bytes(header, Some(extra));
            let xbt = decode_header(&bytes).expect("stored XBT extra is a v2 header");
            header_hash(&xbt)
        }
    }
}

/// Decode a full block, using a 164-byte header when Network is Xbt and bit 31 is set.
#[cfg(not(feature = "liquid"))]
pub fn decode_indexed_block(network: Network, bytes: &[u8]) -> Result<(Block, Option<XbtExtra>)> {
    if network != Network::Xbt {
        let block: Block = deserialize(bytes).chain_err(|| "failed to parse Block")?;
        return Ok((block, None));
    }
    if bytes.len() < 80 {
        bail!("XBT block shorter than 80-byte header");
    }
    let version = u32::from_le_bytes(bytes[0..4].try_into().expect("version bytes"));
    let header_len = if version & XBT_VERSION_BIT != 0 {
        XBT_HEADER_LEN
    } else {
        80
    };
    if bytes.len() < header_len {
        bail!("XBT block truncated header");
    }
    let (header, extra) = decode_indexed_header(network, &bytes[..header_len])?;
    let mut cursor = std::io::Cursor::new(&bytes[header_len..]);
    let txdata = Vec::<Transaction>::consensus_decode(&mut cursor)
        .chain_err(|| "failed to parse XBT transactions")?;
    Ok((Block { header, txdata }, extra))
}

const MTP_SPAN: usize = 11;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BlockId {
    pub height: usize,
    pub hash: BlockHash,
    pub time: u32,
}

impl From<&HeaderEntry> for BlockId {
    fn from(header: &HeaderEntry) -> Self {
        BlockId {
            height: header.height(),
            hash: *header.hash(),
            time: header.header().time,
        }
    }
}

#[derive(Eq, PartialEq, Clone)]
pub struct HeaderEntry {
    height: usize,
    hash: BlockHash,
    header: BlockHeader,
    /// XBT v2 extra 84 bytes after the 80-byte prefix. None for 80-byte headers.
    xbt_extra: Option<[u8; 84]>,
}

impl HeaderEntry {
    pub fn hash(&self) -> &BlockHash {
        &self.hash
    }

    pub fn header(&self) -> &BlockHeader {
        &self.header
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn xbt_extra(&self) -> Option<&[u8; 84]> {
        self.xbt_extra.as_ref()
    }

    /// On-wire header bytes: 80 for Bitcoin, 80 or 164 for XBT.
    pub fn wire_bytes(&self) -> Vec<u8> {
        #[cfg(not(feature = "liquid"))]
        {
            wire_header_bytes(&self.header, self.xbt_extra.as_ref())
        }
        #[cfg(feature = "liquid")]
        {
            serialize(&self.header)
        }
    }
}

impl fmt::Debug for HeaderEntry {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "hash={} height={} @ {}",
            self.hash(),
            self.height(),
            header_time_rfc3339(self.header().time),
        )
    }
}

/// RFC 3339 UTC for a block header unix time. Uses jiff. Not chrono.
pub fn header_time_rfc3339(unix_seconds: u32) -> String {
    Timestamp::from_second(i64::from(unix_seconds))
        .map(|ts| ts.to_string())
        .unwrap_or_else(|_| String::from("invalid-time"))
}

pub struct HeaderList {
    headers: Vec<HeaderEntry>,
    heights: HashMap<BlockHash, usize>,
    tip: BlockHash,
}

impl HeaderList {
    pub fn empty() -> HeaderList {
        HeaderList {
            headers: vec![],
            heights: HashMap::new(),
            tip: BlockHash::from_byte_array([0u8; 32]),
        }
    }

    pub fn new(headers_map: HashMap<BlockHash, BlockHeader>, tip_hash: BlockHash) -> HeaderList {
        Self::new_with_extra(
            headers_map
                .into_iter()
                .map(|(hash, header)| (hash, (header, None)))
                .collect(),
            tip_hash,
        )
    }

    /// Load headers including XBT v2 extra 84 bytes when present.
    pub fn new_with_extra(
        mut headers_map: HashMap<BlockHash, (BlockHeader, Option<[u8; 84]>)>,
        tip_hash: BlockHash,
    ) -> HeaderList {
        trace!(
            "processing {} headers, tip at {:?}",
            headers_map.len(),
            tip_hash
        );

        let mut blockhash = tip_hash;
        let mut headers_chain: Vec<(BlockHash, BlockHeader, Option<[u8; 84]>)> = vec![];
        let null_hash = BlockHash::from_byte_array([0u8; 32]);

        while blockhash != null_hash {
            let (header, extra) = headers_map.remove(&blockhash).unwrap_or_else(|| {
                panic!(
                    "missing expected blockhash in headers map: {:?}, pointed from: {:?}",
                    blockhash,
                    headers_chain.last().map(|(h, _, _)| h)
                )
            });
            let prev = header.prev_blockhash;
            headers_chain.push((blockhash, header, extra));
            blockhash = prev;
        }
        headers_chain.reverse();

        trace!(
            "{} chained headers ({} orphan blocks left)",
            headers_chain.len(),
            headers_map.len()
        );

        let entries = headers_chain
            .into_iter()
            .enumerate()
            .map(|(height, (hash, header, extra))| HeaderEntry {
                height,
                hash,
                header,
                xbt_extra: extra,
            })
            .collect();
        let mut headers = HeaderList::empty();
        headers.apply(entries);
        headers
    }

    pub fn order(&self, new_headers: Vec<BlockHeader>) -> Vec<HeaderEntry> {
        self.order_with_extra(
            new_headers
                .into_iter()
                .map(|header| (header, None))
                .collect(),
        )
    }

    /// Order headers using XBT extra bytes when present (164-byte v2 headers).
    pub fn order_with_extra(
        &self,
        new_headers: Vec<(BlockHeader, Option<[u8; 84]>)>,
    ) -> Vec<HeaderEntry> {
        // header[i] -> header[i-1] (i.e. header.last() is the tip)
        struct HashedHeader {
            blockhash: BlockHash,
            header: BlockHeader,
            extra: Option<[u8; 84]>,
        }
        let hashed_headers =
            Vec::<HashedHeader>::from_iter(new_headers.into_iter().map(|(header, extra)| {
                #[cfg(not(feature = "liquid"))]
                let blockhash = header_hash_with_extra(&header, extra.as_ref());
                #[cfg(feature = "liquid")]
                let blockhash = header.block_hash();
                HashedHeader {
                    blockhash,
                    header,
                    extra,
                }
            }));
        for i in 1..hashed_headers.len() {
            assert_eq!(
                hashed_headers[i].header.prev_blockhash,
                hashed_headers[i - 1].blockhash
            );
        }
        let prev_blockhash = match hashed_headers.first() {
            Some(h) => h.header.prev_blockhash,
            None => return vec![], // hashed_headers is empty
        };
        let null_hash = BlockHash::from_byte_array([0u8; 32]);
        let new_height: usize = if prev_blockhash == null_hash {
            0
        } else {
            self.header_by_blockhash(&prev_blockhash)
                .unwrap_or_else(|| panic!("{} is not part of the blockchain", prev_blockhash))
                .height()
                + 1
        };
        (new_height..)
            .zip(hashed_headers)
            .map(|(height, hashed_header)| HeaderEntry {
                height,
                hash: hashed_header.blockhash,
                header: hashed_header.header,
                xbt_extra: hashed_header.extra,
            })
            .collect()
    }

    /// Returns any rolled back blocks in order from old tip first and first block in the fork is last
    /// It also returns the blockhash of the post-rollback tip.
    pub fn apply(
        &mut self,
        new_headers: Vec<HeaderEntry>,
    ) -> (Vec<HeaderEntry>, Option<BlockHash>) {
        // new_headers[i] -> new_headers[i - 1] (i.e. new_headers.last() is the tip)
        for i in 1..new_headers.len() {
            assert_eq!(new_headers[i - 1].height() + 1, new_headers[i].height());
            assert_eq!(
                *new_headers[i - 1].hash(),
                new_headers[i].header().prev_blockhash
            );
        }
        let new_height = match new_headers.first() {
            Some(entry) => {
                let height = entry.height();
                let expected_prev_blockhash = if height > 0 {
                    *self.headers[height - 1].hash()
                } else {
                    BlockHash::from_byte_array([0u8; 32])
                };
                assert_eq!(entry.header().prev_blockhash, expected_prev_blockhash);
                height
            }
            None => return (vec![], None),
        };
        debug!(
            "applying {} new headers from height {}",
            new_headers.len(),
            new_height
        );
        let mut removed = self.headers.split_off(new_height); // keep [0..new_height) entries

        // If we reorged, we should return the last blockhash before adding the new chain's blockheaders.
        let reorged_tip = if !removed.is_empty() {
            self.headers.last().map(|be| be.hash()).cloned()
        } else {
            None
        };

        for new_header in new_headers {
            let height = new_header.height();
            assert_eq!(height, self.headers.len());
            self.tip = *new_header.hash();
            self.headers.push(new_header);
            self.heights.insert(self.tip, height);
        }
        removed.reverse();
        (removed, reorged_tip)
    }

    pub fn header_by_blockhash(&self, blockhash: &BlockHash) -> Option<&HeaderEntry> {
        let height = self.heights.get(blockhash)?;
        let header = self.headers.get(*height)?;
        if *blockhash == *header.hash() {
            Some(header)
        } else {
            None
        }
    }

    pub fn header_by_height(&self, height: usize) -> Option<&HeaderEntry> {
        self.headers.get(height).inspect(|entry| {
            assert_eq!(entry.height(), height);
        })
    }

    pub fn equals(&self, other: &HeaderList) -> bool {
        self.headers.last() == other.headers.last()
    }

    pub fn tip(&self) -> &BlockHash {
        assert_eq!(
            self.tip,
            self.headers
                .last()
                .map(|h| *h.hash())
                .unwrap_or(BlockHash::from_byte_array([0u8; 32]))
        );
        &self.tip
    }

    pub fn len(&self) -> usize {
        self.headers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
    }

    pub fn iter(&self) -> slice::Iter<'_, HeaderEntry> {
        self.headers.iter()
    }

    /// Get the Median Time Past
    pub fn get_mtp(&self, height: usize) -> u32 {
        // Use the timestamp as the mtp of the genesis block.
        // Matches bitcoind's behaviour: bitcoin-cli getblock `bitcoin-cli getblockhash 0` | jq '.time == .mediantime'
        if height == 0 {
            self.headers.first().unwrap().header.time
        } else if height > self.len() - 1 {
            0
        } else {
            let mut timestamps = (height.saturating_sub(MTP_SPAN - 1)..=height)
                .map(|p_height| self.headers.get(p_height).unwrap().header.time)
                .collect::<Vec<_>>();
            timestamps.sort_unstable();
            timestamps[timestamps.len() / 2]
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct BlockStatus {
    pub in_best_chain: bool,
    pub height: Option<usize>,
    pub next_best: Option<BlockHash>,
}

impl BlockStatus {
    pub fn confirmed(height: usize, next_best: Option<BlockHash>) -> BlockStatus {
        BlockStatus {
            in_best_chain: true,
            height: Some(height),
            next_best,
        }
    }

    pub fn orphaned() -> BlockStatus {
        BlockStatus {
            in_best_chain: false,
            height: None,
            next_best: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlockMeta {
    pub tx_count: u32,
    pub size: u32,
    pub weight: u32,
    /// Mining pool when the coinbase tagged; omitted in JSON when none.
    /// On-disk little-endian records are a 4-tuple `(tx_count, size, weight, pool)`;
    /// legacy 12-byte records are three u32s with no pool (see [`Self::from_txstore_bytes`]).
    pub(crate) pool: Option<BlockPool>,
}

impl Serialize for BlockMeta {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            let mut field_count = 3;
            if self.pool.is_some() {
                field_count += 1;
            }
            let mut state = serializer.serialize_struct("BlockMeta", field_count)?;
            state.serialize_field("tx_count", &self.tx_count)?;
            state.serialize_field("size", &self.size)?;
            state.serialize_field("weight", &self.weight)?;
            if let Some(ref pool) = self.pool {
                state.serialize_field("pool", pool)?;
            }
            state.end()
        } else {
            let mut state = serializer.serialize_tuple(4)?;
            state.serialize_element(&self.tx_count)?;
            state.serialize_element(&self.size)?;
            state.serialize_element(&self.weight)?;
            state.serialize_element(&self.pool)?;
            state.end()
        }
    }
}

impl<'de> Deserialize<'de> for BlockMeta {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct BlockMetaVisitor;
        impl<'de> Visitor<'de> for BlockMetaVisitor {
            type Value = BlockMeta;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("BlockMeta")
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<BlockMeta, A::Error> {
                let tx_count = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let size = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                let weight = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(2, &self))?;
                let pool = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(3, &self))?;
                Ok(BlockMeta {
                    tx_count,
                    size,
                    weight,
                    pool,
                })
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<BlockMeta, A::Error> {
                let mut tx_count = None;
                let mut size = None;
                let mut weight = None;
                let mut pool = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "tx_count" | "nTx" => {
                            tx_count = Some(map.next_value()?);
                        }
                        "size" => {
                            size = Some(map.next_value()?);
                        }
                        "weight" => {
                            weight = Some(map.next_value()?);
                        }
                        "pool" => {
                            pool = map.next_value()?;
                        }
                        _ => {
                            let _: de::IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(BlockMeta {
                    tx_count: tx_count.ok_or_else(|| de::Error::missing_field("tx_count"))?,
                    size: size.ok_or_else(|| de::Error::missing_field("size"))?,
                    weight: weight.ok_or_else(|| de::Error::missing_field("weight"))?,
                    pool,
                })
            }
        }
        // serde-wincode rejects deserialize_any. JSON is a map; on-disk is a 4-tuple.
        if deserializer.is_human_readable() {
            deserializer.deserialize_map(BlockMetaVisitor)
        } else {
            deserializer.deserialize_tuple(4, BlockMetaVisitor)
        }
    }
}

pub struct BlockHeaderMeta {
    pub header_entry: HeaderEntry,
    pub meta: BlockMeta,
    pub mtp: u32,
}

impl From<&BlockEntry> for BlockMeta {
    fn from(b: &BlockEntry) -> BlockMeta {
        #[cfg(not(feature = "liquid"))]
        let weight = b.block.weight().to_wu() as u32;
        #[cfg(feature = "liquid")]
        let weight = b.block.weight() as u32;
        BlockMeta {
            tx_count: b.block.txdata.len() as u32,
            weight,
            size: b.size,
            pool: pool_from_block(&b.block),
        }
    }
}

fn pool_from_block(block: &crate::chain::Block) -> Option<BlockPool> {
    #[cfg(feature = "liquid")]
    {
        let _ = block;
        None
    }
    #[cfg(not(feature = "liquid"))]
    {
        let tx = block.txdata.first()?;
        let script = tx.input.first()?.script_sig.as_bytes();
        crate::util::pool::match_coinbase(script).map(|p| p.to_block_pool())
    }
}

impl BlockMeta {
    /// Decode a txstore `M{blockhash}` value: legacy 12-byte three-u32 records
    /// or the current 4-tuple little-endian encoding (pool as `Option`).
    pub fn from_txstore_bytes(
        bytes: &[u8],
    ) -> std::result::Result<Self, crate::util::bincode_util::Error> {
        if bytes.len() == 12 {
            let mut tx_count = [0u8; 4];
            let mut size = [0u8; 4];
            let mut weight = [0u8; 4];
            tx_count.copy_from_slice(&bytes[0..4]);
            size.copy_from_slice(&bytes[4..8]);
            weight.copy_from_slice(&bytes[8..12]);
            return Ok(BlockMeta {
                tx_count: u32::from_le_bytes(tx_count),
                size: u32::from_le_bytes(size),
                weight: u32::from_le_bytes(weight),
                pool: None,
            });
        }
        crate::util::bincode_util::deserialize_little(bytes)
    }

    /// Mempool `extras.pool` object (`id` / `name` / `slug`) for BlockValue wiring.
    pub fn pool_json(&self) -> Option<serde_json::Value> {
        self.pool.as_ref().map(|p| {
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "slug": p.slug,
            })
        })
    }

    pub fn parse_getblock(val: ::serde_json::Value) -> Result<BlockMeta> {
        Ok(BlockMeta {
            tx_count: val
                .get("nTx")
                .chain_err(|| "missing nTx")?
                .as_f64()
                .chain_err(|| "nTx not a number")? as u32,
            size: val
                .get("size")
                .chain_err(|| "missing size")?
                .as_f64()
                .chain_err(|| "size not a number")? as u32,
            weight: val
                .get("weight")
                .chain_err(|| "missing weight")?
                .as_f64()
                .chain_err(|| "weight not a number")? as u32,
            pool: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BlockMeta;
    use super::header_time_rfc3339;
    #[cfg(not(feature = "liquid"))]
    use super::{decode_indexed_header, header_hash_with_extra};
    #[cfg(not(feature = "liquid"))]
    use crate::chain::Network;
    use crate::util::bincode_util;
    #[cfg(not(feature = "liquid"))]
    use crate::xbt_header::{XBT_EXTRA_BYTES, XBT_HEADER_LEN};

    #[test]
    fn unix_epoch_header_time_is_rfc3339_zulu() {
        let formatted = header_time_rfc3339(0);
        assert!(formatted.starts_with("1970-01-01T00:00:00"), "{formatted}");
        assert!(formatted.ends_with('Z'), "{formatted}");
    }

    #[test]
    fn bitcoin_genesis_header_time_is_rfc3339_zulu() {
        let formatted = header_time_rfc3339(1_231_006_505);
        assert!(formatted.starts_with("2009-01-03T18:15:05"), "{formatted}");
        assert!(formatted.ends_with('Z'), "{formatted}");
    }

    #[test]
    fn legacy_block_meta_without_pool_deserializes() {
        // three little-endian u32s: tx_count=1, size=2, weight=3
        let bytes = [1u8, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
        let meta = BlockMeta::from_txstore_bytes(&bytes).expect("legacy 12-byte BlockMeta");
        assert_eq!(meta.tx_count, 1);
        assert_eq!(meta.size, 2);
        assert_eq!(meta.weight, 3);
        assert!(meta.pool.is_none());
        assert!(meta.pool_json().is_none());
    }

    #[test]
    fn json_getblock_without_pool_deserializes() {
        let meta: BlockMeta = serde_json::from_value(serde_json::json!({
            "nTx": 10,
            "size": 20,
            "weight": 30
        }))
        .unwrap();
        assert_eq!(meta.tx_count, 10);
        assert_eq!(meta.size, 20);
        assert_eq!(meta.weight, 30);
        assert!(meta.pool.is_none());
    }

    #[test]
    fn untagged_block_meta_roundtrip_omits_pool() {
        let meta = BlockMeta {
            tx_count: 4,
            size: 5,
            weight: 6,
            pool: None,
        };
        let v = serde_json::to_value(&meta).unwrap();
        assert!(v.get("pool").is_none());
        let bytes = bincode_util::serialize_little(&meta).unwrap();
        let back: BlockMeta = bincode_util::deserialize_little(&bytes).unwrap();
        assert_eq!(back.tx_count, 4);
        assert!(back.pool.is_none());
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn decode_indexed_header_xbt_80_byte_is_sha256d() {
        use bitcoin::Network as BNetwork;
        use bitcoin::blockdata::constants::genesis_block;
        use bitcoin::consensus::encode::serialize;

        let genesis = genesis_block(BNetwork::Bitcoin);
        let bytes = serialize(&genesis.header);
        assert_eq!(bytes.len(), 80);
        let (header, extra) = decode_indexed_header(Network::Xbt, &bytes).expect("xbt 80-byte");
        assert!(extra.is_none());
        assert_eq!(header.block_hash(), genesis.header.block_hash());
        let (btc, extra_btc) =
            decode_indexed_header(Network::Bitcoin, &bytes).expect("bitcoin 80-byte");
        assert!(extra_btc.is_none());
        assert_eq!(btc.block_hash(), genesis.header.block_hash());
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn decode_indexed_header_xbt_164_byte_uses_blake2b() {
        // Knots src/test/data/block_header_v2.json profile 0.
        const PROFILE_0: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211efcdab89ffeeddccbbaa998877665544332211005802000003001c000000000000000000000000000000000040d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
        const PROFILE_0_HASH: &str =
            "4b495dcf05d70a49785b799b22284fbcd9dd1209237c53c87e4674b15587d704";
        let bytes = hex::decode(PROFILE_0).expect("hex");
        assert_eq!(bytes.len(), XBT_HEADER_LEN);
        let (header, extra) = decode_indexed_header(Network::Xbt, &bytes).expect("xbt 164-byte");
        let extra = extra.expect("v2 extra");
        assert_eq!(extra.len(), XBT_EXTRA_BYTES);
        assert_eq!(
            header_hash_with_extra(&header, Some(&extra)).to_string(),
            PROFILE_0_HASH
        );
        assert!(
            decode_indexed_header(Network::Bitcoin, &bytes).is_err(),
            "non-XBT networks stay 80-byte"
        );
    }
}
