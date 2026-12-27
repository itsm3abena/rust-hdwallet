//! An HD that is reused or cleaned must not keep anything of the previous key.

use rust_hdwallet::hdwallet::hds::algorand::AlgorandHd;
use rust_hdwallet::hdwallet::hds::bip32::Bip32Hd;
use rust_hdwallet::hdwallet::hds::cardano::CardanoHd;
use rust_hdwallet::hdwallet::hds::slip10::Slip10Hd;
use rust_hdwallet::hdwallet::hds::Ihd;
use rust_hdwallet::hdwallet::hdwallet::{HDWallet, HDWalletConfig};

const SEED: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const OTHER_SEED: [u8; 16] = [0xff; 16];
// m/0' and m/0'/1 of SEED, from BIP32 test vector 1
const XPRIVATE_KEY: &str = "xprv9uHRZZhk6KAJC1avXpDAp4MDc3sQKNxDiPvvkX8Br5ngLNv1TxvUxt4cV1rGL5hj6KCesnDYUhd7oWgT11eZG7XnxHrnYeSvkzY7d2bhkJ7";
const XPUBLIC_KEY: &str = "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw";
const CHILD_XPUBLIC_KEY: &str = "xpub6ASuArnXKPbfEwhqN6e3mwBcDTgzisQN1wXN9BJcM47sSikHjJf3UFHKkNAWbWMiGj7Wf5uMash7SyYq527Hqck2AxYysAA7xmALppuCkwQ";

fn bip32(seed: &[u8]) -> Bip32Hd {
    Bip32Hd::from_seed(bitcoin::Network::Bitcoin, seed).unwrap()
}

/// Every HD with extended keys, loaded from a seed.
fn hds(seed: &[u8]) -> Vec<Box<dyn Ihd>> {
    let mut hds: Vec<Box<dyn Ihd>> = vec![
        Box::new(bip32(seed)),
        Box::new(Slip10Hd::new("SLIP10Nist256p1ECC").unwrap()),
        Box::new(AlgorandHd::from_seed_bytes(seed).unwrap()),
        Box::new(CardanoHd::new("shelley-icarus", "mainnet").unwrap()),
    ];
    for hd in &mut hds {
        hd.from_seed(seed).unwrap();
    }
    hds
}

type State = (Option<String>, Option<String>, Option<u32>, Option<u32>, Option<String>);

fn state(hd: &dyn Ihd) -> State {
    (hd.xprivate_key(true), hd.xpublic_key(true), hd.depth(), hd.index(), hd.parent_fingerprint())
}

#[test]
fn imported_child_key_is_the_root() {
    for (mut hd, mut source) in hds(&OTHER_SEED).into_iter().zip(hds(&SEED)) {
        source.from_derivation("m/44'/7'").unwrap();
        let parent = state(source.as_ref());
        source.from_derivation("m/44'/7'/5").unwrap();
        let child = source.xpublic_key(true);
        let name = hd.registry_name();

        // Imported as a private and then as a public key, over another seed
        hd.from_xprivate_key(parent.0.as_ref().unwrap(), true, false).unwrap();
        assert_eq!(state(hd.as_ref()), parent, "{name}");
        assert_eq!(hd.root_xprivate_key(true), parent.0, "{name}");
        for watch_only in [false, true] {
            if watch_only {
                hd.from_xpublic_key(parent.1.as_ref().unwrap(), true, false).unwrap();
                assert_eq!((hd.root_xprivate_key(true), hd.root_private_key()), (None, None), "{name}");
            }
            assert_eq!((hd.seed_hex(), hd.root_xpublic_key(true)), (None, parent.1.clone()), "{name}");
            // The second derivation starts at the root again
            for _ in 0..2 {
                hd.from_derivation("m/5").unwrap();
                assert_eq!(hd.xpublic_key(true), child, "{name}");
                if watch_only {
                    assert_eq!(hd.private_key(), None, "{name}");
                }
            }
            hd.clean_derivation().unwrap();
            assert_eq!((hd.xpublic_key(true), hd.depth(), hd.index()), (parent.1.clone(), parent.2, parent.3), "{name}");
        }

        hd.from_seed(&SEED).unwrap();
        source.clean_derivation().unwrap();
        assert_eq!(state(hd.as_ref()), state(source.as_ref()), "{name}");
    }
}

