//! Malformed addresses and public keys that used to be read as valid ones.

use rust_hdwallet::hdwallet::addresses::{
    AlgorandAddress, AptosAddress, DecodeKwargs, EncodeKwargs, FilecoinAddress, IAddress, InternetComputerAddress,
    MoneroAddress, NanoAddress, SuiAddress, ADDRESS_TYPE_INTEGRATED, ADDRESS_TYPE_STANDARD,
};
use rust_hdwallet::hdwallet::eccs::{
    IPublicKey, KholawEd25519PublicKey, PublicKeyInput, Slip10Ed25519PublicKeyStd,
};
use rust_hdwallet::hdwallet::seeds::CardanoSeed;

// https://github.com/filecoin-project/go-address/blob/master/address_test.go
const FILECOIN: &str = "f1xpbyy4tkdx5si2bgo37dubc2xwv6fum5tk57mia";
// https://github.com/algorand/go-algorand/blob/master/data/basics/address_test.go
const ALGORAND: &str = "J5YDZLPOHWB5O6MVRHNFGY4JXIQAYYM6NUJWPBSYBBIXH5ENQ4Z5LTJELU";
const NANO: &str = "nano_1pu7p5n3ghq1i1p4rhmek41f5add1uh34xpb94nkbxe8g4a6x1p69emk8y1d";
const ICP: &str = "hpikg-6exdt-jn33w-ndty3-fc7jc-tl2lr-buih3-cs3y7-tftkp-sfp62-gqe";

const SPEND: &str = "57ed0a8c1cd4033d9201c0bf5a0cbfe8903ebc7d26c1a5caa73a40fd1b237dc0";
const VIEW: &str = "fed8b4e2c51b40ba55daa7c2d9cb1df83d4ece2a7366772658a84cb38d7d1e64";
const INTEGRATED: &str = "4Ef37MVe73pBJJwswSXdmxfuA6faEg3yeatzS4usMWQtZHJHe3G9agPYAgpKPjVbMEiXEa1MyCJJ27R1Rd9S3n53HqgiQTJehg4Ebsunvg";
const PAYMENT_ID: &str = "ad17dc6e6793d178";

fn is_valid(address_type: &dyn IAddress, kind: Option<&'static str>, address: &str) -> bool {
    let mut kwargs = DecodeKwargs::default();
    kwargs.address_type = kind;
    address_type.decode(address, &kwargs).is_ok()
}

#[test]
fn base32_addresses_are_canonical() {
    assert!(is_valid(&FilecoinAddress, Some("secp256k1"), FILECOIN));
    assert!(is_valid(&AlgorandAddress, None, ALGORAND));
    assert!(is_valid(&NanoAddress, None, NANO));
    assert!(is_valid(&InternetComputerAddress, Some("principal"), ICP));

    // The unused low bits of the last character are not zero
    let last = |address: &str, end: &str| format!("{}{end}", &address[..address.len() - 1]);
    assert!(!is_valid(&FilecoinAddress, Some("secp256k1"), &last(FILECOIN, "d")));
    assert!(!is_valid(&AlgorandAddress, None, &last(ALGORAND, "V")));
    assert!(!is_valid(&InternetComputerAddress, Some("principal"), &last(ICP, "f")));
    // Characters that are not in the alphabet of the address
    let upper = format!("f1{}", FILECOIN[2..].to_uppercase());
    assert!(!is_valid(&FilecoinAddress, Some("secp256k1"), &upper));
    assert!(!is_valid(&NanoAddress, None, &NANO.replace('k', "S")));
}

#[test]
fn ed25519_public_keys_are_in_the_prime_order_subgroup() {
    for (key, valid) in [
        (SPEND, true),
        // Not on the curve or not in canonical form, small order, and mixed order
        ("0000000000000000000000000000000000000000000000000000000000000000", false),
        ("0100000000000000000000000000000000000000000000000000000000000000", false),
        ("c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a", false),
        ("98519eadf35b995233b51b5cd23e9cc5a28b639b5a4af0ec903cb960d81b7819", false),
    ] {
        for key in [key.to_string(), format!("00{key}")] {
            let bytes = hex::decode(&key).unwrap();
            assert_eq!(Slip10Ed25519PublicKeyStd::from_bytes(&bytes).is_ok(), valid, "{key}");
            assert_eq!(KholawEd25519PublicKey::from_bytes(&bytes).is_ok(), valid, "{key}");
        }
    }
}

