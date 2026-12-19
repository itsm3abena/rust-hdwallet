use super::segwit_bech32::{convertbits, CHARSET};

const GENERATOR: [u64; 5] = [
    0x98f2bc8e61,
    0x79b76d99e2,
    0xf33e5fb3c4,
    0xae2eabe2a8,
    0x1e4f43e470,
];

const CHECKSUM_SIZE: usize = 8;
/// Hash size in bytes, indexed by the 3 size bits of the version byte.
const HASH_SIZES: [usize; 8] = [20, 24, 28, 32, 40, 48, 56, 64];

fn charset_index(c: char) -> Option<u8> {
    CHARSET.find(c).map(|i| i as u8)
}

fn hrp_expand(hrp: &str) -> Vec<u8> {
    hrp.bytes().map(|b| b & 0x1f).chain(std::iter::once(0)).collect()
}

fn polymod(values: &[u8]) -> u64 {
    let mut chk: u64 = 1;
    for &value in values {
        let top = chk >> 35;
        chk = ((chk & 0x07ffffffff) << 5) ^ u64::from(value);
        for i in 0..5 {
            if (top >> i) & 1 != 0 {
                chk ^= GENERATOR[i];
            }
        }
    }
    chk ^ 1
}

fn encode_payload(hrp: &str, data: &[u8]) -> Option<String> {
    if !data.iter().all(|&d| d < 32) {
        return None;
    }
    let mut values = hrp_expand(hrp);
    values.extend_from_slice(data);
    values.extend([0u8; CHECKSUM_SIZE]);
    let polymod_val = polymod(&values);
    let checksum: [u8; CHECKSUM_SIZE] =
        std::array::from_fn(|i| ((polymod_val >> (5 * (7 - i))) & 0x1f) as u8);
    let mut s = String::with_capacity(hrp.len() + 1 + data.len() + CHECKSUM_SIZE);
    s.push_str(hrp);
    s.push(':');
    for &d in data.iter().chain(checksum.iter()) {
        s.push(CHARSET.as_bytes()[d as usize] as char);
    }
    Some(s)
}

pub fn cashaddr_encode(hrp: &str, payload: &[u8]) -> Option<String> {
    let data = convertbits(payload, 8, 5, true)?;
    encode_payload(hrp, &data)
}

/// Checks the reserved bit and that the size bits match the hash length.
fn is_valid_version(version: u8, hash_len: usize) -> bool {
    version & 0x80 == 0 && HASH_SIZES[usize::from(version & 0x07)] == hash_len
}

/// Decodes a CashAddr address into its version byte followed by its hash.
///
/// The prefix may be omitted from `address`; the checksum, which covers it, is then
/// verified with `hrp`. Mixed case addresses are rejected.
pub fn cashaddr_decode(hrp: &str, address: &str) -> Option<Vec<u8>> {
    let hrp = hrp.to_ascii_lowercase();
    let lowercase = address.to_ascii_lowercase();
    if lowercase != address && address.to_ascii_uppercase() != address {
        return None;
    }
    let payload = match lowercase.split_once(':') {
        Some((prefix, _)) if prefix != hrp => return None,
        Some((_, payload)) => payload,
        None => lowercase.as_str(),
    };

    let data = payload.chars().map(charset_index).collect::<Option<Vec<u8>>>()?;
    if data.len() <= CHECKSUM_SIZE {
        return None;
    }
    let mut values = hrp_expand(&hrp);
    values.extend_from_slice(&data);
    if polymod(&values) != 0 {
        return None;
    }

    let decoded = convertbits(&data[..data.len() - CHECKSUM_SIZE], 5, 8, false)?;
    let (version, hash) = decoded.split_first()?;
    is_valid_version(*version, hash.len()).then_some(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p2pkh_roundtrip() {
        let pk_hash = hex::decode("62e907b15cbf27d5425399ebf6f0fb50ebb88f18").unwrap();
        let mut payload = vec![0u8];
        payload.extend_from_slice(&pk_hash);
        let enc = cashaddr_encode("bitcoincash", &payload).expect("encode");
        assert!(enc.starts_with("bitcoincash:q"));
        let dec = cashaddr_decode("bitcoincash", &enc).expect("decode");
        assert_eq!(dec, payload);
    }

    const ADDRESS: &str = "bitcoincash:qpm2qsznhks23z7629mms6s4cwef74vcwvy22gdx6a";

    #[test]
    fn decode_accepts_missing_prefix_and_uppercase() {
        let expected = cashaddr_decode("bitcoincash", ADDRESS).expect("decode");
        let (_, payload) = ADDRESS.split_once(':').unwrap();
        for address in [payload.to_string(), ADDRESS.to_uppercase()] {
            assert_eq!(cashaddr_decode("bitcoincash", &address), Some(expected.clone()));
        }
    }

    #[test]
    fn decode_rejects_invalid_addresses() {
        let (_, payload) = ADDRESS.split_once(':').unwrap();
        let typo = payload.replacen("qpm", "qpn", 1);
        let invalid = [
            typo.clone(),
            format!("bitcoincash:{typo}"),
            payload.replacen('q', "Q", 1),
            format!("bchtest:{payload}"),
            "bitcoincash:".to_string(),
        ];
        for address in invalid {
            assert_eq!(cashaddr_decode("bitcoincash", &address), None, "{address}");
        }
        // Reserved bit set, and a size that doesn't match the hash
        for version in [0x80, 0x03] {
            let mut data = vec![version];
            data.extend([0u8; 20]);
            let address = cashaddr_encode("bitcoincash", &data).unwrap();
            assert_eq!(cashaddr_decode("bitcoincash", &address), None);
        }
    }
}
