use super::conftest::{
    assert_address_name, assert_error_contains, assert_simple_encode_decode, json_str, TestData,
};
use rust_hdwallet::hdwallet::addresses::iaddress::{DecodeKwargs, IAddress};
use rust_hdwallet::hdwallet::addresses::NanoAddress;

#[test]
fn test_nano_address() {
    let data = TestData::load();
    assert_address_name::<NanoAddress>(data, "SLIP10-Ed25519-Blake2b", "Nano");
    assert_simple_encode_decode::<NanoAddress>(data, "SLIP10-Ed25519-Blake2b", "Nano", "public-key");
}

#[test]
fn test_nano_address_legacy_prefix() {
    let data = TestData::load();
    let fixture = &data.addresses["SLIP10-Ed25519-Blake2b"]["addresses"]["Nano"];
    let address = json_str(&fixture["encode"]);
    let body = address.strip_prefix("nano_").expect("nano_ prefix");

    let decoded = NanoAddress
        .decode(&format!("xrb_{body}"), &DecodeKwargs::default())
        .expect("decode legacy prefix");
    assert_eq!(decoded, json_str(&fixture["decode"]));
}

#[test]
fn test_nano_address_nonzero_padding() {
    let data = TestData::load();
    let fixture = &data.addresses["SLIP10-Ed25519-Blake2b"]["addresses"]["Nano"];
    let address = json_str(&fixture["encode"]);
    let body = address.strip_prefix("nano_").expect("nano_ prefix");
    assert!(body.starts_with('1'));

    // "4" keeps the low bit of "1" (so the key and checksum still match) but sets a padding bit
    for prefix in ["nano_", "xrb_"] {
        assert_error_contains(
            NanoAddress.decode(&format!("{prefix}4{}", &body[1..]), &DecodeKwargs::default()),
            "Invalid padding",
        );
    }
}
