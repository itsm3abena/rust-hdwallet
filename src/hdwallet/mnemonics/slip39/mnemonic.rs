use std::collections::HashMap;

use super::shamir::{combine, split, Share};
use crate::hdwallet::entropies::{IEntropy, SLIP39Entropy};
use crate::hdwallet::exceptions::MnemonicError;
use crate::hdwallet::mnemonics::bip39::BIP39Mnemonic;
use crate::hdwallet::mnemonics::imnemonic::IMnemonic;
use crate::hdwallet::utils::parse_wordlist_text;

/// Words of every share.
pub struct SLIP39MnemonicWords;

impl SLIP39MnemonicWords {
    pub const TWENTY: usize = 20;
    pub const TWENTY_THREE: usize = 23;
    pub const TWENTY_SEVEN: usize = 27;
    pub const THIRTY: usize = 30;
    pub const THIRTY_THREE: usize = 33;
    pub const FIFTY_NINE: usize = 59;
}

pub struct SLIP39MnemonicLanguages;

impl SLIP39MnemonicLanguages {
    pub const ENGLISH: &'static str = "english";
}

/// How a master secret is split into shares, a single 1-of-1 share by default.
#[derive(Clone, Debug)]
pub struct SLIP39Options {
    /// How many groups are needed to recover the secret.
    pub group_threshold: usize,
    /// The (threshold, count) of every group.
    pub groups: Vec<(usize, usize)>,
    /// Encrypts the master secret.
    pub passphrase: String,
    /// Whether more shares can be added later for the same secret.
    pub extendable: bool,
    /// The PBKDF2 iteration exponent of the encryption, 0 to 15.
    pub iteration_exponent: u8,
}

impl Default for SLIP39Options {
    fn default() -> Self {
        Self {
            group_threshold: 1,
            groups: vec![(1, 1)],
            passphrase: String::new(),
            extendable: true,
            iteration_exponent: 1,
        }
    }
}

/// SLIP39 (Shamir's Secret-Sharing for Mnemonic Codes): a master secret is split into shares,
/// optionally in groups, and any threshold of them recovers it.
///
/// A mnemonic holds one or more shares, one share per line. The recovered master secret is used
/// directly as the BIP32 seed, as Trezor and other SLIP39 wallets do. To back up a BIP39 mnemonic
/// instead, use [`Self::from_bip39`] and recover the same words with [`Self::to_bip39`].
#[derive(Clone, Debug)]
pub struct SLIP39Mnemonic {
    shares: Vec<String>,
}

impl SLIP39Mnemonic {
    pub const WORDS_LIST_NUMBER: usize = 1024;

    /// Loads enough shares to recover the master secret, one per line.
    pub fn new(mnemonic: &str) -> Result<Self, MnemonicError> {
        let shares = <Self as IMnemonic>::normalize(mnemonic);
        Self::decode(&shares)?;
        Ok(Self { shares })
    }

    pub fn shares(&self) -> &[String] {
        &self.shares
    }

    /// Splits the entropy (master secret) into shares, one per line, group by group.
    pub fn from_entropy_with_options(
        entropy: &[u8],
        options: &SLIP39Options,
    ) -> Result<String, MnemonicError> {
        if !SLIP39Entropy.is_valid_bytes_strength(entropy.len()) {
            return Err(MnemonicError::simple("Wrong entropy strength"));
        }
        let shares = split(
            entropy,
            options.group_threshold,
            &options.groups,
            &options.passphrase,
            options.extendable,
            options.iteration_exponent,
            &Self::get_words_list_by_language(SLIP39MnemonicLanguages::ENGLISH)?,
        )?;
        Ok(shares.join("\n"))
    }

    /// Generates a random master secret and splits it into shares of the given words.
    pub fn from_words_with_options(
        words: usize,
        options: &SLIP39Options,
    ) -> Result<String, MnemonicError> {
        let position = Self::words_list()
            .iter()
            .position(|valid| *valid == words)
            .ok_or_else(|| MnemonicError::simple("Invalid mnemonic words number"))?;
        let entropy = SLIP39Entropy
            .generate(SLIP39Entropy.strengths()[position])
            .map_err(|error| MnemonicError::simple(&error.to_string()))?;
        let entropy = hex::decode(entropy).map_err(|error| MnemonicError::simple(&error.to_string()))?;
        Self::from_entropy_with_options(&entropy, options)
    }

    /// Recovers the entropy (master secret) from enough shares, more than enough are fine.
    ///
    /// A wrong passphrase can't be detected, it recovers a different master secret.
    pub fn decode_with_passphrase(mnemonic: &str, passphrase: &str) -> Result<Vec<u8>, MnemonicError> {
        let words = Self::get_words_list_by_language(SLIP39MnemonicLanguages::ENGLISH)?;
        let positions = word_positions(&words);
        let shares = <Self as IMnemonic>::normalize(mnemonic)
            .iter()
            .map(|share| Share::parse(share, &positions))
            .collect::<Result<Vec<_>, _>>()?;
        combine(shares, passphrase)
    }

    /// Checks a single share: its words, layout and checksum.
    pub fn is_valid_share(share: &str) -> bool {
        Self::get_words_list_by_language(SLIP39MnemonicLanguages::ENGLISH)
            .is_ok_and(|words| Share::parse(&share.to_lowercase(), &word_positions(&words)).is_ok())
    }

