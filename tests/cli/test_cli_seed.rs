use serde_json::Value;

use super::conftest::{cli_tester, TestData};

#[test]
fn test_cli_seed() {
    let data = TestData::load();
    let seeds = data.seeds.as_object().expect("seeds object");

    for (client, words_map) in seeds {
        let words_map = words_map.as_object().expect("words map");
        for (words, client_words) in words_map {
            if client == "Electrum-V2" {
                let mnemonic_types = client_words.as_object().expect("mnemonic types");
                for (mnemonic_type, languages) in mnemonic_types {
                    let languages = languages.as_object().expect("languages");
                    for (language, language_data) in languages {
                        let mut cli_args = vec![
                            "generate",
                            "seed",
                            "--client",
                            client,
                            "--mnemonic-type",
                            mnemonic_type,
                            "--mnemonic",
                            language_data["mnemonic"].as_str().expect("mnemonic"),
                        ];
                        let seed = if language_data["passphrases"].is_null() {
                            language_data["non-passphrase-seed"]
                                .as_str()
                                .expect("non-passphrase-seed")
                        } else {
                            cli_args.push("--passphrase");
                            cli_args.push("hdwallet");
                            language_data["passphrases"]["hdwallet"]
                                .as_str()
                                .expect("passphrase seed")
                        };

                        let output = cli_tester(&cli_args)
                            .unwrap_or_else(|_| panic!("{client}/{words}/{mnemonic_type}/{language}"));
                        let parsed: Value = serde_json::from_str(&output).expect("seed json");
                        assert_eq!(parsed["client"], *client);
                        assert_eq!(parsed["seed"], seed);
                    }
                }
            } else if client == "Cardano" {
                let cardano_types = client_words.as_object().expect("cardano types");
                for (cardano_type, languages) in cardano_types {
                    let languages = languages.as_object().expect("languages");
                    for (language, language_data) in languages {
                        let mut cli_args = vec![
                            "generate",
                            "seed",
                            "--client",
                            client,
                            "--cardano-type",
                            cardano_type,
                            "--mnemonic",
                            language_data["mnemonic"].as_str().expect("mnemonic"),
                        ];
                        let seed = if language_data["passphrases"].is_null() {
                            language_data["non-passphrase-seed"]
                                .as_str()
                                .expect("non-passphrase-seed")
                        } else {
                            cli_args.push("--passphrase");
                            cli_args.push("hdwallet");
                            language_data["passphrases"]["hdwallet"]
                                .as_str()
                                .expect("passphrase seed")
                        };

                        let output = cli_tester(&cli_args)
                            .unwrap_or_else(|_| panic!("{client}/{words}/{cardano_type}/{language}"));
                        let parsed: Value = serde_json::from_str(&output).expect("seed json");
                        assert_eq!(parsed["client"], *client);
                        assert_eq!(parsed["seed"], seed);
                    }
                }
            } else {
                let languages = client_words.as_object().expect("languages");
                for (language, language_data) in languages {
                    let mut cli_args = vec![
                        "generate",
                        "seed",
                        "--client",
                        client,
                        "--mnemonic",
                        language_data["mnemonic"].as_str().expect("mnemonic"),
                    ];
                    let seed = if language_data["passphrases"].is_null() {
                        language_data["non-passphrase-seed"]
                            .as_str()
                            .expect("non-passphrase-seed")
                    } else {
                        cli_args.push("--passphrase");
                        cli_args.push("hdwallet");
                        language_data["passphrases"]["hdwallet"]
                            .as_str()
                            .expect("passphrase seed")
                    };

                    let output = cli_tester(&cli_args)
                        .unwrap_or_else(|_| panic!("{client}/{words}/{language}"));
                    let parsed: Value = serde_json::from_str(&output).expect("seed json");
                    assert_eq!(parsed["client"], *client);
                    assert_eq!(parsed["seed"], seed);
                }
            }
        }
    }
}

#[test]
fn test_cli_seed_electrum_v2_legacy() {
    // Made by python-hdwallet 3.7.1, before Electrum-V2 followed Electrum's normalize_text
    let args = [
        "generate",
        "seed",
        "--client",
        "Electrum-V2",
        "--mnemonic",
        "lección anís temor moho canica luz líquido rostro acoso regalo altar flota morsa burla imán paso freír asiento laico sutil tenaz roce dueño abrazo",
        "--passphrase",
        "Señor",
        "--legacy",
        "true",
    ];
    let output: Value = serde_json::from_str(&cli_tester(&args).unwrap()).unwrap();
    assert_eq!(output["seed"], "4c14728b560402566449735fbd53b82f16b7d9f9bc5a7c3ea40a4447ddc2ffba859d43cf15fd0dee8cf5216e5886a888ef807c6fd51f00e1aaef7e5819917ba0");
    assert_eq!(output["legacy"], true);
    // Without --legacy it is not a valid Electrum-V2 mnemonic
    assert!(cli_tester(&args[..args.len() - 2]).is_err());
}
