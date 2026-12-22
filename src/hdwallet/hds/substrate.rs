//! Sr25519 (Schnorrkel on Ristretto25519) keys with Substrate hierarchical derivation, the
//! scheme Polkadot.js, Talisman, SubWallet and `subkey` use for Polkadot accounts.
//!
//! The 32-byte mini secret (the first half of the [`SubstrateSeed`]) expands to a keypair in
//! Ed25519 mode. A derivation path is a list of junctions: `//hard` hashes the secret key, so
//! only the private key can follow it, while `/soft` adds a scalar to both keys, so a public key
//! can follow it too. A junction that parses as a `u64` is encoded as a number, any other as a
//! string, the same as `sp-core`'s `DeriveJunction`.
//!
//! A soft junction derives the nonce half of the secret key from the parent secret key and
//! nonce. Schnorrkel also mixes in fresh randomness there by default, so `sp-core` gives a
//! different nonce on each run, although every nonce signs validly. This HD mixes in nothing,
//! so a path always gives the same secret key. Public keys and addresses are the same either way.
//!
//! [`SubstrateSeed`]: crate::hdwallet::seeds::SubstrateSeed

use blake2::digest::{Update, VariableOutput};
use blake2::Blake2bVar;
use schnorrkel::derive::{ChainCode, Derivation};
use schnorrkel::{ExpansionMode, Keypair, MiniSecretKey, PublicKey, SecretKey};
use rand::{CryptoRng, RngCore};
use zeroize::Zeroizing;

use crate::hdwallet::exceptions::{Error, Result};
use crate::hdwallet::hds::ihd::Ihd;

const CHAIN_CODE_LENGTH: usize = 32;
pub const MINI_SECRET_LENGTH: usize = 32;
pub const SECRET_KEY_LENGTH: usize = 64;
pub const PUBLIC_KEY_LENGTH: usize = 32;
/// Name of the curve, shown as the `ecc` of Substrate wallet dumps.
pub const ECC_NAME: &str = "Sr25519";

/// Adds no randomness to Schnorrkel's nonce derivation, which keeps derived keys reproducible;
/// the nonce still comes from the secret key and nonce through the Merlin transcript.
struct NoRandomness;

impl RngCore for NoRandomness {
    fn next_u32(&mut self) -> u32 {
        0
    }

    fn next_u64(&mut self) -> u64 {
        0
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        dest.fill(0);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> std::result::Result<(), rand::Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for NoRandomness {}

fn error(message: &str, got: Option<&str>) -> Error {
    Error::new(message, None, None, got)
}

/// One step of a Substrate derivation path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Junction {
    pub hard: bool,
    pub chain_code: [u8; CHAIN_CODE_LENGTH],
}

impl Junction {
    /// The chain code of a junction: its SCALE encoding, zero padded, or the BLAKE2b-256 hash
    /// of the encoding when it is longer than 32 bytes.
    fn new(code: &str, hard: bool) -> Self {
        let encoded = match code.parse::<u64>() {
            Ok(number) => number.to_le_bytes().to_vec(),
            Err(_) => {
                let mut encoded = scale_compact_length(code.len());
                encoded.extend_from_slice(code.as_bytes());
                encoded
            }
        };
        let mut chain_code = [0u8; CHAIN_CODE_LENGTH];
        if encoded.len() > CHAIN_CODE_LENGTH {
            let mut hasher = Blake2bVar::new(CHAIN_CODE_LENGTH).expect("valid BLAKE2b size");
            hasher.update(&encoded);
            hasher
                .finalize_variable(&mut chain_code)
                .expect("BLAKE2b output size");
        } else {
            chain_code[..encoded.len()].copy_from_slice(&encoded);
        }
        Self { hard, chain_code }
    }
}

/// SCALE compact encoding of a string length.
fn scale_compact_length(length: usize) -> Vec<u8> {
    match length {
        0..=0x3f => vec![(length as u8) << 2],
        0x40..=0x3fff => (((length as u16) << 2) | 0b01).to_le_bytes().to_vec(),
        0x4000..=0x3fff_ffff => (((length as u32) << 2) | 0b10).to_le_bytes().to_vec(),
        _ => {
            let bytes = (length as u64).to_le_bytes();
            let used = 8 - (length as u64).leading_zeros() as usize / 8;
            let mut encoded = vec![(((used - 4) as u8) << 2) | 0b11];
            encoded.extend_from_slice(&bytes[..used]);
            encoded
        }
    }
}

/// Parses a path such as `//polkadot//0/1` into junctions; the empty path is the root key.
pub fn parse_path(path: &str) -> Result<Vec<Junction>> {
    let expected = "a path of //hard and /soft junctions, such as //polkadot//0/1";
    let mut junctions = Vec::new();
    let mut rest = path;
    while !rest.is_empty() {
        if rest.starts_with("///") {
            return Err(Error::new(
                "Substrate path passwords are not supported, use the passphrase instead",
                None,
                None,
                Some(path),
            ));
        }
        let Some(body) = rest.strip_prefix('/') else {
            return Err(Error::new("Invalid Substrate path", None, Some(expected), Some(path)));
        };
        let (hard, body) = match body.strip_prefix('/') {
            Some(body) => (true, body),
            None => (false, body),
        };
        let end = body.find('/').unwrap_or(body.len());
        let code = &body[..end];
        if code.is_empty() {
            return Err(Error::new("Empty Substrate path junction", None, Some(expected), Some(path)));
        }
        junctions.push(Junction::new(code, hard));
        rest = &body[end..];
    }
    Ok(junctions)
}

/// Sr25519 keys derived along a Substrate path.
pub struct SubstrateHd {
    /// Mini secret of the root key, when it was made from a seed.
    root_mini_secret: Option<Zeroizing<[u8; MINI_SECRET_LENGTH]>>,
    root_secret: Option<SecretKey>,
    root_public: PublicKey,
    /// Mini secret of the derived key, known while the path only has hard junctions.
    mini_secret: Option<Zeroizing<[u8; MINI_SECRET_LENGTH]>>,
    secret: Option<SecretKey>,
    public: PublicKey,
    path: String,
}

impl SubstrateHd {
    fn from_parts(
        mini_secret: Option<[u8; MINI_SECRET_LENGTH]>,
        secret: Option<SecretKey>,
        public: PublicKey,
    ) -> Self {
        let mini_secret = mini_secret.map(Zeroizing::new);
        Self {
            root_mini_secret: mini_secret.clone(),
            root_secret: secret.clone(),
            root_public: public,
            mini_secret,
            secret,
            public,
            path: String::new(),
        }
    }

