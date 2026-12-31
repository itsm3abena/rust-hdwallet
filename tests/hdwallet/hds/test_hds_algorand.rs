//! Algorand private keys must control the shown address, also on non-hardened levels.

use rust_hdwallet::hdwallet::eccs::{IPrivateKey, IPublicKey, KholawEd25519PrivateKey};
use rust_hdwallet::hdwallet::hds::algorand::AlgorandHd;
use rust_hdwallet::hdwallet::hds::Ihd;

/// BIP39 seed of "abandon" x 11 + "about", without a passphrase.
const SEED: &str = "5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc1\
                    9a5ac40b389cd370d086206dec8aa6c43daea6690f20ad3d8d48b2d2ce9e38e4";
const DEFAULT_ADDRESS: &str = "ACJDJWM7GWMKJFROZP2VSWZBP5FLSSMMMFXL5MPLZQRPQFARUKKRLAZ53E";
const DEFAULT_PRIVATE_KEY: &str = "30eea1ebcfa10444b5ec00acb81f229ae7ae7bb639099f0e393203334c68b5619240cf3c596ba3e78723c6005f245e88e28ac68de9c84103031ef838613fcb91";
const DEFAULT_XPRIVATE_KEY: &str = "xprv3TB6UmkBBVY3SvKUwTGRRNFkvXG6CMJ3ufbB1euxyPV7Kmw6unA1bMD6efZ5GJnMKuTpr8vLAA4EeLia3onUrsFeYpZdekfY1eC6MNLAvLQ3xpeQkQvn4eyp3Ayy5RZMukbnM88Bk7o29sprW6Q3s9n";

fn derive(path: &str) -> AlgorandHd {
    let mut hd = AlgorandHd::from_seed_hex(SEED).unwrap();
    hd.derive_path(path).unwrap();
    hd
}

fn watch_only(path: &str) -> AlgorandHd {
    let mut hd = AlgorandHd::from_seed_hex(SEED).unwrap();
    hd.from_xpublic_key(&derive(path).xpublic_key(true).unwrap(), true, false).unwrap();
    hd
}

#[test]
fn private_keys_match_their_addresses() {
    for path in [
        "m/44'/283'/0'", "m/44'/283'/0'/0'", "m/44'/283'/0'/0", "m/44'/283'/0'/0/0", "m/44'/283'/0'/1/7",
        "m/0'/0", "m/0/0'",
    ] {
        let hd = derive(path);
        let private = KholawEd25519PrivateKey::from_bytes(hd.private_extended().unwrap()).unwrap();
        assert_eq!(&private.public_key().raw_compressed()[1..], hd.pub_key_bytes(), "{path}");

        let mut restored = AlgorandHd::from_seed_bytes(&[0; 32]).unwrap();
        restored.from_xprivate_key(&hd.xprivate_key(true).unwrap(), true, false).unwrap();
        assert_eq!(restored.address().unwrap(), hd.address().unwrap(), "{path}");
    }
}

#[test]
fn default_path_matches_python_hdwallet_and_the_watch_only_wallet() {
    let hd = derive("m/44'/283'/0'/0/0");
    assert_eq!(hd.address().unwrap(), DEFAULT_ADDRESS);
    assert_eq!(hd.private_key().as_deref(), Some(DEFAULT_PRIVATE_KEY));
    assert_eq!(hd.xprivate_key(true).as_deref(), Some(DEFAULT_XPRIVATE_KEY));

    let mut public = watch_only("m/44'/283'/0'");
    public.derive_path("m/0/0").unwrap();
    assert_eq!(public.address().unwrap(), DEFAULT_ADDRESS);
    assert_eq!(public.xpublic_key(true), hd.xpublic_key(true));
    assert_eq!(public.private_key(), None);
}

/// Private keys exceed the scalar limit after 19 levels, watch-only wallets reach the maximum depth.
#[test]
fn depth_limits() {
    let mut hd = derive(&format!("m{}", "/0".repeat(19)));
    assert!(hd.drive(0).unwrap_err().to_string().contains("exceeds Ed25519 scalar limit"));

    let mut public = watch_only("m");
    public.derive_path(&format!("m{}", "/0".repeat(255))).unwrap();
    assert!(public.drive(0).unwrap_err().to_string().contains("can't exceed 255"));
}
