use rust_hdwallet::hdwallet::libs::base58::{check_encode, encode};
use rust_hdwallet::hdwallet::wif::{decode_wif, private_key_to_wif, wif_to_private_key};

const PRIVATE_KEY: &str = "0c28fca386c7a227600b2fe50b7cae11ec86d3bf1fbe471be89827e19d72aa1d";
const WIFS: [(&str, &str); 2] = [
    ("5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ", "wif"),
    ("KwdMAjGmerYanjeui5SHS7JkmpZvVipYvB2LJGU1ZxJwYvP98617", "wif-compressed"),
];
const PREFIX: u8 = 0x80;

#[test]
fn round_trip() {
    let private_key = hex::decode(PRIVATE_KEY).unwrap();
    for (wif, wif_type) in WIFS {
        assert_eq!(private_key_to_wif(&private_key, wif_type, PREFIX).unwrap(), wif);
        assert_eq!(wif_to_private_key(wif, PREFIX).unwrap(), PRIVATE_KEY);
        assert_eq!(decode_wif(wif, PREFIX).unwrap().1, wif_type);
    }
}

#[test]
fn rejects_mistyped_characters() {
    // One wrong character must not silently import another private key
    for (wif, _) in WIFS {
        for position in 0..wif.len() {
            let other = if &wif[position..=position] == "A" { "B" } else { "A" };
            let mut typo = wif.to_string();
            typo.replace_range(position..=position, other);
            assert!(decode_wif(&typo, PREFIX).is_err(), "{typo}");
        }
    }
}

#[test]
fn rejects_invalid_payloads() {
    let payload = [&[PREFIX], hex::decode(PRIVATE_KEY).unwrap().as_slice()].concat();
    let compressed = |suffix: u8| check_encode(&[&payload[..], &[suffix]].concat(), None);
    assert_eq!(decode_wif(&compressed(0x01), PREFIX).unwrap().1, "wif-compressed");
    assert!(decode_wif(&compressed(0x55), PREFIX).is_err());

    let error = decode_wif(&encode(&[&payload[..], &[0; 4]].concat(), None), PREFIX).unwrap_err();
    assert!(error.to_string().contains("Invalid WIF checksum"), "{error}");
    for wif in ["", "1", &encode(&payload[..4], None), &check_encode(&[PREFIX], None)] {
        assert!(decode_wif(wif, PREFIX).is_err(), "{wif}");
    }
}