    fn keypair_from_mini_secret(mini_secret: &[u8]) -> Result<Keypair> {
        let mini_secret = MiniSecretKey::from_bytes(mini_secret)
            .map_err(|e| Error::new("Invalid Sr25519 mini secret", Some(&e.to_string()), None, None))?;
        Ok(mini_secret.expand_to_keypair(ExpansionMode::Ed25519))
    }

    /// Root key from a seed: its first 32 bytes are the mini secret, so this takes both the
    /// 64-byte [`SubstrateSeed`](crate::hdwallet::seeds::SubstrateSeed) and a 32-byte raw seed.
    pub fn from_seed_bytes(seed: &[u8]) -> Result<Self> {
        if seed.len() < MINI_SECRET_LENGTH {
            return Err(Error::new(
                "Invalid Sr25519 seed length",
                None,
                Some("at least 32 bytes"),
                Some(&seed.len().to_string()),
            ));
        }
        let mut mini_secret = [0u8; MINI_SECRET_LENGTH];
        mini_secret.copy_from_slice(&seed[..MINI_SECRET_LENGTH]);
        let keypair = Self::keypair_from_mini_secret(&mini_secret)?;
        Ok(Self::from_parts(Some(mini_secret), Some(keypair.secret.clone()), keypair.public))
    }

    /// Root key from a 32-byte mini secret (a `0x` secret seed in Polkadot.js and `subkey`) or
    /// from a 64-byte Schnorrkel secret key (scalar followed by nonce).
    pub fn from_private_key_hex(private_key: &str) -> Result<Self> {
        let bytes = Zeroizing::new(
            hex::decode(private_key.trim().trim_start_matches("0x"))
                .map_err(|e| Error::new("Invalid Sr25519 private key hex", Some(&e.to_string()), None, None))?,
        );
        match bytes.len() {
            MINI_SECRET_LENGTH => Self::from_seed_bytes(&bytes),
            SECRET_KEY_LENGTH => {
                let secret = SecretKey::from_bytes(&bytes).map_err(|e| {
                    Error::new("Invalid Sr25519 secret key", Some(&e.to_string()), None, None)
                })?;
                let public = secret.to_public();
                Ok(Self::from_parts(None, Some(secret), public))
            }
            other => Err(Error::new(
                "Invalid Sr25519 private key length",
                None,
                Some("32-byte mini secret or 64-byte secret key"),
                Some(&other.to_string()),
            )),
        }
    }

    /// Watch-only root key, which can only follow soft junctions.
    pub fn from_public_key_hex(public_key: &str) -> Result<Self> {
        let bytes = hex::decode(public_key.trim().trim_start_matches("0x"))
            .map_err(|e| Error::new("Invalid Sr25519 public key hex", Some(&e.to_string()), None, None))?;
        let public = PublicKey::from_bytes(&bytes).map_err(|e| {
            Error::new("Invalid Sr25519 public key", Some(&e.to_string()), None, Some(public_key))
        })?;
        Ok(Self::from_parts(None, None, public))
    }

