//! Sr25519 keys of the Substrate HD, the scheme of Polkadot.js and `subkey`.

use std::collections::HashSet;

use rust_hdwallet::hdwallet::addresses::PolkadotAddress;
use rust_hdwallet::hdwallet::cryptocurrencies::get_cryptocurrency;
use rust_hdwallet::hdwallet::hdwallet::{build_derivation, HDWallet, HDWalletConfig};
use rust_hdwallet::hdwallet::hds::substrate::ECC_NAME as SR25519;
use rust_hdwallet::hdwallet::seeds::SubstrateSeed;
use serde_json::Value;

const DEV_PHRASE: &str = "bottom drive obey lake curtain smoke basket hold race lonely fit walk";

fn fixture() -> Vec<Value> {
    let data: Value =
        serde_json::from_str(include_str!("../../data/json/substrate.json")).unwrap();
    data["wallets"].as_array().unwrap().clone()
}

fn wallet(hd: &str, passphrase: &str) -> HDWallet {
    HDWallet::new(HDWalletConfig {
        symbol: "DOT".to_string(),
        hd: hd.to_string(),
        network: "mainnet".to_string(),
        language: "english".to_string(),
        passphrase: (!passphrase.is_empty()).then(|| passphrase.to_string()),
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
    .unwrap()
}

fn derive(wallet: &mut HDWallet, name: &str, path: &str) -> Result<Value, String> {
    let cryptocurrency = get_cryptocurrency("DOT").unwrap();
    let derivation = build_derivation(
        name, cryptocurrency, "0", "external-chain", "0", "0", "SLIP10-Ed25519", "1", "0",
        Some(path), &[],
    )
    .map_err(|error| error.to_string())?;
    wallet
        .from_derivation(name, derivation)
        .map_err(|error| error.to_string())?;
    wallet.dump(&HashSet::new()).map_err(|error| error.to_string())
}

fn encode(public_key: &str, prefix: u32) -> String {
    PolkadotAddress::encode_sr25519(public_key.into(), Some(prefix)).unwrap()
}

/// Whether a path has a `/soft` junction, a single slash.
fn has_soft_junction(path: &str) -> bool {
    path.replace("//", "\0").contains('/')
}

fn text<'a>(case: &'a Value, key: &str) -> &'a str {
    case[key].as_str().unwrap()
}

#[test]
fn derives_reference_wallets() {
    for case in fixture() {
        let label = format!("{} {:?}", &text(&case, "phrase")[..6], text(&case, "path"));
        let mut wallet = wallet("Substrate", text(&case, "password"));
        wallet.from_mnemonic(text(&case, "phrase"), "BIP39").unwrap();
        let dump = derive(&mut wallet, "Substrate", text(&case, "path")).unwrap();

        assert_eq!(dump["hd"], "Substrate", "{label}");
        assert_eq!(dump["ecc"], SR25519, "{label}");
        assert_eq!(dump["seed"], case["seed"], "{label}");
        let derivation = &dump["derivation"];
        assert_eq!(derivation["at"]["path"], case["path"], "{label}");
        // The reference mixes randomness into the nonce of soft junctions, so after one only
        // the scalar half of the secret key is comparable
        let private_key = derivation["private_key"].as_str().unwrap();
        if has_soft_junction(text(&case, "path")) {
            assert_eq!(private_key[..64], text(&case, "secret_key")[..64], "{label}");
        } else {
            assert_eq!(private_key, text(&case, "secret_key"), "{label}");
        }
        assert_eq!(derivation["public_key"], case["public_key"], "{label}");
        let prefix = case["prefix"].as_u64().unwrap() as u32;
        if prefix == 0 {
            assert_eq!(derivation["address"], case["address"], "{label}");
        }
        // Other networks, such as Kusama (2) and generic Substrate (42)
        assert_eq!(encode(text(&case, "public_key"), prefix), text(&case, "address"), "{label}");
    }
}

#[test]
fn published_sp_core_vectors() {
    // sp-core sr25519 tests: derive_hard_known_pair, derive_soft_known_pair, sr_test_vector,
    // seeded_pair, and the DEV_ADDRESS of the default phrase
    for (path, public_key) in [
        ("//Alice", "d43593c715fdd31c61141abd04a99fd6822c8558854ccde39a5684e7a56da27d"),
        ("/Alice", "d6c71059dbbe9ad2b0ed3f289738b800836eb425544ce694825285b958ca755e"),
    ] {
        let mut wallet = wallet("Substrate", "");
        wallet.from_mnemonic(DEV_PHRASE, "BIP39").unwrap();
        let dump = derive(&mut wallet, "Substrate", path).unwrap();
        assert_eq!(dump["derivation"]["public_key"], public_key, "{path}");
    }
    let alice = "d43593c715fdd31c61141abd04a99fd6822c8558854ccde39a5684e7a56da27d";
    assert_eq!(encode(alice, 42), "5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY");

    let mut dev = wallet("Substrate", "");
    dev.from_mnemonic(DEV_PHRASE, "BIP39").unwrap();
    let root = dev.dump(&HashSet::new()).unwrap();
    assert_eq!(
        encode(root["root_public_key"].as_str().unwrap(), 42),
        "5DfhGyQdFobKM8NsWvEeAKk5EQQgYe9AydgJ7rMB6E1EqRzV"
    );

    for (mini_secret, public_key) in [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "44a996beb1eef7bdcab976ab6d2ca26104834164ecf28fb375600576fcc6eb0f",
        ),
        (
            &hex::encode(b"12345678901234567890123456789012"),
            "741c08a06f41c596608f6774259bd9043304adfa5d3eea62760bd9be97634d63",
        ),
    ] {
        let mut wallet = wallet("Substrate", "");
        wallet.from_private_key(mini_secret).unwrap();
        let dump = derive(&mut wallet, "Substrate", "").unwrap();
        assert_eq!(dump["derivation"]["public_key"], public_key);
        assert_eq!(dump["derivation"]["mini_secret"], *mini_secret);
    }
}