#[test]
fn monero_payment_id_belongs_to_integrated_addresses() {
    let payment_id = hex::decode(PAYMENT_ID).unwrap();
    let decode = |address: &str, kind: &str, payment_id: Option<&[u8]>| {
        MoneroAddress::decode(address, "mainnet", kind, payment_id).map_err(|error| error.to_string())
    };
    let integrated = |payment_id| decode(INTEGRATED, ADDRESS_TYPE_INTEGRATED, payment_id);
    assert_eq!(integrated(Some(&payment_id)).unwrap(), (SPEND.to_string(), VIEW.to_string()));
    assert!(integrated(None).unwrap_err().contains("Invalid payment ID"));
    let error = integrated(Some(&[0; 8])).unwrap_err();
    assert!(error.contains(PAYMENT_ID) && error.contains("0000000000000000"), "{error}");

    let encode = |kind: &str, payment_id: Option<&[u8]>| {
        MoneroAddress::encode(PublicKeyInput::Hex(SPEND), PublicKeyInput::Hex(VIEW), "mainnet", kind, payment_id).unwrap()
    };
    let standard = encode(ADDRESS_TYPE_STANDARD, Some(&[0; 8]));
    let error = decode(&standard, ADDRESS_TYPE_STANDARD, Some(&[0; 8])).unwrap_err();
    assert!(error.contains("Invalid length"), "{error}");
    let missing = encode(ADDRESS_TYPE_INTEGRATED, None);
    let error = decode(&missing, ADDRESS_TYPE_INTEGRATED, Some(&[0; 8])).unwrap_err();
    assert!(error.contains("Invalid length"), "{error}");
}

#[test]
fn icarus_seed_lengths_follow_the_mnemonic() {
    for bytes in [16, 20, 24, 28, 32] {
        for cardano_type in ["byron-icarus", "shelley-icarus"] {
            assert!(CardanoSeed::is_valid(&"0a".repeat(bytes), cardano_type).unwrap(), "{bytes}");
        }
    }
    assert!(!CardanoSeed::is_valid(&"0a".repeat(17), "byron-icarus").unwrap());
}

/// Addresses from `AccountAddress.from_key` of the official aptos-sdk.
#[test]
fn aptos_addresses_keep_their_leading_zeros() {
    for (public_key, address) in [
        (
            "42a7cbe55b06f2e541aa9c5238fa61b858135156335deb057f1e45972d065b4a",
            "0x0561a326d10def25bf9baa06475eaea10a8091d6f17236a7d5eb7356d988a069",
        ),
        (
            "7cd91bd3e94ce2cf4d5c6126be7934ce4cef6ea66b51387490642a36fc08fa6a",
            "0x0388810c20163f8744eb4407176efb9aadbee3b295a171a46feeb8251cb16d4b",
        ),
    ] {
        let encoded = AptosAddress.encode(public_key.into(), &EncodeKwargs::default()).unwrap();
        assert_eq!(encoded, address);
        // Earlier versions left the zeros out
        for text in [address.to_string(), address.replacen("0x0", "0x", 1)] {
            let decoded = AptosAddress.decode(&text, &DecodeKwargs::default()).unwrap();
            assert_eq!(decoded, address[2..]);
        }
    }
}

#[test]
fn sui_and_aptos_addresses_are_hexadecimal() {
    let (non_hex, hex) = (format!("0x{}", "z".repeat(64)), format!("0x{}", "0".repeat(64)));
    for address_type in [&SuiAddress as &dyn IAddress, &AptosAddress] {
        assert!(is_valid(address_type, None, &hex));
        for address in [&non_hex, "0x", "0xzz", &format!("{hex}0")] {
            assert!(!is_valid(address_type, None, address), "{address}");
        }
    }
    let short = AptosAddress.decode("0x1", &DecodeKwargs::default()).unwrap();
    assert_eq!(short, format!("{}1", "0".repeat(63)));
}
