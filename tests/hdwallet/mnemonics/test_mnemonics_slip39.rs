use rust_hdwallet::hdwallet::mnemonics::{IMnemonic, Mnemonics, SLIP39Mnemonic, SLIP39Options};

const BIP39_WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon \
                           abandon abandon abandon about";

fn split(groups: &str, group_threshold: usize, passphrase: &str) -> Vec<String> {
    let options = SLIP39Options {
        group_threshold,
        groups: SLIP39Mnemonic::parse_groups(groups).unwrap(),
        passphrase: passphrase.to_string(),
        ..Default::default()
    };
    let shares = SLIP39Mnemonic::from_entropy_with_options(&[7; 32], &options).unwrap();
    shares.lines().map(str::to_string).collect()
}

/// Official test vectors of trezor/python-shamir-mnemonic, an empty secret must fail.
#[test]
fn test_slip39_vectors() {
    let vectors: Vec<(String, Vec<String>, String, String)> =
        serde_json::from_str(include_str!("../../data/json/slip39-vectors.json")).unwrap();
    assert_eq!(vectors.len(), 45);
    for (description, shares, master_secret, _) in vectors {
        let secret = SLIP39Mnemonic::decode_with_passphrase(&shares.join("\n"), "TREZOR");
        assert_eq!(secret.map(hex::encode).unwrap_or_default(), master_secret, "{description}");
        assert_eq!(SLIP39Mnemonic::is_valid(&shares), !master_secret.is_empty(), "{description}");
    }
}

#[test]
fn test_slip39_words() {
    assert!(Mnemonics::is_mnemonic("SLIP39"));
    assert!(Mnemonics::names().contains(&"SLIP39"));
    for (words, bytes) in [(20, 16), (23, 20), (27, 24), (30, 28), (33, 32), (59, 64)] {
        let share = SLIP39Mnemonic::from_words(words, "english").unwrap();
        let mnemonic = SLIP39Mnemonic::new(&share).unwrap();
        assert_eq!(mnemonic.words(), words);
        assert_eq!(SLIP39Mnemonic::decode(mnemonic.shares()).unwrap().len(), bytes);
    }
    assert!(SLIP39Mnemonic::from_words(24, "english").is_err());
    assert!(SLIP39Mnemonic::from_words(20, "french").is_err());
    assert!(SLIP39Mnemonic::from_entropy(&[0; 17], "english").is_err());
}

#[test]
fn test_slip39_groups_and_passphrase() {
    let decode = |shares: &[String]| {
        SLIP39Mnemonic::decode_with_passphrase(&shares.join(", "), "hdwallet")
    };
    let shares = split("2/3,3/5,1/1", 2, "hdwallet");
    assert_eq!(shares.len(), 9);
    let (first, second, single) = (&shares[..3], &shares[3..8], &shares[8..]);

    for enough in [&shares[..], &[&first[1..], &second[2..]].concat(), &[&second[..3], single].concat()] {
        assert_eq!(decode(enough).unwrap(), [7; 32]);
    }
    for missing in [first, &second[..2], &[&first[..1], &second[..3]].concat(), &[]] {
        assert!(decode(missing).is_err());
    }
    // Every passphrase recovers a valid secret, only one is the right one
    assert_ne!(SLIP39Mnemonic::decode(&shares).unwrap(), [7; 32]);
    // Shares of two different splits don't mix
    assert!(decode(&[&first[..1], &split("2/3", 1, "hdwallet")[1..2]].concat()).is_err());
}

#[test]
fn test_slip39_share_checksum() {
    let share = &split("1/1", 1, "")[0];
    assert!(SLIP39Mnemonic::is_valid_share(&share.to_uppercase()));
    let mut words: Vec<&str> = share.split(' ').collect();
    words[5] = if words[5] == "academic" { "acid" } else { "academic" };
    assert!(!SLIP39Mnemonic::is_valid_share(&words.join(" ")));
    assert!(!SLIP39Mnemonic::is_valid_share(BIP39_WORDS));
}

#[test]
fn test_slip39_options() {
    let decoded = |groups| SLIP39Mnemonic::parse_groups(groups);
    assert_eq!(decoded("2/3, 3/5").unwrap(), [(2, 3), (3, 5)]);
    for groups in ["3/2", "0/1", "2", "a/b", "", "2/3/4"] {
        assert!(decoded(groups).is_err(), "{groups}");
    }

    let options = |group_threshold, groups, passphrase: &str, iteration_exponent| SLIP39Options {
        group_threshold,
        groups,
        passphrase: passphrase.to_string(),
        extendable: false,
        iteration_exponent,
    };
    let split = |options| SLIP39Mnemonic::from_entropy_with_options(&[0; 16], &options);
    let share = split(options(1, vec![(16, 16)], "p", 0)).unwrap();
    assert_eq!(SLIP39Mnemonic::decode_with_passphrase(&share, "p").unwrap(), [0; 16]);
    for invalid in [
        options(2, vec![(1, 1)], "", 0),
        options(0, vec![(1, 1)], "", 0),
        options(1, vec![(1, 2)], "", 0),
        options(1, vec![(2, 17)], "", 0),
        options(1, vec![(1, 1); 17], "", 0),
        options(1, vec![], "", 0),
        options(1, vec![(1, 1)], "pässphrase", 0),
        options(1, vec![(1, 1)], "", 16),
    ] {
        assert!(split(invalid.clone()).is_err(), "{invalid:?}");
    }
}

#[test]
fn test_slip39_bip39_backup() {
    let options = SLIP39Options { passphrase: "hdwallet".to_string(), ..Default::default() };
    let share = SLIP39Mnemonic::from_bip39(BIP39_WORDS, &options).unwrap();
    assert_eq!(SLIP39Mnemonic::to_bip39(&share, "hdwallet", "english").unwrap(), BIP39_WORDS);
    assert_ne!(SLIP39Mnemonic::to_bip39(&share, "", "english").unwrap(), BIP39_WORDS);
    assert!(SLIP39Mnemonic::from_bip39(&"abandon ".repeat(12), &options).is_err());
}
