//! XBT (Bitcoin Knots BLAKE2b) block headers.
//!
//! Wire form is 80 bytes (SHA256d) before [`XBT_FIRST_BLAKE2B_HEIGHT`] and
//! 164 bytes (BLAKE2b) from that height. Hashing follows
//! `CBlockHeader::GetHash()` in Bitcoin Knots
//! `b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1`.

use std::fmt;
use std::str::FromStr;

use bitcoin::block::Header as BitcoinHeader;
use bitcoin::block::Version;
use bitcoin::hashes::Hash;
use bitcoin::{BlockHash, CompactTarget, TxMerkleNode};
use blake2::Blake2b256;
use lazy_static::lazy_static;
use sha2::{Digest, Sha256};

/// Serialized size of a v2 (BLAKE2b) header.
pub const XBT_HEADER_LEN: usize = 164;
/// Bytes after the legacy 80-byte prefix in a v2 header.
pub const XBT_EXTRA_BYTES: usize = 84;
/// Mainnet P2P magic.
pub const XBT_MAGIC: [u8; 4] = [0xf9, 0xbe, 0xb4, 0xd9];
/// First BIP-110 / RDTS-only height on the Knots split.
pub const XBT_SPLIT_HEIGHT: u32 = 961_632;
/// Last SHA256d height on the XBT chain.
pub const XBT_LAST_SHA256D_HEIGHT: u32 = 961_639;
/// First BLAKE2b height.
pub const XBT_FIRST_BLAKE2B_HEIGHT: u32 = 961_640;

fn blockhash(hex: &str) -> BlockHash {
    BlockHash::from_str(hex).expect("XBT checkpoint hex")
}

lazy_static! {
    /// Bitcoin genesis block hash (display order).
    pub static ref XBT_GENESIS: BlockHash =
        blockhash("000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f");
    /// Block hash of height [`XBT_LAST_SHA256D_HEIGHT`].
    /// Knots `src/test/data/block_header_v2.json` at
    /// `b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1` is synthetic (height 840000).
    /// No in-tree Knots/Core JSON carries 961639/961640 wire bytes, so these
    /// checkpoints stay hash-only.
    pub static ref XBT_LAST_SHA256D_HASH: BlockHash =
        blockhash("00000000000000000001bbc439e13f749dca850d32c7a2834165338713027e65");
    /// Block hash of height [`XBT_FIRST_BLAKE2B_HEIGHT`]. Hash-only; see
    /// [`XBT_LAST_SHA256D_HASH`].
    pub static ref XBT_FIRST_BLAKE2B_HASH: BlockHash =
        blockhash("0000000000000050c1e5f69672f459293be14f46e5a494e7a8c8541396f18eeb");
}
/// Version bit 31, set on v2 headers.
pub const XBT_VERSION_BIT: u32 = 0x8000_0000;
/// ASIC miner profile count (`flags & 3`).
pub const XBT_MINER_PROFILE_COUNT: u8 = 4;

const LEGACY_HEADER_LEN: usize = XBT_HEADER_LEN - XBT_EXTRA_BYTES;
/// `BlockHeaderFlag::UseTimeOffset` in Knots `primitives/block.h`.
const FLAG_USE_TIME_OFFSET: u8 = 4;

/// Decode or checkpoint failure for an XBT header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XbtHeaderError {
    /// Buffer was not 80 or 164 bytes.
    InvalidLength(usize),
    /// 164-byte header without [`XBT_VERSION_BIT`].
    MissingVersionBit,
    /// 80-byte header with [`XBT_VERSION_BIT`].
    UnexpectedVersionBit,
    /// Hash did not match the pinned checkpoint at `height`.
    CheckpointMismatch {
        height: u32,
        expected: BlockHash,
        actual: BlockHash,
    },
}

impl fmt::Display for XbtHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XbtHeaderError::InvalidLength(n) => {
                write!(f, "XBT header length {n} is not 80 or 164")
            }
            XbtHeaderError::MissingVersionBit => {
                write!(f, "164-byte XBT header missing version bit 31")
            }
            XbtHeaderError::UnexpectedVersionBit => {
                write!(f, "80-byte XBT header must not set version bit 31")
            }
            XbtHeaderError::CheckpointMismatch {
                height,
                expected,
                actual,
            } => write!(
                f,
                "XBT checkpoint mismatch at {height}: expected {expected}, got {actual}"
            ),
        }
    }
}