    /// Derives the root key along `path`, replacing any earlier derivation.
    pub fn derive_path(&mut self, path: &str) -> Result<()> {
        let junctions = parse_path(path)?;
        let mut mini_secret = self.root_mini_secret.clone();
        let mut secret = self.root_secret.clone();
        let mut public = self.root_public;
        for junction in &junctions {
            let chain_code = ChainCode(junction.chain_code);
            match (&secret, junction.hard) {
                (Some(current), true) => {
                    let (child, _) = current.hard_derive_mini_secret_key(Some(chain_code), b"");
                    let keypair = child.expand_to_keypair(ExpansionMode::Ed25519);
                    mini_secret = Some(Zeroizing::new(child.to_bytes()));
                    public = keypair.public;
                    secret = Some(keypair.secret.clone());
                }
                (Some(current), false) => {
                    let keypair = Keypair {
                        secret: current.clone(),
                        public,
                    };
                    let (child, _) = keypair.derived_key_simple_rng(chain_code, [], NoRandomness);
                    mini_secret = None;
                    public = child.public;
                    secret = Some(child.secret.clone());
                }
                (None, true) => {
                    return Err(error(
                        "Hard derivation needs the private key, a public key only follows soft junctions",
                        Some(path),
                    ));
                }
                (None, false) => {
                    public = public.derived_key_simple(chain_code, []).0;
                }
            }
        }
        self.mini_secret = mini_secret;
        self.secret = secret;
        self.public = public;
        self.path = path.to_string();
        Ok(())
    }

    pub fn clean_derivation(&mut self) {
        self.mini_secret = self.root_mini_secret.clone();
        self.secret = self.root_secret.clone();
        self.public = self.root_public;
        self.path.clear();
    }

    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    #[must_use]
    pub fn root_mini_secret(&self) -> Option<String> {
        self.root_mini_secret.as_ref().map(|key| hex::encode(key.as_slice()))
    }

    #[must_use]
    pub fn root_private_key(&self) -> Option<String> {
        self.root_secret.as_ref().map(|key| hex::encode(key.to_bytes()))
    }

    #[must_use]
    pub fn root_public_key(&self) -> String {
        hex::encode(self.root_public.to_bytes())
    }

    /// Mini secret of the derived key, which wallets import as a raw `0x` seed. Soft junctions
    /// derive the secret key directly, so after one there is none.
    #[must_use]
    pub fn mini_secret(&self) -> Option<String> {
        self.mini_secret.as_ref().map(|key| hex::encode(key.as_slice()))
    }

    /// 64-byte Schnorrkel secret key: the scalar followed by the nonce.
    #[must_use]
    pub fn private_key(&self) -> Option<String> {
        self.secret.as_ref().map(|key| hex::encode(key.to_bytes()))
    }

    #[must_use]
    pub fn public_key(&self) -> String {
        hex::encode(self.public.to_bytes())
    }

    /// Whether `bytes` is a valid Sr25519 (Ristretto25519) public key.
    #[must_use]
    pub fn is_valid_public_key(bytes: &[u8]) -> bool {
        PublicKey::from_bytes(bytes).is_ok()
    }
}

impl Ihd for SubstrateHd {
    fn registry_name(&self) -> &'static str {
        "Substrate"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junction_chain_codes() {
        let numeric = parse_path("//1").unwrap();
        assert!(numeric[0].hard);
        assert_eq!(numeric[0].chain_code[..8], 1u64.to_le_bytes());
        assert!(numeric[0].chain_code[8..].iter().all(|byte| *byte == 0));

        let text = parse_path("/Alice").unwrap();
        assert!(!text[0].hard);
        assert_eq!(text[0].chain_code[..6], [0x14, b'A', b'l', b'i', b'c', b'e']);

        // Longer than 32 bytes once encoded, so hashed
        let long = parse_path(&format!("//{}", "x".repeat(40))).unwrap();
        assert_ne!(long[0].chain_code[0], 40 << 2);

        assert!(parse_path("").unwrap().is_empty());
        assert_eq!(parse_path("//polkadot//0/1").unwrap().len(), 3);
    }

    #[test]
    fn invalid_paths() {
        for path in ["polkadot", "//", "//a///password", "//a//", "m/44'/354'"] {
            assert!(parse_path(path).is_err(), "{path}");
        }
    }

    #[test]
    fn scale_compact_lengths() {
        assert_eq!(scale_compact_length(5), [0x14]);
        assert_eq!(scale_compact_length(64), [0x01, 0x01]);
        assert_eq!(scale_compact_length(16384), [0x02, 0x00, 0x01, 0x00]);
    }
}
