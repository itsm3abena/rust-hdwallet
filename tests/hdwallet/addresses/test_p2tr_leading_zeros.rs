//! X coordinates that start with a zero byte, against rust-bitcoin's BIP341 implementation.

use bitcoin::key::{Keypair, Secp256k1, TapTweak};
use bitcoin::{Address, Network};
use rust_hdwallet::hdwallet::addresses::iaddress::{
    DecodeKwargs, EncodeKwargs, EncodePublicKey, IAddress,
};
use rust_hdwallet::hdwallet::addresses::P2TRAddress;

#[test]
fn test_p2tr_address_with_leading_zeros() {
    let secp = Secp256k1::new();
    let (mut internal_keys, mut output_keys) = (0, 0);
    for number in 1..=2000u32 {
        let mut secret = [0u8; 32];
        secret[28..].copy_from_slice(&number.to_be_bytes());
        let keypair = Keypair::from_seckey_slice(&secp, &secret).unwrap();
        let (internal, _) = keypair.x_only_public_key();
        let output = internal.tap_tweak(&secp, None).0.to_x_only_public_key();
        let (internal_zero, output_zero) =
            (internal.serialize()[0] == 0, output.serialize()[0] == 0);
        if !internal_zero && !output_zero {
            continue;
        }
        internal_keys += usize::from(internal_zero);
        output_keys += usize::from(output_zero);

        let expected = Address::p2tr(&secp, internal, None, Network::Bitcoin).to_string();
        let address = P2TRAddress
            .encode(
                EncodePublicKey::Bytes(&keypair.public_key().serialize()),
                &EncodeKwargs::default(),
            )
            .unwrap();
        assert_eq!(address, expected, "secret key {number}");
        assert_eq!(
            P2TRAddress.decode(&address, &DecodeKwargs::default()).unwrap(),
            hex::encode(output.serialize())
        );
    }
    assert!(internal_keys > 0 && output_keys > 0);
}
