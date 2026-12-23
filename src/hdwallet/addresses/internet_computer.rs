use crate::hdwallet::crypto::{crc32, sha224};
use crate::hdwallet::cryptocurrencies::internet_computer::InternetComputer;
use crate::hdwallet::eccs::{
    validate_and_get_public_key, IPublicKey, PublicKeyInput, Slip10Secp256k1PublicKey,
};
use crate::hdwallet::exceptions::PublicKeyError;
use crate::hdwallet::libs::base32;

use super::iaddress::{
    AddressDecodeResult, AddressEncodeResult, AddressSchemeError, DecodeKwargs, EncodeKwargs,
    EncodePublicKey, IAddress,
};

const CHECKSUM_LEN: usize = 4;
const PRINCIPAL_LEN: usize = 29;
const ACCOUNT_ID_HEX_LEN: usize = 64;
const PRINCIPAL_GROUP_LEN: usize = 5;
const BASE32_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz234567";

/// Internet Computer address of a secp256k1 public key, as an account identifier (`account-id`,
/// 64 hex characters, the default) or as a principal (`principal`, dash-separated base32 text):
/// <https://internetcomputer.org/docs/references/ledger>
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct InternetComputerAddress;

impl InternetComputerAddress {
    pub const REGISTRY_NAME: &'static str = "Internet-Computer";

    /// Whether the address type is a principal, `false` for an account identifier.
    fn is_principal(address_type: Option<&str>) -> Result<bool, AddressSchemeError> {
        match address_type.unwrap_or(InternetComputer::ACCOUNT_ID) {
            InternetComputer::ACCOUNT_ID => Ok(false),
            InternetComputer::PRINCIPAL => Ok(true),
            other => Err(AddressSchemeError::Msg(format!(
                "Invalid {} address type (expected: {}, {}, got: {other})",
                Self::REGISTRY_NAME,
                InternetComputer::ACCOUNT_ID,
                InternetComputer::PRINCIPAL
            ))),
        }
    }

    /// Self-authenticating principal of a public key: the SHA-224 hash of the DER-encoded public
    /// key, followed by the tag `0x02`.
    pub fn principal(
        public_key: PublicKeyInput<'_, Slip10Secp256k1PublicKey>,
    ) -> Result<Vec<u8>, AddressSchemeError> {
        let pk = validate_and_get_public_key(public_key)
            .map_err(|e: PublicKeyError| AddressSchemeError::Msg(e.to_string()))?;
        let mut der = InternetComputer::DER_PUBLIC_KEY_PREFIX.to_vec();
        der.extend_from_slice(&pk.raw_uncompressed());
        let mut principal = sha224(der);
        principal.push(InternetComputer::SELF_AUTHENTICATING_TAG);
        Ok(principal)
    }

    /// Account identifier of a principal and subaccount (zeros for the default account): the
    /// big-endian CRC-32 of the SHA-224 hash, followed by the hash.
    #[must_use]
    pub fn account_id(principal: &[u8], subaccount: &[u8; 32]) -> Vec<u8> {
        Self::with_checksum(&sha224(
            [InternetComputer::ACCOUNT_ID_DOMAIN_SEPARATOR, principal, subaccount].concat(),
        ))
    }

    fn with_checksum(data: &[u8]) -> Vec<u8> {
        let mut out = crc32(data);
        out.extend_from_slice(data);
        out
    }

    /// Checks the leading CRC-32 and returns the data after it.
    fn verify_checksum(decoded: &[u8]) -> Result<&[u8], AddressSchemeError> {
        let (checksum, data) = decoded.split_at(CHECKSUM_LEN);
        let checksum_got = crc32(data);
        if checksum != checksum_got {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid checksum (expected: {}, got: {})",
                hex::encode(checksum_got),
                hex::encode(checksum)
            )));
        }
        Ok(data)
    }

    /// Joins groups of five characters with dashes.
    fn group(text: &str) -> Vec<u8> {
        text.as_bytes().chunks(PRINCIPAL_GROUP_LEN).collect::<Vec<_>>().join(&b'-')
    }

    fn decode_account_id(address: &str) -> AddressDecodeResult {
        if address.len() != ACCOUNT_ID_HEX_LEN {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid length (expected: {ACCOUNT_ID_HEX_LEN}, got: {})",
                address.len()
            )));
        }
        let decoded = hex::decode(address).map_err(|_| {
            AddressSchemeError::Msg(format!(
                "Invalid {} account identifier, not a hex string",
                Self::REGISTRY_NAME
            ))
        })?;
        Ok(hex::encode(Self::verify_checksum(&decoded)?))
    }

    fn decode_principal(address: &str) -> AddressDecodeResult {
        let text = address.replace('-', "");
        if address.as_bytes() != Self::group(&text) || text != text.to_lowercase() {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid {} principal, not lowercase groups of five characters",
                Self::REGISTRY_NAME
            )));
        }
        let decoded = base32::decode(&text, Some(BASE32_ALPHABET))
            .ok()
            .and_then(|decoded| hex::decode(decoded).ok())
            .ok_or_else(|| {
                AddressSchemeError::Msg(format!(
                    "Invalid {} principal, not lowercase base32",
                    Self::REGISTRY_NAME
                ))
            })?;
        let expected_length = CHECKSUM_LEN + PRINCIPAL_LEN;
        if decoded.len() != expected_length {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid length (expected: {expected_length}, got: {})",
                decoded.len()
            )));
        }
        let (hash, tag) = Self::verify_checksum(&decoded)?.split_at(PRINCIPAL_LEN - 1);
        if tag != [InternetComputer::SELF_AUTHENTICATING_TAG] {
            return Err(AddressSchemeError::Msg(format!(
                "Invalid principal tag (expected: {:#04x}, got: {:#04x})",
                InternetComputer::SELF_AUTHENTICATING_TAG,
                tag[0]
            )));
        }
        Ok(hex::encode(hash))
    }
}

impl IAddress for InternetComputerAddress {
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
        let principal = Self::principal(input)?;
        if !Self::is_principal(kwargs.address_type)? {
            return Ok(hex::encode(Self::account_id(&principal, &[0; 32])));
        }

        let payload = hex::encode(Self::with_checksum(&principal));
        let text = base32::encode_no_padding(&payload, Some(BASE32_ALPHABET))
            .map_err(|e| AddressSchemeError::Msg(e.to_string()))?;
        String::from_utf8(Self::group(&text)).map_err(|e| AddressSchemeError::Msg(e.to_string()))
    }

    /// An account identifier decodes into its SHA-224 hash, and a principal into the SHA-224 hash
    /// of the DER-encoded public key; neither can be turned back into the public key.
    fn decode(&self, address: &str, kwargs: &DecodeKwargs) -> AddressDecodeResult {
        if Self::is_principal(kwargs.address_type)? {
            Self::decode_principal(address)
        } else {
            Self::decode_account_id(address)
        }
    }
}