impl std::error::Error for XbtHeaderError {}

/// Bitcoin header in either the 80-byte SHA256d or 164-byte BLAKE2b form.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct XbtHeader {
    /// Version without [`XBT_VERSION_BIT`].
    pub version: Version,
    pub prev_blockhash: BlockHash,
    pub merkle_root: TxMerkleNode,
    /// Logical nTime (time_offset already applied when the flag is set).
    pub time: u32,
    pub bits: CompactTarget,
    pub nonce: u32,
    /// True when the wire form is 164 bytes.
    pub header_v2: bool,
    pub nonce2: u32,
    pub nonce3: u32,
    pub extranonce: [u8; 16],
    pub time_offset: u32,
    pub txcount: u16,
    pub flags: u8,
    pub xor_key_mask_clear_bits: u8,
    pub xor_key: [u8; 16],
    pub height: i32,
    pub mm_rhs: [u8; 32],
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes.try_into().expect("4-byte slice"))
}

fn le_i32(bytes: &[u8]) -> i32 {
    i32::from_le_bytes(bytes.try_into().expect("4-byte slice"))
}

fn le_u16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes(bytes.try_into().expect("2-byte slice"))
}

fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn tagged_sha256(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let tag_hash = sha256(tag.as_bytes());
    let mut hasher = Sha256::new();
    hasher.update(tag_hash);
    hasher.update(tag_hash);
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

fn blake2b256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Blake2b256::new();
    hasher.update(data);
    hasher.finalize().into()
}

fn complete_version(header: &XbtHeader) -> u32 {
    let version = header.version.to_consensus() as u32;
    if header.header_v2 {
        version | XBT_VERSION_BIT
    } else {
        version
    }
}

fn time_on_wire(header: &XbtHeader) -> u32 {
    if header.flags & FLAG_USE_TIME_OFFSET == 0 {
        header.time
    } else {
        header.time.wrapping_sub(header.time_offset)
    }
}

fn header_hash_v2(header: &XbtHeader) -> BlockHash {
    let xor_key_hash = tagged_sha256("Bitcoin block hash PoW XOR key", &[&header.xor_key]);

    let mut xor_key_mask = [0u8; 32];
    if header.xor_key.iter().any(|&b| b != 0) {
        xor_key_mask = tagged_sha256("Bitcoin block hash PoW XOR mask", &[&header.xor_key]);
        let clear_bytes = usize::from(header.xor_key_mask_clear_bits) / 8;
        let rem_bits = header.xor_key_mask_clear_bits % 8;
        xor_key_mask[..clear_bytes].fill(0);
        xor_key_mask[clear_bytes] &= 0xffu8 >> rem_bits;
    }

    let mut prevblock_ordered_sane = header.prev_blockhash.to_byte_array();
    prevblock_ordered_sane.reverse();
    let mut prevblock_hidden = tagged_sha256(
        "Bitcoin prevblock header, hashed",
        &[&prevblock_ordered_sane],
    );

    let mut h1_msg = Vec::with_capacity(119);
    h1_msg.extend_from_slice(&complete_version(header).to_le_bytes());
    h1_msg.extend_from_slice(&prevblock_ordered_sane);
    h1_msg.extend_from_slice(&header.height.to_le_bytes());
    h1_msg.extend_from_slice(&header.merkle_root.to_byte_array());
    h1_msg.extend_from_slice(&time_on_wire(header).to_le_bytes());
    h1_msg.push(0);
    h1_msg.extend_from_slice(&header.bits.to_consensus().to_le_bytes());
    h1_msg.extend_from_slice(&u32::from(header.txcount).to_le_bytes());
    h1_msg.push(header.flags);
    h1_msg.push(header.xor_key_mask_clear_bits);
    h1_msg.extend_from_slice(&xor_key_hash);
    debug_assert_eq!(h1_msg.len(), 119);
    let h1 = tagged_sha256("Bitcoin block header 1", &[&h1_msg]);

    let mut h2_msg = Vec::with_capacity(96);
    h2_msg.extend_from_slice(&h1);
    h2_msg.extend_from_slice(&[0u8; 32]);
    h2_msg.extend_from_slice(&header.mm_rhs);
    debug_assert_eq!(h2_msg.len(), 96);
    let h2 = tagged_sha256("Merge-mining hook", &[&h2_msg]);

    let mut first = Vec::with_capacity(52);
    first.extend_from_slice(&0u32.to_le_bytes());
    first.extend_from_slice(&h2);
    first.extend_from_slice(&header.extranonce);
    debug_assert_eq!(first.len(), 52);
    let first_hash = blake2b256(&first);

    let mut second = Vec::new();
    match header.flags & 3 {
        3 => {
            second.extend_from_slice(&[0u8; 32]);
            second.extend_from_slice(&[0u8; 48]);
            second.extend_from_slice(&h2);
            second.extend_from_slice(&header.nonce.to_le_bytes());
            second.extend_from_slice(&header.nonce2.to_le_bytes());
            second.extend_from_slice(&header.time_offset.to_le_bytes());
            second.extend_from_slice(&header.nonce3.to_le_bytes());
            second.extend_from_slice(&first_hash);
        }
        2 => {
            second.extend_from_slice(&[0u8; 48]);
            second.extend_from_slice(&h2);
            second.extend_from_slice(&header.nonce.to_le_bytes());
            second.extend_from_slice(&header.nonce2.to_le_bytes());
            second.extend_from_slice(&header.time_offset.to_le_bytes());
            second.extend_from_slice(&header.nonce3.to_le_bytes());
            second.extend_from_slice(&first_hash);
        }
        1 => {
            second.extend_from_slice(&header.nonce.to_le_bytes());
            second.extend_from_slice(&header.nonce2.to_le_bytes());
            second.extend_from_slice(&header.nonce3.to_le_bytes());
            second.extend_from_slice(&header.time_offset.to_le_bytes());
            second.extend_from_slice(&first_hash);
            second.extend_from_slice(&h2);
        }
        _ => {
            prevblock_hidden[..6].fill(0);
            second.extend_from_slice(&prevblock_hidden);
            second.extend_from_slice(&header.nonce.to_le_bytes());
            second.extend_from_slice(&header.nonce2.to_le_bytes());
            second.extend_from_slice(&header.time_offset.to_le_bytes());
            second.extend_from_slice(&header.nonce3.to_le_bytes());
            second.extend_from_slice(&first_hash);
        }
    }
    let second_hash = blake2b256(&second);

    let mut xored = [0u8; 32];
    for (i, byte) in second_hash.iter().enumerate() {
        xored[i] = byte ^ xor_key_mask[i];
    }
    xored.reverse();
    BlockHash::from_byte_array(xored)
}

