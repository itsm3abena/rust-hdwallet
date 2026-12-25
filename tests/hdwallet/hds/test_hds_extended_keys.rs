//! Extended keys that must be rejected, and the deepest one that can be serialized.

use super::conftest::assert_error_contains;
use rust_hdwallet::hdwallet::derivations::CustomDerivation;
use rust_hdwallet::hdwallet::hdwallet::{HDWallet, HDWalletConfig};
use rust_hdwallet::hdwallet::hds::bip32::Bip32Hd;
use rust_hdwallet::hdwallet::hds::Ihd;

/// Test vector 5 of BIP32, see:
/// https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki#test-vector-5
const INVALID_EXTENDED_KEYS: [(&str, &str); 16] = [
    (
        "xpub661MyMwAqRbcEYS8w7XLSVeEsBXy79zSzH1J8vCdxAZningWLdN3zgtU6LBpB85b3D2yc8sfvZU521AAwdZafEz7mnzBBsz4wKY5fTtTQBm",
        "pubkey version / prvkey mismatch",
    ),
    (
        "xprv9s21ZrQH143K24Mfq5zL5MhWK9hUhhGbd45hLXo2Pq2oqzMMo63oStZzFGTQQD3dC4H2D5GBj7vWvSQaaBv5cxi9gafk7NF3pnBju6dwKvH",
        "prvkey version / pubkey mismatch",
    ),
    (
        "xpub661MyMwAqRbcEYS8w7XLSVeEsBXy79zSzH1J8vCdxAZningWLdN3zgtU6Txnt3siSujt9RCVYsx4qHZGc62TG4McvMGcAUjeuwZdduYEvFn",
        "invalid pubkey prefix 04",
    ),
    (
        "xprv9s21ZrQH143K24Mfq5zL5MhWK9hUhhGbd45hLXo2Pq2oqzMMo63oStZzFGpWnsj83BHtEy5Zt8CcDr1UiRXuWCmTQLxEK9vbz5gPstX92JQ",
        "invalid prvkey prefix 04",
    ),
    (
        "xpub661MyMwAqRbcEYS8w7XLSVeEsBXy79zSzH1J8vCdxAZningWLdN3zgtU6N8ZMMXctdiCjxTNq964yKkwrkBJJwpzZS4HS2fxvyYUA4q2Xe4",
        "invalid pubkey prefix 01",
    ),
    (
        "xprv9s21ZrQH143K24Mfq5zL5MhWK9hUhhGbd45hLXo2Pq2oqzMMo63oStZzFAzHGBP2UuGCqWLTAPLcMtD9y5gkZ6Eq3Rjuahrv17fEQ3Qen6J",
        "invalid prvkey prefix 01",
    ),
    (
        "xprv9s2SPatNQ9Vc6GTbVMFPFo7jsaZySyzk7L8n2uqKXJen3KUmvQNTuLh3fhZMBoG3G4ZW1N2kZuHEPY53qmbZzCHshoQnNf4GvELZfqTUrcv",
        "zero depth with non-zero parent fingerprint",
    ),
    (
        "xpub661no6RGEX3uJkY4bNnPcw4URcQTrSibUZ4NqJEw5eBkv7ovTwgiT91XX27VbEXGENhYRCf7hyEbWrR3FewATdCEebj6znwMfQkhRYHRLpJ",
        "zero depth with non-zero parent fingerprint",
    ),
    (
        "xprv9s21ZrQH4r4TsiLvyLXqM9P7k1K3EYhA1kkD6xuquB5i39AU8KF42acDyL3qsDbU9NmZn6MsGSUYZEsuoePmjzsB3eFKSUEh3Gu1N3cqVUN",
        "zero depth with non-zero index",
    ),
    (
        "xpub661MyMwAuDcm6CRQ5N4qiHKrJ39Xe1R1NyfouMKTTWcguwVcfrZJaNvhpebzGerh7gucBvzEQWRugZDuDXjNDRmXzSZe4c7mnTK97pTvGS8",
        "zero depth with non-zero index",
    ),
    (
        "DMwo58pR1QLEFihHiXPVykYB6fJmsTeHvyTp7hRThAtCX8CvYzgPcn8XnmdfHGMQzT7ayAmfo4z3gY5KfbrZWZ6St24UVf2Qgo6oujFktLHdHY4",
        "unknown extended key version",
    ),
    (
        "DMwo58pR1QLEFihHiXPVykYB6fJmsTeHvyTp7hRThAtCX8CvYzgPcn8XnmdfHPmHJiEDXkTiJTVV9rHEBUem2mwVbbNfvT2MTcAqj3nesx8uBf9",
        "unknown extended key version",
    ),
    (
        "xprv9s21ZrQH143K24Mfq5zL5MhWK9hUhhGbd45hLXo2Pq2oqzMMo63oStZzF93Y5wvzdUayhgkkFoicQZcP3y52uPPxFnfoLZB21Teqt1VvEHx",
        "private key 0 not in 1..n-1",
    ),
    (
        "xprv9s21ZrQH143K24Mfq5zL5MhWK9hUhhGbd45hLXo2Pq2oqzMMo63oStZzFAzHGBP2UuGCqWLTAPLcMtD5SDKr24z3aiUvKr9bJpdrcLg1y3G",
        "private key n not in 1..n-1",
    ),
    (
        "xpub661MyMwAqRbcEYS8w7XLSVeEsBXy79zSzH1J8vCdxAZningWLdN3zgtU6Q5JXayek4PRsn35jii4veMimro1xefsM58PgBMrvdYre8QyULY",
        "invalid pubkey 020000000000000000000000000000000000000000000000000000000000000007",
    ),
    (
        "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHL",
        "invalid checksum",
    ),
];
const XPRIVATE_KEY: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const XPUBLIC_KEY: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
/// Chain m/0H/1 of test vector 1
const CHILD_XPUBLIC_KEY: &str = "xpub6ASuArnXKPbfEwhqN6e3mwBcDTgzisQN1wXN9BJcM47sSikHjJf3UFHKkNAWbWMiGj7Wf5uMash7SyYq527Hqck2AxYysAA7xmALppuCkwQ";

