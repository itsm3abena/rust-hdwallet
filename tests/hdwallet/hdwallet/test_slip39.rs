use std::collections::HashSet;

use rust_hdwallet::hdwallet::cryptocurrencies::get_cryptocurrency;
use rust_hdwallet::hdwallet::hdwallet::{build_derivation, HDWallet, HDWalletConfig};
use rust_hdwallet::hdwallet::mnemonics::{SLIP39Mnemonic, SLIP39Options};
use serde_json::Value;

const BIP39_WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon \
                           abandon abandon abandon about";
const SECRET: &str = "00000000000000000000000000000000";
/// m/84'/0'/0'/0/0 when the master secret 00..00 is the BIP32 seed, as Trezor does
const TREZOR_ADDRESS: &str = "bc1qsqs4ja3sm84vhtc7k3palld0nwga7tf47azjsq";
/// m/84'/0'/0'/0/0 of the BIP39 words
const BIP39_ADDRESS: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

fn wallet(symbol: &str, hd: &str, passphrase: Option<&str>) -> HDWallet {
    let network = "mainnet";
    HDWallet::new(HDWalletConfig {
        symbol: symbol.to_string(),
        hd: hd.to_string(),
        network: network.to_string(),
        language: "english".to_string(),
        passphrase: passphrase.map(str::to_string),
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

fn dump(wallet: &HDWallet) -> Value {
    wallet.dump(&HashSet::new()).unwrap()
}

fn address(wallet: &mut HDWallet) -> String {
    let first = build_derivation(
        "BIP84", get_cryptocurrency("BTC").unwrap(), "0", "0", "0", "0", "0", "0", "0", None, &[],
    )
    .unwrap();
    wallet.from_derivation("BIP84", first).unwrap();
    dump(wallet)["derivation"]["address"].as_str().unwrap().to_string()
}

fn two_of_three(passphrase: &str) -> SLIP39Options {
    SLIP39Options {
        groups: vec![(2, 3)],
        passphrase: passphrase.to_string(),
        ..Default::default()
    }
}

#[test]
fn official_vectors_root_key() {
    let vectors: Vec<(String, Vec<String>, String, String)> =
        serde_json::from_str(include_str!("../../data/json/slip39-vectors.json")).unwrap();
    for (description, shares, master_secret, xprivate_key) in vectors {
        let mut wallet = wallet("BTC", "BIP32", Some("TREZOR"));
        let result = wallet.from_mnemonic(&shares.join("\n"), "SLIP39");
        assert_eq!(result.is_ok(), !master_secret.is_empty(), "{description}");
        if result.is_ok() {
            let exclude = HashSet::from(["derivation".to_string()]);
            let dump = wallet.dump(&exclude).unwrap();
            assert_eq!(dump["entropy"], master_secret, "{description}");
            assert_eq!(dump["seed"], master_secret, "{description}");
            assert_eq!(dump["root_xprivate_key"], xprivate_key, "{description}");
        }
    }
}

#[test]
fn trezor_way() {
    let shares = SLIP39Mnemonic::from_entropy_with_options(&[0; 16], &two_of_three("hdwallet")).unwrap();
    let shares: Vec<&str> = shares.lines().collect();
    for chosen in [&shares[..2], &shares[1..], &[shares[0], shares[2]], &shares] {
        let mut wallet = wallet("BTC", "BIP84", Some("hdwallet"));
        wallet.from_mnemonic(&chosen.join(" , ").to_uppercase(), "SLIP39").unwrap();
        assert_eq!(address(&mut wallet), TREZOR_ADDRESS);
        assert_eq!(dump(&wallet)["mnemonic"], chosen.join("\n"));
        assert_eq!(dump(&wallet)["entropy"], SECRET);
    }
    // The wrong passphrase opens another wallet
    let mut other = wallet("BTC", "BIP84", None);
    other.from_mnemonic(&shares[..2].join("\n"), "SLIP39").unwrap();
    assert_ne!(address(&mut other), TREZOR_ADDRESS);

    let mut wallet = wallet("BTC", "BIP84", Some("hdwallet"));
    wallet.from_entropy(SECRET, "SLIP39").unwrap();
    assert_eq!(address(&mut wallet), TREZOR_ADDRESS);
    let mnemonic = dump(&wallet)["mnemonic"].as_str().unwrap().to_string();
    assert_eq!(SLIP39Mnemonic::decode_with_passphrase(&mnemonic, "hdwallet").unwrap(), [0; 16]);
    wallet.from_seed_hex(SECRET).unwrap();
    assert_eq!(address(&mut wallet), TREZOR_ADDRESS);
}

#[test]
fn bip39_backup_way() {
    let shares = SLIP39Mnemonic::from_bip39(BIP39_WORDS, &two_of_three("")).unwrap();
    let words = SLIP39Mnemonic::to_bip39(&shares, "", "english").unwrap();
    let mut wallet = wallet("BTC", "BIP84", None);
    wallet.from_mnemonic(&words, "BIP39").unwrap();
    assert_eq!(address(&mut wallet), BIP39_ADDRESS);
    // The same shares used directly open the wallet of the entropy instead
    wallet.from_mnemonic(&shares, "SLIP39").unwrap();
    assert_eq!(address(&mut wallet), TREZOR_ADDRESS);
}

#[test]
fn cryptocurrencies() {
    let share = SLIP39Mnemonic::from_entropy_with_options(&[0; 16], &Default::default()).unwrap();
    wallet("ETH", "BIP44", None).from_mnemonic(&share, "SLIP39").unwrap();
    assert!(wallet("ADA", "Cardano", None).from_mnemonic(&share, "SLIP39").is_err());
    assert!(wallet("XMR", "Monero", None).from_mnemonic(&share, "SLIP39").is_err());
}
