//! SLIP-0010 / BIP32-Ed25519 (Khovratovich-Law) derivation for the curves that
//! `bitcoin::bip32` can't handle. Secp256k1 wallets use [`super::bip32::Bip32Hd`].

use num_bigint::BigUint;
use num_traits::{One, Zero};

use crate::hdwallet::consts::PublicKeyTypes;
use crate::hdwallet::eccs::{
    display_ecc_registry_name, EccsError, IPoint, IPrivateKey, IPublicKey, KholawEd25519Ecc,
    KholawEd25519Point, KholawEd25519PrivateKey, KholawEd25519PublicKey, Slip10Ed25519Blake2bEcc,
    Slip10Ed25519Blake2bPrivateKey, Slip10Ed25519Blake2bPublicKey, Slip10Ed25519Ecc,
    Slip10Ed25519MoneroEcc, Slip10Ed25519MoneroPrivateKey, Slip10Ed25519MoneroPublicKey,
    Slip10Ed25519PrivateKeyStd, Slip10Ed25519PublicKeyStd, Slip10Nist256p1Ecc,
    Slip10Nist256p1Point, Slip10Nist256p1PrivateKey, Slip10Nist256p1PublicKey,
};
use crate::hdwallet::exceptions::{Error, Result as HdResult};
use crate::hdwallet::extended_keys::{
    deserialize_extended, is_root_extended_key, serialize_extended,
};
use crate::hdwallet::hds::ihd::Ihd;
use crate::hdwallet::libs::ecc::hash160;
use crate::hdwallet::libs::ed25519::{point_scalar_mul_base, scalar_reduce_from_int};
use crate::hdwallet::utils::{get_hmac, hmac_sha256, hmac_sha512, path_to_indexes};
use crate::hdwallet::wif::{decode_wif, encode_wif};

const HARDENED: u32 = 0x8000_0000;
const MAX_DEPTH: u8 = u8::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Curve {
    Ed25519,
    Ed25519Blake2b,
    Ed25519Monero,
    Nist256p1,
    Kholaw,
}

impl Curve {
    fn from_registry(ecc: &str) -> Option<Self> {
        let name = display_ecc_registry_name(ecc);
        if name == Slip10Ed25519Ecc::NAME {
            Some(Self::Ed25519)
        } else if name == Slip10Ed25519Blake2bEcc::NAME {
            Some(Self::Ed25519Blake2b)
        } else if name == Slip10Ed25519MoneroEcc::NAME {
            Some(Self::Ed25519Monero)
        } else if name == Slip10Nist256p1Ecc::NAME {
            Some(Self::Nist256p1)
        } else if name == KholawEd25519Ecc::NAME {
            Some(Self::Kholaw)
        } else {
            None
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Ed25519 => Slip10Ed25519Ecc::NAME,
            Self::Ed25519Blake2b => Slip10Ed25519Blake2bEcc::NAME,
            Self::Ed25519Monero => Slip10Ed25519MoneroEcc::NAME,
            Self::Nist256p1 => Slip10Nist256p1Ecc::NAME,
            Self::Kholaw => KholawEd25519Ecc::NAME,
        }
    }

    /// Validates a private key and returns its public key.
    fn public_from_private(self, private_key: &[u8]) -> Result<PublicKey, EccsError> {
        Ok(match self {
            Self::Ed25519 => {
                PublicKey::new(&Slip10Ed25519PrivateKeyStd::from_bytes(private_key)?.public_key())
            }
            Self::Ed25519Blake2b => PublicKey::new(
                &Slip10Ed25519Blake2bPrivateKey::from_bytes(private_key)?.public_key(),
            ),
            Self::Ed25519Monero => PublicKey::new(
                &Slip10Ed25519MoneroPrivateKey::from_bytes(private_key)?.public_key(),
            ),
            Self::Nist256p1 => {
                PublicKey::new(&Slip10Nist256p1PrivateKey::from_bytes(private_key)?.public_key())
            }
            Self::Kholaw => {
                PublicKey::new(&KholawEd25519PrivateKey::from_bytes(private_key)?.public_key())
            }
        })
    }