#[test]
fn single_keys_have_no_root_and_no_children() {
    for (mut hd, other) in hds(&SEED).into_iter().zip(hds(&OTHER_SEED)) {
        let name = hd.registry_name();
        hd.from_private_key(&other.private_key().unwrap()).unwrap();
        assert_eq!(hd.public_key(), other.public_key(), "{name}");
        let kept = [
            hd.seed_hex(), hd.root_private_key(), hd.root_public_key(), hd.root_chain_code(),
            hd.root_xprivate_key(true), hd.root_xpublic_key(true), hd.xprivate_key(true),
            hd.xpublic_key(true), hd.chain_code(),
        ];
        assert!(kept.iter().all(Option::is_none), "{name}: {kept:?}");
        assert!(hd.from_derivation("m/0").is_err(), "{name}");

        if name != "Algorand" {
            hd.from_seed(&SEED).unwrap();
            hd.from_public_key(&other.public_key().unwrap()).unwrap();
            assert_eq!((hd.public_key(), hd.private_key()), (other.public_key(), None), "{name}");
            assert!(hd.from_derivation("m/0").is_err(), "{name}");
        }
    }
}

#[test]
fn bip32_vector() {
    let mut hd = bip32(&OTHER_SEED);
    hd.from_xprivate_key(XPRIVATE_KEY, true, false).unwrap();
    assert_eq!(hd.root_xpublic_key(true).as_deref(), Some(XPUBLIC_KEY));
    hd.from_derivation("m/1").unwrap();
    assert_eq!(hd.xpublic_key(true).as_deref(), Some(CHILD_XPUBLIC_KEY));
    hd.clean_derivation().unwrap();
    assert_eq!((hd.xpublic_key(true).as_deref(), hd.depth()), (Some(XPUBLIC_KEY), Some(1)));
}

#[test]
fn uncompressed_import_keeps_its_parent_fingerprint() {
    let mut hd = bip32(&OTHER_SEED);
    hd.configure(Some(0x80), "uncompressed", false);
    hd.from_xprivate_key(XPRIVATE_KEY, true, false).unwrap();
    assert_eq!(hd.xprivate_key(true).as_deref(), Some(XPRIVATE_KEY));
    assert_eq!(hd.parent_fingerprint().as_deref(), Some("3442193e"));
}

#[test]
fn hex_extended_keys() {
    for (mut hd, source) in hds(&OTHER_SEED).into_iter().zip(hds(&SEED)) {
        let xprivate_key = source.xprivate_key(false).unwrap();
        hd.from_xprivate_key(&xprivate_key, false, true).unwrap();
        assert_eq!(state(hd.as_ref()), state(source.as_ref()));
        assert!(hd.from_xprivate_key(&format!("{xprivate_key}00"), false, false).is_err());
        let xpublic_key = source.xpublic_key(false).unwrap();
        hd.from_xpublic_key(&xpublic_key, false, true).unwrap();
        assert_eq!(hd.xpublic_key(true), source.xpublic_key(true));
        assert!(hd.from_xpublic_key(&xpublic_key[..xpublic_key.len() - 2], false, false).is_err());
    }
}

#[test]
fn wallet_forgets_the_previous_source() {
    let (symbol, hd, network) = ("BTC", "BIP32", "mainnet");
    let mut wallet = HDWallet::new(HDWalletConfig {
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
    .unwrap();
    let mnemonic = format!("{}about", "abandon ".repeat(11));
    let dump = |wallet: &HDWallet| wallet.dump(&["derivation".to_string()].into()).unwrap();

    wallet.from_mnemonic(&mnemonic, "BIP39").unwrap();
    assert_eq!(dump(&wallet)["mnemonic"], mnemonic);
    assert_eq!(dump(&wallet)["strength"], 128);
    // A seed that can't be loaded changes nothing
    let before = dump(&wallet);
    assert!(wallet.from_seed_hex("zz").is_err());
    assert_eq!(dump(&wallet), before);

    wallet.from_xpublic_key(XPUBLIC_KEY, true, false).unwrap();
    let after = dump(&wallet);
    for key in ["entropy", "strength", "mnemonic", "seed", "root_xprivate_key", "root_private_key"] {
        assert!(after[key].is_null(), "{key}: {after}");
    }
    assert_eq!(after["root_xpublic_key"], XPUBLIC_KEY);
}
