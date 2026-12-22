use std::fmt;

use crate::hdwallet::exceptions::DerivationError;
use crate::hdwallet::hds::substrate::parse_path;

use super::iderivation::{DerivationData, IDerivation};

/// Substrate derivation path of `//hard` and `/soft` junctions, such as `//polkadot//0/1`, for
/// the Substrate (Sr25519) HD. The empty path is the root key, the default of Polkadot.js.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubstrateDerivation {
    data: DerivationData,
}

impl SubstrateDerivation {
    pub fn new(path: Option<&str>) -> Result<Self, DerivationError> {
        let path = path.unwrap_or("");
        parse_path(path).map_err(|error| DerivationError::new(&error.to_string(), None, None, None))?;
        Ok(Self {
            data: DerivationData::from_raw_path(path),
        })
    }
}

impl IDerivation for SubstrateDerivation {
    fn name() -> &'static str {
        "Substrate"
    }

    fn data(&self) -> &DerivationData {
        &self.data
    }

    fn data_mut(&mut self) -> &mut DerivationData {
        &mut self.data
    }

    fn clean(&mut self) -> Result<(), DerivationError> {
        self.data = DerivationData::from_raw_path("");
        Ok(())
    }
}

impl fmt::Display for SubstrateDerivation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.data.path())
    }
}
