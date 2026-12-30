#[cfg(feature = "liquid")]
use elements::address as elements_address;

use crate::chain::{Network, Script, TxIn, TxOut, script};
use script::Instruction::PushBytes;

pub struct InnerScripts {
    pub redeem_script: Option<Script>,
    pub witness_script: Option<Script>,
}

pub trait IsProvablyUnspendable {
    fn is_provably_unspendable_(&self) -> bool;
}

#[cfg(not(feature = "liquid"))]
impl IsProvablyUnspendable for bitcoin::Script {
    // is_provably_unspendable() is deprecated in rust-bitcoin
    // so we re-implement it here. Copy pasted.
    fn is_provably_unspendable_(&self) -> bool {
        use bitcoin::blockdata::opcodes::{
            Class::{IllegalOp, ReturnOp},
            ClassifyContext, Opcode,
        };

        match self.as_bytes().first() {
            Some(b) => {
                let first = Opcode::from(*b);
                let class = first.classify(ClassifyContext::Legacy);

                class == ReturnOp || class == IllegalOp
            }
            None => false,
        }
    }
}

#[cfg(feature = "liquid")]
impl IsProvablyUnspendable for elements::Script {
    #[inline(always)]
    fn is_provably_unspendable_(&self) -> bool {
        // Not deprecated yet
        self.is_provably_unspendable()
    }
}

// Extension trait for segwit script detection that works across bitcoin and elements
pub trait SegwitDetection {
    fn segwit_is_p2wpkh(&self) -> bool;
    fn segwit_is_p2wsh(&self) -> bool;
    fn segwit_is_p2tr(&self) -> bool;
}

#[cfg(not(feature = "liquid"))]
impl SegwitDetection for bitcoin::Script {
    fn segwit_is_p2wpkh(&self) -> bool {
        self.is_p2wpkh()
    }
    fn segwit_is_p2wsh(&self) -> bool {
        self.is_p2wsh()
    }
    fn segwit_is_p2tr(&self) -> bool {
        self.is_p2tr()
    }
}

#[cfg(not(feature = "liquid"))]
impl SegwitDetection for bitcoin::ScriptBuf {
    fn segwit_is_p2wpkh(&self) -> bool {
        self.is_p2wpkh()
    }
    fn segwit_is_p2wsh(&self) -> bool {
        self.is_p2wsh()
    }
    fn segwit_is_p2tr(&self) -> bool {
        self.is_p2tr()
    }
}

#[cfg(feature = "liquid")]
impl SegwitDetection for elements::Script {
    fn segwit_is_p2wpkh(&self) -> bool {
        self.is_v0_p2wpkh()
    }
    fn segwit_is_p2wsh(&self) -> bool {
        self.is_v0_p2wsh()
    }
    fn segwit_is_p2tr(&self) -> bool {
        self.is_v1_p2tr()
    }
}

pub trait ScriptToAsm: std::fmt::Debug {
    fn to_asm(&self) -> String {
        let asm = format!("{:?}", self);
        asm[7..asm.len() - 1].to_string()
    }
}
impl ScriptToAsm for bitcoin::Script {}
impl ScriptToAsm for bitcoin::ScriptBuf {}
#[cfg(feature = "liquid")]
impl ScriptToAsm for elements::Script {}

pub trait ScriptToAddr {
    fn to_address_str(&self, network: Network) -> Option<String>;
}

/// Address encoding network. Testnet5 uses the same params as
/// `BNetwork::Testnet4` (Bech32 `tb`, Base58 pubkey 111 / script 196).
/// Xbt uses Bitcoin mainnet params.
#[cfg(not(feature = "liquid"))]
fn bitcoin_address_network(network: Network) -> bitcoin::Network {
    match network {
        Network::Bitcoin | Network::Xbt => bitcoin::Network::Bitcoin,
        Network::Testnet => bitcoin::Network::Testnet,
        Network::Testnet4 | Network::Testnet5 => bitcoin::Network::Testnet4,
        Network::Regtest => bitcoin::Network::Regtest,
        Network::Signet => bitcoin::Network::Signet,
    }
}

#[cfg(not(feature = "liquid"))]
impl ScriptToAddr for bitcoin::Script {
    fn to_address_str(&self, network: Network) -> Option<String> {
        bitcoin::Address::from_script(self, bitcoin_address_network(network))
            .ok()
            .map(|s| s.to_string())
    }
}
#[cfg(feature = "liquid")]
impl ScriptToAddr for elements::Script {
    fn to_address_str(&self, network: Network) -> Option<String> {
        elements_address::Address::from_script(self, None, network.address_params())
            .map(|a| a.to_string())
    }
}

