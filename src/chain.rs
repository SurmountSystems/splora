use std::str::FromStr;

#[cfg(not(feature = "liquid"))] // use regular Bitcoin data structures
pub use bitcoin::{
    Block, BlockHash, OutPoint, ScriptBuf as Script, Transaction, TxIn, TxOut, Txid, Witness,
    address,
    block::Header as BlockHeader,
    blockdata::{opcodes, script},
    consensus::deserialize,
    hashes,
};

#[cfg(feature = "liquid")]
pub use {
    crate::elements::asset,
    elements::{
        Address, AssetId, Block, BlockHash, BlockHeader, OutPoint, Script, Transaction, TxIn,
        TxInWitness as Witness, TxOut, Txid, address, bitcoin::bech32::Hrp, confidential,
        encode::deserialize, hashes, opcodes, script,
    },
};

pub use bitcoin::Network as BNetwork;
use bitcoin::blockdata::constants::genesis_block;

// Extension trait for getting txid in a cross-compatible way
pub trait TxidCompat {
    fn get_txid(&self) -> Txid;
}

#[cfg(not(feature = "liquid"))]
impl TxidCompat for Transaction {
    fn get_txid(&self) -> Txid {
        self.compute_txid()
    }
}

#[cfg(feature = "liquid")]
impl TxidCompat for Transaction {
    fn get_txid(&self) -> Txid {
        self.txid()
    }
}

// Extension trait for getting block size in a cross-compatible way
pub trait BlockSizeCompat {
    fn get_block_size(&self) -> usize;
}

#[cfg(not(feature = "liquid"))]
impl BlockSizeCompat for Block {
    fn get_block_size(&self) -> usize {
        self.total_size()
    }
}

#[cfg(feature = "liquid")]
impl BlockSizeCompat for Block {
    fn get_block_size(&self) -> usize {
        self.size()
    }
}

#[cfg(not(feature = "liquid"))]
pub type Value = u64;
#[cfg(feature = "liquid")]
pub use confidential::Value;

#[derive(Debug, Copy, Clone, PartialEq, Hash, Serialize, Ord, PartialOrd, Eq)]
pub enum Network {
    #[cfg(not(feature = "liquid"))]
    Bitcoin,
    #[cfg(not(feature = "liquid"))]
    Testnet,
    #[cfg(not(feature = "liquid"))]
    Testnet4,
    #[cfg(not(feature = "liquid"))]
    Testnet5,
    #[cfg(not(feature = "liquid"))]
    Regtest,
    #[cfg(not(feature = "liquid"))]
    Signet,
    #[cfg(not(feature = "liquid"))]
    Xbt,

    #[cfg(feature = "liquid")]
    Liquid,
    #[cfg(feature = "liquid")]
    LiquidTestnet,
    #[cfg(feature = "liquid")]
    LiquidRegtest,
}

#[cfg(feature = "liquid")]
pub const LIQUID_TESTNET_PARAMS: address::AddressParams = address::AddressParams {
    p2pkh_prefix: 36,
    p2sh_prefix: 19,
    blinded_prefix: 23,
    bech_hrp: Hrp::parse_unchecked("tex"),
    blech_hrp: Hrp::parse_unchecked("tlq"),
};

/// Magic for testnet4, 0x1c163f28 (from BIP94) with flipped endianness.
#[cfg(not(feature = "liquid"))]
const TESTNET4_MAGIC: u32 = 0x283f161c;

/// Magic for testnet5, BIP 95 v1.0.0 wire bytes 46 49 56 45 (LE u32 0x45564946, ASCII "FIVE").
#[cfg(not(feature = "liquid"))]
const TESTNET5_MAGIC: u32 = 0x45564946;

/// Frozen XBT magic. Same bytes as Bitcoin mainnet.
#[cfg(not(feature = "liquid"))]
const XBT_MAGIC: u32 = u32::from_le_bytes([0xf9, 0xbe, 0xb4, 0xd9]);

impl Network {
    #[cfg(not(feature = "liquid"))]
    pub fn magic(self) -> u32 {
        match self {
            Self::Testnet4 => TESTNET4_MAGIC,
            Self::Testnet5 => TESTNET5_MAGIC,
            Self::Xbt => XBT_MAGIC,
            _ => {
                let magic = BNetwork::from(self).magic();
                u32::from_le_bytes(magic.to_bytes())
            }
        }
    }

