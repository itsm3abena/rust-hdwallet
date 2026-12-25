//! CashAddr and token-aware (CashTokens) addresses, with the vectors of
//! <https://github.com/cashtokens/cashtokens/blob/master/test-vectors/cashaddr.json>.

use std::collections::HashSet;

use super::conftest::{assert_error_contains, json_str, TestData};
use rust_hdwallet::hdwallet::addresses::iaddress::{
    DecodeKwargs, EncodeKwargs, EncodePublicKey, IAddress,
};
use rust_hdwallet::hdwallet::addresses::BitcoinCashAddress;
use rust_hdwallet::hdwallet::hdwallet::{HDWallet, HDWalletConfig};
use rust_hdwallet::hdwallet::libs::cashaddr::{cashaddr_decode, cashaddr_encode};
use serde_json::Value;

const HASH_SIZES: [u64; 8] = [20, 24, 28, 32, 40, 48, 56, 64];
const PUBLIC_KEY_HASH: &str = "d0922970a0d10b34833d306246258260cc51ffbb";
const STD: u32 = 0x00;
const TOKEN: u32 = 0x10;
/// HRP, standard address, token-aware address.
const ADDRESSES: [(&str, &str, &str); 3] = [
    (
        "bitcoincash",
        "bitcoincash:qrgfy2ts5rgskdyr85cxy339sfsvc50lhv53p906xq",
        "bitcoincash:zrgfy2ts5rgskdyr85cxy339sfsvc50lhvnmjmpuen",
    ),
    (
        "bchtest",
        "bchtest:qrgfy2ts5rgskdyr85cxy339sfsvc50lhvsr9zddpu",
        "bchtest:zrgfy2ts5rgskdyr85cxy339sfsvc50lhvhfkurt70",
    ),
    (
        "bchreg",
        "bchreg:qrgfy2ts5rgskdyr85cxy339sfsvc50lhv2lnrw7z6",
        "bchreg:zrgfy2ts5rgskdyr85cxy339sfsvc50lhvd4qaqcaf",
    ),
];

fn encode(hrp: &'static str, prefix: Option<u32>) -> Result<String, String> {
    let public_key = json_str(&TestData::load().addresses["SLIP10-Secp256k1"]["compressed-public-key"]);
    let mut kwargs = EncodeKwargs::default();
    kwargs.hrp = Some(hrp);
    kwargs.public_key_address_prefix = prefix;
    BitcoinCashAddress
        .encode(EncodePublicKey::Str(&public_key), &kwargs)
        .map_err(|error| error.to_string())
}

fn decode(address: &str, hrp: &'static str, prefix: Option<u32>) -> Result<String, String> {
    let mut kwargs = DecodeKwargs::default();
    kwargs.hrp = Some(hrp);
    kwargs.public_key_address_prefix = prefix;
    BitcoinCashAddress
        .decode(address, &kwargs)
        .map_err(|error| error.to_string())
}

#[test]
fn test_cashaddr_vectors() {
    let vectors: Vec<Value> =
        serde_json::from_str(include_str!("../../data/json/cashaddr.json")).unwrap();
    assert_eq!(vectors.len(), 67);
    for vector in &vectors {
        let cashaddr = json_str(&vector["cashaddr"]);
        let (prefix, address) = cashaddr.split_once(':').unwrap();
        let size = vector["payloadSize"].as_u64().unwrap();
        let size_bits = HASH_SIZES.iter().position(|&bytes| bytes == size).unwrap();
        let mut payload = vec![((vector["type"].as_u64().unwrap() as u8) << 3) | size_bits as u8];
        payload.extend(hex::decode(json_str(&vector["payload"])).unwrap());

        assert_eq!(cashaddr_encode(prefix, &payload), Some(cashaddr.clone()));
        for form in [cashaddr.clone(), address.to_string(), cashaddr.to_uppercase()] {
            assert_eq!(cashaddr_decode(prefix, &form), Some(payload.clone()), "{form}");
        }
    }
}

#[test]
fn test_token_aware_addresses() {
    for (hrp, address, token_address) in ADDRESSES {
        assert_eq!(encode(hrp, None).unwrap(), address);
        assert_eq!(encode(hrp, Some(STD)).unwrap(), address);
        assert_eq!(encode(hrp, Some(TOKEN)).unwrap(), token_address);
        assert_eq!(decode(address, hrp, Some(STD)).unwrap(), PUBLIC_KEY_HASH);
        assert_eq!(decode(token_address, hrp, Some(TOKEN)).unwrap(), PUBLIC_KEY_HASH);
    }
}

#[test]
fn test_invalid_version_bytes() {
    let (hrp, address, token_address) = ADDRESSES[0];
    let p2sh = cashaddr_encode(hrp, &[&[0x08][..], &[0; 20]].concat()).unwrap();
    assert_error_contains(decode(token_address, hrp, None), "Invalid CashAddr version byte");
    assert_error_contains(decode(address, hrp, Some(TOKEN)), "Invalid CashAddr version byte");
    assert_error_contains(decode(&p2sh, hrp, None), "Invalid CashAddr version byte");
    // The Base58 prefix of testnet is not a CashAddr version byte
    assert_error_contains(encode(hrp, Some(0x6f)), "Invalid CashAddr P2PKH version byte");
    assert_error_contains(decode(address, hrp, Some(0x6f)), "Invalid CashAddr P2PKH version byte");
}

#[test]
fn test_only_bitcoin_cash_dumps_token_addresses() {
    for (symbol, token_address) in [
        ("BCH", Some("bitcoincash:zqyx49mu0kkn9ftfj6hje6g2wfer34yfnqnpwfwhlf")),
        ("SLP", None),
        ("XEC", None),
    ] {
        let mut wallet = HDWallet::new(HDWalletConfig {
            symbol: symbol.to_string(),
            hd: "BIP44".to_string(),
            network: "mainnet".to_string(),
            language: "english".to_string(),
            passphrase: None,
            public_key_type: "compressed".to_string(),
            cardano_type: "shelley-icarus".to_string(),
            address_type: None,
            mode: "standard".to_string(),
            mnemonic_type: "standard".to_string(),
            checksum: false,
            payment_id: None,
            staking_public_key: None,
            semantic: None,
            strict: true,
            encoded: true,
        })
        .unwrap();
        wallet.from_entropy(&"00".repeat(16), "BIP39").unwrap();
        let derivation = rust_hdwallet::hdwallet::derivations::CustomDerivation::new(
            Some("m/44'/145'/0'/0/0"),
            None,
        )
        .unwrap();
        wallet.from_derivation("Custom", Box::new(derivation)).unwrap();

        let dump = wallet.dump(&HashSet::new()).unwrap();
        let addresses = dump["derivation"]["addresses"].as_object().unwrap();
        let tokens: Vec<&str> = addresses
            .iter()
            .filter(|(label, _)| label.starts_with("token-"))
            .map(|(_, address)| address.as_str().unwrap())
            .collect();
        assert_eq!(tokens, token_address.into_iter().collect::<Vec<_>>(), "{symbol}");
    }
}
