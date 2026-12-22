use crate::hdwallet::crypto::blake2b_512;
use crate::hdwallet::cryptocurrencies::polkadot::{Mainnet, Polkadot};
use crate::hdwallet::eccs::{
    validate_and_get_public_key, IPublicKey, PublicKeyInput, Slip10Ed25519PublicKeyStd,
};
use crate::hdwallet::exceptions::PublicKeyError;
use crate::hdwallet::hds::substrate::{SubstrateHd, ECC_NAME as SR25519, PUBLIC_KEY_LENGTH};
use crate::hdwallet::libs::base58;

use super::iaddress::{
    AddressDecodeResult, AddressEncodeResult, AddressSchemeError, DecodeKwargs, EncodeKwargs,
    EncodePublicKey, IAddress,
};

/// SS58 address of an Ed25519 account. The `public_key_address_prefix` is the SS58 address format
/// (network identifier), `0` for Polkadot, `2` for Kusama and `42` for generic Substrate. Sr25519
/// accounts, from the Substrate HD, use [`PolkadotAddress::encode_sr25519`] and
/// [`PolkadotAddress::decode_sr25519`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PolkadotAddress;

impl PolkadotAddress {
    pub const REGISTRY_NAME: &'static str = "Polkadot";

    /// Encodes a 32-byte Sr25519 public key, from bytes or hex, with an optional `0x` prefix.
    pub fn encode_sr25519(
        public_key: EncodePublicKey<'_>,
        public_key_address_prefix: Option<u32>,
    ) -> AddressEncodeResult {
        let bytes = match public_key {
            EncodePublicKey::Bytes(bytes) => bytes.to_vec(),
            EncodePublicKey::Str(text) => hex::decode(text.trim().trim_start_matches("0x"))
                .map_err(|e| AddressSchemeError::Msg(format!("Invalid public key hex: {e}")))?,
        };
        if bytes.len() != PUBLIC_KEY_LENGTH || !SubstrateHd::is_valid_public_key(&bytes) {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid {SR25519} public key {}",
                hex::encode(&bytes)
            )));
        }
        Self::encode_payload(&bytes, public_key_address_prefix)
    }

    /// Decodes the Sr25519 public key of an address, as hex.
    pub fn decode_sr25519(address: &str, public_key_address_prefix: Option<u32>) -> AddressDecodeResult {
        let public_key = Self::decode_payload(address, public_key_address_prefix)?;
        if !SubstrateHd::is_valid_public_key(&public_key) {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid {SR25519} public key {}",
                hex::encode(&public_key)
            )));
        }
        Ok(hex::encode(public_key))
    }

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

    /// SS58 address of a 32-byte public key: format, key and checksum, in Base58.
    fn encode_payload(public_key: &[u8], prefix: Option<u32>) -> AddressEncodeResult {
        let mut data = Self::encode_prefix(prefix)?;
        data.extend_from_slice(public_key);
        let checksum = Self::compute_checksum(&data);
        data.extend_from_slice(&checksum);
        Ok(base58::encode(&data, None))
    }

    /// The 32-byte public key of an SS58 address, after checking its length, checksum and format.
    fn decode_payload(address: &str, prefix: Option<u32>) -> Result<Vec<u8>, AddressSchemeError> {
        let prefix = Self::encode_prefix(prefix)?;
        let decoded = base58::decode(address.as_bytes(), None)
            .map_err(|e| AddressSchemeError::Msg(e.to_string()))?;

        let expected_length = prefix.len() + PUBLIC_KEY_LENGTH + Polkadot::CHECKSUM_LENGTH;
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
        Ok(public_key.to_vec())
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
        Self::encode_payload(&pk.raw_compressed()[1..], kwargs.public_key_address_prefix)
    }

    fn decode(&self, address: &str, kwargs: &DecodeKwargs) -> AddressDecodeResult {
        let public_key = Self::decode_payload(address, kwargs.public_key_address_prefix)?;
        if !Slip10Ed25519PublicKeyStd::is_valid_bytes(&public_key) {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid {} public key {}",
                Slip10Ed25519PublicKeyStd::ecc_name(),
                hex::encode(&public_key)
            )));
        }
        Ok(hex::encode(public_key))
    }
}
