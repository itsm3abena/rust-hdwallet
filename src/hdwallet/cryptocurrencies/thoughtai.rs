use crate::hdwallet::slip44::coin_types;

use super::icryptocurrency::{
    CryptocurrencyDescriptor, Info, InfoItem, InfoValue, NetworkDescriptor, XPrivateKeyVersions,
    XPublicKeyVersions,
};
use super::NetworkName;

pub struct Mainnet;

impl Mainnet {
    pub const NAME: &'static str = "mainnet";
    pub const PUBLIC_KEY_ADDRESS_PREFIX: u32 = 0x07;
    pub const SCRIPT_ADDRESS_PREFIX: u32 = 0x09;
    pub const WIF_PREFIX: u8 = 0x7b;
    pub const XPRIVATE_KEY_VERSIONS: XPrivateKeyVersions = &[
        ("P2PKH", 0x5aebd8c6),
        ("P2SH", 0x5aebd8c6),
    ];
    pub const XPUBLIC_KEY_VERSIONS: XPublicKeyVersions = &[
        ("P2PKH", 0xfbc6a00d),
        ("P2SH", 0xfbc6a00d),
    ];
}

pub static MAINNET: NetworkDescriptor = NetworkDescriptor {
    name: Mainnet::NAME,
    public_key_address_prefix: Some(Mainnet::PUBLIC_KEY_ADDRESS_PREFIX),
    script_address_prefix: Some(Mainnet::SCRIPT_ADDRESS_PREFIX),
    hrp: None,
    witness_versions: None,
    xprivate_key_versions: Some(Mainnet::XPRIVATE_KEY_VERSIONS),
    xpublic_key_versions: Some(Mainnet::XPUBLIC_KEY_VERSIONS),
    message_prefix: None,
    wif_prefix: Some(Mainnet::WIF_PREFIX),
    legacy_public_key_address_prefix: None,
    std_public_key_address_prefix: None,
    legacy_script_address_prefix: None,
    std_script_address_prefix: None,
    standard: None,
    integrated: None,
    sub_address: None,
    network_type: None,
    payment_address_hrp: None,
    reward_address_hrp: None,
};

pub static NETWORKS: &[(&'static str, &'static NetworkDescriptor)] = &[("MAINNET", &MAINNET)];

pub struct ThoughtAI {
    pub network: NetworkName,
}

impl ThoughtAI {
    pub const NAME: &'static str = "Thought-AI";
    pub const SYMBOL: &'static str = "THT";
    pub const COIN_TYPE: u32 = coin_types::THOUGHT_AI;
    pub const ECC: &'static str = "SLIP10Secp256k1ECC";
    pub const SUPPORT_BIP38: bool = true;
    pub const DEFAULT_HD: &'static str = "BIP44";
    pub const DEFAULT_PATH: &'static str = "m/44'/502'/0'/0/0";
    pub const DEFAULT_ADDRESS: &'static str = "P2PKH";
    pub const ENTROPIES: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const MNEMONICS: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const SEEDS: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const HDS: &'static [&'static str] = &["BIP32", "BIP44"];
    pub const ADDRESSES: &'static [&'static str] = &["P2PKH", "P2SH"];
    pub const SEMANTICS: &'static [&'static str] = &["p2pkh", "p2sh"];
    pub const DEFAULT_SEMANTIC: Option<&'static str> = Some("p2pkh");

    pub const INFO: Info<'static> = Info(&[
        InfoItem {
            key: "SOURCE_CODE",
            value: InfoValue::Str("https://github.com/thoughtnetwork"),
        },
        InfoItem {
            key: "WHITEPAPER",
            value: InfoValue::Str("https://github.com/thoughtnetwork/thought-whitepaper"),
        },
        InfoItem {
            key: "WEBSITES",
            value: InfoValue::List(&["https://thought.live"]),
        },
    ]);

    #[must_use]
    pub fn network_descriptor(&self) -> &'static NetworkDescriptor {
        match self.network {
            NetworkName::Mainnet => &MAINNET,
            NetworkName::Testnet | NetworkName::Regtest => &MAINNET,
        }
    }
}

pub static DESCRIPTOR: CryptocurrencyDescriptor = CryptocurrencyDescriptor {
    name: ThoughtAI::NAME,
    symbol: ThoughtAI::SYMBOL,
    info: ThoughtAI::INFO,
    ecc: ThoughtAI::ECC,
    coin_type: ThoughtAI::COIN_TYPE,
    support_bip38: ThoughtAI::SUPPORT_BIP38,
    networks: NETWORKS,
    default_network: &MAINNET,
    entropies: ThoughtAI::ENTROPIES,
    mnemonics: ThoughtAI::MNEMONICS,
    seeds: ThoughtAI::SEEDS,
    hds: ThoughtAI::HDS,
    default_hd: ThoughtAI::DEFAULT_HD,
    default_path: ThoughtAI::DEFAULT_PATH,
    addresses: ThoughtAI::ADDRESSES,
    default_address: ThoughtAI::DEFAULT_ADDRESS,
    address_types: None,
    default_address_type: None,
    address_prefixes: None,
    default_address_prefix: None,
    semantics: ThoughtAI::SEMANTICS,
    default_semantic: ThoughtAI::DEFAULT_SEMANTIC,
    params: None,
};
