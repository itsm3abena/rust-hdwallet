use rust_hdwallet::hdwallet::mnemonics::SLIP39Mnemonic;
use serde_json::{json, Value};

use super::conftest::cli_tester;

const BIP39_WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon \
                           abandon abandon abandon about";
const SECRET: &str = "00000000000000000000000000000000";

fn run(args: &[&str]) -> Value {
    serde_json::from_str(&cli_tester(args).unwrap()).unwrap()
}

fn generate_mnemonic(args: &[&str]) -> (Value, Vec<String>) {
    let output = run(&[&["generate", "mnemonic", "--client", "SLIP39"], args].concat());
    let shares = serde_json::from_value(output["mnemonic"].clone()).unwrap();
    (output, shares)
}

#[test]
fn test_slip39_entropy() {
    let output = run(&["generate", "entropy", "--client", "SLIP39"]);
    assert_eq!((&output["client"], &output["strength"]), (&json!("SLIP39"), &json!(128)));
    let output = run(&["generate", "entropy", "--client", "SLIP39", "--strength", "512"]);
    assert_eq!(output["entropy"].as_str().unwrap().len(), 128);
}

#[test]
fn test_slip39_mnemonic() {
    let (output, shares) = generate_mnemonic(&[]);
    assert_eq!((&output["words"], shares.len()), (&json!(20), 1));
    assert_eq!(generate_mnemonic(&["--words", "33"]).0["words"], 33);

    let (output, shares) = generate_mnemonic(&[
        "--entropy", SECRET, "--group-threshold", "2", "--groups", "2/3,3/5", "--passphrase",
        "hdwallet", "--extendable", "false", "--iteration-exponent", "0",
    ]);
    assert_eq!(shares.len(), 8);
    assert_eq!(output["group_threshold"], 2);
    assert_eq!(output["groups"], json!([[2, 3], [3, 5]]));
    assert_eq!(
        SLIP39Mnemonic::decode_with_passphrase(&shares.join("\n"), "hdwallet").unwrap(),
        [0; 16]
    );

    let (_, shares) = generate_mnemonic(&["--bip39", BIP39_WORDS, "--groups", "2/3"]);
    let words = SLIP39Mnemonic::to_bip39(&shares[1..].join("\n"), "", "english").unwrap();
    assert_eq!(words, BIP39_WORDS);

    for args in [["--groups", "3/2"], ["--groups", "1/2"], ["--group-threshold", "2"], ["--words", "24"], ["--iteration-exponent", "16"]] {
        let args = [&["generate", "mnemonic", "--client", "SLIP39"], &args[..]].concat();
        assert_eq!(cli_tester(&args), Err(1), "{args:?}");
    }
}

#[test]
fn test_slip39_seed_and_dump() {
    let (_, shares) =
        generate_mnemonic(&["--entropy", SECRET, "--groups", "2/3", "--passphrase", "hdwallet"]);
    let mnemonic = shares[..2].join(", ");
    let master = ["--mnemonic", &mnemonic, "--passphrase", "hdwallet"];

    let output = run(&[&["generate", "seed", "--client", "SLIP39"], &master[..]].concat());
    assert_eq!(output, json!({"client": "SLIP39", "seed": SECRET}));
    let one_share = ["generate", "seed", "--client", "SLIP39", "--mnemonic", &shares[0]];
    assert_eq!(cli_tester(&one_share), Err(1));

    let coin = ["--hd", "BIP84", "--derivation", "BIP84", "--mnemonic-client", "SLIP39"];
    let output = run(&[&["dump"], &coin[..], &master[..]].concat());
    assert_eq!(output["entropy"], SECRET);
    assert_eq!(output["seed"], SECRET);
    assert_eq!(output["derivation"]["address"], "bc1qsqs4ja3sm84vhtc7k3palld0nwga7tf47azjsq");
}
