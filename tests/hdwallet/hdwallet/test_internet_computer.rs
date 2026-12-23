use std::collections::HashSet;

use rust_hdwallet::hdwallet::addresses::{
    DecodeKwargs, EncodeKwargs, IAddress, InternetComputerAddress,
};
use rust_hdwallet::hdwallet::cryptocurrencies::{get_cryptocurrency, InternetComputer};
use rust_hdwallet::hdwallet::eccs::{IPrivateKey, IPublicKey, Slip10Secp256k1PrivateKey};
use rust_hdwallet::hdwallet::hdwallet::{build_derivation, HDWallet, HDWalletConfig};
use serde_json::{json, Value};

/// <https://github.com/trustwallet/wallet-core/blob/master/swift/Tests/CoinAddressDerivationTests.swift>
const MNEMONIC: &str =
    "shoot island position soft burden budget tooth cruel issue economy destroy above";
const ACCOUNT_ID: &str = "6f8e568160a3c8362789848dc0fa52891964473c045cc25208a305fb35b7c4ab";
const PRINCIPAL: &str = "yp2or-rd5pz-rb6ze-jc7ox-bgzsw-bdzl6-kw7hx-waxlv-opogo-csipn-yqe";

fn public_key(private_key: &str) -> String {
    let private_key =
        Slip10Secp256k1PrivateKey::from_bytes(&hex::decode(private_key).unwrap()).unwrap();
    hex::encode(private_key.public_key().raw_compressed())
}

fn encode(private_key: &str, address_type: Option<&'static str>) -> Result<String, String> {
    let mut kwargs = EncodeKwargs::default();
    kwargs.address_type = address_type;
    InternetComputerAddress
        .encode(public_key(private_key).as_str().into(), &kwargs)
        .map_err(|error| error.to_string())
}

fn decode(address: &str, address_type: Option<&'static str>) -> Result<String, String> {
    let mut kwargs = DecodeKwargs::default();
    kwargs.address_type = address_type;
    InternetComputerAddress.decode(address, &kwargs).map_err(|error| error.to_string())
}

fn dump(address_type: Option<&str>) -> Result<Value, String> {
    let mut wallet = HDWallet::new(HDWalletConfig {
        symbol: InternetComputer::SYMBOL.to_string(),
        hd: InternetComputer::DEFAULT_HD.to_string(),
        network: "mainnet".to_string(),
        language: "english".to_string(),
        passphrase: None,
        public_key_type: "compressed".to_string(),
        cardano_type: "shelley-icarus".to_string(),
        address_type: address_type.map(str::to_string),
        mode: "standard".to_string(),
        mnemonic_type: "standard".to_string(),
        checksum: false,
        payment_id: None,
        staking_public_key: None,
        semantic: None,
        strict: true,
        encoded: true,
    })
    .map_err(|error| error.to_string())?;
    wallet.from_mnemonic(MNEMONIC, "BIP39").map_err(|error| error.to_string())?;
    let derivation = build_derivation(
        "BIP44", get_cryptocurrency("ICP").unwrap(), "0", "external-chain", "0", "0",
        "SLIP10-Secp256k1", "1", "0", None, &[],
    )
    .map_err(|error| error.to_string())?;
    wallet.from_derivation("BIP44", derivation).map_err(|error| error.to_string())?;
    wallet.dump(&HashSet::new()).map_err(|error| error.to_string())
}

#[test]
fn registry() {
    let cryptocurrency = get_cryptocurrency("ICP").unwrap();
    assert_eq!(cryptocurrency.name, "Internet-Computer");
    assert_eq!(cryptocurrency.coin_type, 223);
    assert_eq!(cryptocurrency.default_path, "m/44'/223'/0'/0/0");
}