    #[cfg(feature = "liquid")]
    pub fn magic(self) -> u32 {
        match self {
            Network::Liquid | Network::LiquidRegtest => 0xDAB5_BFFA,
            Network::LiquidTestnet => 0x62DD_0E41,
        }
    }

    pub fn is_regtest(self) -> bool {
        match self {
            #[cfg(not(feature = "liquid"))]
            Network::Regtest => true,
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => true,
            _ => false,
        }
    }

    #[cfg(feature = "liquid")]
    pub fn address_params(self) -> &'static address::AddressParams {
        // Liquid regtest uses elements's address params
        match self {
            Network::Liquid => &address::AddressParams::LIQUID,
            Network::LiquidRegtest => &address::AddressParams::ELEMENTS,
            Network::LiquidTestnet => &LIQUID_TESTNET_PARAMS,
        }
    }

    #[cfg(feature = "liquid")]
    pub fn native_asset(self) -> &'static AssetId {
        match self {
            Network::Liquid => &asset::NATIVE_ASSET_ID,
            Network::LiquidTestnet => &asset::NATIVE_ASSET_ID_TESTNET,
            Network::LiquidRegtest => &asset::NATIVE_ASSET_ID_REGTEST,
        }
    }

    #[cfg(feature = "liquid")]
    pub fn pegged_asset(self) -> Option<&'static AssetId> {
        match self {
            Network::Liquid => Some(&*asset::NATIVE_ASSET_ID),
            Network::LiquidTestnet | Network::LiquidRegtest => None,
        }
    }

    pub fn names() -> Vec<String> {
        #[cfg(not(feature = "liquid"))]
        return vec![
            "mainnet".to_string(),
            "testnet".to_string(),
            "testnet4".to_string(),
            "testnet5".to_string(),
            "regtest".to_string(),
            "signet".to_string(),
            "xbt".to_string(),
        ];

        #[cfg(feature = "liquid")]
        return vec![
            "liquid".to_string(),
            "liquidtestnet".to_string(),
            "liquidregtest".to_string(),
        ];
    }
}

pub fn genesis_hash(network: Network) -> BlockHash {
    #[cfg(not(feature = "liquid"))]
    return bitcoin_genesis_hash(network);
    #[cfg(feature = "liquid")]
    return liquid_genesis_hash(network);
}

pub fn bitcoin_genesis_hash(network: Network) -> bitcoin::BlockHash {
    lazy_static! {
        static ref BITCOIN_GENESIS: bitcoin::BlockHash =
            genesis_block(BNetwork::Bitcoin).block_hash();
        static ref TESTNET_GENESIS: bitcoin::BlockHash =
            genesis_block(BNetwork::Testnet).block_hash();
        static ref TESTNET4_GENESIS: bitcoin::BlockHash = bitcoin::BlockHash::from_str(
            "00000000da84f2bafbbc53dee25a72ae507ff4914b867c565be350b0da8bf043"
        )
        .unwrap();
        static ref TESTNET5_GENESIS: bitcoin::BlockHash = bitcoin::BlockHash::from_str(
            "00000000000008c1637e7d3252dc1c333d4546fd6fff6a474b200d674a91d497"
        )
        .unwrap();
        static ref REGTEST_GENESIS: bitcoin::BlockHash =
            genesis_block(BNetwork::Regtest).block_hash();
        static ref SIGNET_GENESIS: bitcoin::BlockHash =
            genesis_block(BNetwork::Signet).block_hash();
        static ref XBT_GENESIS: bitcoin::BlockHash = bitcoin::BlockHash::from_str(
            "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
        )
        .unwrap();
    }
    #[cfg(not(feature = "liquid"))]
    match network {
        Network::Bitcoin => *BITCOIN_GENESIS,
        Network::Testnet => *TESTNET_GENESIS,
        Network::Testnet4 => *TESTNET4_GENESIS,
        Network::Testnet5 => *TESTNET5_GENESIS,
        Network::Regtest => *REGTEST_GENESIS,
        Network::Signet => *SIGNET_GENESIS,
        Network::Xbt => *XBT_GENESIS,
    }
    #[cfg(feature = "liquid")]
    match network {
        Network::Liquid => *BITCOIN_GENESIS,
        Network::LiquidTestnet => *TESTNET_GENESIS,
        Network::LiquidRegtest => *REGTEST_GENESIS,
    }
}