    fn public_from_bytes(self, public_key: &[u8]) -> Result<PublicKey, EccsError> {
        Ok(match self {
            Self::Ed25519 => PublicKey::new(&Slip10Ed25519PublicKeyStd::from_bytes(public_key)?),
            Self::Ed25519Blake2b => {
                PublicKey::new(&Slip10Ed25519Blake2bPublicKey::from_bytes(public_key)?)
            }
            Self::Ed25519Monero => {
                PublicKey::new(&Slip10Ed25519MoneroPublicKey::from_bytes(public_key)?)
            }
            Self::Nist256p1 => PublicKey::new(&Slip10Nist256p1PublicKey::from_bytes(public_key)?),
            Self::Kholaw => PublicKey::new(&KholawEd25519PublicKey::from_bytes(public_key)?),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PublicKey {
    compressed: Vec<u8>,
    uncompressed: Vec<u8>,
}

impl PublicKey {
    fn new<P: IPublicKey>(public_key: &P) -> Self {
        Self {
            compressed: public_key.raw_compressed(),
            uncompressed: public_key.raw_uncompressed(),
        }
    }
}

#[derive(Debug, Clone)]
struct Node {
    private_key: Option<Vec<u8>>,
    public_key: PublicKey,
    /// Missing for wallets imported from a bare private or public key.
    chain_code: Option<[u8; 32]>,
    depth: u8,
    index: u32,
    parent_fingerprint: [u8; 4],
}

#[derive(Debug, Clone)]
pub struct Slip10Hd {
    curve: Curve,
    wif_prefix: Option<u8>,
    compressed: bool,
    xprivate_version: u32,
    xpublic_version: u32,
    seed: Option<Vec<u8>>,
    root: Option<Node>,
    node: Option<Node>,
    strict: Option<bool>,
    derivation_path: Option<String>,
}

fn curve_error(message: &'static str) -> impl Fn(EccsError) -> Error {
    move |error| Error::new(message, Some(&error.to_string()), None, None)
}

fn decode_hex(value: &str, message: &str) -> HdResult<Vec<u8>> {
    hex::decode(value.trim())
        .map_err(|error| Error::new(message, Some(&error.to_string()), None, None))
}

fn split_hmac(key: &[u8], data: &[u8]) -> ([u8; 32], [u8; 32]) {
    let digest = hmac_sha512(key, data);
    let mut left = [0u8; 32];
    let mut right = [0u8; 32];
    left.copy_from_slice(&digest[..32]);
    right.copy_from_slice(&digest[32..64]);
    (left, right)
}

fn fixed_32(value: &BigUint, big_endian: bool) -> [u8; 32] {
    let mut out = [0u8; 32];
    if big_endian {
        let bytes = value.to_bytes_be();
        out[32 - bytes.len()..].copy_from_slice(&bytes);
    } else {
        let bytes = value.to_bytes_le();
        out[..bytes.len()].copy_from_slice(&bytes);
    }
    out
}

impl Slip10Hd {
    /// Returns an error for Secp256k1, which is handled by `Bip32Hd`.
    pub fn new(ecc: &str) -> HdResult<Self> {
        let curve = Curve::from_registry(ecc)
            .ok_or_else(|| Error::new("Unsupported SLIP10 ECC", None, None, Some(ecc)))?;
        Ok(Self {
            curve,
            wif_prefix: None,
            compressed: true,
            xprivate_version: 0x0488_ade4,
            xpublic_version: 0x0488_b21e,
            seed: None,
            root: None,
            node: None,
            strict: None,
            derivation_path: None,
        })
    }

    pub fn configure(&mut self, wif_prefix: Option<u8>, public_key_type: &str) {
        self.wif_prefix = wif_prefix;
        self.compressed = public_key_type != PublicKeyTypes::UNCOMPRESSED;
    }

    pub fn set_xkey_versions(&mut self, xprivate_version: u32, xpublic_version: u32) {
        self.xprivate_version = xprivate_version;
        self.xpublic_version = xpublic_version;
    }

    fn set_root(&mut self, node: Node, strict: bool) {
        self.node = Some(node.clone());
        self.root = Some(node);
        self.strict = Some(strict);
        self.derivation_path = None;
    }

    fn set_leaf(&mut self, private_key: Option<Vec<u8>>, public_key: PublicKey) {
        self.seed = None;
        self.root = None;
        self.strict = None;
        self.derivation_path = None;
        self.node = Some(Node {
            private_key,
            public_key,
            chain_code: None,
            depth: 0,
            index: 0,
            parent_fingerprint: [0u8; 4],
        });
    }

    fn master_key(&self, seed: &[u8]) -> HdResult<(Vec<u8>, [u8; 32])> {
        let key = get_hmac(self.curve.name())
            .ok_or_else(|| Error::new("Unsupported SLIP10 ECC", None, None, None))?;
        let (mut left, mut right) = split_hmac(key, seed);

        if self.curve == Curve::Kholaw {
            while left[31] & 0x20 != 0 {
                (left, right) = split_hmac(key, &[left, right].concat());
            }
            left[0] &= !0x07;
            left[31] &= !0x80;
            left[31] |= 0x40;
            let chain_code: [u8; 32] = hmac_sha256(key, &[&[0x01], seed].concat())[..32]
                .try_into()
                .expect("HMAC-SHA256 is 32 bytes");
            return Ok(([left, right].concat(), chain_code));
        }

        while self.curve.public_from_private(&left).is_err() {
            (left, right) = split_hmac(key, &[left, right].concat());
        }
        Ok((left.to_vec(), right))
    }

    fn fingerprint_of(&self, public_key: &PublicKey) -> [u8; 4] {
        hash160(self.select(public_key))[..4]
            .try_into()
            .expect("HASH160 is 20 bytes")
    }

    fn select<'a>(&self, public_key: &'a PublicKey) -> &'a [u8] {
        if self.compressed {
            &public_key.compressed
        } else {
            &public_key.uncompressed
        }
    }

    fn derive_child(&self, parent: &Node, index: u32) -> HdResult<Node> {
        if parent.depth == MAX_DEPTH {
            return Err(Error::new("Derivation depth can't exceed 255", None, None, None));
        }
        let chain_code = parent.chain_code.ok_or_else(|| {
            Error::new("A key without a chain code can't be derived", None, None, None)
        })?;
        if index & HARDENED != 0 && parent.private_key.is_none() {
            return Err(Error::new(
                "Hardened derivation path is invalid for xpublic key",
                None,
                None,
                None,
            ));
        }

        let (private_key, public_key, chain_code) = match self.curve {
            Curve::Kholaw => self.derive_kholaw(parent, &chain_code, index)?,
            Curve::Nist256p1 => self.derive_nist256p1(parent, &chain_code, index)?,
            Curve::Ed25519 | Curve::Ed25519Blake2b | Curve::Ed25519Monero => {
                let private_key = parent.private_key.as_ref().ok_or_else(|| {
                    Error::new(
                        &format!(
                            "On {} ECC, public key derivation is not supported",
                            self.curve.name()
                        ),
                        None,
                        None,
                        None,
                    )
                })?;
                // Every child is derived from the private key. SLIP-0010 only defines
                // hardened children; other indexes follow python-hdwallet.
                let data = [&[0x00], private_key.as_slice(), &index.to_be_bytes()].concat();
                let (left, right) = split_hmac(&chain_code, &data);
                let public_key = self
                    .curve
                    .public_from_private(&left)
                    .map_err(curve_error("Computed child key is not valid"))?;
                (Some(left.to_vec()), public_key, right)
            }
        };

        Ok(Node {
            private_key,
            public_key,
            chain_code: Some(chain_code),
            depth: parent.depth + 1,
            index,
            parent_fingerprint: self.fingerprint_of(&parent.public_key),
        })
    }

    fn derive_nist256p1(
        &self,
        parent: &Node,
        chain_code: &[u8; 32],
        index: u32,
    ) -> HdResult<(Option<Vec<u8>>, PublicKey, [u8; 32])> {
        let index_bytes = index.to_be_bytes();
        let mut data = match parent.private_key.as_ref() {
            Some(private_key) if index & HARDENED != 0 => {
                [&[0x00], private_key.as_slice(), &index_bytes].concat()
            }
            _ => [parent.public_key.compressed.as_slice(), &index_bytes].concat(),
        };
        let order = Slip10Nist256p1Ecc::order();

        loop {
            let (left, right) = split_hmac(chain_code, &data);
            let tweak = BigUint::from_bytes_be(&left);
            if tweak < order {
                if let Some(private_key) = parent.private_key.as_ref() {
                    let child = (&tweak + BigUint::from_bytes_be(private_key)) % &order;
                    if !child.is_zero() {
                        let child = fixed_32(&child, true);
                        let public_key = self
                            .curve
                            .public_from_private(&child)
                            .map_err(curve_error("Computed child key is not valid"))?;
                        return Ok((Some(child.to_vec()), public_key, right));
                    }
                } else if !tweak.is_zero() {
                    let invalid = curve_error("Computed public child key is not valid");
                    let parent_key = Slip10Nist256p1PublicKey::from_bytes(&parent.public_key.compressed)
                        .map_err(&invalid)?;
                    let child = Slip10Nist256p1Point::generator()
                        .mul_scalar(&tweak)
                        .and_then(|point| point.add(&parent_key.point()))
                        .and_then(|point| Slip10Nist256p1PublicKey::from_point(&point));
                    if let Ok(child) = child {
                        return Ok((None, PublicKey::new(&child), right));
                    }
                }
            }
            // SLIP-0010: retry with the right half when the child key is invalid
            data = [&[0x01], right.as_slice(), &index_bytes].concat();
        }
    }

    fn derive_kholaw(
        &self,
        parent: &Node,
        chain_code: &[u8; 32],
        index: u32,
    ) -> HdResult<(Option<Vec<u8>>, PublicKey, [u8; 32])> {
        let index_bytes = index.to_le_bytes();
        let (z_tag, cc_tag, key): (u8, u8, &[u8]) = match parent.private_key.as_ref() {
            Some(private_key) if index & HARDENED != 0 => (0x00, 0x01, private_key),
            _ => (0x02, 0x03, &parent.public_key.compressed[1..]),
        };
        let (z_left, z_right) =
            split_hmac(chain_code, &[&[z_tag], key, &index_bytes].concat());
        let (_, child_chain_code) =
            split_hmac(chain_code, &[&[cc_tag], key, &index_bytes].concat());
        let tweak = BigUint::from_bytes_le(&z_left[..28]) * 8u32;

        if let Some(private_key) = parent.private_key.as_ref() {
            let left = tweak + BigUint::from_bytes_le(&private_key[..32]);
            if (&left % KholawEd25519Ecc::order()).is_zero() || left.bits() > 256 {
                return Err(Error::new(
                    "Computed child key is not valid, very unlucky index",
                    None,
                    None,
                    None,
                ));
            }
            let right = (BigUint::from_bytes_le(&z_right)
                + BigUint::from_bytes_le(&private_key[32..]))
                % (BigUint::one() << 256usize);
            let child = [fixed_32(&left, false), fixed_32(&right, false)].concat();
            let public_key = self
                .curve
                .public_from_private(&child)
                .map_err(curve_error("Computed child key is not valid"))?;
            return Ok((Some(child), public_key, child_chain_code));
        }

        let invalid = curve_error("Computed public child key is not valid");
        let parent_key =
            KholawEd25519PublicKey::from_bytes(&parent.public_key.compressed).map_err(&invalid)?;
        let tweak_point =
            KholawEd25519Point::from_bytes(&point_scalar_mul_base(&scalar_reduce_from_int(&tweak)))
                .map_err(&invalid)?;
        let child = parent_key
            .point()
            .add(&tweak_point)
            .and_then(|point| KholawEd25519PublicKey::from_point(&point))
            .map_err(&invalid)?;
        if child.point().x().is_zero() && child.point().y().is_one() {
            return Err(Error::new(
                "Computed public child key is not valid, very unlucky index",
                None,
                None,
                None,
            ));
        }
        Ok((None, PublicKey::new(&child), child_chain_code))
    }

    fn serialize_node(&self, node: &Node, private: bool, root: bool, encoded: bool) -> Option<String> {
        let chain_code = node.chain_code.as_ref()?;
        let (version, key) = if private {
            let private_key = node.private_key.as_ref()?;
            (self.xprivate_version, [&[0x00], private_key.as_slice()].concat())
        } else {
            (self.xpublic_version, node.public_key.compressed.clone())
        };
        let parent_fingerprint = if root { [0u8; 4] } else { node.parent_fingerprint };
        serialize_extended(
            version,
            node.depth,
            &parent_fingerprint,
            node.index,
            chain_code,
            &key,
            encoded,
        )
        .ok()
    }

    fn encode_node_wif(&self, node: &Node) -> Option<String> {
        let (wif, wif_compressed) =
            encode_wif(node.private_key.as_ref()?, self.wif_prefix?).ok()?;
        Some(if self.compressed { wif_compressed } else { wif })
    }
}

impl Ihd for Slip10Hd {
    fn registry_name(&self) -> &'static str {
        "BIP32"
    }

    fn from_seed(&mut self, seed: &[u8]) -> HdResult<()> {
        if seed.len() < 16 {
            return Err(Error::new(
                "Invalid seed length",
                None,
                Some(">= 16"),
                Some(&seed.len().to_string()),
            ));
        }
        let (private_key, chain_code) = self.master_key(seed)?;
        let public_key = self
            .curve
            .public_from_private(&private_key)
            .map_err(curve_error("Invalid master key"))?;
        self.seed = Some(seed.to_vec());
        self.set_root(
            Node {
                private_key: Some(private_key),
                public_key,
                chain_code: Some(chain_code),
                depth: 0,
                index: 0,
                parent_fingerprint: [0u8; 4],
            },
            true,
        );
        Ok(())
    }

    fn from_xprivate_key(&mut self, xprivate_key: &str, encoded: bool, strict: bool) -> HdResult<()> {
        let parts = deserialize_extended(xprivate_key, encoded)?;
        if parts.key.first() != Some(&0x00) {
            return Err(Error::new("Invalid extended private key", None, None, None));
        }
        let is_root = is_root_extended_key(xprivate_key, encoded)?;
        if strict && !is_root {
            return Err(Error::new("Invalid root extended private key", None, None, None));
        }
        let private_key = parts.key[1..].to_vec();
        let public_key = self
            .curve
            .public_from_private(&private_key)
            .map_err(curve_error("Invalid extended private key"))?;
        self.seed = None;
        self.set_root(
            Node {
                private_key: Some(private_key),
                public_key,
                chain_code: Some(parts.chain_code),
                depth: parts.depth,
                index: parts.index,
                parent_fingerprint: parts.parent_fingerprint,
            },
            is_root,
        );
        Ok(())
    }

    fn from_xpublic_key(&mut self, xpublic_key: &str, encoded: bool, strict: bool) -> HdResult<()> {
        let parts = deserialize_extended(xpublic_key, encoded)?;
        let is_root = is_root_extended_key(xpublic_key, encoded)?;
        if strict && !is_root {
            return Err(Error::new("Invalid root extended public key", None, None, None));
        }
        let public_key = self
            .curve
            .public_from_bytes(&parts.key)
            .map_err(curve_error("Invalid extended public key"))?;
        self.seed = None;
        self.set_root(
            Node {
                private_key: None,
                public_key,
                chain_code: Some(parts.chain_code),
                depth: parts.depth,
                index: parts.index,
                parent_fingerprint: parts.parent_fingerprint,
            },
            is_root,
        );
        Ok(())
    }

    fn from_wif(&mut self, wif: &str) -> HdResult<()> {
        let prefix = self
            .wif_prefix
            .ok_or_else(|| Error::new("WIF prefix is required", None, None, None))?;
        let (private_key, wif_type, _) = decode_wif(wif, prefix)
            .map_err(|error| Error::new("Invalid WIF", Some(&error.to_string()), None, None))?;
        self.compressed = wif_type == "wif-compressed";
        self.from_private_key(&hex::encode(private_key))
    }

    fn from_private_key(&mut self, private_key: &str) -> HdResult<()> {
        let private_key = decode_hex(private_key, "Invalid private key hex")?;
        let public_key = self
            .curve
            .public_from_private(&private_key)
            .map_err(curve_error("Invalid private key data"))?;
        self.set_leaf(Some(private_key), public_key);
        Ok(())
    }

    fn from_public_key(&mut self, public_key: &str) -> HdResult<()> {
        let public_key = self
            .curve
            .public_from_bytes(&decode_hex(public_key, "Invalid public key hex")?)
            .map_err(curve_error("Invalid public key data"))?;
        self.set_leaf(None, public_key);
        Ok(())
    }

    fn from_derivation(&mut self, derivation: &str) -> HdResult<()> {
        let indexes = path_to_indexes(derivation)
            .map_err(|error| Error::new("Invalid derivation path", Some(&error), None, None))?;
        let mut node = self
            .root
            .clone()
            .ok_or_else(|| Error::new("You can't drive this master key", None, None, None))?;
        for index in indexes {
            node = self.derive_child(&node, index)?;
        }
        self.node = Some(node);
        self.derivation_path = Some(derivation.to_string());
        Ok(())
    }

    fn update_derivation(&mut self, derivation: &str) -> HdResult<()> {
        self.from_derivation(derivation)
    }

    fn clean_derivation(&mut self) -> HdResult<()> {
        self.from_derivation("m/")
    }

    fn seed_hex(&self) -> Option<String> {
        self.seed.as_ref().map(hex::encode)
    }

    fn strict(&self) -> Option<bool> {
        self.strict
    }

    fn public_key_type(&self) -> Option<String> {
        Some(if self.compressed {
            PublicKeyTypes::COMPRESSED.to_string()
        } else {
            PublicKeyTypes::UNCOMPRESSED.to_string()
        })
    }

    fn wif_type(&self) -> Option<String> {
        self.wif().map(|_| {
            if self.compressed {
                "wif-compressed".to_string()
            } else {
                "wif".to_string()
            }
        })
    }

    fn root_xprivate_key(&self, encoded: bool) -> Option<String> {
        self.serialize_node(self.root.as_ref()?, true, true, encoded)
    }

    fn root_xpublic_key(&self, encoded: bool) -> Option<String> {
        self.serialize_node(self.root.as_ref()?, false, true, encoded)
    }

    fn root_private_key(&self) -> Option<String> {
        self.root.as_ref()?.private_key.as_ref().map(hex::encode)
    }

    fn root_wif(&self) -> Option<String> {
        self.encode_node_wif(self.root.as_ref()?)
    }

    fn root_chain_code(&self) -> Option<String> {
        self.root.as_ref()?.chain_code.map(hex::encode)
    }

    fn root_public_key(&self) -> Option<String> {
        self.root
            .as_ref()
            .map(|node| hex::encode(self.select(&node.public_key)))
    }

    fn xprivate_key(&self, encoded: bool) -> Option<String> {
        self.serialize_node(self.node.as_ref()?, true, false, encoded)
    }

    fn xpublic_key(&self, encoded: bool) -> Option<String> {
        self.serialize_node(self.node.as_ref()?, false, false, encoded)
    }

    fn private_key(&self) -> Option<String> {
        self.node.as_ref()?.private_key.as_ref().map(hex::encode)
    }

    fn wif(&self) -> Option<String> {
        self.encode_node_wif(self.node.as_ref()?)
    }

    fn chain_code(&self) -> Option<String> {
        self.node.as_ref()?.chain_code.map(hex::encode)
    }

    fn public_key(&self) -> Option<String> {
        self.node
            .as_ref()
            .map(|node| hex::encode(self.select(&node.public_key)))
    }

    fn compressed(&self) -> Option<String> {
        self.node
            .as_ref()
            .map(|node| hex::encode(&node.public_key.compressed))
    }

    fn uncompressed(&self) -> Option<String> {
        self.node
            .as_ref()
            .map(|node| hex::encode(&node.public_key.uncompressed))
    }

    fn hash(&self) -> Option<String> {
        self.node
            .as_ref()
            .map(|node| hex::encode(hash160(self.select(&node.public_key))))
    }

    fn fingerprint(&self) -> Option<String> {
        self.node
            .as_ref()
            .map(|node| hex::encode(self.fingerprint_of(&node.public_key)))
    }

    fn parent_fingerprint(&self) -> Option<String> {
        let node = self.node.as_ref()?;
        node.chain_code.map(|_| hex::encode(node.parent_fingerprint))
    }

    fn depth(&self) -> Option<u32> {
        self.node.as_ref().map(|node| u32::from(node.depth))
    }

    fn path(&self) -> Option<String> {
        self.derivation_path.clone()
    }

    fn indexes(&self) -> Option<Vec<u32>> {
        path_to_indexes(self.derivation_path.as_ref()?).ok()
    }

    fn index(&self) -> Option<u32> {
        self.node.as_ref().map(|node| node.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test vector 1 of https://github.com/satoshilabs/slips/blob/master/slip-0010.md
    const SEED: &str = "000102030405060708090a0b0c0d0e0f";

    fn derived(ecc: &str, path: &str) -> Slip10Hd {
        let mut hd = Slip10Hd::new(ecc).unwrap();
        hd.from_seed(&hex::decode(SEED).unwrap()).unwrap();
        hd.from_derivation(path).unwrap();
        hd
    }

    #[test]
    fn slip10_ed25519_vector() {
        let root = derived("SLIP10Ed25519ECC", "m/");
        assert_eq!(
            root.private_key().unwrap(),
            "2b4be7f19ee27bbf30c667b642d5f4aa69fd169872f8fc3059c08ebae2eb19e7"
        );
        assert_eq!(
            root.public_key().unwrap(),
            "00a4b2856bfec510abab89753fac1ac0e1112364e7d250545963f135f2a33188ed"
        );
        let child = derived("SLIP10Ed25519ECC", "m/0'");
        assert_eq!(
            child.private_key().unwrap(),
            "68e0fe46dfb67e368c75379acec591dad19df3cde26e63b93a8e704f1dade7a3"
        );
        assert_eq!(child.parent_fingerprint().unwrap(), "ddebc675");
    }

    #[test]
    fn slip10_nist256p1_vector() {
        let root = derived("SLIP10Nist256p1ECC", "m/");
        assert_eq!(
            root.private_key().unwrap(),
            "612091aaa12e22dd2abef664f8a01a82cae99ad7441b7ef8110424915c268bc2"
        );
        let child = derived("SLIP10Nist256p1ECC", "m/0'/1");
        assert_eq!(
            child.private_key().unwrap(),
            "284e9d38d07d21e4e281b645089a94f4cf5a5a81369acf151a1c3a57f18b2129"
        );
    }

    #[test]
    fn public_derivation_matches_private_derivation() {
        for ecc in ["SLIP10Nist256p1ECC", "KholawEd25519ECC"] {
            let parent = derived(ecc, "m/44'/1'");
            let mut watch_only = Slip10Hd::new(ecc).unwrap();
            watch_only
                .from_xpublic_key(&parent.xpublic_key(true).unwrap(), true, false)
                .unwrap();
            watch_only.from_derivation("m/0/5").unwrap();
            let child = derived(ecc, "m/44'/1'/0/5");
            assert_eq!(watch_only.public_key(), child.public_key(), "{ecc}");
            assert_eq!(watch_only.xpublic_key(true), child.xpublic_key(true), "{ecc}");
            assert_eq!(watch_only.private_key(), None);
            assert!(watch_only.from_derivation("m/0'").is_err());
        }
    }

    #[test]
    fn ed25519_rejects_public_derivation() {
        let parent = derived("SLIP10Ed25519ECC", "m/44'");
        let mut watch_only = Slip10Hd::new("SLIP10Ed25519ECC").unwrap();
        watch_only
            .from_xpublic_key(&parent.xpublic_key(true).unwrap(), true, false)
            .unwrap();
        assert!(watch_only.from_derivation("m/0").is_err());
    }

    #[test]
    fn rejects_derivation_deeper_than_255() {
        let mut hd = derived("SLIP10Ed25519ECC", &format!("m{}", "/0'".repeat(255)));
        assert_eq!(hd.depth(), Some(255));
        let error = hd.from_derivation(&format!("m{}", "/0'".repeat(256))).unwrap_err();
        assert!(error.to_string().contains("can't exceed 255"));
    }
}
