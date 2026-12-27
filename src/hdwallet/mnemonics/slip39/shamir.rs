//! The share maths of SLIP-0039: https://github.com/satoshilabs/slips/blob/master/slip-0039.md

use std::collections::HashMap;

use hmac::{Hmac, KeyInit, Mac};
use rand::RngCore;
use sha2::Sha256;

use crate::hdwallet::exceptions::MnemonicError;
use crate::hdwallet::utils::hmac_sha256;

const RADIX_BITS: usize = 10;
const CHECKSUM_WORDS: usize = 3;
/// Identifier and exponent (2), group and member parameters (2) and checksum words.
const METADATA_WORDS: usize = 4 + CHECKSUM_WORDS;
const MIN_WORDS: usize = 20;
const MAX_SHARES: usize = 16;
const DIGEST_LENGTH: usize = 4;
const DIGEST_INDEX: u8 = 254;
const SECRET_INDEX: u8 = 255;
const ROUNDS: [u8; 4] = [0, 1, 2, 3];
/// 10000 PBKDF2 iterations, split over the rounds.
const ROUND_ITERATIONS: u32 = 2500;
const MAX_ITERATION_EXPONENT: u8 = 15;

fn error(message: &str) -> MnemonicError {
    MnemonicError::simple(message)
}

/// What all the shares of a secret have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Common {
    identifier: u16,
    extendable: bool,
    iteration_exponent: u8,
    group_threshold: usize,
    group_count: usize,
}