/// Pinned XBT hashes at 961639 (last SHA256d) and 961640 (first BLAKE2b).
#[cfg(not(feature = "liquid"))]
pub fn xbt_post_fork_checkpoint(height: u32) -> Option<bitcoin::BlockHash> {
    use crate::xbt_header::{
        XBT_FIRST_BLAKE2B_HASH, XBT_FIRST_BLAKE2B_HEIGHT, XBT_LAST_SHA256D_HASH,
        XBT_LAST_SHA256D_HEIGHT,
    };
    match height {
        XBT_LAST_SHA256D_HEIGHT => Some(*XBT_LAST_SHA256D_HASH),
        XBT_FIRST_BLAKE2B_HEIGHT => Some(*XBT_FIRST_BLAKE2B_HASH),
        _ => None,
    }
}

#[cfg(feature = "liquid")]
pub fn liquid_genesis_hash(network: Network) -> elements::BlockHash {
    lazy_static! {
        static ref LIQUID_GENESIS: BlockHash =
            "1466275836220db2944ca059a3a10ef6fd2ea684b0688d2c379296888a206003"
                .parse()
                .unwrap();
        static ref ZERO_HASH: BlockHash =
            "0000000000000000000000000000000000000000000000000000000000000000"
                .parse()
                .unwrap();
    }

    match network {
        Network::Liquid => *LIQUID_GENESIS,
        // The genesis block for liquid regtest chains varies based on the chain configuration.
        // This instead uses an all zeroed-out hash, which doesn't matter in practice because its
        // only used for Electrum server discovery, which isn't active on regtest.
        _ => *ZERO_HASH,
    }
}

impl From<&str> for Network {
    fn from(network_name: &str) -> Self {
        match network_name {
            #[cfg(not(feature = "liquid"))]
            "mainnet" => Network::Bitcoin,
            #[cfg(not(feature = "liquid"))]
            "testnet" => Network::Testnet,
            #[cfg(not(feature = "liquid"))]
            "testnet4" => Network::Testnet4,
            #[cfg(not(feature = "liquid"))]
            "testnet5" => Network::Testnet5,
            #[cfg(not(feature = "liquid"))]
            "regtest" => Network::Regtest,
            #[cfg(not(feature = "liquid"))]
            "signet" => Network::Signet,
            #[cfg(not(feature = "liquid"))]
            "xbt" => Network::Xbt,

            #[cfg(feature = "liquid")]
            "liquid" => Network::Liquid,
            #[cfg(feature = "liquid")]
            "liquidtestnet" => Network::LiquidTestnet,
            #[cfg(feature = "liquid")]
            "liquidregtest" => Network::LiquidRegtest,

            _ => panic!("unsupported Bitcoin network: {:?}", network_name),
        }
    }
}

#[cfg(not(feature = "liquid"))]
impl From<Network> for BNetwork {
    fn from(network: Network) -> Self {
        match network {
            Network::Bitcoin => BNetwork::Bitcoin,
            Network::Testnet => BNetwork::Testnet,
            Network::Testnet4 => BNetwork::Testnet4,
            Network::Testnet5 => BNetwork::Testnet4,
            Network::Regtest => BNetwork::Regtest,
            Network::Signet => BNetwork::Signet,
            Network::Xbt => BNetwork::Bitcoin,
        }
    }
}

