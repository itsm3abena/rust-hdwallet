use std::collections::HashSet;

use rust_hdwallet::hdwallet::cryptocurrencies::Nano;
use rust_hdwallet::hdwallet::derivations::CustomDerivation;
use rust_hdwallet::hdwallet::hdwallet::{HDWallet, HDWalletConfig};

/// <https://docs.nano.org/integration-guides/key-management/>
const MNEMONIC: &str = "edge defense waste choose enrich upon flee junk siren film clown finish \
    luggage leader kid quick brick print evidence swap drill paddle truly occur";

#[test]
fn test_nano_default_path() {
    // Nano wallets (Ledger, Nault, Natrium) derive accounts at m/44'/165'/<index>', hardened only
    assert_eq!(Nano::DEFAULT_HD, "BIP32");
    assert_eq!(Nano::DEFAULT_PATH, "m/44'/165'/0'");

    let mut wallet = HDWallet::new(HDWalletConfig {
        symbol: Nano::SYMBOL.to_string(),
        hd: Nano::DEFAULT_HD.to_string(),
        network: "mainnet".to_string(),
        language: "english".to_string(),
        passphrase: Some("some password".to_string()),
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
    wallet.from_mnemonic(MNEMONIC, "BIP39").unwrap();
    let derivation = CustomDerivation::new(Some(Nano::DEFAULT_PATH), None).unwrap();
    wallet.from_derivation("Custom", Box::new(derivation)).unwrap();

    let dump = wallet.dump(&HashSet::new()).unwrap();
    let derivation = &dump["derivation"];
    assert_eq!(derivation["at"]["path"], "m/44'/165'/0'");
    assert_eq!(
        derivation["private_key"],
        "3be4fc2ef3f3b7374e6fc4fb6e7bb153f8a2998b3b3dab50853eabe128024143"
    );
    assert_eq!(
        derivation["address"],
        "nano_1pu7p5n3ghq1i1p4rhmek41f5add1uh34xpb94nkbxe8g4a6x1p69emk8y1d"
    );
}
