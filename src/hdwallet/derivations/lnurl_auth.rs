use std::fmt;

use crate::hdwallet::crypto::hmac_sha256;
use crate::hdwallet::exceptions::DerivationError;
use crate::hdwallet::utils::hex_to_bytes;

use super::iderivation::{DerivationData, DerivationStep, IDerivation};

const PURPOSE: u32 = 138;
const HARDENED_OFFSET: u32 = 0x8000_0000;
const HASHING_KEY_PATH: &str = "m/138'/0";

/// LNURL-auth (LUD-05) linking key derivation for BIP32 based wallets.
///
/// A wallet has one `hashingKey` at `m/138'/0`. The first 16 bytes of
/// HMAC-SHA256(`hashingKey`, domain) are read as four big-endian `u32` indexes,
/// which give the service specific `linkingKey` path
/// `m/138'/<long1>/<long2>/<long3>/<long4>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LnurlAuthDerivation {
    data: DerivationData,
}

impl LnurlAuthDerivation {
    /// The `hashingKey` path `m/138'/0`, or an already known `linkingKey` path.
    pub fn new(path: Option<&str>) -> Result<Self, DerivationError> {
        let data = DerivationData::new(Some(path.unwrap_or(HASHING_KEY_PATH)), None)?;
        let purpose = DerivationStep::Index {
            index: PURPOSE,
            hardened: true,
        };
        if data.derivations().first() != Some(&purpose) {
            return Err(DerivationError::new(
                "Bad LNURL-auth derivation purpose",
                None,
                Some("m/138'"),
                Some(data.path()),
            ));
        }
        Ok(Self { data })
    }

    /// The `linkingKey` path of a service domain name.
    ///
    /// `hashing_key` is the hex private key derived at [`Self::hashing_key_path`].
    pub fn from_hashing_key(hashing_key: &str, domain: &str) -> Result<Self, DerivationError> {
        let key = hex_to_bytes(hashing_key).map_err(|_| {
            DerivationError::new(
                "Bad hashing key, it must be a hex string or bytes",
                None,
                None,
                None,
            )
        })?;
        Self::from_hashing_key_bytes(&key, domain)
    }

    /// Same as [`Self::from_hashing_key`], with the raw 32 bytes of the key.
    pub fn from_hashing_key_bytes(
        hashing_key: &[u8],
        domain: &str,
    ) -> Result<Self, DerivationError> {
        if domain.is_empty() {
            return Err(DerivationError::new("Domain name is required", None, None, None));
        }
        if hashing_key.len() != 32 {
            return Err(DerivationError::new(
                "Bad hashing key length",
                None,
                Some("32"),
                Some(&hashing_key.len().to_string()),
            ));
        }

        let digest = hmac_sha256(hashing_key, domain.as_bytes());
        let mut indexes = vec![PURPOSE + HARDENED_OFFSET];
        indexes.extend(
            digest[..16]
                .chunks_exact(4)
                .map(|chunk| u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])),
        );
        Ok(Self {
            data: DerivationData::new(None, Some(&indexes))?,
        })
    }

    pub fn hashing_key_path() -> &'static str {
        HASHING_KEY_PATH
    }

    /// Resets the path to the `hashingKey` path.
    pub fn clean(&mut self) -> Result<&mut Self, DerivationError> {
        self.do_clean()?;
        Ok(self)
    }

    fn do_clean(&mut self) -> Result<(), DerivationError> {
        self.data = DerivationData::new(Some(HASHING_KEY_PATH), None)?;
        Ok(())
    }
}

impl IDerivation for LnurlAuthDerivation {
    fn name() -> &'static str {
        "LNURL-Auth"
    }

    fn data(&self) -> &DerivationData {
        &self.data
    }

    fn data_mut(&mut self) -> &mut DerivationData {
        &mut self.data
    }

    fn clean(&mut self) -> Result<(), DerivationError> {
        self.do_clean()
    }

    fn purpose(&self) -> Option<u32> {
        Some(PURPOSE)
    }
}

impl fmt::Display for LnurlAuthDerivation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.data.fmt(f)
    }
}
