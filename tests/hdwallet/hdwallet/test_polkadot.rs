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
        "bc9bc9991e2ef95c835ef44b9b1b6b5e2615e29d1f8457b0e46394fe8a9c5dd5",
        0,
        "15GJHHsLuGzbo5EXwKkn6fbwuaWbdzPCiwgoX7VqA2c4eeCH",
    ),
    (
        "8ebb52da3030f06e0c0c5f7d0fbacf6a22cedb1229bb4824a230fbe84bf89304",
        2,
        "FoTxsgYKH4AUngJAJNsqgmK85RzCc6cerkrsN18wiFfwBrn",
    ),
    (
        "c8d35b9ba5791e02eb437b926f7ac9cb6b335132a07f4fbc0d8964831fc6dc39",
        42,
        "5Gc2DjzzF21Uddk3aYYwjBRsjxVwgudDNnKzn9UzHFJp8gKJ",
    ),
    (
        "2bf6deb9b2f60ec281497eb01c005515c8123d50c52ab572f72f384acfb77357",
        70,
        "ctps9QwSgf32DV7a4PpDXWfBH2boVpSvbNTHL9vBS2K8p1bZX",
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
