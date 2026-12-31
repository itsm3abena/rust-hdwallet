//! Keys and addresses of single cryptocurrencies, from their own projects or other wallets.

use std::collections::HashSet;

use rust_hdwallet::hdwallet::addresses::{
    DecodeKwargs, IAddress, P2TRAddress, P2WPKHAddress, P2WSHAddress,
};
use rust_hdwallet::hdwallet::cli::run_from;
use rust_hdwallet::hdwallet::cryptocurrencies::{get_cryptocurrency, Solana};
use rust_hdwallet::hdwallet::hdwallet::{build_derivation, HDWallet, HDWalletConfig};
use serde_json::Value;

const ABANDON: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                       abandon abandon about";

fn wallet(symbol: &str, hd: &str, network: &str) -> HDWallet {
    HDWallet::new(HDWalletConfig {
        symbol: symbol.to_string(),
        hd: hd.to_string(),
        network: network.to_string(),
        language: "english".to_string(),
        passphrase: None,
        public_key_type: "compressed".to_string(),
        cardano_type: "shelley-icarus".to_string(),
        address_type: None,
        mode: "segwit".to_string(),
        mnemonic_type: "segwit".to_string(),
        checksum: false,
        payment_id: None,
        staking_public_key: None,
        semantic: None,
        strict: false,
        encoded: true,
    })
    .unwrap()
}

fn derivation(wallet: &HDWallet) -> Value {
    wallet.dump(&HashSet::from(["root".to_string()])).unwrap()
}

/// (network, private key, wif), <https://github.com/dogecoin/dogecoin/blob/master/src/test/data/base58_keys_valid.json>
const DOGECOIN: [(&str, &str, &str); 2] = [
    (
        "mainnet",
        "0e017cc6ad98c6646a1139114e8dcd9bf2537f3e0306a2f43dea03f91fea370a",
        "QP5rQxpaP8HHPEdCEqxTjiHGWRvsyPvzZJeJ9BCxpfT13FN9VesQ",
    ),
    (
        "testnet",
        "ae03398655b29f80badf1e6909e75ccf9bcdb6062e8886d0aca4b3d46a82aa83",
        "ckaDjxhDsVyZTHLUF7uoojCXVYcciUGeEk53VFzKUJsKUKhnbUnZ",
    ),
];

#[test]
fn dogecoin_wif() {
    for (network, private_key, wif) in DOGECOIN {
        let mut wallet = wallet("DOGE", "BIP44", network);
        wallet.from_private_key(private_key).unwrap();
        assert_eq!(derivation(&wallet)["wif"], wif);
        wallet.from_wif(wif).unwrap();
        assert_eq!(derivation(&wallet)["private_key"], private_key);
    }
}

/// <https://github.com/iancoleman/bip39/blob/master/tests/spec/tests.js>
#[test]
fn namecoin_wif() {
    let private_key = "cf05e2029714b97f03e7c3993f80e146b0c3bc2c98f1ef6115f79b91835226f7";
    let wif = "TkJvbqVdNnGsCtFaV2nE8x3qqhYnYriRkGAB4747cEDRg9VUKKiz";
    let mut wallet = wallet("NMC", "BIP44", "mainnet");
    wallet.from_private_key(private_key).unwrap();
    assert_eq!(derivation(&wallet)["wif"], wif);
    wallet.from_wif(wif).unwrap();
    assert_eq!(derivation(&wallet)["private_key"], private_key);
    assert_eq!(derivation(&wallet)["address"], "Mw2vK2Bvex1yYtYF6sfbEg2YGoUc98YUD2");
}

/// <https://github.com/qtumproject/qtum/blob/master/src/test/data/key_io_valid.json>
#[test]
fn qtum_segwit_addresses() {
    let vectors: [(&dyn IAddress, &str, &str, &str); 6] = [
        (&P2WPKHAddress, "qc", "qc1qvyq0cc6rahyvsazfdje0twl7ez82ndmu3tfnhk", "6100fc6343edc8c874496cb2f5bbfec88ea9b77c"),
        (&P2WSHAddress, "qc", "qc1qyucykdlhp62tezs0hagqury402qwhk589q80tqs5myh3rxq34nwqyr4y7j", "27304b37f70e94bc8a0fbf500e0c957a80ebda87280ef58214d92f119811acdc"),
        (&P2TRAddress, "qc", "qc1p83n3au0rjylefxq2nc2xh2y4jzz4pm6zxj4mw5pagdjjr2a9f36sf82qps", "3c671ef1e3913f94980a9e146ba895908550ef4234abb7503d436521aba54c75"),
        (&P2WPKHAddress, "tq", "tq1qcrh3yqn4nlleplcez2yndq2ry8h9ncg3y58j76", "c0ef1202759fff90ff19128936814321ee59e111"),
        (&P2WSHAddress, "tq", "tq1quyl9ujpgwr2chdzdnnalen48sup245vdfnh2jxhsuq3yx80rrwlq8l8vyu", "e13e5e482870d58bb44d9cfbfccea78702aad18d4ceea91af0e022431de31bbe"),
        (&P2TRAddress, "tq", "tq1p35n52jy6xkm4wd905tdy8qtagrn73kqdz73xe4zxpvq9t3fp50aq9ehl4t", "8d2745489a35b75734afa2da43817d40e7e8d80d17a26cd4460b0055c521a3fa"),
    ];
    for (address_type, hrp, address, program) in vectors {
        let mut kwargs = DecodeKwargs::default();
        kwargs.hrp = Some(hrp);
        assert_eq!(address_type.decode(address, &kwargs).unwrap(), program);
    }

    // https://github.com/trustwallet/wallet-core/blob/master/swift/Tests/Blockchains/QtumTests.swift
    let mut wallet = wallet("QTUM", "BIP32", "mainnet");
    wallet
        .from_private_key("55f9cbb0376c422946fa28397c1219933ac60b312ede41bfacaf701ecd546625")
        .unwrap();
    assert_eq!(
        derivation(&wallet)["addresses"]["p2wpkh"],
        "qc1qytnqzjknvv03jwfgrsmzt0ycmwqgl0as6uywkk"
    );
}

