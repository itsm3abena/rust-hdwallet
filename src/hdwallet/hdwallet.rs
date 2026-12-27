use std::collections::HashSet;

use bitcoin::Network;
use serde_json::{json, Map, Value};

use crate::hdwallet::addresses::iaddress::{EncodeKwargs, EncodePublicKey};
use crate::hdwallet::addresses::{Addresses, PolkadotAddress};
use crate::hdwallet::consts::PublicKeyTypes;
use crate::hdwallet::cryptocurrencies::bitcoin_cash::{BitcoinCash, Mainnet as BitcoinCashMainnet};
use crate::hdwallet::cryptocurrencies::icryptocurrency::CryptocurrencyDescriptor;
use crate::hdwallet::cryptocurrencies::{get_cryptocurrency, resolve_network};
use crate::hdwallet::derivations::{
    Bip44Derivation, Bip49Derivation, Bip84Derivation, Bip86Derivation, Cip1852Derivation,
    ChangeInput, ChangeValue, CustomDerivation, Derivations, EccInput, ElectrumDerivation,
    HdwDerivation, IDerivation, IndexInput, LnurlAuthDerivation, MoneroDerivation, RoleInput,
    SubstrateDerivation,
};
use crate::hdwallet::entropies::{ElectrumV2Entropy, Entropies, IEntropy};
use crate::hdwallet::exceptions::Error;
use crate::hdwallet::extended_keys::deserialize_extended;
use crate::hdwallet::hds::bip32::Bip32Hd;
use crate::hdwallet::hds::algorand::AlgorandHd;
use crate::hdwallet::hds::cardano::CardanoHd;
use crate::hdwallet::hds::electrum::{ElectrumV1Hd, ElectrumV2Hd};
use crate::hdwallet::hds::ihd::Ihd;
use crate::hdwallet::hds::monero::MoneroHd;
use crate::hdwallet::hds::slip10::Slip10Hd;
use crate::hdwallet::hds::substrate::{SubstrateHd, ECC_NAME as SR25519};
use crate::hdwallet::hds::Hds;
use crate::hdwallet::mnemonics::{
    AlgorandMnemonic, BIP39Mnemonic, ElectrumV1Mnemonic, ElectrumV2Mnemonic, IMnemonic,
    Mnemonics, MoneroMnemonic, SLIP39Mnemonic, SLIP39Options,
};
use crate::hdwallet::seeds::{ElectrumV2Seed, Seeds};

pub struct HDWallet {
    cryptocurrency: &'static CryptocurrencyDescriptor,
    network: &'static crate::hdwallet::cryptocurrencies::icryptocurrency::NetworkDescriptor,
    hd: String,
    semantic: Option<String>,
    language: String,
    passphrase: Option<String>,
    public_key_type: String,
    cardano_type: String,
    address_type: Option<String>,
    mode: String,
    mnemonic_type: String,
    checksum: bool,
    legacy: bool,
    payment_id: Option<String>,
    staking_public_key: Option<String>,

    entropy: Option<String>,
    strength: Option<usize>,
    mnemonic: Option<String>,
    seed_hex: Option<String>,

    strict: bool,
    encoded: bool,

    derivation: Option<Box<dyn IDerivation>>,
    derivation_name: Option<String>,
    backend: Option<HdBackend>,
}

/// The BIP32-family operations, whatever the curve.
type DynBip32Hd = dyn Ihd + Send + Sync;

enum HdBackend {
    /// [`Bip32Hd`] on Secp256k1, [`Slip10Hd`] on any other curve.
    Bip32(Box<DynBip32Hd>),
    ElectrumV1(ElectrumV1Hd),
    ElectrumV2(ElectrumV2Hd),
    Cardano(CardanoHd),
    Algorand(AlgorandHd),
    Monero(MoneroHd),
    /// Sr25519 keys with Substrate junction derivation.
    Substrate(SubstrateHd),
}

pub struct HDWalletConfig {
    pub symbol: String,
    pub hd: String,
    pub network: String,
    pub language: String,
    pub passphrase: Option<String>,
    pub public_key_type: String,
    pub cardano_type: String,
    pub address_type: Option<String>,
    pub mode: String,
    pub mnemonic_type: String,
    pub checksum: bool,
    pub payment_id: Option<String>,
    pub staking_public_key: Option<String>,
    pub semantic: Option<String>,
    pub strict: bool,
    pub encoded: bool,
}

impl HDWallet {
    pub fn new(config: HDWalletConfig) -> Result<Self, Error> {
        let cryptocurrency = get_cryptocurrency(&config.symbol)?;
        if !Hds::is_hd(&config.hd) {
            return Err(Error::new(
                "Wrong HD name",
                None,
                Some(&Hds::names().join(", ")),
                Some(&config.hd),
            ));
        }
        if !cryptocurrency
            .hds
            .iter()
            .any(|hd| hd_name_matches(hd, &config.hd))
        {
            return Err(Error::new(
                &format!(
                    "{} HD not implemented on {} cryptocurrency",
                    config.hd, cryptocurrency.name
                ),
                None,
                None,
                Some(&config.hd),
            ));
        }

        let network = resolve_network(cryptocurrency, &config.network)?;
        let semantic = resolve_semantic(
            &config.hd,
            config.semantic.as_deref(),
            cryptocurrency,
        );

        Ok(Self {
            cryptocurrency,
            network,
            hd: config.hd,
            semantic,
            language: config.language,
            passphrase: config.passphrase,
            public_key_type: config.public_key_type,
            cardano_type: config.cardano_type,
            address_type: config.address_type,
            mode: config.mode,
            mnemonic_type: config.mnemonic_type,
            checksum: config.checksum,
            legacy: false,
            payment_id: config.payment_id,
            staking_public_key: config.staking_public_key,
            entropy: None,
            strength: None,
            mnemonic: None,
            seed_hex: None,
            strict: config.strict,
            encoded: config.encoded,
            derivation: None,
            derivation_name: None,
            backend: None,
        })
    }

    /// Selects the Electrum-V2 normalization of rust-hdwallet v0.1.3 and earlier.
    ///
    /// It has to be set before the wallet is loaded from an entropy or a mnemonic.
    pub fn set_legacy(&mut self, legacy: bool) {
        self.legacy = legacy;
    }

    pub fn legacy(&self) -> bool {
        self.legacy
    }

    pub fn from_entropy(&mut self, entropy: &str, client: &str) -> Result<(), Error> {
        if !Entropies::is_entropy(client) {
            return Err(Error::new(
                "Wrong entropy client",
                None,
                Some(&Entropies::names().join(", ")),
                Some(client),
            ));
        }
        if !self
            .cryptocurrency
            .entropies
            .iter()
            .any(|name| client_name_matches(name, client))
        {
            return Err(Error::new(
                &format!("Invalid entropy class for {} cryptocurrency", self.cryptocurrency.name),
                None,
                None,
                None,
            ));
        }

        let entropy_bytes = hex::decode(entropy.trim()).map_err(|error| {
            Error::new("Invalid entropy hex", Some(&error.to_string()), None, None)
        })?;
        let mnemonic = match client {
            "Electrum-V2" => ElectrumV2Mnemonic::from_entropy_with_legacy(
                &hex::encode(&entropy_bytes),
                &self.language,
                &self.mnemonic_type,
                u128::MAX,
                self.legacy,
            )
            .map(|m| m.mnemonic())
            .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Monero" => MoneroMnemonic::from_entropy_with_checksum(
                &entropy_bytes,
                &self.language,
                self.checksum,
            )
            .map(|m| m.mnemonic())
            .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "BIP39" => BIP39Mnemonic::from_entropy(&entropy_bytes, &self.language)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Electrum-V1" => ElectrumV1Mnemonic::from_entropy(&entropy_bytes, &self.language)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Algorand" => AlgorandMnemonic::from_entropy(&entropy_bytes, &self.language)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            // A single share, from_mnemonic decrypts it with the same passphrase
            "SLIP39" => SLIP39Mnemonic::from_entropy_with_options(
                &entropy_bytes,
                &SLIP39Options {
                    passphrase: self.passphrase.clone().unwrap_or_default(),
                    ..Default::default()
                },
            )?,
            other => {
                return Err(Error::new(
                    "Wrong entropy client",
                    None,
                    Some(&Entropies::names().join(", ")),
                    Some(other),
                ));
            }
        };

