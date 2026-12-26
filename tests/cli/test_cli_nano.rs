use serde_json::Value;

use super::conftest::cli_tester;

/// <https://docs.nano.org/integration-guides/key-management/>
const MNEMONIC: &str = "edge defense waste choose enrich upon flee junk siren film clown finish \
    luggage leader kid quick brick print evidence swap drill paddle truly occur";
const ACCOUNTS: [&str; 3] = [
    "nano_1pu7p5n3ghq1i1p4rhmek41f5add1uh34xpb94nkbxe8g4a6x1p69emk8y1d",
    "nano_3phqgrqbso99xojkb1bijmfryo7dy1k38ep1o3k3yrhb7rqu1h1k47yu78gz",
    "nano_3b5fnnerfrkt4me4wepqeqggwtfsxu8fai4n473iu6gxprfq4xd8pk9gh1dg",
];

fn run(command: &str, args: &[&str]) -> Result<String, i32> {
    let mut cli_args =
        vec![command, "--symbol", "XNO", "--mnemonic", MNEMONIC, "--passphrase", "some password"];
    cli_args.extend(args);
    cli_tester(&cli_args)
}

fn dump(args: &[&str]) -> (String, String) {
    let output: Value = serde_json::from_str(&run("dump", args).unwrap()).unwrap();
    let derivation = &output["derivation"];
    (
        derivation["at"]["path"].as_str().unwrap().to_string(),
        derivation["address"].as_str().unwrap().to_string(),
    )
}

#[test]
fn test_nano_defaults() {
    assert_eq!(dump(&[]), ("m/44'/165'/0'".to_string(), ACCOUNTS[0].to_string()));
    assert_eq!(
        dump(&["--account", "1"]),
        ("m/44'/165'/1'".to_string(), ACCOUNTS[1].to_string())
    );

    let output = run("dumps", &["--account", "0-2", "--include", "address"]).unwrap();
    assert_eq!(output.lines().collect::<Vec<_>>(), ACCOUNTS);
}

#[test]
fn test_nano_explicit_bip44() {
    // The default of rust-hdwallet v0.1.4 and earlier
    let expected = (
        "m/44'/165'/0'/0/0".to_string(),
        "nano_3o779j9sn6ha9rwtay7kcqdjx4a1uot7nkuyp8neo6rijhmbuh96dxorjdj6".to_string(),
    );
    assert_eq!(dump(&["--hd", "BIP44"]), expected);
    assert_eq!(dump(&["--derivation", "BIP44"]), expected);
}

#[test]
fn test_nano_rejects_change_and_address() {
    for args in [["--change", "1"], ["--address", "1"], ["--address", "0-2"], ["--account", "1/5"]] {
        assert_eq!(run("dump", &args), Err(1), "{args:?}");
    }
}