/// Solana wallets derive accounts at m/44'/501'/<index>'/0', hardened only.
#[test]
fn solana_default_path() {
    let mut wallet = wallet("SOL", Solana::DEFAULT_HD, "mainnet");
    wallet.from_mnemonic(ABANDON, "BIP39").unwrap();
    let path = build_derivation(
        "Custom", get_cryptocurrency("SOL").unwrap(), "0", "0", "0", "0", "0", "0", "0",
        Some(Solana::DEFAULT_PATH), &[],
    )
    .unwrap();
    wallet.from_derivation("Custom", path).unwrap();
    assert_eq!(derivation(&wallet)["address"], "HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk");
}

/// <https://github.com/spesmilo/electrum/blob/master/tests/test_wallet_vertical.py>
#[test]
fn electrum_v2_segwit_address() {
    let mut wallet = wallet("BTC", "Electrum-V2", "mainnet");
    wallet
        .from_mnemonic(
            "bitter grass shiver impose acquire brush forget axis eager alone wine silver",
            "Electrum-V2",
        )
        .unwrap();
    let first = build_derivation(
        "Electrum", get_cryptocurrency("BTC").unwrap(), "0", "0", "0", "0", "0", "0", "0", None, &[],
    )
    .unwrap();
    wallet.from_derivation("Electrum", first).unwrap();
    assert_eq!(derivation(&wallet)["address"], "bc1q3g5tmkmlvxryhh843v4dz026avatc0zzr6h3af");
}

fn dump_bip38(symbol: &str, wif: &str) -> Result<String, i32> {
    run_from(&[
        "dump", "--symbol", symbol, "--wif", wif, "--bip38", "--passphrase", "TestingOneTwoThree",
    ])
}

#[test]
fn bip38_uses_the_wif_prefix_of_the_network() {
    // https://github.com/bitcoin/bips/blob/master/bip-0038.mediawiki#test-vectors
    let encrypted = "6PRVWUbkzzsbcVac2qwfssoUJAN1Xhrg6bNk8J7Nzm5H7kxEbn2Nh2ZoGg";
    let private_key = "cbf4b9f70470856bb4f40f80b87edb90865997ffee6df315ab166d713af433a5";
    for (symbol, prefix) in [("BTC", "5KN7MzqK5wt2TP1fQCYyHBtDrXdJuXbUzm4A9rKAteGu3Qi5CVR"), ("DOGE", "6")] {
        let output: Value = serde_json::from_str(&dump_bip38(symbol, encrypted).unwrap()).unwrap();
        assert_eq!(output["derivation"]["private_key"], private_key);
        assert!(output["derivation"]["wif"].as_str().unwrap().starts_with(prefix), "{symbol}");
    }
    // Encrypted for a Dogecoin address, which the bip38 crate can't check
    let dogecoin = "6PYVzmXj7TGYrc3qtmvSmhQBwMi4ZEFs6DA7FBKBKiaS9xcMzb3BVzaue3";
    assert_eq!(dump_bip38("DOGE", dogecoin), Err(1));
}

/// (private key, wif) of testnet, the same in the three nodes:
/// <https://github.com/RavenProject/Ravencoin/blob/master/src/test/data/base58_keys_valid.json>
const RAVENCOIN_TESTNET: (&str, &str) = (
    "b9f4892c9e8282028fea1d2667c4dc5213564d41fc5783896a0d843fc15089f3",
    "cTpB4YiyKiBcPxnefsDpbnDxFDffjqJob8wGCEDXxgQ7zQoMXJdH",
);
const TESTNET_ROOT_XPRIVATE_KEY: &str = "tprv8ZgxMBicQKsPe5YMU9gHen4Ez3ApihUfykaqUorj9t6FDqy3nP6eoXiAo2ssvpAjoLroQxHqr3R5nE3a5dU3DHTjTgJDd7zrbniJr6nrCzd";
const TESTNET_ROOT_XPUBLIC_KEY: &str = "tpubD6NzVbkrYhZ4XYa9MoLt4BiMZ4gkt2faZ4BcmKu2a9te4LDpQmvEz2L2yDERivHxFPnxXXhqDRkUNnQCpZggCyEZLBktV7VaSmwayqMJy1s";

#[test]
fn ravencoin_family_testnet_prefixes() {
    let (private_key, wif) = RAVENCOIN_TESTNET;
    for symbol in ["RVN", "EVR", "FOXD"] {
        let mut hd_wallet = wallet(symbol, "BIP32", "testnet");
        hd_wallet.from_wif(wif).unwrap();
        let dump = derivation(&hd_wallet);
        assert_eq!((&dump["private_key"], &dump["wif"]), (&private_key.into(), &wif.into()), "{symbol}");

        hd_wallet.from_mnemonic(ABANDON, "BIP39").unwrap();
        for _ in 0..2 {
            let dump = hd_wallet.dump(&HashSet::new()).unwrap();
            assert_eq!(dump["root_xprivate_key"], TESTNET_ROOT_XPRIVATE_KEY, "{symbol}");
            assert_eq!(dump["root_xpublic_key"], TESTNET_ROOT_XPUBLIC_KEY, "{symbol}");
            hd_wallet.from_xprivate_key(TESTNET_ROOT_XPRIVATE_KEY, true, true).unwrap();
        }
    }
}
