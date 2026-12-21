use crate::hdwallet::crypto::blake2b_512;
use crate::hdwallet::cryptocurrencies::polkadot::{Mainnet, Polkadot};
use crate::hdwallet::eccs::{
    validate_and_get_public_key, IPublicKey, PublicKeyInput, Slip10Ed25519PublicKeyStd,
};
use crate::hdwallet::exceptions::PublicKeyError;
use crate::hdwallet::libs::base58;

use super::iaddress::{
    AddressDecodeResult, AddressEncodeResult, AddressSchemeError, DecodeKwargs, EncodeKwargs,
    EncodePublicKey, IAddress,
};

/// SS58 address of an Ed25519 account. The `public_key_address_prefix` is the SS58 address format
/// (network identifier), `0` for Polkadot, `2` for Kusama and `42` for generic Substrate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PolkadotAddress;

impl PolkadotAddress {
    pub const REGISTRY_NAME: &'static str = "Polkadot";

    /// SS58 checksum of the address format and public key bytes.
    fn compute_checksum(data: &[u8]) -> Vec<u8> {
        let mut checksum = blake2b_512([Polkadot::CHECKSUM_PREFIX, data].concat());
        checksum.truncate(Polkadot::CHECKSUM_LENGTH);
        checksum
    }

    /// Encodes an SS58 address format, as one byte up to 63 and as two bytes from 64 to 16383.
    fn encode_prefix(prefix: Option<u32>) -> Result<Vec<u8>, AddressSchemeError> {
        let prefix = prefix.unwrap_or(Mainnet::PUBLIC_KEY_ADDRESS_PREFIX);
        match prefix {
            // 46 and 47 are reserved
            46 | 47 | 16384.. => Err(AddressSchemeError::Msg(format!(
                "Invalid SS58 address format (expected: 0-16383 except 46 and 47, got: {prefix})"
            ))),
            0..=63 => Ok(vec![prefix as u8]),
            _ => Ok(vec![
                ((prefix & 0xfc) >> 2) as u8 | 0x40,
                (prefix >> 8) as u8 | ((prefix & 0x03) << 6) as u8,
            ]),
        }
    }
}

impl IAddress for PolkadotAddress {
    fn name(&self) -> &'static str {
        Self::REGISTRY_NAME
    }

    fn encode(
        &self,
        public_key: EncodePublicKey<'_>,
        kwargs: &EncodeKwargs<'_>,
    ) -> AddressEncodeResult {
        let input = match public_key {
            EncodePublicKey::Bytes(b) => PublicKeyInput::Bytes(b),
            EncodePublicKey::Str(s) => PublicKeyInput::Hex(s),
        };
        let pk = validate_and_get_public_key::<Slip10Ed25519PublicKeyStd>(input).map_err(
            |e: PublicKeyError| AddressSchemeError::Msg(e.to_string()),
        )?;

        let mut data = Self::encode_prefix(kwargs.public_key_address_prefix)?;
        data.extend_from_slice(&pk.raw_compressed()[1..]);
        let checksum = Self::compute_checksum(&data);
        data.extend_from_slice(&checksum);
        Ok(base58::encode(&data, None))
    }

    fn decode(&self, address: &str, kwargs: &DecodeKwargs) -> AddressDecodeResult {
        let prefix = Self::encode_prefix(kwargs.public_key_address_prefix)?;
        let decoded = base58::decode(address.as_bytes(), None)
            .map_err(|e| AddressSchemeError::Msg(e.to_string()))?;

        let expected_length = prefix.len() + Slip10Ed25519PublicKeyStd::compressed_len() - 1
            + Polkadot::CHECKSUM_LENGTH;
        if decoded.len() != expected_length {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid length (expected: {expected_length}, got: {})",
                decoded.len()
            )));
        }

        let (data, checksum) = decoded.split_at(expected_length - Polkadot::CHECKSUM_LENGTH);
        let checksum_got = Self::compute_checksum(data);
        if checksum != checksum_got {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid checksum (expected: {}, got: {})",
                hex::encode(checksum_got),
                hex::encode(checksum)
            )));
        }

        let (prefix_got, public_key) = data.split_at(prefix.len());
        if prefix_got != prefix {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid prefix (expected: {}, got: {})",
                hex::encode(prefix),
                hex::encode(prefix_got)
            )));
        }

        if !Slip10Ed25519PublicKeyStd::is_valid_bytes(public_key) {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid {} public key {}",
                Slip10Ed25519PublicKeyStd::ecc_name(),
                hex::encode(public_key)
            )));
        }

        Ok(hex::encode(public_key))
    }
}
