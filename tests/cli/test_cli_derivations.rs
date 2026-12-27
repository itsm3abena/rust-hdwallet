use serde_json::Value;

use super::conftest::cli_tester;

const SEED: &str = "000102030405060708090a0b0c0d0e0f";

fn run(command: &str, args: &[&str]) -> Result<String, i32> {
    cli_tester(&[&[command, "--symbol", "BTC", "--hd", "BIP32"], args].concat())
}

fn dump(args: &[&str]) -> Value {
    serde_json::from_str(&run("dump", args).unwrap()).unwrap()
}

#[test]
fn test_hdw_derivation() {
    let output = dump(&[
        "--seed", SEED, "--derivation", "HDW", "--account", "5", "--ecc", "0", "--address", "7",
    ]);
    assert_eq!(output["derivation"]["at"]["path"], "m/5'/0/7");
}

#[test]
fn test_indexes() {
    for indexes in ["44',0',0',0,1", "2147483692,2147483648,2147483648,0,1", "44', 0', 0', 0, 1"] {
        let args = ["--seed", SEED, "--derivation", "Custom", "--indexes", indexes];
        assert_eq!(dump(&args)["derivation"]["at"]["path"], "m/44'/0'/0'/0/1", "{indexes}");
        let rows = run("dumps", &[&args[..], &["--include", "at:path"]].concat()).unwrap();
        assert!(rows.contains("m/44'/0'/0'/0/1"), "{rows}");
    }
}

#[test]
fn test_invalid_indexes() {
    for indexes in ["44,x", "4294967296", "2147483648'", "-1", "-1'", "+1", "1_0", "1,,2", "1''"] {
        let indexes = format!("--indexes={indexes}");
        let args = ["--seed", SEED, "--derivation", "Custom", &indexes];
        assert!(run("dump", &args).is_err(), "{indexes}");
    }
}

#[test]
fn test_hex_extended_keys() {
    let root = dump(&["--seed", SEED, "--derivation", "Custom", "--path", "m/0'"]);
    let key = root["root_xprivate_key"].as_str().unwrap();
    let raw = rust_hdwallet::hdwallet::libs::base58::check_decode(key.as_bytes(), None).unwrap();
    let hex_key = hex::encode(raw);
    let master = ["--xprivate-key", &hex_key, "--derivation", "Custom", "--path", "m/0'"];
    let imported = dump(&[&master[..], &["--encoded", "false"]].concat());
    assert_eq!(imported["root_xprivate_key"], hex_key);
    assert_eq!(imported["derivation"]["address"], root["derivation"]["address"]);
    assert!(run("dump", &master).is_err());

    // Without a value it stays the flag it was
    let flag = dump(&["--encoded", "--xprivate-key", key, "--derivation", "Custom", "--path", "m/0'"]);
    assert_eq!(flag["derivation"], root["derivation"]);
}