/// Decode an 80-byte SHA256d header or a 164-byte BLAKE2b header.
pub fn decode_header(bytes: &[u8]) -> Result<XbtHeader, XbtHeaderError> {
    match bytes.len() {
        LEGACY_HEADER_LEN => decode_v1(bytes),
        XBT_HEADER_LEN => decode_v2(bytes),
        n => Err(XbtHeaderError::InvalidLength(n)),
    }
}

fn decode_prefix(bytes: &[u8]) -> (u32, BlockHash, TxMerkleNode, u32, CompactTarget, u32) {
    let version = le_u32(&bytes[0..4]);
    let prev_blockhash = BlockHash::from_byte_array(bytes[4..36].try_into().expect("prev"));
    let merkle_root = TxMerkleNode::from_byte_array(bytes[36..68].try_into().expect("merkle"));
    let time = le_u32(&bytes[68..72]);
    let bits = CompactTarget::from_consensus(le_u32(&bytes[72..76]));
    let nonce = le_u32(&bytes[76..80]);
    (version, prev_blockhash, merkle_root, time, bits, nonce)
}

fn decode_v1(bytes: &[u8]) -> Result<XbtHeader, XbtHeaderError> {
    let (version, prev_blockhash, merkle_root, time, bits, nonce) = decode_prefix(bytes);
    if version & XBT_VERSION_BIT != 0 {
        return Err(XbtHeaderError::UnexpectedVersionBit);
    }
    Ok(XbtHeader {
        version: Version::from_consensus(version as i32),
        prev_blockhash,
        merkle_root,
        time,
        bits,
        nonce,
        header_v2: false,
        nonce2: 0,
        nonce3: 0,
        extranonce: [0; 16],
        time_offset: 0,
        txcount: 0,
        flags: 0,
        xor_key_mask_clear_bits: 0,
        xor_key: [0; 16],
        height: 0,
        mm_rhs: [0; 32],
    })
}