fn wallet_on(network: &str, symbol: &str, hd: &str) -> HDWallet {
    HDWallet::new(HDWalletConfig {
        symbol: symbol.to_string(),
        hd: hd.to_string(),
        network: network.to_string(),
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
        strict: false,
        encoded: true,
    })
    .unwrap()
}

fn wallet(symbol: &str, hd: &str) -> HDWallet {
    wallet_on("mainnet", symbol, hd)
}

#[test]
fn rejects_invalid_extended_keys() {
    for (key, reason) in INVALID_EXTENDED_KEYS {
        let mut wallet = wallet("BTC", "BIP32");
        let result = if key.starts_with("xpub") {
            wallet.from_xpublic_key(key, true, false)
        } else {
            wallet.from_xprivate_key(key, true, false)
        };
        assert!(result.is_err(), "{reason}: {key}");
    }
}

#[test]
fn rejects_invalid_key_data_without_a_network() {
    for (key, reason) in INVALID_EXTENDED_KEYS {
        let expected = if reason.starts_with("zero depth") {
            "zero depth with non-zero parent fingerprint or index"
        } else if reason.starts_with("prvkey version") || reason.starts_with("invalid prvkey") {
            "private key data must start with 0x00"
        } else {
            continue;
        };
        let mut hd = Bip32Hd::from_seed(bitcoin::Network::Bitcoin, &[0; 32]).unwrap();
        if key.starts_with("xpub") {
            assert_error_contains(hd.from_xpublic_key(key, true, false), expected);
        } else {
            assert_error_contains(hd.from_xprivate_key(key, true, false), expected);
        }
    }
}

#[test]
fn loads_valid_extended_keys_of_the_network_only() {
    wallet("BTC", "BIP32").from_xprivate_key(XPRIVATE_KEY, true, true).unwrap();
    wallet("BTC", "BIP32").from_xpublic_key(XPUBLIC_KEY, true, true).unwrap();
    wallet("BTC", "BIP32").from_xpublic_key(CHILD_XPUBLIC_KEY, true, false).unwrap();
    assert_error_contains(
        wallet_on("testnet", "BTC", "BIP32").from_xprivate_key(XPRIVATE_KEY, true, true),
        "Invalid Bitcoin extended(x) private key",
    );
    assert_error_contains(
        wallet_on("testnet", "BTC", "BIP32").from_xpublic_key(XPUBLIC_KEY, true, true),
        "Invalid Bitcoin extended(x) public key",
    );
}

#[test]
fn rejects_depths_over_255() {
    let mnemonic = format!("{}about", "abandon ".repeat(11));
    // Hardened Algorand keys exceed the scalar limit after 19 levels
    for (symbol, hd, level) in [
        ("BTC", "BIP32", "/0'"),
        ("ADA", "Cardano", "/0'"),
        ("SOL", "BIP32", "/0'"),
        ("ALGO", "Algorand", "/0"),
    ] {
        let derive = |depth: usize| {
            let mut wallet = wallet(symbol, hd);
            wallet.from_mnemonic(&mnemonic, "BIP39").unwrap();
            let path = format!("m{}", level.repeat(depth));
            let derivation = CustomDerivation::new(Some(&path), None).unwrap();
            wallet.from_derivation("Custom", Box::new(derivation))
        };
        if symbol != "ALGO" {
            derive(255).unwrap();
        }
        assert!(derive(256).is_err(), "{symbol}");
    }
}