        self.from_mnemonic(&mnemonic, client)
    }

    pub fn from_mnemonic(&mut self, mnemonic: &str, client: &str) -> Result<(), Error> {
        if !Mnemonics::is_mnemonic(client) {
            return Err(Error::new(
                "Wrong mnemonic client",
                None,
                Some(&Mnemonics::names().join(", ")),
                Some(client),
            ));
        }
        if !self
            .cryptocurrency
            .mnemonics
            .iter()
            .any(|name| client_name_matches(name, client))
        {
            return Err(Error::new(
                &format!("Invalid mnemonic class for {} cryptocurrency", self.cryptocurrency.name),
                None,
                None,
                None,
            ));
        }

        let words: Vec<String> = mnemonic.split_whitespace().map(str::to_string).collect();
        let entropy_bytes = match client {
            "BIP39" => BIP39Mnemonic::decode(&words)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Electrum-V2" => ElectrumV2Mnemonic::decode_phrase_with_legacy(
                mnemonic,
                &self.mnemonic_type,
                self.legacy,
            )
            .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Monero" => MoneroMnemonic::decode(&words)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Electrum-V1" => ElectrumV1Mnemonic::decode(&words)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "Algorand" => AlgorandMnemonic::decode(&words)
                .map_err(|error| Error::new(&error.to_string(), None, None, None))?,
            "SLIP39" => SLIP39Mnemonic::decode_with_passphrase(
                mnemonic,
                self.passphrase.as_deref().unwrap_or_default(),
            )?,
            other => {
                return Err(Error::new(
                    "Wrong mnemonic client",
                    None,
                    Some(&Mnemonics::names().join(", ")),
                    Some(other),
                ));
            }
        };

        let seed_client = match self.hd.as_str() {
            "Cardano" => "Cardano",
            "Electrum-V1" | "Electrum-V2" | "Substrate" => self.hd.as_str(),
            _ => client,
        };
        let seed_hex = if seed_client == "Electrum-V2" {
            ElectrumV2Seed::from_mnemonic_phrase_with_legacy(
                mnemonic,
                self.passphrase.as_deref(),
                &self.mnemonic_type,
                self.legacy,
            )
        } else {
            Seeds::seed_from_mnemonic(
                seed_client,
                mnemonic,
                self.passphrase.as_deref(),
                &self.cardano_type,
                &self.mnemonic_type,
            )
        }
        .map_err(|error| Error::new(&error.to_string(), None, None, None))?;

        self.from_seed_hex(&seed_hex)?;
        self.entropy = Some(hex::encode(&entropy_bytes));
        self.strength = Some(if client == "Electrum-V2" {
            IEntropy::strength_bits_from_hex(&ElectrumV2Entropy, &hex::encode(&entropy_bytes))
                .unwrap_or(entropy_bytes.len() * 8)
        } else {
            entropy_bytes.len() * 8
        });
        self.mnemonic = Some(if client == "SLIP39" {
            SLIP39Mnemonic::normalize(mnemonic).join("\n")
        } else {
            mnemonic.to_string()
        });
        Ok(())
    }

    /// Loads a new master key source and forgets everything known about the previous one.
    fn set_backend(&mut self, backend: HdBackend) {
        self.entropy = None;
        self.strength = None;
        self.mnemonic = None;
        self.seed_hex = None;
        self.derivation = None;
        self.derivation_name = None;
        self.backend = Some(backend);
    }

    pub fn from_seed_hex(&mut self, seed_hex: &str) -> Result<(), Error> {
        let seed_bytes = hex::decode(seed_hex.trim()).map_err(|error| {
            Error::new("Invalid seed hex", Some(&error.to_string()), None, None)
        })?;

        let backend = self.backend_from_seed(&seed_bytes)?;
        self.set_backend(backend);
        self.seed_hex = Some(seed_hex.to_string());
        if self.cryptocurrency.name == "Ton" {
            let derivation = CustomDerivation::new(Some(self.cryptocurrency.default_path), None)
                .map_err(map_derivation_error)?;
            return self.from_derivation("Custom", Box::new(derivation));
        }
        Ok(())
    }

    pub fn from_xprivate_key(
        &mut self,
        xprivate_key: &str,
        encoded: bool,
        strict: bool,
    ) -> Result<(), Error> {
        if matches!(self.hd.as_str(), "Electrum-V1" | "Monero" | "Substrate") {
            return Err(Error::new(
                &format!("Conversion from xprivate key is not implemented for the {} HD type", self.hd),
                None,
                None,
                None,
            ));
        }
        check_extended_key(
            self.cryptocurrency,
            self.network.xprivate_key_versions,
            xprivate_key,
            encoded,
            "private",
        )?;
        self.strict = strict;
        self.encoded = encoded;
        match self.hd.as_str() {
            "Cardano" => {
                let mut hd = CardanoHd::new(&self.cardano_type, self.network.name)?;
                self.configure_cardano_hd(&mut hd)?;
                hd.from_xprivate_key(xprivate_key, encoded, strict)?;
                self.set_backend(HdBackend::Cardano(hd));
                Ok(())
            }
            "Algorand" => {
                let mut hd = AlgorandHd::from_seed_bytes(&[0u8; 32])?;
                hd.from_xprivate_key(xprivate_key, encoded, strict)?;
                self.set_backend(HdBackend::Algorand(hd));
                Ok(())
            }
            _ => {
                let mut bip32 = self.new_bip32_backend(strict)?;
                bip32.from_xprivate_key(xprivate_key, encoded, strict)?;
                self.set_backend(HdBackend::Bip32(bip32));
                Ok(())
            }
        }
    }

    pub fn from_xpublic_key(
        &mut self,
        xpublic_key: &str,
        encoded: bool,
        strict: bool,
    ) -> Result<(), Error> {
        if matches!(self.hd.as_str(), "Electrum-V1" | "Monero" | "Substrate") {
            return Err(Error::new(
                &format!("Conversion from xpublic key is not implemented for the {} HD type", self.hd),
                None,
                None,
                None,
            ));
        }
        if self.hd.as_str() == "Cardano" && self.cardano_type == "byron-legacy" {
            return Err(Error::new(
                &format!(
                    "Conversion from xpublic key is not implemented for the {} HD {} type",
                    self.hd, self.cardano_type
                ),
                None,
                None,
                None,
            ));
        }
        check_extended_key(
            self.cryptocurrency,
            self.network.xpublic_key_versions,
            xpublic_key,
            encoded,
            "public",
        )?;
        self.strict = strict;
        self.encoded = encoded;
        match self.hd.as_str() {
            "Cardano" => {
                let mut hd = CardanoHd::new(&self.cardano_type, self.network.name)?;
                self.configure_cardano_hd(&mut hd)?;
                hd.from_xpublic_key(xpublic_key, encoded, strict)?;
                self.set_backend(HdBackend::Cardano(hd));
                Ok(())
            }
            "Algorand" => {
                let mut hd = AlgorandHd::from_seed_bytes(&[0u8; 32])?;
                hd.from_xpublic_key(xpublic_key, encoded, strict)?;
                self.set_backend(HdBackend::Algorand(hd));
                Ok(())
            }
            hd if self.uses_bip32_hd() || hd == "Electrum-V2" => {
                let mut bip32 = self.new_bip32_backend(strict)?;
                bip32.from_xpublic_key(xpublic_key, encoded, strict)?;
                self.set_backend(HdBackend::Bip32(bip32));
                Ok(())
            }
            other => Err(Error::new(
                &format!("Conversion from xpublic key is not implemented for the {other} HD type"),
                None,
                None,
                None,
            )),
        }
    }

    pub fn from_private_key(&mut self, private_key: &str) -> Result<(), Error> {
        match self.hd.as_str() {
            "Electrum-V1" => {
                let mut hd = ElectrumV1Hd::new(&self.public_key_type, self.network.wif_prefix)?;
                hd.from_private_key(private_key)?;
                self.set_backend(HdBackend::ElectrumV1(hd));
                Ok(())
            }
            "Monero" => {
                let mut hd = MoneroHd::new(self.network.name)?;
                hd.from_private_key(private_key)?;
                self.set_backend(HdBackend::Monero(hd));
                Ok(())
            }
            "Cardano" => {
                let mut hd = CardanoHd::new(&self.cardano_type, self.network.name)?;
                self.configure_cardano_hd(&mut hd)?;
                hd.from_private_key_hex(private_key)?;
                self.set_backend(HdBackend::Cardano(hd));
                Ok(())
            }
            "Algorand" => {
                let mut hd = AlgorandHd::from_seed_bytes(&[0u8; 32])?;
                hd.from_private_key_hex(private_key)?;
                self.set_backend(HdBackend::Algorand(hd));
                Ok(())
            }
            "Substrate" => {
                self.set_backend(HdBackend::Substrate(SubstrateHd::from_private_key_hex(
                    private_key,
                )?));
                Ok(())
            }
            hd if self.uses_bip32_hd() || hd == "Electrum-V2" => {
                let mut bip32 = self.new_bip32_backend(self.strict)?;
                bip32.from_private_key(private_key)?;
                self.set_backend(HdBackend::Bip32(bip32));
                Ok(())
            }
            other => Err(Error::new(
                &format!("Conversion from private key is not implemented for the {other} HD type"),
                None,
                None,
                None,
            )),
        }
    }

    pub fn from_wif(&mut self, wif: &str) -> Result<(), Error> {
        match self.hd.as_str() {
            "Electrum-V1" => {
                let mut hd = ElectrumV1Hd::new(&self.public_key_type, self.network.wif_prefix)?;
                hd.from_wif(wif)?;
                self.set_backend(HdBackend::ElectrumV1(hd));
                Ok(())
            }
            other if self.uses_bip32_hd() || other == "Electrum-V2" => {
                let mut bip32 = self.new_bip32_backend(self.strict)?;
                bip32.from_wif(wif)?;
                self.set_backend(HdBackend::Bip32(bip32));
                Ok(())
            }
            other => Err(Error::new(
                &format!("Conversion from WIF is not implemented for the {other} HD type"),
                None,
                None,
                None,
            )),
        }
    }

    pub fn from_public_key(&mut self, public_key: &str) -> Result<(), Error> {
        match self.hd.as_str() {
            "Electrum-V1" => {
                let mut hd = ElectrumV1Hd::new(&self.public_key_type, self.network.wif_prefix)?;
                hd.from_public_key_hex(public_key)?;
                self.set_backend(HdBackend::ElectrumV1(hd));
                Ok(())
            }
            "Cardano" => {
                let mut hd = CardanoHd::new(&self.cardano_type, self.network.name)?;
                self.configure_cardano_hd(&mut hd)?;
                hd.from_public_key_hex(public_key)?;
                self.set_backend(HdBackend::Cardano(hd));
                Ok(())
            }
            "Substrate" => {
                self.set_backend(HdBackend::Substrate(SubstrateHd::from_public_key_hex(
                    public_key,
                )?));
                Ok(())
            }
            hd if self.uses_bip32_hd() || hd == "Electrum-V2" => {
                let mut bip32 = self.new_bip32_backend(self.strict)?;
                bip32.from_public_key(public_key)?;
                self.set_backend(HdBackend::Bip32(bip32));
                Ok(())
            }
            other => Err(Error::new(
                &format!("Conversion from public key is not implemented for the {other} HD type"),
                None,
                None,
                None,
            )),
        }
    }

    pub fn from_spend_private_key(&mut self, spend_private_key: &str) -> Result<(), Error> {
        match self.hd.as_str() {
            "Monero" => {
                let mut hd = MoneroHd::new(self.network.name)?;
                hd.from_spend_private_key(spend_private_key)?;
                self.set_backend(HdBackend::Monero(hd));
                Ok(())
            }
            other => Err(Error::new(
                &format!(
                    "Conversion from spend private key is not implemented for the {other} HD type"
                ),
                None,
                None,
                None,
            )),
        }
    }

    pub fn from_watch_only(
        &mut self,
        view_private_key: &str,
        spend_public_key: &str,
    ) -> Result<(), Error> {
        match self.hd.as_str() {
            "Monero" => {
                let mut hd = MoneroHd::new(self.network.name)?;
                hd.from_watch_only(view_private_key, spend_public_key)?;
                self.set_backend(HdBackend::Monero(hd));
                Ok(())
            }
            other => Err(Error::new(
                &format!("Conversion from watch-only keys is not implemented for the {other} HD type"),
                None,
                None,
                None,
            )),
        }
    }

    pub fn from_derivation(
        &mut self,
        derivation_name: &str,
        derivation: Box<dyn IDerivation>,
    ) -> Result<(), Error> {
        self.check_derivation(derivation_name, derivation.as_ref())?;
        self.derivation_name = Some(derivation_name.to_string());
        self.derivation = Some(derivation);
        self.apply_derivation()?;
        Ok(())
    }

    pub fn update_derivation(
        &mut self,
        derivation_name: &str,
        derivation: Box<dyn IDerivation>,
    ) -> Result<(), Error> {
        self.check_derivation(derivation_name, derivation.as_ref())?;
        self.derivation_name = Some(derivation_name.to_string());
        self.derivation = Some(derivation);
        self.apply_derivation()?;
        Ok(())
    }

    pub(crate) fn derivation_name(&self) -> &str {
        self.derivation_name.as_deref().unwrap_or("Custom")
    }

    pub fn cryptocurrency_descriptor(&self) -> &'static CryptocurrencyDescriptor {
        self.cryptocurrency
    }

    pub fn derivation(&self) -> Option<&dyn IDerivation> {
        self.derivation.as_deref()
    }

    pub fn dump(&self, exclude: &HashSet<String>) -> Result<Value, Error> {
        if exclude.contains("root") {
            let mut derivation = self.build_derivation_dump()?;
            if exclude.contains("at") {
                if let Some(object) = derivation.as_object_mut() {
                    object.remove("at");
                }
            }
            return Ok(apply_value_exclude(derivation, exclude));
        }

        let mut derivation = if exclude.contains("derivation") {
            None
        } else {
            Some(self.build_derivation_dump()?)
        };

        if let Some(derivation) = derivation.as_mut() {
            if exclude.contains("at") {
                if let Some(object) = derivation.as_object_mut() {
                    object.remove("at");
                }
            }
        }

        let mut root = json!({
            "cryptocurrency": self.cryptocurrency.name,
            "symbol": self.cryptocurrency.symbol,
            "network": self.network.name,
            "coin_type": self.cryptocurrency.coin_type,
            "entropy": self.entropy,
            "strength": self.strength,
            "mnemonic": self.mnemonic,
            "passphrase": self.passphrase,
            "language": if self.mnemonic.is_some() {
                json!(self.language)
            } else {
                json!(null)
            },
            "seed": self.seed_hex,
            "ecc": if self.hd == "Substrate" {
                SR25519.to_string()
            } else {
                display_ecc_name(self.cryptocurrency.ecc)
            },
            "hd": self.hd,
        });

        if let Some(map) = root.as_object_mut() {
            if self.uses_bip32_hd() || matches!(self.hd.as_str(), "Cardano" | "Algorand") {
                map.insert("semantic".to_string(), json!(self.semantic));
            }
            match self.backend.as_ref() {
                Some(HdBackend::Bip32(bip32)) if self.uses_bip32_hd() => {
                    map.insert(
                        "root_xprivate_key".to_string(),
                        json!(bip32.root_xprivate_key(self.encoded)),
                    );
                    map.insert(
                        "root_xpublic_key".to_string(),
                        json!(bip32.root_xpublic_key(self.encoded)),
                    );
                    map.insert(
                        "root_private_key".to_string(),
                        json!(bip32.root_private_key()),
                    );
                    map.insert("root_wif".to_string(), json!(bip32.root_wif()));
                    map.insert(
                        "root_chain_code".to_string(),
                        json!(bip32.root_chain_code()),
                    );
                    map.insert(
                        "root_public_key".to_string(),
                        json!(bip32.root_public_key()),
                    );
                    map.insert("strict".to_string(), json!(bip32.strict()));
                    map.insert(
                        "public_key_type".to_string(),
                        json!(bip32.public_key_type()),
                    );
                    map.insert("wif_type".to_string(), json!(bip32.wif_type()));
                }
                Some(HdBackend::ElectrumV1(hd)) => {
                    map.insert(
                        "master_private_key".to_string(),
                        json!(hd.master_private_key()),
                    );
                    map.insert("master_wif".to_string(), json!(hd.master_wif()));
                    map.insert(
                        "master_public_key".to_string(),
                        json!(hd.master_public_key()),
                    );
                    map.insert(
                        "public_key_type".to_string(),
                        json!(hd.public_key_type()),
                    );
                    map.insert("wif_type".to_string(), json!(hd.wif_type()));
                }
                Some(HdBackend::ElectrumV2(hd)) => {
                    map.insert(
                        "master_private_key".to_string(),
                        json!(hd.master_private_key()),
                    );
                    map.insert("master_wif".to_string(), json!(hd.master_wif()));
                    map.insert(
                        "master_public_key".to_string(),
                        json!(hd.master_public_key()),
                    );
                    map.insert(
                        "public_key_type".to_string(),
                        json!(hd.public_key_type()),
                    );
                    map.insert("wif_type".to_string(), json!(hd.wif_type()));
                    map.insert("mode".to_string(), json!(hd.mode()));
                    map.insert("mnemonic_type".to_string(), json!(self.mnemonic_type));
                    if self.legacy {
                        map.insert("legacy".to_string(), json!(true));
                    }
                }
                Some(HdBackend::Cardano(hd)) => {
                    map.insert("cardano_type".to_string(), json!(hd.cardano_type()));
                    map.insert(
                        "root_xprivate_key".to_string(),
                        json!(hd.root_xprivate_key(self.encoded)),
                    );
                    map.insert(
                        "root_xpublic_key".to_string(),
                        json!(hd.root_xpublic_key(self.encoded)),
                    );
                    map.insert(
                        "root_private_key".to_string(),
                        json!(hd.root_private_key()),
                    );
                    map.insert(
                        "root_chain_code".to_string(),
                        json!(hd.root_chain_code()),
                    );
                    map.insert(
                        "root_public_key".to_string(),
                        json!(hd.root_public_key()),
                    );
                    map.insert("strict".to_string(), json!(hd.strict()));
                    if hd.cardano_type() == "byron-legacy" {
                        map.insert("path_key".to_string(), json!(hd.path_key()));
                    }
                }
                Some(HdBackend::Algorand(hd)) => {
                    map.insert(
                        "root_xprivate_key".to_string(),
                        json!(hd.root_xprivate_key(self.encoded)),
                    );
                    map.insert(
                        "root_xpublic_key".to_string(),
                        json!(hd.root_xpublic_key(self.encoded)),
                    );
                    map.insert(
                        "root_private_key".to_string(),
                        json!(hd.root_private_key()),
                    );
                    map.insert(
                        "root_chain_code".to_string(),
                        json!(hd.root_chain_code()),
                    );
                    map.insert(
                        "root_public_key".to_string(),
                        json!(hd.root_public_key()),
                    );
                }
                Some(HdBackend::Substrate(hd)) => {
                    map.insert("root_mini_secret".to_string(), json!(hd.root_mini_secret()));
                    map.insert("root_private_key".to_string(), json!(hd.root_private_key()));
                    map.insert("root_public_key".to_string(), json!(hd.root_public_key()));
                }
                Some(HdBackend::Monero(hd)) => {
                    map.insert("private_key".to_string(), json!(hd.private_key()));
                    map.insert(
                        "spend_private_key".to_string(),
                        json!(hd.spend_private_key()),
                    );
                    map.insert(
                        "view_private_key".to_string(),
                        json!(hd.view_private_key()),
                    );
                    map.insert(
                        "spend_public_key".to_string(),
                        json!(hd.spend_public_key()),
                    );
                    map.insert(
                        "view_public_key".to_string(),
                        json!(hd.view_public_key()),
                    );
                    map.insert(
                        "primary_address".to_string(),
                        json!(MoneroHd::primary_address(hd).ok()),
                    );
                    if hd.private_key().is_none() {
                        if let Some(payment_id) = self.payment_id.as_deref() {
                            if let Ok(bytes) = hex::decode(payment_id.trim()) {
                                map.insert(
                                    "integrated_address".to_string(),
                                    json!(hd.integrated_address(&bytes).ok()),
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if let Some(derivation) = derivation {
            if let Some(map) = root.as_object_mut() {
                map.insert("derivation".to_string(), derivation);
            }
        }

        Ok(apply_value_exclude(root, exclude))
    }

    fn build_derivation_dump(&self) -> Result<Value, Error> {
        let backend = self.backend.as_ref().ok_or_else(|| {
            Error::new("HD wallet is not initialized from a master key source", None, None, None)
        })?;
        let derivation_name = self.derivation_name();
        let at = self
            .derivation
            .as_ref()
            .map(|derivation| derivation_at(derivation_name, derivation.as_ref()));

        match backend {
            HdBackend::Bip32(bip32) => {
                let mut dump = json!({
                    "xprivate_key": bip32.xprivate_key(self.encoded),
                    "xpublic_key": bip32.xpublic_key(self.encoded),
                    "private_key": bip32.private_key(),
                    "wif": bip32.wif(),
                    "chain_code": bip32.chain_code(),
                    "public_key": bip32.public_key(),
                    "uncompressed": bip32.uncompressed(),
                    "compressed": bip32.compressed(),
                    "hash": bip32.hash(),
                    "fingerprint": bip32.fingerprint(),
                    "parent_fingerprint": bip32.parent_fingerprint(),
                });
                if let Some(at) = at {
                    if let Some(object) = dump.as_object_mut() {
                        object.insert("at".to_string(), at);
                    }
                }
                if let Some(object) = dump.as_object_mut() {
                    self.insert_addresses(object, bip32.public_key().as_deref())?;
                }
                Ok(dump)
            }
            HdBackend::ElectrumV1(hd) => {
                let address =
                    hd.encode_address(self.network.public_key_address_prefix)?;
                Ok(json!({
                    "at": at,
                    "private_key": hd.private_key(),
                    "wif": hd.wif(),
                    "public_key": hd.public_key(),
                    "uncompressed": hd.uncompressed(),
                    "compressed": hd.compressed(),
                    "address": address,
                }))
            }
            HdBackend::ElectrumV2(hd) => {
                let witness_version = if hd.mode().as_deref() == Some(crate::hdwallet::consts::Modes::SEGWIT) {
                    Some(0)
                } else {
                    self.network
                        .witness_versions
                        .map(|versions| versions.0[0])
                };
                let address = hd.encode_address(
                    self.network.public_key_address_prefix,
                    self.network.hrp,
                    witness_version,
                )?;
                Ok(json!({
                    "at": at,
                    "private_key": hd.private_key(),
                    "wif": hd.wif(),
                    "public_key": hd.public_key(),
                    "uncompressed": hd.uncompressed(),
                    "compressed": hd.compressed(),
                    "address": address,
                }))
            }
            HdBackend::Cardano(hd) => {
                let address = hd.encode_address()?;
                let mut dump = json!({
                    "xprivate_key": hd.xprivate_key(self.encoded),
                    "xpublic_key": hd.xpublic_key(self.encoded),
                    "private_key": hd.private_key(),
                    "chain_code": hd.chain_code(),
                    "public_key": hd.public_key(),
                    "hash": hd.hash(),
                    "fingerprint": hd.fingerprint(),
                    "parent_fingerprint": hd.parent_fingerprint(),
                    "address": address,
                });
                if let Some(at) = at {
                    if let Some(object) = dump.as_object_mut() {
                        object.insert("at".to_string(), at);
                    }
                }
                Ok(dump)
            }
            HdBackend::Algorand(hd) => {
                let address = hd.address().map_err(|error| {
                    Error::new("Address encoding failed", Some(&error.to_string()), None, None)
                })?;
                Ok(json!({
                    "at": at,
                    "xprivate_key": hd.xprivate_key(self.encoded),
                    "xpublic_key": hd.xpublic_key(self.encoded),
                    "private_key": hd.private_key(),
                    "chain_code": hd.chain_code(),
                    "public_key": hd.public_key(),
                    "fingerprint": hd.fingerprint(),
                    "parent_fingerprint": hd.parent_fingerprint(),
                    "address": address,
                }))
            }
            HdBackend::Substrate(hd) => {
                let public_key = hd.public_key();
                let mut dump = Map::new();
                dump.insert("at".to_string(), json!(at));
                dump.insert("mini_secret".to_string(), json!(hd.mini_secret()));
                dump.insert("private_key".to_string(), json!(hd.private_key()));
                let address = PolkadotAddress::encode_sr25519(
                    EncodePublicKey::Str(&public_key),
                    self.network.public_key_address_prefix,
                )
                .map_err(|error| {
                    Error::new("Address encoding failed", Some(&error.to_string()), None, None)
                })?;
                dump.insert("public_key".to_string(), json!(public_key));
                dump.insert("address".to_string(), json!(address));
                Ok(Value::Object(dump))
            }
            HdBackend::Monero(hd) => Ok(json!({
                "at": at,
                "sub_address": Ihd::sub_address(hd).unwrap_or_default(),
            })),
        }
    }

    /// Adds `address` or `addresses` to a derivation dump, with the same layout as
    /// python-hdwallet: coins with several address formats or types list them all.
    fn insert_addresses(
        &self,
        dump: &mut Map<String, Value>,
        public_key: Option<&str>,
    ) -> Result<(), Error> {
        let public_key = public_key.ok_or_else(|| {
            Error::new("Public key is not available for address encoding", None, None, None)
        })?;
        let has_one_address = self.cryptocurrency.addresses.len() <= 1
            && !matches!(self.cryptocurrency.name, "Internet-Computer" | "Tezos" | "Ton");
        if has_one_address {
            let address =
                self.encode_address(self.cryptocurrency.default_address, public_key, |_| ())?;
            dump.insert("address".to_string(), json!(address));
            return Ok(());
        }

        let mut addresses = Map::new();
        match self.cryptocurrency.name {
            "Avalanche" => {
                addresses.insert(
                    "c-chain".to_string(),
                    json!(self.encode_address("Ethereum", public_key, |_| ())?),
                );
                for chain in ["p-chain", "x-chain"] {
                    let address = self.encode_address("Avalanche", public_key, |kwargs| {
                        kwargs.address_type = Some(chain);
                    })?;
                    addresses.insert(chain.to_string(), json!(address));
                }
            }
            "Binance" => {
                for (chain, address_name) in [("chain", "Cosmos"), ("smart-chain", "Ethereum")] {
                    let address = self.encode_address(address_name, public_key, |_| ())?;
                    addresses.insert(chain.to_string(), json!(address));
                }
            }
            "Bitcoin-Cash" | "Bitcoin-Cash-SLP" | "eCash" => {
                for address_type in ["std", "legacy"] {
                    for address_name in self.cryptocurrency.addresses {
                        // CashAddr has its own version bytes, never the legacy Base58 prefixes
                        let label = if *address_name == "BITCOINCASH" { "std" } else { address_type };
                        let address = self.encode_address(address_name, public_key, |kwargs| {
                            kwargs.public_key_address_prefix = legacy_or_std_prefix(
                                self.network.legacy_public_key_address_prefix,
                                self.network.std_public_key_address_prefix,
                                label,
                            );
                            kwargs.script_address_prefix = legacy_or_std_prefix(
                                self.network.legacy_script_address_prefix,
                                self.network.std_script_address_prefix,
                                label,
                            );
                        })?;
                        addresses.insert(
                            format!("{address_type}-{}", address_name.to_ascii_lowercase()),
                            json!(address),
                        );
                    }
                }
                // Token-aware addresses (CashTokens) are only available as CashAddr
                if let Some(prefix) = token_public_key_address_prefix(self.cryptocurrency.name) {
                    let address = self.encode_address("BitcoinCash", public_key, |kwargs| {
                        kwargs.public_key_address_prefix = Some(u32::from(prefix));
                    })?;
                    addresses.insert("token-bitcoincash".to_string(), json!(address));
                }
            }
            "Internet-Computer" => {
                for (_, address_type) in self.cryptocurrency.address_types.unwrap_or(&[]) {
                    let address =
                        self.encode_address("Internet-Computer", public_key, |kwargs| {
                            kwargs.address_type = Some(address_type);
                        })?;
                    addresses.insert((*address_type).to_string(), json!(address));
                }
            }
            "Tezos" => {
                for prefix in ["tz1", "tz2", "tz3"] {
                    let address = self.encode_address("Tezos", public_key, |kwargs| {
                        kwargs.address_prefix = Some(prefix);
                    })?;
                    addresses.insert(prefix.to_string(), json!(address));
                }
            }
            "Ton" => {
                for wallet_version in ["v4r2", "v5r1"] {
                    let address = self.encode_address("Ton", public_key, |kwargs| {
                        kwargs.wallet_version = Some(wallet_version);
                    })?;
                    addresses.insert(wallet_version.to_string(), json!(address));
                }
            }
            _ => {
                let address_name = match (self.hd.as_str(), self.semantic.as_deref()) {
                    ("BIP44", _) => Some("P2PKH"),
                    ("BIP49", _) | ("BIP141", Some("p2wpkh-in-p2sh")) => Some("P2WPKH-In-P2SH"),
                    ("BIP84", _) | ("BIP141", Some("p2wpkh")) => Some("P2WPKH"),
                    ("BIP86", _) => Some("P2TR"),
                    ("BIP141", Some("p2wsh")) => Some("P2WSH"),
                    ("BIP141", Some("p2wsh-in-p2sh")) => Some("P2WSH-In-P2SH"),
                    ("BIP32", _) => None,
                    _ => Some(self.cryptocurrency.default_address),
                };
                if let Some(address_name) = address_name {
                    let address = self.encode_address(address_name, public_key, |_| ())?;
                    dump.insert("address".to_string(), json!(address));
                }
                if !matches!(self.hd.as_str(), "BIP44" | "BIP49" | "BIP84" | "BIP86" | "BIP141") {
                    for address_name in self.cryptocurrency.addresses {
                        let address = self.encode_address(address_name, public_key, |_| ())?;
                        addresses.insert(
                            address_name.to_ascii_lowercase().replace('-', "_"),
                            json!(address),
                        );
                    }
                }
            }
        }
        if !addresses.is_empty() {
            dump.insert("addresses".to_string(), Value::Object(addresses));
        }
        Ok(())
    }

    fn base_encode_kwargs(&self, address_registry: Option<&str>) -> EncodeKwargs<'_> {
        let compressed = self.public_key_type != PublicKeyTypes::UNCOMPRESSED;
        EncodeKwargs {
            public_key_type: Some(if compressed {
                PublicKeyTypes::COMPRESSED
            } else {
                PublicKeyTypes::UNCOMPRESSED
            }),
            network: Some(self.network.name),
            public_key_address_prefix: self.network.public_key_address_prefix,
            script_address_prefix: self.network.script_address_prefix,
            witness_version: address_registry.and_then(|address| {
                self.network
                    .witness_versions
                    .and_then(|versions| versions.get_witness_version(address))
            }),
            alphabet: self
                .cryptocurrency
                .params
                .and_then(|params| params.alphabet),
            hrp: self.network.hrp,
            ton_testnet: Some(self.network.name == "testnet"),
            ..Default::default()
        }
    }

    fn configure_cardano_hd(&self, hd: &mut CardanoHd) -> Result<(), Error> {
        if let Some(staking_public_key) = self.staking_public_key.as_deref() {
            let bytes = hex::decode(staking_public_key.trim()).map_err(|error| {
                Error::new(
                    "Invalid staking public key hex",
                    Some(&error.to_string()),
                    None,
                    None,
                )
            })?;
            hd.set_staking_public_key(Some(&bytes));
        }
        hd.set_address_type(self.address_type.clone());
        Ok(())
    }

    fn encode_address<'a>(
        &'a self,
        address_name: &str,
        public_key: &str,
        adjust: impl FnOnce(&mut EncodeKwargs<'a>),
    ) -> Result<String, Error> {
        let scheme = Addresses::address(address_name)
            .map_err(|error| Error::new(&error.to_string(), None, None, None))?;
        let mut kwargs = self.base_encode_kwargs(Some(scheme.name()));
        if matches!(scheme.name(), "Ergo" | "Filecoin" | "Internet-Computer" | "Stellar") {
            kwargs.address_type = self.requested_address_type()?;
        }
        adjust(&mut kwargs);
        scheme
            .encode(EncodePublicKey::Str(public_key), &kwargs)
            .map_err(|error| {
                Error::new("Address encoding failed", Some(&error.to_string()), None, None)
            })
    }

    /// The label of the address type chosen by the user, `None` for the coin's default.
    fn requested_address_type(&self) -> Result<Option<&'static str>, Error> {
        let Some(requested) = self.address_type.as_deref() else {
            return Ok(None);
        };
        let labels = self.cryptocurrency.address_types.unwrap_or(&[]);
        labels
            .iter()
            .find(|(key, label)| {
                key.eq_ignore_ascii_case(requested) || label.eq_ignore_ascii_case(requested)
            })
            .map(|(_, label)| Some(*label))
            .ok_or_else(|| {
                Error::new(
                    &format!("Wrong {} address type", self.cryptocurrency.name),
                    None,
                    None,
                    Some(requested),
                )
            })
    }

    fn uses_bip32_hd(&self) -> bool {
        matches!(
            self.hd.as_str(),
            "BIP32" | "BIP44" | "BIP49" | "BIP84" | "BIP86" | "BIP141"
        )
    }

    fn new_bip32_backend(&self, strict: bool) -> Result<Box<DynBip32Hd>, Error> {
        let versions = (
            xprivate_version_for_semantic(self.network, self.semantic.as_deref()),
            xpublic_version_for_semantic(self.network, self.semantic.as_deref()),
        );
        if self.cryptocurrency.ecc != "SLIP10Secp256k1ECC" {
            let mut hd = Slip10Hd::new(self.cryptocurrency.ecc)?;
            hd.configure(self.network.wif_prefix, &self.public_key_type);
            hd.set_xkey_versions(versions.0, versions.1);
            return Ok(Box::new(hd));
        }

        let mut hd = Bip32Hd::from_seed(map_bitcoin_network(self.network.name), &[0u8; 32])?;
        hd.configure(self.network.wif_prefix, &self.public_key_type, strict);
        if self.uses_bip32_hd() {
            hd.set_xkey_versions(versions.0, versions.1);
        }
        Ok(Box::new(hd))
    }

    fn backend_from_seed(&self, seed_bytes: &[u8]) -> Result<HdBackend, Error> {
        match self.hd.as_str() {
            "BIP32" | "BIP44" | "BIP49" | "BIP84" | "BIP86" | "BIP141" => {
                let mut bip32 = self.new_bip32_backend(true)?;
                bip32.from_seed(seed_bytes)?;
                Ok(HdBackend::Bip32(bip32))
            }
            "Electrum-V1" => {
                let mut hd = ElectrumV1Hd::new(&self.public_key_type, self.network.wif_prefix)?;
                hd.from_seed_bytes(seed_bytes)?;
                Ok(HdBackend::ElectrumV1(hd))
            }
            "Electrum-V2" => {
                let mut hd = ElectrumV2Hd::new(
                    map_bitcoin_network(self.network.name),
                    &self.mode,
                    &self.public_key_type,
                    self.network.wif_prefix,
                )?;
                hd.from_seed_bytes(seed_bytes)?;
                Ok(HdBackend::ElectrumV2(hd))
            }
            "Cardano" => {
                let mut hd = CardanoHd::new(&self.cardano_type, self.network.name)?;
                self.configure_cardano_hd(&mut hd)?;
                hd.from_seed_bytes(seed_bytes, self.passphrase.as_deref())?;
                Ok(HdBackend::Cardano(hd))
            }
            "Monero" => {
                let mut hd = MoneroHd::new(self.network.name)?;
                hd.from_seed_bytes(seed_bytes)?;
                Ok(HdBackend::Monero(hd))
            }
            "Algorand" => {
                let hd = AlgorandHd::from_seed_bytes(seed_bytes)?;
                Ok(HdBackend::Algorand(hd))
            }
            "Substrate" => Ok(HdBackend::Substrate(SubstrateHd::from_seed_bytes(seed_bytes)?)),
            other => Err(Error::new(
                &format!("Dump from seed is not implemented yet for {other} HD"),
                None,
                None,
                Some(other),
            )),
        }
    }

    /// The Substrate HD only takes Substrate junction paths, and those mean nothing to the other
    /// HDs. SLIP-0010 Ed25519 only defines hardened derivation, so no other wallet could restore
    /// the Polkadot addresses of a path with unhardened levels.
    fn check_derivation(&self, derivation_name: &str, derivation: &dyn IDerivation) -> Result<(), Error> {
        let is_substrate = derivation_name == SubstrateDerivation::name();
        if (self.hd == "Substrate") != is_substrate {
            return Err(Error::new(
                &format!("The {} derivation does not apply to the {} HD", derivation_name, self.hd),
                None,
                Some(if is_substrate { "Substrate HD" } else { "Substrate derivation" }),
                Some(derivation_name),
            ));
        }
        let is_hardened = |index: &u32| index & 0x8000_0000 != 0;
        if self.cryptocurrency.name == "Polkadot"
            && !is_substrate
            && !derivation.indexes().iter().all(is_hardened)
        {
            return Err(Error::new(
                "Polkadot requires every path level to be hardened, use a Custom derivation",
                None,
                Some(self.cryptocurrency.default_path),
                Some(derivation.path()),
            ));
        }
        Ok(())
    }

    fn apply_derivation(&mut self) -> Result<(), Error> {
        let derivation = self
            .derivation
            .as_ref()
            .ok_or_else(|| Error::new("Derivation is not set", None, None, None))?;
        match self.backend.as_mut() {
            Some(HdBackend::Bip32(bip32)) => {
                bip32.from_derivation(derivation.path())?;
            }
            Some(HdBackend::ElectrumV1(hd)) => {
                let (change, address) = electrum_derivation_indices(derivation.as_ref())?;
                hd.from_derivation_indices(change, address)?;
            }
            Some(HdBackend::ElectrumV2(hd)) => {
                let (change, address) = electrum_derivation_indices(derivation.as_ref())?;
                hd.from_derivation_indices(change, address)?;
            }
            Some(HdBackend::Cardano(hd)) => {
                hd.derive_path(derivation.path())?;
            }
            Some(HdBackend::Algorand(hd)) => {
                hd.derive_path(derivation.path())?;
            }
            Some(HdBackend::Monero(hd)) => {
                let minor = derivation.minor().unwrap_or(1);
                let major = derivation.major().unwrap_or(0);
                hd.set_derivation_indices(minor, major);
            }
            Some(HdBackend::Substrate(hd)) => {
                hd.derive_path(derivation.path())?;
            }
            None => {
                return Err(Error::new(
                    "HD wallet is not initialized from a master key source",
                    None,
                    None,
                    None,
                ));
            }
        }
        Ok(())
    }
}

fn electrum_derivation_indices(derivation: &dyn IDerivation) -> Result<(u32, u32), Error> {
    let change = match derivation.change() {
        Some(ChangeValue::Index(index)) => index,
        Some(ChangeValue::Label(label)) => label.parse().map_err(|_| {
            Error::new("Invalid Electrum change index", None, None, Some(label))
        })?,
        None => 0,
    };
    let address = derivation.address().unwrap_or(0);
    Ok((change, address))
}

pub fn build_derivation(
    derivation_name: &str,
    cryptocurrency: &CryptocurrencyDescriptor,
    account: &str,
    change: &str,
    address: &str,
    role: &str,
    ecc: &str,
    minor: &str,
    major: &str,
    path: Option<&str>,
    indexes: &[u32],
) -> Result<Box<dyn IDerivation>, Error> {
    if !Derivations::is_derivation(derivation_name) {
        return Err(Error::new(
            "Wrong from derivation name",
            None,
            Some(&Derivations::names().join(", ")),
            Some(derivation_name),
        ));
    }

    let account_input = IndexInput::Str(account);
    let address_input = IndexInput::Str(address);
    let minor_input = IndexInput::Str(minor);
    let major_input = IndexInput::Str(major);

    match derivation_name {
        "BIP44" => Ok(Box::new(
            Bip44Derivation::new(
                Some(IndexInput::Int(cryptocurrency.coin_type)),
                Some(account_input),
                Some(ChangeInput::Str(change)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        "BIP49" => Ok(Box::new(
            Bip49Derivation::new(
                Some(IndexInput::Int(cryptocurrency.coin_type)),
                Some(account_input),
                Some(ChangeInput::Str(change)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        "BIP84" => Ok(Box::new(
            Bip84Derivation::new(
                Some(IndexInput::Int(cryptocurrency.coin_type)),
                Some(account_input),
                Some(ChangeInput::Str(change)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        "BIP86" => Ok(Box::new(
            Bip86Derivation::new(
                Some(IndexInput::Int(cryptocurrency.coin_type)),
                Some(account_input),
                Some(ChangeInput::Str(change)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        "CIP1852" => Ok(Box::new(
            Cip1852Derivation::new(
                Some(IndexInput::Int(cryptocurrency.coin_type)),
                Some(account_input),
                Some(RoleInput::Str(role)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        "Custom" => Ok(Box::new(
            CustomDerivation::new(
                path,
                if indexes.is_empty() {
                    None
                } else {
                    Some(indexes)
                },
            )
            .map_err(map_derivation_error)?,
        )),
        "Electrum" => Ok(Box::new(
            ElectrumDerivation::new(
                Some(IndexInput::Str(change)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        "Substrate" => Ok(Box::new(
            SubstrateDerivation::new(path).map_err(map_derivation_error)?,
        )),
        "LNURL-Auth" => Ok(Box::new(
            LnurlAuthDerivation::new(path).map_err(map_derivation_error)?,
        )),
        "Monero" => Ok(Box::new(
            MoneroDerivation::new(Some(minor_input), Some(major_input))
                .map_err(map_derivation_error)?,
        )),
        "HDW" => Ok(Box::new(
            HdwDerivation::new(
                Some(account_input),
                Some(EccInput::Str(ecc)),
                Some(address_input),
            )
            .map_err(map_derivation_error)?,
        )),
        other => Err(Error::new(
            "Dump for this derivation is not implemented yet",
            None,
            Some(&Derivations::names().join(", ")),
            Some(other),
        )),
    }
}

pub fn default_include_for_hd(hd: &str, cryptocurrency: &CryptocurrencyDescriptor) -> String {
    let mut include = match hd {
        "BIP32" => "at:path,addresses:p2pkh,public_key,wif".to_string(),
        "BIP44" | "BIP49" | "BIP84" | "BIP86" | "BIP141" => {
            "at:path,address,public_key,wif".to_string()
        }
        "Cardano" => "at:path,address,public_key,private_key".to_string(),
        "Algorand" => "at:path,address,public_key,private_key".to_string(),
        "Electrum-V1" | "Electrum-V2" => {
            "at:change,at:address,address,public_key,wif".to_string()
        }
        "Monero" => "at:minor,at:major,sub_address".to_string(),
        "Substrate" => "at:path,address,public_key,private_key".to_string(),
        _ => "at:path,address,public_key,wif".to_string(),
    };

    if matches!(
        cryptocurrency.name,
        "Bitcoin-Cash" | "Bitcoin-Cash-SLP" | "eCash"
    ) {
        include = "at:path,addresses:legacy-p2pkh,public_key,wif".to_string();
    } else if cryptocurrency.name == "Avalanche" {
        include = "at:path,addresses:p-chain,public_key,wif".to_string();
    } else if cryptocurrency.name == "Binance" {
        include = "at:path,addresses:chain,public_key,wif".to_string();
    } else if cryptocurrency.name == "Internet-Computer" {
        include = "at:path,addresses:account-id,public_key,wif".to_string();
    } else if cryptocurrency.name == "Tezos" {
        include = "at:path,addresses:tz1,public_key,private_key".to_string();
    } else if cryptocurrency.name == "Ton" {
        include = "at:path,addresses:v5r1,public_key,private_key".to_string();
    } else if cryptocurrency.addresses.len() > 1
        || matches!(
            cryptocurrency.name,
            "Algorand" | "Aptos" | "Avalanche" | "Cosmos" | "EOS" | "Ergo" | "Ethereum"
                | "Filecoin" | "Harmony" | "Icon" | "Injective" | "MultiversX" | "Nano" | "Near"
                | "Neo" | "OKT-Chain" | "Polkadot" | "Ripple" | "Solana" | "Stellar" | "Sui"
                | "Tezos" | "Ton" | "Tron" | "XinFin" | "Zilliqa"
        )
    {
        include = "at:path,address,public_key,private_key".to_string();
    }

    include
}

pub fn flatten_dump_row(dump: &Value, include: &str) -> Map<String, Value> {
    let mut row = Map::new();
    let derivation = dump.get("derivation");
    for key in include.split(',').filter(|item| !item.is_empty()) {
        let parts: Vec<&str> = key.split(':').collect();
        if parts.len() == 2 {
            if let Some(value) = dump
                .get(parts[0])
                .and_then(|item| item.get(parts[1]))
                .or_else(|| {
                    derivation
                        .and_then(|item| item.get(parts[0]))
                        .and_then(|item| item.get(parts[1]))
                })
            {
                row.insert(key.to_string(), value.clone());
            }
        } else if let Some(value) = dump.get(parts[0]).or_else(|| {
            derivation.and_then(|item| item.get(parts[0]))
        }) {
            row.insert(parts[0].to_string(), value.clone());
        }
    }
    row
}

fn derivation_at(derivation_name: &str, derivation: &dyn IDerivation) -> Value {
    match derivation_name {
        "BIP44" | "BIP49" | "BIP84" | "BIP86" => json!({
            "path": derivation.path(),
            "indexes": derivation.indexes(),
            "depth": derivation.depth(),
            "purpose": derivation.purpose(),
            "coin_type": derivation.coin_type(),
            "account": derivation.account(),
            "change": match derivation.change() {
                Some(ChangeValue::Label(label)) => label,
                Some(ChangeValue::Index(0)) => "external-chain",
                Some(ChangeValue::Index(1)) => "internal-chain",
                Some(ChangeValue::Index(_)) => "external-chain",
                None => "external-chain",
            },
            "address": derivation.address(),
        }),
        "CIP1852" => json!({
            "path": derivation.path(),
            "indexes": derivation.indexes(),
            "depth": derivation.depth(),
            "purpose": derivation.purpose(),
            "coin_type": derivation.coin_type(),
            "account": derivation.account(),
            "role": derivation.role(),
            "address": derivation.address(),
        }),
        "Electrum" => json!({
            "change": derivation.change().map(|value| match value {
                ChangeValue::Label(label) => json!(label),
                ChangeValue::Index(index) => json!(index),
            }),
            "address": derivation.address(),
        }),
        "Substrate" => json!({
            "path": derivation.path(),
        }),
        "Monero" => json!({
            "minor": derivation.minor(),
            "major": derivation.major(),
        }),
        _ => {
            let indexes = derivation.indexes();
            let mut at = json!({
                "path": derivation.path(),
                "indexes": indexes,
                "depth": derivation.depth(),
            });
            if let Some(index) = indexes.last() {
                if let Some(object) = at.as_object_mut() {
                    object.insert("index".to_string(), json!(index));
                }
            }
            at
        }
    }
}

fn apply_value_exclude(mut value: Value, exclude: &HashSet<String>) -> Value {
    if exclude.is_empty() {
        return value;
    }
    if let Some(object) = value.as_object_mut() {
        object.retain(|key, nested| {
            if exclude.contains(key) {
                return false;
            }
            if let Value::Object(inner) = nested {
                let mut inner = inner.clone();
                inner.retain(|inner_key, _| !exclude.contains(inner_key));
                *nested = Value::Object(inner);
            }
            true
        });
    }
    value
}

fn resolve_semantic(
    hd: &str,
    semantic: Option<&str>,
    cryptocurrency: &CryptocurrencyDescriptor,
) -> Option<String> {
    if let Some(value) = semantic {
        return Some(value.to_string());
    }
    match hd {
        "BIP32" | "BIP44" | "BIP86" | "Cardano" => {
            cryptocurrency.default_semantic.map(str::to_string)
        }
        "BIP49" => Some("p2wpkh-in-p2sh".to_string()),
        "BIP84" | "BIP141" => Some("p2wpkh".to_string()),
        _ => None,
    }
}

fn semantic_xkey_label(semantic: Option<&str>) -> &'static str {
    match semantic {
        Some("p2wpkh-in-p2sh") => "P2WPKH_IN_P2SH",
        Some("p2wpkh") => "P2WPKH",
        Some("p2wsh") => "P2WSH",
        Some("p2wsh-in-p2sh") => "P2WSH_IN_P2SH",
        Some("p2tr") => "P2TR",
        Some("p2sh") => "P2SH",
        Some("dogecoin") => "DOGECOIN",
        _ => "P2PKH",
    }
}

fn xprivate_version_for_semantic(
    network: &crate::hdwallet::cryptocurrencies::icryptocurrency::NetworkDescriptor,
    semantic: Option<&str>,
) -> u32 {
    let label = semantic_xkey_label(semantic);
    network
        .xprivate_key_versions
        .and_then(|versions| versions.iter().find(|(name, _)| *name == label).map(|(_, v)| *v))
        .unwrap_or(0x0488ade4)
}

fn xpublic_version_for_semantic(
    network: &crate::hdwallet::cryptocurrencies::icryptocurrency::NetworkDescriptor,
    semantic: Option<&str>,
) -> u32 {
    let label = semantic_xkey_label(semantic);
    network
        .xpublic_key_versions
        .and_then(|versions| versions.iter().find(|(name, _)| *name == label).map(|(_, v)| *v))
        .unwrap_or(0x0488b21e)
}

fn display_ecc_name(name: &str) -> String {
    match name {
        "SLIP10Secp256k1ECC" => "SLIP10-Secp256k1".to_string(),
        "SLIP10Ed25519ECC" => "SLIP10-Ed25519".to_string(),
        "SLIP10Ed25519Blake2bECC" => "SLIP10-Ed25519-Blake2b".to_string(),
        "SLIP10Ed25519MoneroECC" => "SLIP10-Ed25519-Monero".to_string(),
        "SLIP10Nist256p1ECC" => "SLIP10-Nist256p1".to_string(),
        "KholawEd25519ECC" => "Kholaw-Ed25519".to_string(),
        other => other.to_string(),
    }
}

fn map_bitcoin_network(name: &str) -> Network {
    match name.to_lowercase().as_str() {
        "testnet" => Network::Testnet,
        "regtest" => Network::Regtest,
        _ => Network::Bitcoin,
    }
}

fn map_derivation_error(error: crate::hdwallet::exceptions::DerivationError) -> Error {
    Error::new(&error.to_string(), None, None, None)
}

fn hd_name_matches(registry_name: &str, candidate: &str) -> bool {
    if registry_name == candidate {
        return true;
    }
    normalize_hd_name(registry_name) == normalize_hd_name(candidate)
}

fn normalize_hd_name(name: &str) -> String {
    name.to_ascii_uppercase().replace('-', "_")
}

fn client_name_matches(registry_name: &str, candidate: &str) -> bool {
    if registry_name == candidate {
        return true;
    }
    normalize_client_name(registry_name) == normalize_client_name(candidate)
}

fn normalize_client_name(name: &str) -> String {
    name.to_ascii_uppercase().replace('-', "_")
}

fn token_public_key_address_prefix(cryptocurrency: &str) -> Option<u8> {
    (cryptocurrency == BitcoinCash::NAME)
        .then_some(BitcoinCashMainnet::TOKEN_PUBLIC_KEY_ADDRESS_PREFIX)
}

/// Checks that an extended key belongs to the network, by its version and length.
fn check_extended_key(
    cryptocurrency: &CryptocurrencyDescriptor,
    versions: Option<&[(&str, u32)]>,
    key: &str,
    encoded: bool,
    kind: &str,
) -> Result<(), Error> {
    /// Serialized lengths with a 33 bytes and a 65 bytes (Cardano, Algorand) key.
    const KEY_LENGTHS: [usize; 2] = [33, 65];

    let parts = deserialize_extended(key, encoded)?;
    let version = u32::from_be_bytes(parts.version);
    let is_version = versions
        .unwrap_or(&[])
        .iter()
        .any(|(_, candidate)| *candidate == version);
    if !is_version || !KEY_LENGTHS.contains(&parts.key.len()) {
        return Err(Error::new(
            &format!("Invalid {} extended(x) {kind} key", cryptocurrency.name),
            None,
            None,
            None,
        ));
    }
    Ok(())
}

fn legacy_or_std_prefix(legacy: Option<u8>, std: Option<u8>, label: &str) -> Option<u32> {
    let value = if label.eq_ignore_ascii_case("legacy") {
        legacy.or(std)
    } else {
        std.or(legacy)
    };
    value.map(u32::from)
}
