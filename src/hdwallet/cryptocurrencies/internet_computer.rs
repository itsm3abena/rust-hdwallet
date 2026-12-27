use crate::hdwallet::slip44::coin_types;

use super::icryptocurrency::{
    AddressTypes, CryptocurrencyDescriptor, Info, InfoItem, InfoValue, NetworkDescriptor,
    XPrivateKeyVersions, XPublicKeyVersions,
};
use super::NetworkName;

pub struct Mainnet;

impl Mainnet {
    pub const NAME: &'static str = "mainnet";
    pub const WIF_PREFIX: u8 = 0x80;
    pub const XPRIVATE_KEY_VERSIONS: XPrivateKeyVersions = &[("P2PKH", 0x0488ade4)];
    pub const XPUBLIC_KEY_VERSIONS: XPublicKeyVersions = &[("P2PKH", 0x0488b21e)];
}

pub static MAINNET: NetworkDescriptor = NetworkDescriptor {
    name: Mainnet::NAME,
    public_key_address_prefix: None,
    script_address_prefix: None,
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

/// The account identifier is what Trust Wallet and exchanges show, the principal is what the NNS
/// dapp shows; both are made from the same public key.
pub static ADDRESS_TYPES: AddressTypes = &[
    ("ACCOUNT_ID", InternetComputer::ACCOUNT_ID),
    ("PRINCIPAL", InternetComputer::PRINCIPAL),
];

pub struct InternetComputer {
    pub network: NetworkName,
}

impl InternetComputer {
    pub const NAME: &'static str = "Internet-Computer";
    pub const SYMBOL: &'static str = "ICP";
    pub const COIN_TYPE: u32 = coin_types::INTERNET_COMPUTER;
    pub const ECC: &'static str = "SLIP10Secp256k1ECC";
    pub const SUPPORT_BIP38: bool = false;
    pub const DEFAULT_HD: &'static str = "BIP44";
    pub const DEFAULT_PATH: &'static str = "m/44'/223'/0'/0/0";
    pub const DEFAULT_ADDRESS: &'static str = "INTERNET_COMPUTER";
    pub const ENTROPIES: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const MNEMONICS: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const SEEDS: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const HDS: &'static [&'static str] = &["BIP32", "BIP44"];
    pub const ADDRESSES: &'static [&'static str] = &["INTERNET_COMPUTER"];
    pub const SEMANTICS: &'static [&'static str] = &["p2pkh"];
    pub const DEFAULT_SEMANTIC: Option<&'static str> = Some("p2pkh");

    pub const ACCOUNT_ID: &'static str = "account-id";
    pub const PRINCIPAL: &'static str = "principal";

    /// DER prefix of a secp256k1 SubjectPublicKeyInfo, followed by the 65-byte uncompressed
    /// public key.
    pub const DER_PUBLIC_KEY_PREFIX: &'static [u8] = &[
        0x30, 0x56, 0x30, 0x10, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x05,
        0x2b, 0x81, 0x04, 0x00, 0x0a, 0x03, 0x42, 0x00,
    ];
    pub const SELF_AUTHENTICATING_TAG: u8 = 0x02;
    pub const ACCOUNT_ID_DOMAIN_SEPARATOR: &'static [u8] = b"\x0aaccount-id";

    pub const INFO: Info<'static> = Info(&[
        InfoItem {
            key: "SOURCE_CODE",
            value: InfoValue::Str("https://github.com/dfinity/ic"),
        },
        InfoItem {
            key: "WHITEPAPER",
            value: InfoValue::Str("https://internetcomputer.org/whitepaper.pdf"),
        },
        InfoItem {
            key: "WEBSITES",
            value: InfoValue::List(&["https://internetcomputer.org"]),
        },
    ]);

    #[must_use]
    pub fn network_descriptor(&self) -> &'static NetworkDescriptor {
        match self.network {
            NetworkName::Mainnet | NetworkName::Testnet | NetworkName::Regtest => &MAINNET,
        }
    }
}

pub static DESCRIPTOR: CryptocurrencyDescriptor = CryptocurrencyDescriptor {
    name: InternetComputer::NAME,
    symbol: InternetComputer::SYMBOL,
    info: InternetComputer::INFO,
    ecc: InternetComputer::ECC,
    coin_type: InternetComputer::COIN_TYPE,
    support_bip38: InternetComputer::SUPPORT_BIP38,
    networks: NETWORKS,
    default_network: &MAINNET,
    entropies: InternetComputer::ENTROPIES,
    mnemonics: InternetComputer::MNEMONICS,
    seeds: InternetComputer::SEEDS,
    hds: InternetComputer::HDS,
    default_hd: InternetComputer::DEFAULT_HD,
    default_path: InternetComputer::DEFAULT_PATH,
    addresses: InternetComputer::ADDRESSES,
    default_address: InternetComputer::DEFAULT_ADDRESS,
    address_types: Some(ADDRESS_TYPES),
    default_address_type: Some("ACCOUNT_ID"),
    address_prefixes: None,
    default_address_prefix: None,
    semantics: InternetComputer::SEMANTICS,
    default_semantic: InternetComputer::DEFAULT_SEMANTIC,
    params: None,
};
