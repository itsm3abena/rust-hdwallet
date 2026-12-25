use std::collections::HashSet;

use super::conftest::{assert_error_contains, json_str, TestData};
use rust_hdwallet::hdwallet::cryptocurrencies::get_cryptocurrency;
use rust_hdwallet::hdwallet::derivations::{DerivationKind, IDerivation, LnurlAuthDerivation};
use rust_hdwallet::hdwallet::hdwallet::{build_derivation, HDWallet, HDWalletConfig};
use serde_json::json;

#[test]
fn derivation_lnurl_auth() {
    let data = &TestData::load().derivations["LNURL-Auth"];
    let default = &data["default"];
    let hashing_key = json_str(&data["hashing-key"]);

    let derivation = LnurlAuthDerivation::new(None).unwrap();
    assert_eq!(LnurlAuthDerivation::name(), json_str(&default["name"]));
    assert_eq!(
        DerivationKind::from_name("LNURL-Auth").unwrap(),
        DerivationKind::LnurlAuth
    );
    assert_eq!(json!(derivation.purpose()), default["purpose"]);
    assert_eq!(derivation.path(), json_str(&default["path"]));
    assert_eq!(json!(derivation.indexes()), default["indexes"]);
    assert_eq!(json!(derivation.depth()), default["depth"]);
    assert_eq!(LnurlAuthDerivation::hashing_key_path(), derivation.path());

    // Test vector of the LUD-05 specification
    let lud05 = &data["lud-05"];
    let derivation = LnurlAuthDerivation::from_hashing_key(
        &json_str(&lud05["hashing-key"]),
        &json_str(&lud05["domain"]),
    )
    .unwrap();
    assert_eq!(json!(derivation.indexes()[1..]), lud05["path-suffix"]);
    assert_eq!(derivation.path(), json_str(&lud05["path"]));

    for from in data["from"].as_array().unwrap() {
        let (domain, path) = (json_str(&from["domain"]), json_str(&from["path"]));
        let derivation = LnurlAuthDerivation::from_hashing_key(&hashing_key, &domain).unwrap();
        assert_eq!(derivation.path(), path);
        assert_eq!(json!(derivation.indexes()), from["indexes"]);
        assert_eq!(json!(derivation.depth()), from["depth"]);

        let mut derivation = LnurlAuthDerivation::new(Some(&path)).unwrap();
        assert_eq!(json!(derivation.indexes()), from["indexes"]);
        derivation.clean().unwrap();
        assert_eq!(derivation.path(), json_str(&default["path"]));
    }
}

#[test]
fn derivation_lnurl_auth_invalid() {
    let hashing_key = json_str(&TestData::load().derivations["LNURL-Auth"]["hashing-key"]);

    for path in ["m/", "m/44'/0", "m/138/0"] {
        assert_error_contains(
            LnurlAuthDerivation::new(Some(path)),
            "Bad LNURL-auth derivation purpose",
        );
    }
    for (key, domain, error) in [
        (hashing_key.as_str(), "", "Domain name is required"),
        ("FAKE_HASHING_KEY", "site.com", "Bad hashing key, it must be a hex string or bytes"),
        (&hashing_key[2..], "site.com", "Bad hashing key length"),
    ] {
        assert_error_contains(LnurlAuthDerivation::from_hashing_key(key, domain), error);
    }
}

#[test]
fn derivation_lnurl_auth_linking_keys() {
    let data = &TestData::load().derivations["LNURL-Auth"];
    let mut wallet = HDWallet::new(HDWalletConfig {
        symbol: "BTC".to_string(),
        hd: "BIP32".to_string(),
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
    wallet.from_seed_hex(&json_str(&data["seed"])).unwrap();

    let derivation = build_derivation(
        "LNURL-Auth",
        get_cryptocurrency("BTC").unwrap(),
        "0", "0", "0", "0", "0", "0", "0",
        None,
        &[],
    )
    .unwrap();
    wallet.from_derivation("LNURL-Auth", derivation).unwrap();
    let hashing_key = wallet.dump(&HashSet::new()).unwrap()["derivation"]["private_key"].clone();
    assert_eq!(hashing_key, data["hashing-key"]);

    let exclude = HashSet::from(["root".to_string()]);
    for from in data["from"].as_array().unwrap() {
        let derivation = LnurlAuthDerivation::from_hashing_key(
            &json_str(&hashing_key),
            &json_str(&from["domain"]),
        )
        .unwrap();
        wallet.update_derivation("LNURL-Auth", Box::new(derivation)).unwrap();

        let dumps = wallet.dumps(&exclude).unwrap().unwrap();
        assert_eq!(dumps.as_array().unwrap().len(), 1);
        assert_eq!(dumps[0]["at"]["path"], from["path"]);
        assert_eq!(dumps[0]["private_key"], from["private-key"]);
        assert_eq!(dumps[0]["public_key"], from["public-key"]);
    }
}