impl Common {
    fn customization(&self) -> &'static [u8] {
        if self.extendable { b"shamir_extendable" } else { b"shamir" }
    }

    /// The Feistel network that encrypts the master secret, decrypts when the rounds are reversed.
    fn feistel(&self, secret: &[u8], passphrase: &[u8], rounds: impl Iterator<Item = u8>) -> Vec<u8> {
        let salt = if self.extendable {
            Vec::new()
        } else {
            [b"shamir".as_slice(), &self.identifier.to_be_bytes()].concat()
        };
        let iterations = ROUND_ITERATIONS << self.iteration_exponent;
        let (left, right) = secret.split_at(secret.len() / 2);
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        for round in rounds {
            let password = [&[round], passphrase].concat();
            let key = pbkdf2_hmac_sha256(&password, &[&salt[..], &right].concat(), iterations, right.len());
            let next = xor(&left, &key);
            left = std::mem::replace(&mut right, next);
        }
        [right, left].concat()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Share {
    common: Common,
    group_index: u8,
    index: u8,
    member_threshold: usize,
    value: Vec<u8>,
}

impl Share {
    /// Reads a normalized share, `positions` maps the words of the list to their index.
    pub(super) fn parse(share: &str, positions: &HashMap<&str, u16>) -> Result<Self, MnemonicError> {
        let data = share
            .split_whitespace()
            .map(|word| {
                positions
                    .get(word)
                    .copied()
                    .ok_or_else(|| error(&format!("Invalid SLIP39 word {word}")))
            })
            .collect::<Result<Vec<u16>, _>>()?;
        if data.len() < MIN_WORDS {
            return Err(error("Invalid SLIP39 share, it has too few words"));
        }
        // The value is padded on the left to whole words, its length is a multiple of 16 bits
        let padding = RADIX_BITS * (data.len() - METADATA_WORDS) % 16;
        if padding > 8 {
            return Err(error("Invalid SLIP39 share length"));
        }

        let id_exponent = u32::from(data[0]) << RADIX_BITS | u32::from(data[1]);
        let parameters = u32::from(data[2]) << RADIX_BITS | u32::from(data[3]);
        let nibble = |position: u32| (parameters >> (16 - 4 * position)) as u8 & 0x0f;
        let common = Common {
            identifier: (id_exponent >> 5) as u16,
            extendable: id_exponent >> 4 & 1 == 1,
            iteration_exponent: id_exponent as u8 & 0x0f,
            group_threshold: usize::from(nibble(1)) + 1,
            group_count: usize::from(nibble(2)) + 1,
        };
        if checksum(common.customization(), &data) != 1 {
            return Err(error("Invalid SLIP39 share checksum"));
        }
        if common.group_threshold > common.group_count {
            return Err(error("Invalid SLIP39 share, group threshold exceeds the group count"));
        }

        let value_words = &data[4..data.len() - CHECKSUM_WORDS];
        if u32::from(value_words[0]) >> (RADIX_BITS - padding) != 0 {
            return Err(error("Invalid SLIP39 share padding"));
        }
        let (mut value, mut buffer, mut bits) = (Vec::new(), 0u32, 0);
        for (position, word) in value_words.iter().enumerate() {
            buffer = buffer << RADIX_BITS | u32::from(*word);
            bits += RADIX_BITS - if position == 0 { padding } else { 0 };
            while bits >= 8 {
                bits -= 8;
                value.push((buffer >> bits) as u8);
            }
        }

        Ok(Self {
            common,
            group_index: nibble(0),
            index: nibble(3),
            member_threshold: usize::from(nibble(4)) + 1,
            value,
        })
    }

    fn to_words(&self, words: &[String]) -> String {
        let common = &self.common;
        let id_exponent = u32::from(common.identifier) << 5
            | u32::from(common.extendable) << 4
            | u32::from(common.iteration_exponent);
        let parameters = u32::from(self.group_index) << 16
            | (common.group_threshold as u32 - 1) << 12
            | (common.group_count as u32 - 1) << 8
            | u32::from(self.index) << 4
            | (self.member_threshold as u32 - 1);
        let mut data: Vec<u16> = [id_exponent, parameters]
            .iter()
            .flat_map(|value| [(value >> RADIX_BITS) as u16, *value as u16 & 0x3ff])
            .collect();

        let value_bits = self.value.len() * 8;
        let mut bits = value_bits.next_multiple_of(RADIX_BITS) - value_bits;
        let mut buffer = 0u32;
        for byte in &self.value {
            buffer = buffer << 8 | u32::from(*byte);
            bits += 8;
            if bits >= RADIX_BITS {
                bits -= RADIX_BITS;
                data.push((buffer >> bits) as u16 & 0x3ff);
            }
        }

        let unchecked = [&data[..], &[0; CHECKSUM_WORDS]].concat();
        let sum = checksum(common.customization(), &unchecked) ^ 1;
        data.extend([20, 10, 0].map(|shift| (sum >> shift) as u16 & 0x3ff));
        data.iter()
            .map(|index| words[usize::from(*index)].as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Splits a master secret into the shares of every group.
pub(super) fn split(
    secret: &[u8],
    group_threshold: usize,
    groups: &[(usize, usize)],
    passphrase: &str,
    extendable: bool,
    iteration_exponent: u8,
    words: &[String],
) -> Result<Vec<String>, MnemonicError> {
    if iteration_exponent > MAX_ITERATION_EXPONENT {
        return Err(error("Invalid SLIP39 iteration exponent, expected 0 to 15"));
    }
    if !passphrase.bytes().all(|byte| (32..=126).contains(&byte)) {
        return Err(error("The SLIP39 passphrase must only have printable ASCII characters"));
    }
    if groups.iter().any(|(threshold, count)| *threshold == 1 && *count > 1) {
        return Err(error("A SLIP39 group with a threshold of 1 can only have one share, use 1/1"));
    }
    let mut identifier = [0u8; 2];
    rand::thread_rng().fill_bytes(&mut identifier);
    let common = Common {
        identifier: u16::from_be_bytes(identifier) & 0x7fff,
        extendable,
        iteration_exponent,
        group_threshold,
        group_count: groups.len(),
    };

    let encrypted = common.feistel(secret, passphrase.as_bytes(), ROUNDS.into_iter());
    let mut shares = Vec::new();
    let group_secrets = split_secret(group_threshold, groups.len(), &encrypted)?;
    for ((group_index, group_secret), (threshold, count)) in group_secrets.iter().zip(groups) {
        for (index, value) in split_secret(*threshold, *count, group_secret)? {
            let share = Share {
                common,
                group_index: *group_index,
                index,
                member_threshold: *threshold,
                value,
            };
            shares.push(share.to_words(words));
        }
    }
    Ok(shares)
}

/// Recovers the master secret from the first `group_threshold` complete groups, extra shares are
/// ignored.
pub(super) fn combine(shares: Vec<Share>, passphrase: &str) -> Result<Vec<u8>, MnemonicError> {
    let common = shares.first().ok_or_else(|| error("No SLIP39 shares"))?.common;
    let mut groups: Vec<Vec<Share>> = Vec::new();
    for share in shares {
        if share.common != common {
            return Err(error("The SLIP39 shares are not of the same secret"));
        }
        let Some(group) = groups.iter_mut().find(|group| group[0].group_index == share.group_index) else {
            groups.push(vec![share]);
            continue;
        };
        if group[0].member_threshold != share.member_threshold {
            return Err(error("The SLIP39 shares of a group have different thresholds"));
        }
        match group.iter().find(|known| known.index == share.index) {
            Some(known) if *known != share => {
                return Err(error("Two different SLIP39 shares have the same index"));
            }
            Some(_) => {}
            None => group.push(share),
        }
    }

    groups.retain(|group| group.len() >= group[0].member_threshold);
    if groups.len() < common.group_threshold {
        return Err(error(&format!(
            "Not enough SLIP39 shares, {} of {} needed groups are complete",
            groups.len(),
            common.group_threshold
        )));
    }
    let group_secrets = groups[..common.group_threshold]
        .iter()
        .map(|group| {
            let members: Vec<_> = group[..group[0].member_threshold]
                .iter()
                .map(|share| (share.index, share.value.clone()))
                .collect();
            Ok((group[0].group_index, recover_secret(&members)?))
        })
        .collect::<Result<Vec<_>, MnemonicError>>()?;
    let encrypted = recover_secret(&group_secrets)?;
    Ok(common.feistel(&encrypted, passphrase.as_bytes(), ROUNDS.into_iter().rev()))
}

type Point = (u8, Vec<u8>);

fn split_secret(threshold: usize, count: usize, secret: &[u8]) -> Result<Vec<Point>, MnemonicError> {
    if !(1..=count).contains(&threshold) || count > MAX_SHARES {
        return Err(error("Invalid SLIP39 threshold, expected 1 <= threshold <= count <= 16"));
    }
    if threshold == 1 {
        return Ok((0..count as u8).map(|index| (index, secret.to_vec())).collect());
    }
    let random = |length: usize| {
        let mut bytes = vec![0u8; length];
        rand::thread_rng().fill_bytes(&mut bytes);
        bytes
    };
    let mut shares: Vec<Point> = (0..threshold as u8 - 2)
        .map(|index| (index, random(secret.len())))
        .collect();
    let mut base = shares.clone();
    let random_part = random(secret.len() - DIGEST_LENGTH);
    base.push((DIGEST_INDEX, [&digest(&random_part, secret)[..], &random_part].concat()));
    base.push((SECRET_INDEX, secret.to_vec()));
    for index in shares.len() as u8..count as u8 {
        shares.push((index, interpolate(&base, index)));
    }
    Ok(shares)
}

/// Recovers a secret from exactly as many shares as its threshold.
fn recover_secret(shares: &[Point]) -> Result<Vec<u8>, MnemonicError> {
    let length = shares[0].1.len();
    if shares.iter().any(|(_, value)| value.len() != length) {
        return Err(error("The SLIP39 shares have different lengths"));
    }
    if shares.len() == 1 {
        return Ok(shares[0].1.clone());
    }
    let secret = interpolate(shares, SECRET_INDEX);
    let digest_share = interpolate(shares, DIGEST_INDEX);
    let (expected, random_part) = digest_share.split_at(DIGEST_LENGTH);
    if digest(random_part, &secret) != expected {
        return Err(error("Invalid SLIP39 digest of the shared secret"));
    }
    Ok(secret)
}

fn digest(random_part: &[u8], secret: &[u8]) -> Vec<u8> {
    hmac_sha256(random_part, secret)[..DIGEST_LENGTH].to_vec()
}

/// Value at `x` of the polynomial through the points, over GF(256) where subtraction is XOR.
fn interpolate(points: &[Point], x: u8) -> Vec<u8> {
    let mut result = vec![0u8; points[0].1.len()];
    for (xi, value) in points {
        let (mut numerator, mut denominator) = (1, 1);
        for (xj, _) in points.iter().filter(|(xj, _)| xj != xi) {
            numerator = gf256_mul(numerator, x ^ xj);
            denominator = gf256_mul(denominator, xi ^ xj);
        }
        // a^254 is the inverse of a
        let inverse = (0..253).fold(denominator, |power, _| gf256_mul(power, denominator));
        let basis = gf256_mul(numerator, inverse);
        for (byte, share_byte) in result.iter_mut().zip(value) {
            *byte ^= gf256_mul(*share_byte, basis);
        }
    }
    result
}

/// Multiplies modulo x^8 + x^4 + x^3 + x + 1, without branches on the secret.
fn gf256_mul(a: u8, b: u8) -> u8 {
    let (mut a, mut product) = (a, 0);
    for bit in 0..8 {
        product ^= a & (b >> bit & 1).wrapping_neg();
        a = a << 1 ^ (0x1b & (a >> 7).wrapping_neg());
    }
    product
}

/// The RS1024 checksum, 1 for valid data.
fn checksum(customization: &[u8], data: &[u16]) -> u32 {
    const GENERATOR: [u32; 10] = [
        0x00e0_e040, 0x01c1_c080, 0x0383_8100, 0x0707_0200, 0x0e0e_0009, 0x1c0c_2412, 0x3808_6c24,
        0x3090_fc48, 0x21b1_f890, 0x03f3_f120,
    ];
    let values = customization.iter().map(|byte| u32::from(*byte));
    values
        .chain(data.iter().map(|word| u32::from(*word)))
        .fold(1, |sum, value| {
            let top = sum >> 20;
            (0..10)
                .filter(|bit| top >> bit & 1 == 1)
                .fold((sum & 0xf_ffff) << 10 ^ value, |sum, bit| sum ^ GENERATOR[bit])
        })
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Vec<u8> {
    let keyed = Hmac::<Sha256>::new_from_slice(password).expect("HMAC takes any key length");
    let hmac = |parts: &[&[u8]]| {
        let mut mac = keyed.clone();
        parts.iter().for_each(|part| mac.update(part));
        mac.finalize().into_bytes()
    };
    let mut output = Vec::new();
    for block in 1u32.. {
        if output.len() >= length {
            break;
        }
        let mut last = hmac(&[salt, &block.to_be_bytes()]);
        let mut result = last.to_vec();
        for _ in 1..iterations {
            last = hmac(&[&last]);
            result.iter_mut().zip(&last).for_each(|(byte, other)| *byte ^= other);
        }
        output.extend(result);
    }
    output.truncate(length);
    output
}

fn xor(a: &[u8], b: &[u8]) -> Vec<u8> {
    a.iter().zip(b).map(|(a, b)| a ^ b).collect()
}