#[test]
fn wallet_dump_lists_both_address_types() {
    for address_type in [None, Some("account-id"), Some("principal")] {
        let derivation = &dump(address_type).unwrap()["derivation"];
        assert_eq!(derivation["at"]["path"], InternetComputer::DEFAULT_PATH);
        assert_eq!(
            derivation["addresses"],
            json!({"account-id": ACCOUNT_ID, "principal": PRINCIPAL})
        );
    }
    let error = dump(Some("legacy")).unwrap_err();
    assert!(error.contains("Wrong Internet-Computer address type"), "{error}");
}

#[test]
fn account_id() {
    // https://github.com/trustwallet/wallet-core/blob/master/rust/chains/tw_internet_computer/src/address.rs
    let address =
        encode("ee42eaada903e20ef6e5069f0428d552475c1ea7ed940842da6448f6ef9d48e7", None).unwrap();
    assert_eq!(address, "2f25874478d06cf68b9833524a6390d0ba69c566b02f46626979a3d6a4153211");
    for address in [
        address.as_str(),
        "fb257577279ecac604d4780214af95aa6adc3a814f6f3d6d7ac844d1deca500a",
        "e90c48d54847f4758f1d6b589a1db2500757a49a6722d4f775e050107b4b752d",
        "a7c5baf393aed527ef6fb3869fbf84dd4e562edf9b04bd8f9bfbd6b8e6a22776",
        "bb3357cba483f268d044d4bbd4639f82c16028a76eebdf62c51bc11fc918d278",
    ] {
        assert_eq!(decode(address, None).unwrap(), address[8..]);
    }

    for (address, expected) in [
        ("3357cba483f268d044d4bbd4639f82c16028a76eebdf62c51bc11fc918d278b", "Invalid length"),
        ("3357cba483f268d044d4bbd4639f82c16028a76eebdf62c51bc11fc918d278bce", "Invalid length"),
        ("553357cba483f268d044d4bbd4639f82c16028a76eebdf62c51bc11fc918d278", "Invalid checksum"),
        ("zz3357cba483f268d044d4bbd4639f82c16028a76eebdf62c51bc11fc918d278", "not a hex string"),
        ("", "Invalid length"),
    ] {
        let error = decode(address, None).expect_err(address);
        assert!(error.contains(expected), "{address}: {error}");
    }
}

#[test]
fn principal() {
    // https://github.com/trustwallet/wallet-core/blob/master/rust/chains/tw_internet_computer/src/protocol/identity.rs
    let principal = encode(
        "227102911bb99ce7285a55f952800912b7d22ebeeeee59d77fc33a5d7c7080be",
        Some("principal"),
    )
    .unwrap();
    assert_eq!(principal, "hpikg-6exdt-jn33w-ndty3-fc7jc-tl2lr-buih3-cs3y7-tftkp-sfp62-gqe");
    assert_eq!(
        decode(&principal, Some("principal")).unwrap(),
        "971cd2ddeecd1cf1b28be914d7a5c43441f6296f1f9966a7c8aff68d"
    );

    for (address, expected) in [
        (principal.to_uppercase(), "not lowercase groups of five"),
        (principal.replace('-', ""), "not lowercase groups of five"),
        (format!("{principal}-"), "not lowercase groups of five"),
        (format!("{}a", &principal[..principal.len() - 1]), "Invalid checksum"),
        (principal.replacen('h', "1", 1), "not lowercase base32"),
        (principal.replacen('h', "é", 1), "Invalid"),
        // The management canister and the anonymous principal aren't made from a public key
        ("aaaaa-aa".to_string(), "Invalid length"),
        ("2vxsx-fae".to_string(), "Invalid length"),
        (String::new(), "Invalid length"),
    ] {
        let error = decode(&address, Some("principal")).expect_err(&address);
        assert!(error.contains(expected), "{address}: {error}");
    }
}

#[test]
fn rejects_unknown_address_types() {
    for error in [
        encode(&"01".repeat(32), Some("legacy")).unwrap_err(),
        decode(ACCOUNT_ID, Some("legacy")).unwrap_err(),
    ] {
        assert!(error.contains("Invalid Internet-Computer address type"), "{error}");
    }
}