fn decode_v2(bytes: &[u8]) -> Result<XbtHeader, XbtHeaderError> {
    let (version, prev_blockhash, merkle_root, wire_time, bits, nonce) = decode_prefix(bytes);
    if version & XBT_VERSION_BIT == 0 {
        return Err(XbtHeaderError::MissingVersionBit);
    }
    let nonce2 = le_u32(&bytes[80..84]);
    let nonce3 = le_u32(&bytes[84..88]);
    let extranonce: [u8; 16] = bytes[88..104].try_into().expect("extranonce");
    let time_offset = le_u32(&bytes[104..108]);
    let txcount = le_u16(&bytes[108..110]);
    let flags = bytes[110];
    let xor_key_mask_clear_bits = bytes[111];
    let xor_key: [u8; 16] = bytes[112..128].try_into().expect("xor_key");
    let height = le_i32(&bytes[128..132]);
    let mm_rhs: [u8; 32] = bytes[132..164].try_into().expect("mm_rhs");
    let time = if flags & FLAG_USE_TIME_OFFSET == 0 {
        wire_time
    } else {
        wire_time.wrapping_add(time_offset)
    };
    Ok(XbtHeader {
        version: Version::from_consensus((version & !XBT_VERSION_BIT) as i32),
        prev_blockhash,
        merkle_root,
        time,
        bits,
        nonce,
        header_v2: true,
        nonce2,
        nonce3,
        extranonce,
        time_offset,
        txcount,
        flags,
        xor_key_mask_clear_bits,
        xor_key,
        height,
        mm_rhs,
    })
}

/// SHA256d for 80-byte headers, BLAKE2b for 164-byte (v2) headers.
pub fn header_hash(header: &XbtHeader) -> BlockHash {
    if header.header_v2 {
        header_hash_v2(header)
    } else {
        BitcoinHeader {
            version: header.version,
            prev_blockhash: header.prev_blockhash,
            merkle_root: header.merkle_root,
            time: header.time,
            bits: header.bits,
            nonce: header.nonce,
        }
        .block_hash()
    }
}