#[test]
fn substrate_bip39_seeds() {
    // substrate-bip39 tests, all generated with the "Substrate" password
    for (phrase, seed) in [
        (
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            "44e9d125f037ac1d51f0a7d3649689d422c2af8b1ec8e00d71db4d7bf6d127e33f50c3d5c84fa3e5399c72d6cbbbbc4a49bf76f76d952f479d74655a2ef2d453",
        ),
        (
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
            "4313249608fe8ac10fd5886c92c4579007272cb77c21551ee5b8d60b780416850f1e26c1f4b8d88ece681cb058ab66d6182bc2ce5a03181f7b74c27576b5c8bf",
        ),
        (
            "gravity machine north sort system female filter attitude volume fold club stay feature office ecology stable narrow fog",
            "fbcc5229ade0c0ff018cb7a329c5459f91876e4dde2a97ddf03c832eab7f26124366a543f1485479c31a9db0d421bda82d7e1fe562e57f3533cb1733b001d84d",
        ),
        (
            "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold",
            "938ba18c3f521f19bd4a399c8425b02c716844325b1a65106b9d1593fbafe5e0b85448f523f91c48e331995ff24ae406757cff47d11f240847352b348ff436ed",
        ),
    ] {
        assert_eq!(
            SubstrateSeed::from_mnemonic_with_passphrase(phrase, Some("Substrate")).unwrap(),
            seed,
            "{phrase}"
        );
    }
}

#[test]
fn imports_seeds_and_private_keys() {
    let cases = fixture();
    let case = cases.iter().find(|case| text(case, "path") == "//polkadot//0/1").unwrap();

    let mut from_seed = wallet("Substrate", "");
    from_seed.from_seed_hex(text(case, "seed")).unwrap();
    let dump = derive(&mut from_seed, "Substrate", text(case, "path")).unwrap();
    assert_eq!(dump["derivation"]["address"], case["address"]);
    // A soft junction derives the secret key directly, so there is no mini secret
    assert_eq!(dump["derivation"]["mini_secret"], Value::Null);

    // The 64-byte secret key of the root, then the same path
    let root = from_seed.dump(&HashSet::new()).unwrap();
    let mut from_key = wallet("Substrate", "");
    from_key
        .from_private_key(root["root_private_key"].as_str().unwrap())
        .unwrap();
    let dump = derive(&mut from_key, "Substrate", text(case, "path")).unwrap();
    assert_eq!(dump["derivation"]["address"], case["address"]);
}

#[test]
fn public_keys_only_follow_soft_junctions() {
    let cases = fixture();
    let root = cases.iter().find(|case| text(case, "path").is_empty() && case["prefix"] == 0).unwrap();
    let soft = cases.iter().find(|case| text(case, "path") == "/0").unwrap();

    let mut wallet = wallet("Substrate", "");
    wallet.from_public_key(text(root, "public_key")).unwrap();
    let dump = derive(&mut wallet, "Substrate", "/0").unwrap();
    assert_eq!(dump["derivation"]["public_key"], soft["public_key"]);
    assert_eq!(dump["derivation"]["address"], soft["address"]);
    assert_eq!(dump["derivation"]["private_key"], Value::Null);

    let error = derive(&mut wallet, "Substrate", "//0").unwrap_err();
    assert!(error.contains("Hard derivation needs the private key"), "{error}");
}

#[test]
fn rejects_mismatched_derivations_and_bad_paths() {
    let mut substrate = wallet("Substrate", "");
    substrate.from_mnemonic(DEV_PHRASE, "BIP39").unwrap();
    for (name, path) in [("Custom", "m/44'/354'/0'/0'/0'"), ("BIP44", "m/44'/354'/0'/0/0")] {
        let error = derive(&mut substrate, name, path).unwrap_err();
        assert!(error.contains("does not apply to the Substrate HD"), "{name}: {error}");
    }
    for path in ["polkadot", "//", "//Alice///password", "m/0'"] {
        assert!(derive(&mut substrate, "Substrate", path).is_err(), "{path}");
    }

    let mut bip32 = wallet("BIP32", "");
    bip32.from_mnemonic(DEV_PHRASE, "BIP39").unwrap();
    let error = derive(&mut bip32, "Substrate", "//Alice").unwrap_err();
    assert!(error.contains("does not apply to the BIP32 HD"), "{error}");
}

#[test]
fn soft_derived_keys_are_reproducible() {
    let derive_once = || {
        let mut wallet = wallet("Substrate", "");
        wallet.from_mnemonic(DEV_PHRASE, "BIP39").unwrap();
        derive(&mut wallet, "Substrate", "//polkadot/0/1").unwrap()["derivation"]["private_key"]
            .clone()
    };
    assert_eq!(derive_once(), derive_once());
}

#[test]
fn sr25519_addresses_round_trip() {
    for case in fixture() {
        let prefix = case["prefix"].as_u64().unwrap() as u32;
        assert_eq!(
            PolkadotAddress::decode_sr25519(text(&case, "address"), Some(prefix)).unwrap(),
            text(&case, "public_key")
        );
    }
    // Not 32 bytes, and not a Ristretto25519 point
    assert!(PolkadotAddress::encode_sr25519([0u8; 31].as_slice().into(), None).is_err());
    assert!(PolkadotAddress::encode_sr25519([0xffu8; 32].as_slice().into(), None).is_err());
}
