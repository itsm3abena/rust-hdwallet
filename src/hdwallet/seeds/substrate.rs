use unicode_normalization::UnicodeNormalization;

use crate::hdwallet::exceptions::SeedError;
use crate::hdwallet::mnemonics::bip39::BIP39Mnemonic;
use crate::hdwallet::mnemonics::imnemonic::IMnemonic;
use crate::hdwallet::seeds::iseed::ISeed;
use crate::hdwallet::utils::pbkdf2_hmac_sha512;

/// Seed of Substrate wallets (`substrate-bip39`), such as Polkadot.js and `subkey`.
///
/// It runs PBKDF2-HMAC-SHA512 over the BIP39 entropy rather than over the phrase, so the same
/// mnemonic gives a different seed than [`BIP39Seed`](super::BIP39Seed). The passphrase plays
/// the role of the `///password` of a Substrate secret URI. The first 32 bytes are the Sr25519
/// mini secret.
pub struct SubstrateSeed {
    seed: String,
}

impl ISeed for SubstrateSeed {
    const LENGTH: usize = 128;

    fn new(seed: String) -> Self {
        Self { seed }
    }

    fn name() -> &'static str {
        "Substrate"
    }

    fn seed(&self) -> &str {
        &self.seed
    }

    fn from_mnemonic(mnemonic: &dyn IMnemonic) -> Result<String, SeedError> {
        Self::from_mnemonic_with_passphrase(&mnemonic.mnemonic(), None)
    }
}

impl SubstrateSeed {
    const SEED_SALT_MODIFIER: &'static str = "mnemonic";
    const SEED_PBKDF2_ROUNDS: u32 = 2048;

    pub fn from_mnemonic_with_passphrase(
        mnemonic: &str,
        passphrase: Option<&str>,
    ) -> Result<String, SeedError> {
        let words: Vec<String> = mnemonic.split_whitespace().map(str::to_string).collect();
        let entropy = BIP39Mnemonic::decode(&words)
            .map_err(|error| SeedError::new(&error.to_string(), None, None, None))?;
        Ok(Self::from_entropy(&entropy, passphrase))
    }

    #[must_use]
    pub fn from_entropy(entropy: &[u8], passphrase: Option<&str>) -> String {
        let salt = format!(
            "{}{}",
            Self::SEED_SALT_MODIFIER,
            passphrase.unwrap_or("").nfkd().collect::<String>()
        );
        hex::encode(pbkdf2_hmac_sha512(
            entropy,
            salt.as_bytes(),
            Self::SEED_PBKDF2_ROUNDS,
            64,
        ))
    }
}
