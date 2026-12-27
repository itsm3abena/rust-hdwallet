use crate::hdwallet::slip44::coin_types;

use super::icryptocurrency::{
    AddressTypes, CryptocurrencyDescriptor, Info, InfoItem, InfoValue, NetworkDescriptor,
    XPrivateKeyVersions, XPublicKeyVersions,
};
use super::NetworkName;

pub struct Mainnet;

impl Mainnet {
    pub const NAME: &'static str = "mainnet";
    /// SS58 address format.
    pub const PUBLIC_KEY_ADDRESS_PREFIX: u32 = 0;
    pub const XPRIVATE_KEY_VERSIONS: XPrivateKeyVersions = &[("P2PKH", 0x0488ade4)];
    pub const XPUBLIC_KEY_VERSIONS: XPublicKeyVersions = &[("P2PKH", 0x0488b21e)];
}

pub static MAINNET: NetworkDescriptor = NetworkDescriptor {
    name: Mainnet::NAME,
    public_key_address_prefix: Some(Mainnet::PUBLIC_KEY_ADDRESS_PREFIX),
    script_address_prefix: None,
    hrp: None,
    witness_versions: None,
    xprivate_key_versions: Some(Mainnet::XPRIVATE_KEY_VERSIONS),
    xpublic_key_versions: Some(Mainnet::XPUBLIC_KEY_VERSIONS),
    message_prefix: None,
    wif_prefix: None,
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

pub static ADDRESS_TYPE_LABELS: AddressTypes = &[("POLKADOT", "Polkadot")];

pub struct Polkadot {
    pub network: NetworkName,
}

impl Polkadot {
    pub const NAME: &'static str = "Polkadot";
    pub const SYMBOL: &'static str = "DOT";
    pub const COIN_TYPE: u32 = coin_types::POLKADOT;
    pub const ECC: &'static str = "SLIP10Ed25519ECC";
    pub const SUPPORT_BIP38: bool = false;
    pub const DEFAULT_HD: &'static str = "BIP32";
    /// Path of Ed25519 wallets that use BIP39 seeds, such as Trust Wallet. It isn't applied
    /// automatically; derive it with a `Custom` derivation on the BIP32 HD.
    pub const DEFAULT_PATH: &'static str = "m/44'/354'/0'/0'/0'";
    pub const DEFAULT_ADDRESS: &'static str = "POLKADOT";
    pub const ENTROPIES: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const MNEMONICS: &'static [&'static str] = &["BIP39", "SLIP39"];
    pub const SEEDS: &'static [&'static str] = &["BIP39", "Substrate", "SLIP39"];
    /// BIP32 gives the SLIP-0010 Ed25519 keys of Trust Wallet and Ledger, Substrate the Sr25519
    /// keys of Polkadot.js, Talisman, SubWallet and `subkey`. SLIP-0010 Ed25519 only defines
    /// hardened derivation, and the change and address levels of the BIP44 HD are never hardened,
    /// so it would derive addresses no other wallet can restore.
    pub const HDS: &'static [&'static str] = &["BIP32", "Substrate"];
    pub const ADDRESSES: &'static [&'static str] = &["POLKADOT"];
    pub const SEMANTICS: &'static [&'static str] = &["p2pkh"];
    pub const DEFAULT_SEMANTIC: Option<&'static str> = Some("p2pkh");

    pub const CHECKSUM_PREFIX: &'static [u8] = b"SS58PRE";
    pub const CHECKSUM_LENGTH: usize = 2;

    pub const INFO: Info<'static> = Info(&[
        InfoItem {
            key: "SOURCE_CODE",
            value: InfoValue::Str("https://github.com/paritytech/polkadot-sdk"),
        },
        InfoItem {
            key: "WHITEPAPER",
            value: InfoValue::Str("https://polkadot.com/papers/Polkadot-whitepaper.pdf"),
        },
        InfoItem {
            key: "WEBSITES",
            value: InfoValue::List(&["https://polkadot.com"]),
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
    name: Polkadot::NAME,
    symbol: Polkadot::SYMBOL,
    info: Polkadot::INFO,
    ecc: Polkadot::ECC,
    coin_type: Polkadot::COIN_TYPE,
    support_bip38: Polkadot::SUPPORT_BIP38,
    networks: NETWORKS,
    default_network: &MAINNET,
    entropies: Polkadot::ENTROPIES,
    mnemonics: Polkadot::MNEMONICS,
    seeds: Polkadot::SEEDS,
    hds: Polkadot::HDS,
    default_hd: Polkadot::DEFAULT_HD,
    default_path: Polkadot::DEFAULT_PATH,
    addresses: Polkadot::ADDRESSES,
    default_address: Polkadot::DEFAULT_ADDRESS,
    address_types: Some(ADDRESS_TYPE_LABELS),
    default_address_type: None,
    address_prefixes: None,
    default_address_prefix: None,
    semantics: Polkadot::SEMANTICS,
    default_semantic: Polkadot::DEFAULT_SEMANTIC,
    params: None,
};