// Returns the witnessScript in the case of p2wsh, or the redeemScript in the case of p2sh.
pub fn get_innerscripts(txin: &TxIn, prevout: &TxOut) -> InnerScripts {
    // Wrapped redeemScript for P2SH spends
    let redeem_script = if prevout.script_pubkey.is_p2sh() {
        if let Some(Ok(PushBytes(redeemscript))) = txin.script_sig.instructions().last() {
            #[cfg(not(feature = "liquid"))]
            let bytes = redeemscript.as_bytes().to_vec();
            #[cfg(feature = "liquid")]
            let bytes = redeemscript.to_vec();
            Some(Script::from(bytes))
        } else {
            None
        }
    } else {
        None
    };

    // Wrapped witnessScript for P2WSH or P2SH-P2WSH spends
    let witness_script = if prevout.script_pubkey.segwit_is_p2wsh()
        || prevout.script_pubkey.segwit_is_p2tr()
        || redeem_script.as_ref().is_some_and(|s| s.segwit_is_p2wsh())
    {
        let witness = &txin.witness;
        #[cfg(feature = "liquid")]
        let witness = &witness.script_witness;

        // rust-bitcoin and rust-elements 0.27 both yield witness items as byte slices.
        let wit_to_vec = |item: &[u8]| -> Vec<u8> { item.to_vec() };

        let inner_script_slice = if prevout.script_pubkey.segwit_is_p2tr() {
            // Witness stack is potentially very large
            // so we avoid to_vec() or iter().collect() for performance
            let w_len = witness.len();
            witness
                .last()
                // Get the position of the script spend script (if it exists)
                .map(|last_elem| {
                    // From BIP341:
                    // If there are at least two witness elements, and the first byte of
                    // the last element is 0x50, this last element is called annex a
                    // and is removed from the witness stack.
                    if w_len >= 2 && last_elem.first().filter(|&&v| v == 0x50).is_some() {
                        // account for the extra item removed from the end
                        3
                    } else {
                        // otherwise script is 2nd from last
                        2
                    }
                })
                // Convert to None if not script spend
                // Note: Option doesn't have filter_map() method
                .filter(|&script_pos_from_last| w_len >= script_pos_from_last)
                .and_then(|script_pos_from_last| {
                    // Can't use second_to_last() since it might be 3rd to last
                    #[allow(clippy::iter_nth)]
                    witness.iter().nth(w_len - script_pos_from_last)
                })
        } else {
            witness.last()
        };

        inner_script_slice.map(wit_to_vec).map(Script::from)
    } else {
        None
    };

    InnerScripts {
        redeem_script,
        witness_script,
    }
}

#[cfg(all(test, not(feature = "liquid")))]
mod tests {
    use super::ScriptToAddr;
    use crate::chain::{Network, Script};

    fn p2wpkh() -> Script {
        Script::from(
            hex::decode("0014751e76e8199196d454941c45d1b3a323f1433bd6").expect("p2wpkh hex"),
        )
    }

    fn p2pkh() -> Script {
        Script::from(
            hex::decode("76a91462e907b15cbf27d5425399ebf6f0fb50ebb88f1888ac").expect("p2pkh hex"),
        )
    }

    fn p2sh() -> Script {
        Script::from(
            hex::decode("a91462e907b15cbf27d5425399ebf6f0fb50ebb88f1887").expect("p2sh hex"),
        )
    }

    /// Named contract: testnet5 uses the same address params as testnet4 /
    /// `BNetwork::Testnet4` (Bech32 `tb`, Base58 pubkey 111 / script 196).
    #[test]
    fn testnet5_to_address_str_matches_testnet4_tb_and_base58_111_196() {
        assert_eq!(
            super::bitcoin_address_network(Network::Testnet5),
            bitcoin::Network::Testnet4
        );
        assert_eq!(
            bitcoin::Network::from(Network::Testnet5),
            bitcoin::Network::Testnet4
        );
        let tb_t4 = p2wpkh().to_address_str(Network::Testnet4).expect("t4 tb");
        let tb_t5 = p2wpkh().to_address_str(Network::Testnet5).expect("t5 tb");
        assert_eq!(tb_t4, tb_t5);
        assert_eq!(tb_t5, "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx");

        let pkh_t4 = p2pkh().to_address_str(Network::Testnet4).expect("t4 p2pkh");
        let pkh_t5 = p2pkh().to_address_str(Network::Testnet5).expect("t5 p2pkh");
        assert_eq!(pkh_t4, pkh_t5);
        let pkh_payload = bitcoin::base58::decode_check(&pkh_t5).expect("p2pkh base58");
        assert_eq!(pkh_payload[0], 111, "testnet5 p2pkh version is 111");

        let sh_t4 = p2sh().to_address_str(Network::Testnet4).expect("t4 p2sh");
        let sh_t5 = p2sh().to_address_str(Network::Testnet5).expect("t5 p2sh");
        assert_eq!(sh_t4, sh_t5);
        let sh_payload = bitcoin::base58::decode_check(&sh_t5).expect("p2sh base58");
        assert_eq!(sh_payload[0], 196, "testnet5 p2sh version is 196");
    }

    /// Named contract: xbt addresses use bitcoin mainnet params
    /// (`Xbt` -> `BNetwork::Bitcoin`, `bc` / 0 / 5).
    #[test]
    fn xbt_to_address_str_matches_bitcoin() {
        assert_eq!(
            super::bitcoin_address_network(Network::Xbt),
            bitcoin::Network::Bitcoin
        );
        assert_eq!(
            bitcoin::Network::from(Network::Xbt),
            bitcoin::Network::Bitcoin
        );
        let bc_main = p2wpkh().to_address_str(Network::Bitcoin).expect("main bc");
        let bc_xbt = p2wpkh().to_address_str(Network::Xbt).expect("xbt bc");
        assert_eq!(bc_main, bc_xbt);
        assert_eq!(bc_xbt, "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");

        let pkh = p2pkh().to_address_str(Network::Xbt).expect("xbt p2pkh");
        let pkh_payload = bitcoin::base58::decode_check(&pkh).expect("p2pkh base58");
        assert_eq!(pkh_payload[0], 0, "xbt p2pkh version is 0");

        let sh = p2sh().to_address_str(Network::Xbt).expect("xbt p2sh");
        let sh_payload = bitcoin::base58::decode_check(&sh).expect("p2sh base58");
        assert_eq!(sh_payload[0], 5, "xbt p2sh version is 5");
    }
}