/// Check `hash` against the pinned XBT checkpoints at 961639 and 961640.
pub fn assert_checkpoint(height: u32, hash: BlockHash) -> Result<(), XbtHeaderError> {
    let expected = match height {
        XBT_LAST_SHA256D_HEIGHT => *XBT_LAST_SHA256D_HASH,
        XBT_FIRST_BLAKE2B_HEIGHT => *XBT_FIRST_BLAKE2B_HASH,
        _ => return Ok(()),
    };
    if hash == expected {
        Ok(())
    } else {
        Err(XbtHeaderError::CheckpointMismatch {
            height,
            expected,
            actual: hash,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitcoin::Network;
    use bitcoin::consensus::encode::serialize;
    use std::str::FromStr;

    // Bitcoin Knots src/test/data/block_header_v2.json
    // commit b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1.
    const PROFILE_0_TIME_OFFSET: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211efcdab89ffeeddccbbaa998877665544332211005802000003001c000000000000000000000000000000000040d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
    const PROFILE_0_TIME_OFFSET_HASH: &str =
        "4b495dcf05d70a49785b799b22284fbcd9dd1209237c53c87e4674b15587d704";

    const PROFILE_1_TIME_OFFSET_NONZERO_KEY: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211efcdab89ffeeddccbbaa998877665544332211005802000001001d00efcdab8967452301efcdab896745230141d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
    const PROFILE_1_TIME_OFFSET_NONZERO_KEY_HASH: &str =
        "44b383821dea9af8d7d81ba7741c34ac8c07ab81ab081d8b6bf0575a787a1eef";

    const PROFILE_2_TIME_OFFSET_SELECTOR_7: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0bddccbbaaefcdab89ffeeddccbbaa998877665544332211005802000003001e071032547698badcfe1032547698badcfe40d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
    const PROFILE_2_TIME_OFFSET_SELECTOR_7_HASH: &str =
        "06fddae4eaca10b85c87a3c7ed71717fd83998a32fe13f4780722b1f5d882e76";

    const PROFILE_3_TIME_OFFSET_SELECTOR_8: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f0a8913577ffff001d0df0ad0b44332211040302010000000000000000ffffffffffffffff5802000003001f081032547698badcfe1032547698badcfe40d10c008967452301efcdab8967452301efcdab8967452301efcdab8967452301efcdab";
    const PROFILE_3_TIME_OFFSET_SELECTOR_8_HASH: &str =
        "e6304527536f619d3ad71b1c21a22fdef9068498acc561b4100b034373a87058";

    const PROFILE_0_TIME_OFFSET_DISABLED_SELECTOR_255: &str = "000000a01f1e1d1c1b1a191817161514131211100f0e0d0c0b0a0908070605040302010000112233445566778899aabbccddeeff00102030405060708090a0b0c0d0e0f000943577ffff001dffffffff44332211efcdab89ffeeddccbbaa9988776655443322110088776655030018ff2222222222222222111111111111111140d10c000000000000000000000000000000000000000000000000000000000000000000";
    const PROFILE_0_TIME_OFFSET_DISABLED_SELECTOR_255_HASH: &str =
        "c31b24420d67f86e524f980a24a18e88f36c821046d5288251b5d88998c69f86";

    fn decode_and_hash(serialized_hex: &str) -> (XbtHeader, BlockHash) {
        let bytes = hex::decode(serialized_hex).expect("vector hex");
        assert_eq!(bytes.len(), XBT_HEADER_LEN);
        let header = decode_header(&bytes).expect("decode_header");
        let hash = header_hash(&header);
        (header, hash)
    }

    #[test]
    fn xbt_frozen_constants() {
        assert_eq!(XBT_HEADER_LEN, 164);
        assert_eq!(XBT_EXTRA_BYTES, 84);
        assert_eq!(LEGACY_HEADER_LEN, 80);
        assert_eq!(XBT_MAGIC, [0xf9, 0xbe, 0xb4, 0xd9]);
        assert_eq!(
            XBT_GENESIS.to_string(),
            "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
        );
        assert_eq!(XBT_SPLIT_HEIGHT, 961_632);
        assert_eq!(XBT_LAST_SHA256D_HEIGHT, 961_639);
        assert_eq!(
            XBT_LAST_SHA256D_HASH.to_string(),
            "00000000000000000001bbc439e13f749dca850d32c7a2834165338713027e65"
        );
        assert_eq!(XBT_FIRST_BLAKE2B_HEIGHT, 961_640);
        assert_eq!(
            XBT_FIRST_BLAKE2B_HASH.to_string(),
            "0000000000000050c1e5f69672f459293be14f46e5a494e7a8c8541396f18eeb"
        );
        assert_eq!(XBT_VERSION_BIT, 0x8000_0000);
        assert_eq!(XBT_MINER_PROFILE_COUNT, 4);
        assert_eq!(XBT_LAST_SHA256D_HEIGHT + 1, XBT_FIRST_BLAKE2B_HEIGHT);
        const {
            assert!(XBT_SPLIT_HEIGHT < XBT_LAST_SHA256D_HEIGHT);
        }
    }

    #[test]
    fn xbt_header_vector_profile_0_time_offset() {
        let (header, hash) = decode_and_hash(PROFILE_0_TIME_OFFSET);
        assert!(header.header_v2);
        assert_eq!(header.flags & (XBT_MINER_PROFILE_COUNT - 1), 0);
        assert_eq!(hash.to_string(), PROFILE_0_TIME_OFFSET_HASH);
    }

    #[test]
    fn xbt_header_vector_profile_1_time_offset_nonzero_key() {
        let (header, hash) = decode_and_hash(PROFILE_1_TIME_OFFSET_NONZERO_KEY);
        assert!(header.header_v2);
        assert_eq!(header.flags & (XBT_MINER_PROFILE_COUNT - 1), 1);
        assert_eq!(hash.to_string(), PROFILE_1_TIME_OFFSET_NONZERO_KEY_HASH);
    }

    #[test]
    fn xbt_header_vector_profile_2_time_offset_selector_7() {
        let (header, hash) = decode_and_hash(PROFILE_2_TIME_OFFSET_SELECTOR_7);
        assert!(header.header_v2);
        assert_eq!(header.flags & (XBT_MINER_PROFILE_COUNT - 1), 2);
        assert_eq!(hash.to_string(), PROFILE_2_TIME_OFFSET_SELECTOR_7_HASH);
    }

    #[test]
    fn xbt_header_vector_profile_3_time_offset_selector_8() {
        let (header, hash) = decode_and_hash(PROFILE_3_TIME_OFFSET_SELECTOR_8);
        assert!(header.header_v2);
        assert_eq!(header.flags & (XBT_MINER_PROFILE_COUNT - 1), 3);
        assert_eq!(hash.to_string(), PROFILE_3_TIME_OFFSET_SELECTOR_8_HASH);
    }

    #[test]
    fn xbt_header_vector_profile_0_time_offset_disabled_selector_255() {
        let (header, hash) = decode_and_hash(PROFILE_0_TIME_OFFSET_DISABLED_SELECTOR_255);
        assert!(header.header_v2);
        assert_eq!(header.flags & (XBT_MINER_PROFILE_COUNT - 1), 0);
        assert_eq!(
            hash.to_string(),
            PROFILE_0_TIME_OFFSET_DISABLED_SELECTOR_255_HASH
        );
    }

    #[test]
    fn xbt_checkpoint_961639_961640_boundary() {
        assert!(
            assert_checkpoint(XBT_LAST_SHA256D_HEIGHT, *XBT_LAST_SHA256D_HASH).is_ok(),
            "961639 last SHA256d checkpoint"
        );
        assert!(
            assert_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT, *XBT_FIRST_BLAKE2B_HASH).is_ok(),
            "961640 first BLAKE2b checkpoint"
        );
    }

    #[test]
    fn xbt_wrong_chain_rejected_against_post_fork_checkpoints() {
        assert!(
            assert_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT, *XBT_LAST_SHA256D_HASH).is_err(),
            "SHA256d last-block hash must not pass as 961640"
        );
        assert!(
            assert_checkpoint(XBT_LAST_SHA256D_HEIGHT, *XBT_FIRST_BLAKE2B_HASH).is_err(),
            "BLAKE2b first-block hash must not pass as 961639"
        );
        assert!(
            assert_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT, *XBT_GENESIS).is_err(),
            "genesis must not pass as 961640"
        );
    }

    #[test]
    fn xbt_header_80_byte_genesis_is_sha256d() {
        let genesis = bitcoin::blockdata::constants::genesis_block(Network::Bitcoin);
        let bytes = serialize(&genesis.header);
        assert_eq!(bytes.len(), LEGACY_HEADER_LEN);
        let header = decode_header(&bytes).expect("80-byte genesis");
        assert!(!header.header_v2);
        assert_eq!(header_hash(&header), *XBT_GENESIS);
        assert_eq!(header_hash(&header), genesis.header.block_hash());
    }

    #[test]
    fn xbt_header_rejects_wrong_length() {
        assert!(matches!(
            decode_header(&[0u8; 79]),
            Err(XbtHeaderError::InvalidLength(79))
        ));
        assert!(matches!(
            decode_header(&[0u8; 81]),
            Err(XbtHeaderError::InvalidLength(81))
        ));
        assert!(matches!(
            decode_header(&[0u8; 163]),
            Err(XbtHeaderError::InvalidLength(163))
        ));
        assert!(matches!(
            decode_header(&[0u8; 165]),
            Err(XbtHeaderError::InvalidLength(165))
        ));
    }

    #[test]
    fn xbt_checkpoint_hash_from_str_round_trip() {
        let last =
            BlockHash::from_str("00000000000000000001bbc439e13f749dca850d32c7a2834165338713027e65")
                .unwrap();
        let first =
            BlockHash::from_str("0000000000000050c1e5f69672f459293be14f46e5a494e7a8c8541396f18eeb")
                .unwrap();
        assert_eq!(last, *XBT_LAST_SHA256D_HASH);
        assert_eq!(first, *XBT_FIRST_BLAKE2B_HASH);
    }

    /// Named contract: Knots `block_header_v2.json` in this tree is absent,
    /// so 961639/961640 stay hash-only. Do not invent 80-byte or 164-byte
    /// wire constants for those heights.
    #[test]
    fn xbt_961639_961640_checkpoints_stay_hash_only() {
        let src = include_str!("xbt_header.rs");
        assert!(
            src.contains(concat!(
                "No in-tree Knots/Core JSON carries ",
                "961639/961640 wire bytes"
            )),
            "keep the honest hash-only comment when no in-tree JSON exists"
        );
        assert!(
            src.contains(concat!("checkpoints stay ", "hash-only")),
            "961639/961640 must stay hash-only without in-tree header bytes"
        );
        assert_eq!(
            XBT_LAST_SHA256D_HASH.to_string(),
            "00000000000000000001bbc439e13f749dca850d32c7a2834165338713027e65"
        );
        assert_eq!(
            XBT_FIRST_BLAKE2B_HASH.to_string(),
            "0000000000000050c1e5f69672f459293be14f46e5a494e7a8c8541396f18eeb"
        );
    }
}