    /// Backs up a BIP39 mnemonic as shares of its entropy.
    ///
    /// The shares are a backup of the BIP39 words: used directly as SLIP39 shares, they open a
    /// different wallet.
    pub fn from_bip39(mnemonic: &str, options: &SLIP39Options) -> Result<String, MnemonicError> {
        let words = BIP39Mnemonic::normalize(mnemonic);
        Self::from_entropy_with_options(&BIP39Mnemonic::decode(&words)?, options)
    }

    /// Recovers the BIP39 mnemonic that was backed up with [`Self::from_bip39`].
    pub fn to_bip39(
        mnemonic: &str,
        passphrase: &str,
        language: &str,
    ) -> Result<String, MnemonicError> {
        let entropy = Self::decode_with_passphrase(mnemonic, passphrase)?;
        BIP39Mnemonic::from_entropy(&entropy, language)
    }

    /// Parses groups like `2/3,3/5` into (threshold, count) pairs.
    pub fn parse_groups(groups: &str) -> Result<Vec<(usize, usize)>, MnemonicError> {
        let parsed = groups
            .split(',')
            .map(str::trim)
            .filter(|group| !group.is_empty())
            .map(|group| {
                let (threshold, count) = group.split_once('/')?;
                let threshold: usize = threshold.trim().parse().ok()?;
                let count: usize = count.trim().parse().ok()?;
                (1..=count).contains(&threshold).then_some((threshold, count))
            })
            .collect::<Option<Vec<_>>>()
            .filter(|groups| !groups.is_empty());
        parsed.ok_or_else(|| {
            MnemonicError::new(
                "Invalid SLIP39 groups",
                None,
                Some("threshold/count with threshold <= count, e.g. 2/3,3/5"),
                Some(groups),
            )
        })
    }
}

fn word_positions(words: &[String]) -> HashMap<&str, u16> {
    words.iter().map(String::as_str).zip(0..).collect()
}

impl IMnemonic for SLIP39Mnemonic {
    fn name() -> &'static str {
        "SLIP39"
    }

    fn from_words(words: usize, language: &str) -> Result<String, MnemonicError> {
        Self::get_words_list_by_language(language)?;
        Self::from_words_with_options(words, &SLIP39Options::default())
    }

    fn from_entropy(entropy: &[u8], language: &str) -> Result<String, MnemonicError> {
        Self::get_words_list_by_language(language)?;
        Self::from_entropy_with_options(entropy, &SLIP39Options::default())
    }

    fn encode(entropy: &[u8], language: &str) -> Result<String, MnemonicError> {
        Self::from_entropy(entropy, language)
    }

    /// Recovers the master secret without a passphrase, every item is a share.
    fn decode(shares: &[String]) -> Result<Vec<u8>, MnemonicError> {
        Self::decode_with_passphrase(&shares.join("\n"), "")
    }

    fn mnemonic(&self) -> String {
        self.shares.join("\n")
    }

    fn language(&self) -> &str {
        SLIP39MnemonicLanguages::ENGLISH
    }

    fn words(&self) -> usize {
        self.shares[0].split(' ').count()
    }

    fn words_list() -> &'static [usize] {
        &[
            SLIP39MnemonicWords::TWENTY,
            SLIP39MnemonicWords::TWENTY_THREE,
            SLIP39MnemonicWords::TWENTY_SEVEN,
            SLIP39MnemonicWords::THIRTY,
            SLIP39MnemonicWords::THIRTY_THREE,
            SLIP39MnemonicWords::FIFTY_NINE,
        ]
    }

    fn languages() -> &'static [&'static str] {
        &[SLIP39MnemonicLanguages::ENGLISH]
    }

    fn wordlist_path() -> HashMap<&'static str, &'static str> {
        HashMap::from([(SLIP39MnemonicLanguages::ENGLISH, "slip39/wordlist/english.txt")])
    }

    /// Splits shares separated by new lines, commas or semicolons, in lower case with single spaces.
    fn normalize(mnemonic: &str) -> Vec<String> {
        mnemonic
            .split(['\n', '\r', ',', ';'])
            .map(|share| share.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|share| !share.is_empty())
            .collect()
    }

    fn get_words_list_by_language(language: &str) -> Result<Vec<String>, MnemonicError> {
        if language != SLIP39MnemonicLanguages::ENGLISH {
            return Err(MnemonicError::simple(&format!("Unknown SLIP39 language: {language}")));
        }
        let words = parse_wordlist_text(include_str!("wordlist/english.txt"));
        if words.len() != Self::WORDS_LIST_NUMBER {
            return Err(MnemonicError::simple("Invalid SLIP39 wordlist length"));
        }
        Ok(words)
    }

    fn find_language(shares: &[String]) -> Result<(Vec<String>, String), MnemonicError> {
        let words = Self::get_words_list_by_language(SLIP39MnemonicLanguages::ENGLISH)?;
        let positions = word_positions(&words);
        let known = shares
            .iter()
            .flat_map(|share| share.split_whitespace())
            .all(|word| positions.contains_key(word));
        if !known {
            return Err(MnemonicError::simple("Not a valid SLIP39 english mnemonic"));
        }
        Ok((words, SLIP39MnemonicLanguages::ENGLISH.to_string()))
    }
}
