use super::conftest::{json_str, TestData};
use rust_hdwallet::hdwallet::seeds::BIP39Seed;

#[test]
fn test_bip39_seeds() {
    let data = TestData::load();
    let bip39 = data.seeds["BIP39"].as_object().expect("BIP39 seeds");

    for (words, languages) in bip39 {
        let languages = languages.as_object().expect("languages");
        for (lang, language_data) in languages {
            let mnemonic = json_str(&language_data["mnemonic"]);
            assert_eq!(
                BIP39Seed::from_mnemonic_with_passphrase(&mnemonic, None).unwrap(),
                json_str(&language_data["non-passphrase-seed"])
            );

            if language_data["passphrases"].is_null() {
                continue;
            }

            for (passphrase, expected_seed) in language_data["passphrases"]
                .as_object()
                .expect("passphrases")
            {
                assert_eq!(
                    BIP39Seed::from_mnemonic_with_passphrase(&mnemonic, Some(passphrase)).unwrap(),
                    json_str(expected_seed)
                );
                assert_eq!(
                    BIP39Seed::from_mnemonic_with_passphrase(&mnemonic, Some(passphrase)).unwrap(),
                    json_str(expected_seed)
                );
            }

            let _ = (words, lang);
        }
    }
}

#[test]
fn test_bip39_seed_japanese_vector() {
    // Vector 0 of test_JP_BIP39.json (linked from BIP39), words separated by U+3000
    let words = [vec!["あいこくしん"; 11], vec!["あおぞら"]].concat();
    assert_eq!(
        BIP39Seed::from_mnemonic_with_passphrase(
            &words.join("\u{3000}"),
            Some("㍍ガバヴァぱばぐゞちぢ十人十色"),
        )
        .unwrap(),
        "a262d6fb6122ecf45be09c50492b31f92e9beb7d9a845987a02cefda57a15f9c\
         467a17872029a9e92299b5cbdf306e3a0ee620245cbd508959b6cb7ca637bd55"
    );
    let invalid_checksum = ["あいこくしん"; 12].join("\u{3000}");
    assert!(BIP39Seed::from_mnemonic_with_passphrase(&invalid_checksum, None).is_err());
}

#[test]
fn test_bip39_seed_same_words_same_seed() {
    let mnemonic = format!("{}about", "abandon ".repeat(11));
    let seed = BIP39Seed::from_mnemonic_with_passphrase(&mnemonic, Some("TREZOR")).unwrap();
    assert!(seed.starts_with("c55257c360c07c72"));
    let typed = format!("  {}\n", mnemonic.to_uppercase().replace(' ', "  "));
    assert_eq!(
        BIP39Seed::from_mnemonic_with_passphrase(&typed, Some("TREZOR")).unwrap(),
        seed
    );
}
