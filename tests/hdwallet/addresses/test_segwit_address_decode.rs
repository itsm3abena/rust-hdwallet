use super::conftest::assert_error_contains;
use rust_hdwallet::hdwallet::addresses::iaddress::{DecodeKwargs, IAddress};
use rust_hdwallet::hdwallet::addresses::{P2TRAddress, P2WPKHAddress, P2WSHAddress};

// Test vectors of BIP-350, which extends the list of BIP-173, see:
// https://github.com/bitcoin/bips/blob/master/bip-0350.mediawiki#test-vectors-for-v0-v16-native-segregated-witness-addresses
const P2WPKH_ADDRESS: (&str, &str, &str) = (
    "bc",
    "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
    "751e76e8199196d454941c45d1b3a323f1433bd6",
);
const P2WSH_ADDRESSES: [(&str, &str, &str); 2] = [
    (
        "tb",
        "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
        "1863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262",
    ),
    (
        "tb",
        "tb1qqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesrxh6hy",
        "000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433",
    ),
];
const OTHER_WITNESS_VERSION_ADDRESSES: [(&str, &str); 5] = [
    ("bc", "bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7kt5nd6y"),
    ("bc", "BC1SW50QGDZ25J"),
    ("bc", "bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs"),
    ("tb", "tb1pqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesf3hn0c"),
    ("bc", "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0"),
];
const INVALID_ADDRESSES: [&str; 15] = [
    "tc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq5zuyut",
    "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
    "tb1z0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqglt7rf",
    "BC1S0XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ54WELL",
    "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kemeawh",
    "tb1q0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq24jc47",
    "bc1p38j9r5y49hruaue7wxjce0updqjuyyx0kh56v8s25huc6995vvpql3jow4",
    "BC130XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ7ZWS8R",
    "bc1pw5dgrnzv",
    "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v8n0nx0muaewav253zgeav",
    "BC1QR508D6QEJXTDG4Y5R3ZARVARYV98GJ9P",
    "tb1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq47Zagq",
    "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v07qwwzcrf",
    "tb1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vpggkg4j",
    "bc1gmk9yu",
];

fn decode(scheme: &dyn IAddress, address: &str, hrp: &'static str) -> Result<String, String> {
    let mut kwargs = DecodeKwargs::default();
    kwargs.hrp = Some(hrp);
    scheme.decode(address, &kwargs).map_err(|error| error.to_string())
}

#[test]
fn test_segwit_v0_address_decode() {
    let (hrp, address, program) = P2WPKH_ADDRESS;
    assert_eq!(decode(&P2WPKHAddress, address, hrp).unwrap(), program);
    assert_error_contains(
        decode(&P2WSHAddress, address, hrp),
        "Invalid length (expected: 32, got: 20)",
    );
    for (hrp, address, program) in P2WSH_ADDRESSES {
        assert_eq!(decode(&P2WSHAddress, address, hrp).unwrap(), program);
        assert_error_contains(
            decode(&P2WPKHAddress, address, hrp),
            "Invalid length (expected: 20, got: 32)",
        );
    }
}

#[test]
fn test_segwit_v0_address_decode_other_witness_version() {
    for (hrp, address) in OTHER_WITNESS_VERSION_ADDRESSES {
        for scheme in [&P2WPKHAddress as &dyn IAddress, &P2WSHAddress] {
            assert_error_contains(decode(scheme, address, hrp), "Invalid witness version");
        }
    }
}

#[test]
fn test_segwit_address_decode_invalid() {
    for address in INVALID_ADDRESSES {
        for hrp in ["bc", "tb"] {
            for scheme in [&P2WPKHAddress as &dyn IAddress, &P2WSHAddress, &P2TRAddress] {
                assert_error_contains(decode(scheme, address, hrp), "invalid segwit address");
            }
        }
    }
}
