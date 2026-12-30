use rust_hdwallet::hdwallet::derivations::{normalize_derivation, Bip44Derivation, DerivationStep};
use rust_hdwallet::hdwallet::utils::{indexes_to_path, path_to_indexes};

#[test]
fn rejects_invalid_paths() {
    for path in [
        "m/0/2147483648", "m/0/2147483648'", "m/0/4294967296", "m////0", "m/m/0", "m/0//1", "m/0/",
        "m/0'1", "m/0''", "m/0/-1", "m/+1", "m/'", "0/1",
    ] {
        assert!(path_to_indexes(path).is_err(), "{path}");
        assert!(normalize_derivation(Some(path), None).is_err(), "{path}");
    }
    for path in ["m/0/0-2147483648", "m/0/0-2147483648'", "m/0-1-2", "m/2-1", "m/1-1", "m/0'-2'"] {
        assert!(normalize_derivation(Some(path), None).is_err(), "{path}");
    }
}

#[test]
fn keeps_the_highest_indexes() {
    let (text, indexes) = ("m/2147483647/2147483647'", [0x7fff_ffff, 0xffff_ffff]);
    let (path, parsed, steps) = normalize_derivation(Some(text), None).unwrap();
    assert_eq!((path.as_str(), &parsed[..]), (text, &indexes[..]));
    let step = |hardened| DerivationStep::Index { index: 0x7fff_ffff, hardened };
    assert_eq!(steps, [step(false), step(true)]);
    assert_eq!(path_to_indexes(text).unwrap(), indexes);
    assert_eq!(indexes_to_path(&indexes), text);
}

#[test]
fn rejects_out_of_range_accounts_and_addresses() {
    let bip44 = |account: u32, address: u32| {
        Bip44Derivation::new(None, Some(account.into()), None, Some(address.into())).is_ok()
    };
    assert!(bip44(0x7fff_ffff, 0x7fff_ffff));
    assert!(!bip44(0x8000_0000, 0));
    assert!(!bip44(0, 0x8000_0000));
}