#[cfg(not(feature = "liquid"))]
impl From<BNetwork> for Network {
    fn from(network: BNetwork) -> Self {
        match network {
            BNetwork::Bitcoin => Network::Bitcoin,
            BNetwork::Testnet => Network::Testnet,
            BNetwork::Testnet4 => Network::Testnet4,
            BNetwork::Regtest => Network::Regtest,
            BNetwork::Signet => Network::Signet,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Network;

    #[test]
    fn names_includes_testnet4() {
        #[cfg(not(feature = "liquid"))]
        {
            assert!(
                Network::names().iter().any(|n| n == "testnet4"),
                "Network::names() must list testnet4 for --network help"
            );
            assert!(!Network::names().iter().any(|n| n == "mutinynet"));
        }
        #[cfg(feature = "liquid")]
        {
            assert!(!Network::names().iter().any(|n| n == "testnet4"));
            assert!(!Network::names().iter().any(|n| n == "mutinynet"));
        }
    }

    #[test]
    fn names_includes_testnet5() {
        #[cfg(not(feature = "liquid"))]
        {
            assert!(
                Network::names().iter().any(|n| n == "testnet5"),
                "Network::names() must list testnet5 for --network help"
            );
            assert_eq!(Network::from("testnet5"), Network::Testnet5);
        }
        #[cfg(feature = "liquid")]
        {
            assert!(!Network::names().iter().any(|n| n == "testnet5"));
        }
    }

    #[test]
    fn names_includes_xbt() {
        #[cfg(not(feature = "liquid"))]
        {
            assert!(
                Network::names().iter().any(|n| n == "xbt"),
                "Network::names() must list xbt for --network help"
            );
            assert_eq!(Network::from("xbt"), Network::Xbt);
        }
        #[cfg(feature = "liquid")]
        {
            assert!(!Network::names().iter().any(|n| n == "xbt"));
        }
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn testnet5_magic_is_0x45564946() {
        assert_eq!(Network::Testnet5.magic(), 0x45564946);
        assert_eq!(
            Network::Testnet5.magic().to_le_bytes(),
            [0x46, 0x49, 0x56, 0x45],
            "BIP 95 v1.0.0 magic wire bytes FIVE"
        );
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn testnet5_genesis_hash_matches_bip95_v1_0_0() {
        assert_eq!(
            super::genesis_hash(Network::Testnet5).to_string(),
            "00000000000008c1637e7d3252dc1c333d4546fd6fff6a474b200d674a91d497"
        );
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn testnet5_addresses_use_bnetwork_testnet4() {
        use bitcoin::hashes::Hash;
        use bitcoin::{Address, PubkeyHash, ScriptHash, WitnessProgram, WitnessVersion};

        let b = super::BNetwork::from(Network::Testnet5);
        assert_eq!(b, super::BNetwork::Testnet4);

        let p2pkh = Address::p2pkh(PubkeyHash::from_byte_array([0x11; 20]), b);
        let p2pkh_s = p2pkh.to_string();
        assert!(
            p2pkh_s.starts_with('m') || p2pkh_s.starts_with('n'),
            "testnet5 p2pkh must use base58 version 111, got {p2pkh_s}"
        );

        let p2sh = Address::p2sh_from_hash(ScriptHash::from_byte_array([0x11; 20]), b);
        let p2sh_s = p2sh.to_string();
        assert!(
            p2sh_s.starts_with('2'),
            "testnet5 p2sh must use base58 version 196, got {p2sh_s}"
        );

        let wp = WitnessProgram::new(WitnessVersion::V0, &[0x11; 20]).expect("v0-20");
        let bech = Address::from_witness_program(wp, b);
        let bech_s = bech.to_string();
        assert!(
            bech_s.starts_with("tb1"),
            "testnet5 bech32 must use hrp tb, got {bech_s}"
        );
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn xbt_addresses_use_bnetwork_bitcoin() {
        use bitcoin::hashes::Hash;
        use bitcoin::{Address, PubkeyHash, ScriptHash, WitnessProgram, WitnessVersion};

        let b = super::BNetwork::from(Network::Xbt);
        assert_eq!(b, super::BNetwork::Bitcoin);

        let p2pkh = Address::p2pkh(PubkeyHash::from_byte_array([0x11; 20]), b);
        let p2pkh_s = p2pkh.to_string();
        assert!(
            p2pkh_s.starts_with('1'),
            "xbt p2pkh must use base58 version 0, got {p2pkh_s}"
        );

        let p2sh = Address::p2sh_from_hash(ScriptHash::from_byte_array([0x11; 20]), b);
        let p2sh_s = p2sh.to_string();
        assert!(
            p2sh_s.starts_with('3'),
            "xbt p2sh must use base58 version 5, got {p2sh_s}"
        );

        let wp = WitnessProgram::new(WitnessVersion::V0, &[0x11; 20]).expect("v0-20");
        let bech = Address::from_witness_program(wp, b);
        let bech_s = bech.to_string();
        assert!(
            bech_s.starts_with("bc1"),
            "xbt bech32 must use hrp bc, got {bech_s}"
        );

        assert_eq!(Network::Xbt.magic().to_le_bytes(), [0xf9, 0xbe, 0xb4, 0xd9]);
        assert_eq!(
            super::genesis_hash(Network::Xbt).to_string(),
            "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
        );
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn bnetwork_from_does_not_yield_testnet5() {
        use super::BNetwork;
        for b in [
            BNetwork::Bitcoin,
            BNetwork::Testnet,
            BNetwork::Testnet4,
            BNetwork::Regtest,
            BNetwork::Signet,
        ] {
            let n = Network::from(b);
            assert_ne!(n, Network::Testnet5);
            assert_ne!(n, Network::Xbt);
        }
        assert_eq!(Network::from(BNetwork::Testnet4), Network::Testnet4);
        assert_eq!(Network::from(BNetwork::Bitcoin), Network::Bitcoin);
        assert_eq!(BNetwork::from(Network::Xbt), BNetwork::Bitcoin);
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn xbt_checkpoint_961639_961640_boundary() {
        use crate::xbt_header::{
            XBT_FIRST_BLAKE2B_HASH, XBT_FIRST_BLAKE2B_HEIGHT, XBT_GENESIS, XBT_LAST_SHA256D_HASH,
            XBT_LAST_SHA256D_HEIGHT, assert_checkpoint,
        };

        assert_eq!(super::genesis_hash(Network::Xbt), *XBT_GENESIS);
        assert_eq!(
            super::xbt_post_fork_checkpoint(XBT_LAST_SHA256D_HEIGHT),
            Some(*XBT_LAST_SHA256D_HASH),
            "961639 last SHA256d checkpoint"
        );
        assert_eq!(
            super::xbt_post_fork_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT),
            Some(*XBT_FIRST_BLAKE2B_HASH),
            "961640 first BLAKE2b checkpoint"
        );
        assert!(
            assert_checkpoint(XBT_LAST_SHA256D_HEIGHT, *XBT_LAST_SHA256D_HASH).is_ok(),
            "961639 last SHA256d checkpoint"
        );
        assert!(
            assert_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT, *XBT_FIRST_BLAKE2B_HASH).is_ok(),
            "961640 first BLAKE2b checkpoint"
        );
        assert_eq!(XBT_LAST_SHA256D_HEIGHT, 961_639);
        assert_eq!(XBT_FIRST_BLAKE2B_HEIGHT, 961_640);
    }

    #[cfg(not(feature = "liquid"))]
    #[test]
    fn xbt_wrong_chain_rejected_against_post_fork_checkpoints() {
        use crate::xbt_header::{
            XBT_FIRST_BLAKE2B_HASH, XBT_FIRST_BLAKE2B_HEIGHT, XBT_GENESIS, XBT_LAST_SHA256D_HASH,
            XBT_LAST_SHA256D_HEIGHT, assert_checkpoint,
        };

        let bitcoin_genesis = super::genesis_hash(Network::Bitcoin);
        assert_eq!(bitcoin_genesis, super::genesis_hash(Network::Xbt));
        assert_eq!(
            super::xbt_post_fork_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT),
            Some(*XBT_FIRST_BLAKE2B_HASH),
            "961640 must be the first BLAKE2b checkpoint"
        );
        assert_ne!(
            super::xbt_post_fork_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT),
            Some(*XBT_LAST_SHA256D_HASH),
            "SHA256d last-block hash must not pass as 961640"
        );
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
        assert!(
            assert_checkpoint(XBT_FIRST_BLAKE2B_HEIGHT, bitcoin_genesis).is_err(),
            "Bitcoin mainnet genesis must not pass as 961640"
        );
    }
}
