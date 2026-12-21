use std::collections::HashSet;

use rust_hdwallet::hdwallet::addresses::{DecodeKwargs, EncodeKwargs, IAddress, PolkadotAddress};
use rust_hdwallet::hdwallet::cryptocurrencies::{get_cryptocurrency, Polkadot};
use rust_hdwallet::hdwallet::hdwallet::{build_derivation, HDWallet, HDWalletConfig};

const ABANDON: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                       abandon abandon about";

/// (mnemonic, address index, address) at `m/44'/354'/0'/0'/{index}'`
const WALLET_VECTORS: [(&str, u32, &str); 6] = [
    // https://github.com/trustwallet/wallet-core/blob/master/swift/Tests/CoinAddressDerivationTests.swift
    (
        "shoot island position soft burden budget tooth cruel issue economy destroy above",
        0,
        "13nN6BGAoJwd7Nw1XxeBCx5YcBXuYnL94Mh7i3xBprqVSsFk",
    ),
    // https://github.com/ebellocchia/bip_utils/blob/master/tests/bip/bip44/test_bip44.py
    (ABANDON, 0, "14E9StbjYhJiAfsNMEcq5tETq79Q6EqaGyebdziY214hNWDH"),
    (ABANDON, 1, "12t8DsmWZSwJHSjNkLoku3boNVPjfxEzR31TFAk3R8Ps5JD8"),
    (ABANDON, 2, "12KJdAGdZbuxkdjreWgAYyPJ7pUxZaiSqEPB5feaEmaSr1v"),
    (ABANDON, 3, "16Rj6LBHXcy7VPU3RuueZ1SHS6orLXxQs1jLXMnakFX9326p"),
    (ABANDON, 4, "1f96jQiJ3W5A6zYSHJkUeAhodj1c4no4PwPtH9EF5yjFJsf"),
];

/// (public key, SS58 address format, address) of Ed25519 accounts:
/// <https://github.com/ebellocchia/bip_utils/blob/master/tests/addr/test_substrate_addr.py>
const ADDRESS_VECTORS: [(&str, u32, &str); 4] = [
    (
        "46ebddef8cd9bb167dc30878d7113b7e168e6f0646beffd77d69d39bad76b47a",
        0,
        "12bzRJfh7arnnfPPUZHeJUaE62QLEwhK48QnH9LXeK2m1iZU",
    ),
    (
        "8ebb52da3030f06e0c0c5f7d0fbacf6a22cedb1229bb4824a230fbe84bf89304",
        2,
        "FoTxsgYKH4AUngJAJNsqgmK85RzCc6cerkrsN18wiFfwBrn",
    ),
    (
        "e92b4b43a62fa66293f315486d66a67076e860e2aad76acb8e54f9bb7c925cd9",
        42,
        "5HLRsimRtdb11HX73JtRd79avhCMruocgDJUXdosSJK1s6nz",
    ),
    (
        "2b0538c7c738a370385dc9404fbde697e29d1243d7d7f5c5e558bf4be738b82c",
        70,
        "ctpqudSL8v7QCi3dVRZkBK55i6JGLQuyCAxqFsTho4DCMmw87",
    ),
];

