use super::IEntropy;

pub struct SLIP39EntropyStrengths;

impl SLIP39EntropyStrengths {
    pub const ONE_HUNDRED_TWENTY_EIGHT: usize = 128;
    pub const ONE_HUNDRED_SIXTY: usize = 160;
    pub const ONE_HUNDRED_NINETY_TWO: usize = 192;
    pub const TWO_HUNDRED_TWENTY_FOUR: usize = 224;
    pub const TWO_HUNDRED_FIFTY_SIX: usize = 256;
    pub const FIVE_HUNDRED_TWELVE: usize = 512;
}

/// The master secret that is split into SLIP39 shares.
#[derive(Clone, Copy, Default)]
pub struct SLIP39Entropy;

impl IEntropy for SLIP39Entropy {
    fn name(&self) -> &'static str {
        "SLIP39"
    }

    fn strengths(&self) -> &'static [usize] {
        &[
            SLIP39EntropyStrengths::ONE_HUNDRED_TWENTY_EIGHT,
            SLIP39EntropyStrengths::ONE_HUNDRED_SIXTY,
            SLIP39EntropyStrengths::ONE_HUNDRED_NINETY_TWO,
            SLIP39EntropyStrengths::TWO_HUNDRED_TWENTY_FOUR,
            SLIP39EntropyStrengths::TWO_HUNDRED_FIFTY_SIX,
            SLIP39EntropyStrengths::FIVE_HUNDRED_TWELVE,
        ]
    }
}
