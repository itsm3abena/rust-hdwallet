use crate::hdwallet::exceptions::SeedError;
use crate::hdwallet::mnemonics::imnemonic::IMnemonic;
use crate::hdwallet::mnemonics::slip39::SLIP39Mnemonic;
use crate::hdwallet::seeds::iseed::ISeed;

/// The master secret recovered from SLIP39 shares, used directly as the BIP32 seed.
pub struct SLIP39Seed {
    seed: String,
}

impl SLIP39Seed {
    pub const LENGTHS: [usize; 6] = [32, 40, 48, 56, 64, 128];

    pub fn from_mnemonic_with_passphrase(
        mnemonic: &str,
        passphrase: Option<&str>,
    ) -> Result<String, SeedError> {
        SLIP39Mnemonic::decode_with_passphrase(mnemonic, passphrase.unwrap_or_default())
            .map(hex::encode)
            .map_err(SeedError::from)
    }
}

impl ISeed for SLIP39Seed {
    const LENGTH: usize = 32;

    fn new(seed: String) -> Self {
        Self { seed }
    }

    fn name() -> &'static str {
        "SLIP39"
    }

    fn is_valid(seed: &str) -> bool {
        Self::LENGTHS.contains(&seed.len()) && seed.bytes().all(|byte| byte.is_ascii_hexdigit())
    }

    fn seed(&self) -> &str {
        &self.seed
    }

    fn from_mnemonic(mnemonic: &dyn IMnemonic) -> Result<String, SeedError> {
        Self::from_mnemonic_with_passphrase(&mnemonic.mnemonic(), None)
    }
}