fn wallet(hd: &str) -> Result<HDWallet, String> {
    HDWallet::new(HDWalletConfig {
        symbol: Polkadot::SYMBOL.to_string(),
        hd: hd.to_string(),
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
    .map_err(|error| error.to_string())
}

fn encode(public_key: &str, prefix: u32) -> Result<String, String> {
    let mut kwargs = EncodeKwargs::default();
    kwargs.public_key_address_prefix = Some(prefix);
    PolkadotAddress
        .encode(public_key.into(), &kwargs)
        .map_err(|error| error.to_string())
}

#[test]
fn derives_published_wallet_addresses() {
    let cryptocurrency = get_cryptocurrency("DOT").unwrap();
    for (mnemonic, index, address) in WALLET_VECTORS {
        let path = format!("m/44'/354'/0'/0'/{index}'");
        let derivation = build_derivation(
            "Custom", cryptocurrency, "0", "external-chain", "0", "0", "SLIP10-Ed25519", "1", "0",
            Some(&path), &[],
        )
        .unwrap();
        let mut wallet = wallet(Polkadot::DEFAULT_HD).unwrap();
        wallet.from_mnemonic(mnemonic, "BIP39").unwrap();
        wallet.from_derivation("Custom", derivation).unwrap();

        let dump = wallet.dump(&HashSet::new()).unwrap();
        assert_eq!(dump["derivation"]["address"], address, "{path}");
        let public_key = dump["derivation"]["public_key"].as_str().unwrap();
        assert_eq!(
            PolkadotAddress.decode(address, &DecodeKwargs::default()).unwrap(),
            public_key[2..]
        );
    }
}

#[test]
fn default_path_is_fully_hardened() {
    assert_eq!(Polkadot::DEFAULT_PATH, "m/44'/354'/0'/0'/0'");
}

#[test]
fn bip44_hd_is_not_supported() {
    // The BIP44 HD can't harden the change and address levels, which SLIP-0010 Ed25519 requires
    let error = wallet("BIP44").err().expect("BIP44 HD must be rejected");
    assert!(error.contains("BIP44 HD not implemented on Polkadot"), "{error}");
}

#[test]
fn rejects_unhardened_paths() {
    let cryptocurrency = get_cryptocurrency("DOT").unwrap();
    let derive = |wallet: &mut HDWallet, name: &str, path: &str| {
        let derivation = build_derivation(
            name, cryptocurrency, "0", "external-chain", "0", "0", "SLIP10-Ed25519", "1", "0",
            Some(path), &[],
        )
        .unwrap();
        wallet.from_derivation(name, derivation).map_err(|error| error.to_string())
    };
    let mut wallet = wallet("BIP32").unwrap();
    wallet.from_mnemonic(ABANDON, "BIP39").unwrap();
    derive(&mut wallet, "Custom", Polkadot::DEFAULT_PATH).unwrap();

    for (name, path) in [
        ("Custom", "m/44'/354'/0'/0/0"),
        ("Custom", "m/44'/354'/0'/0'/0"),
        ("Custom", "m/44/354'/0'/0'/0'"),
        ("BIP44", "m/44'/354'/0'/0/0"),
    ] {
        let error = derive(&mut wallet, name, path).expect_err(path);
        assert!(error.contains("every path level to be hardened"), "{name} {path}: {error}");
    }

    // A rejected path leaves the previous derivation in place
    let dump = wallet.dump(&HashSet::new()).unwrap();
    assert_eq!(dump["derivation"]["at"]["path"], Polkadot::DEFAULT_PATH);
    assert_eq!(dump["derivation"]["address"], WALLET_VECTORS[1].2);
}

#[test]
fn encodes_and_decodes_ss58_formats() {
    for (public_key, prefix, address) in ADDRESS_VECTORS {
        assert_eq!(encode(public_key, prefix).unwrap(), address);
        let mut kwargs = DecodeKwargs::default();
        kwargs.public_key_address_prefix = Some(prefix);
        assert_eq!(PolkadotAddress.decode(address, &kwargs).unwrap(), public_key);
    }
}

#[test]
fn rejects_invalid_addresses() {
    for (address, expected) in [
        ("12bzRJfh7arnnfPPUZHeJUaE62QLEwhK48QnH9LXeK2m1iZV", "checksum"),
        // Kusama
        ("FoTxsgYKH4AUngJAJNsqgmK85RzCc6cerkrsN18wiFfwBrn", "prefix"),
        ("12bzRJfh7arnnfPPUZHeJUaE62QLEwhK48QnH9LXeK2m1i", "length"),
        ("12bzRJfh7arnnfPPUZHeJUaE62QLEwhK48QnH9LXeK2m1iZ0", "character"),
        ("", "length"),
    ] {
        let error = PolkadotAddress
            .decode(address, &DecodeKwargs::default())
            .expect_err(address)
            .to_string();
        assert!(error.to_lowercase().contains(expected), "{address}: {error}");
    }
}

#[test]
fn rejects_invalid_ss58_formats() {
    for prefix in [46, 47, 16384, u32::MAX] {
        let error = encode(ADDRESS_VECTORS[0].0, prefix).unwrap_err();
        assert!(error.contains("SS58 address format"), "{prefix}: {error}");
    }
}
