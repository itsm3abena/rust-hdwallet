use regex::Regex;

use crate::hdwallet::exceptions::SeedError;
use crate::hdwallet::mnemonics::imnemonic::IMnemonic;
use crate::hdwallet::mnemonics::monero::{MoneroMnemonic, mnemonic::normalize_word};
use crate::hdwallet::seeds::iseed::ISeed;

pub struct MoneroSeed {
    seed: String,
}

impl ISeed for MoneroSeed {
    const LENGTH: usize = 32;

    fn new(seed: String) -> Self {
        Self { seed }
    }

    fn name() -> &'static str {
        "Monero"
    }

    fn is_valid(seed: &str) -> bool {
        let re = Regex::new(r"^[0-9a-fA-F]+$").unwrap();
        if !re.is_match(seed) {
            return false;
        }
        matches!(seed.len(), 32 | 64)
    }

    fn seed(&self) -> &str {
        &self.seed
    }

    fn from_mnemonic(mnemonic: &dyn IMnemonic) -> Result<String, SeedError> {
        Self::from_mnemonic_phrase(&mnemonic.mnemonic())
    }
}

impl MoneroSeed {
    pub fn from_mnemonic_phrase(phrase: &str) -> Result<String, SeedError> {
        let words: Vec<String> = phrase
            .split_whitespace()
            .map(normalize_word)
            .collect();

        if !MoneroMnemonic::words_list().contains(&words.len()) {
            return Err(SeedError::new(
                &format!("Invalid {} mnemonic words", Self::name()),
                None,
                None,
                None,
            ));
        }

        let entropy = MoneroMnemonic::parse_phrase(phrase)
            .map_err(|e| SeedError::new(&e.to_string(), None, None, None))?;

        Ok(hex::encode(entropy))
    }
}
