use super::conftest::{json_str, TestData};
use rust_hdwallet::hdwallet::mnemonics::{ElectrumV2Mnemonic, IMnemonic};
use rust_hdwallet::hdwallet::seeds::ElectrumV2Seed;
use unicode_normalization::UnicodeNormalization;

#[test]
fn test_electrum_v2_seeds() {
    let data = TestData::load();
    let electrum_v2 = data.seeds["Electrum-V2"]
        .as_object()
        .expect("Electrum-V2 seeds");

    for (words, mnemonic_types) in electrum_v2 {
        let mnemonic_types = mnemonic_types.as_object().expect("mnemonic types");
        for (mnemonic_type, languages) in mnemonic_types {
            let languages = languages.as_object().expect("languages");
            for (lang, language_data) in languages {
                let mnemonic = json_str(&language_data["mnemonic"]);
                assert_eq!(
                    ElectrumV2Seed::from_mnemonic_phrase(&mnemonic, None, mnemonic_type).unwrap(),
                    json_str(&language_data["non-passphrase-seed"])
                );

                for (passphrase, expected_seed) in language_data["passphrases"]
                    .as_object()
                    .expect("passphrases")
                {
                    assert_eq!(
                        ElectrumV2Seed::from_mnemonic_phrase(
                            &mnemonic,
                            Some(passphrase),
                            mnemonic_type,
                        )
                        .unwrap(),
                        json_str(expected_seed)
                    );
                    assert_eq!(
                        ElectrumV2Seed::from_mnemonic_phrase(
                            &mnemonic,
                            Some(passphrase),
                            mnemonic_type,
                        )
                        .unwrap(),
                        json_str(expected_seed)
                    );
                }

                let _ = (words, lang);
            }
        }
    }
}

/// Mnemonic, passphrase, mnemonic type and seed of `SEED_TEST_CASES` in Electrum's
/// tests/test_mnemonic.py.
const ELECTRUM_VECTORS: [(&str, Option<&str>, &str, &str); 7] = [
    (
        "wild father tree among universe such mobile favorite target dynamic credit identify",
        None,
        "segwit",
        "aac2a6302e48577ab4b46f23dbae0774e2e62c796f797d0a1b5faeb528301e3064342dafb79069e7c4c6b8c38ae11d7a973bec0d4f70626f8cc5184a8d0b0756",
    ),
    (
        "wild father tree among universe such mobile favorite target dynamic credit identify",
        Some("Did you ever hear the tragedy of Darth Plagueis the Wise?"),
        "segwit",
        "4aa29f2aeb0127efb55138ab9e7be83b36750358751906f86c662b21a1ea1370f949e6d1a12fa56d3d93cadda93038c76ac8118597364e46f5156fde6183c82f",
    ),
    (
        "almíbar tibio superar vencer hacha peatón príncipe matar consejo polen vehículo odisea",
        None,
        "standard",
        "18bffd573a960cc775bbd80ed60b7dc00bc8796a186edebe7fc7cf1f316da0fe937852a969c5c79ded8255cdf54409537a16339fbe33fb9161af793ea47faa7a",
    ),
    (
        "almíbar tibio superar vencer hacha peatón príncipe matar consejo polen vehículo odisea",
        Some("araña difícil solución término cárcel"),
        "standard",
        "363dec0e575b887cfccebee4c84fca5a3a6bed9d0e099c061fa6b85020b031f8fe3636d9af187bf432d451273c625e20f24f651ada41aae2c4ea62d87e9fa44c",
    ),
    (
        "equipo fiar auge langosta hacha calor trance cubrir carro pulmón oro áspero",
        None,
        "segwit",
        "001ebce6bfde5851f28a0d44aae5ae0c762b600daf3b33fc8fc630aee0d207646b6f98b18e17dfe3be0a5efe2753c7cdad95860adbbb62cecad4dedb88e02a64",
    ),
    (
        "眼 悲 叛 改 节 跃 衡 响 疆 股 遂 冬",
        None,
        "segwit",
        "0b9077db7b5a50dbb6f61821e2d35e255068a5847e221138048a20e12d80b673ce306b6fe7ac174ebc6751e11b7037be6ee9f17db8040bb44f8466d519ce2abf",
    ),
    (
        "眼 悲 叛 改 节 跃 衡 响 疆 股 遂 冬",
        Some("给我一些测试向量谷歌"),
        "segwit",
        "6c03dd0615cf59963620c0af6840b52e867468cc64f20a1f4c8155705738e87b8edb0fc8a6cee4085776cb3a629ff88bb1a38f37085efdbf11ce9ec5a7fa5f71",
    ),
];
/// Mnemonic, language, mnemonic type and seed, made from `LEGACY_ENTROPY` with the passphrase
/// "Señor" by python-hdwallet 3.7.1, which has the normalization of rust-hdwallet 0.1.3.
const LEGACY_VECTORS: [(&str, &str, &str, &str); 4] = [
    (
        "lección anís temor moho canica luz líquido rostro acoso regalo altar flota morsa burla imán paso freír asiento laico sutil tenaz roce dueño abrazo",
        "spanish",
        "standard",
        "4c14728b560402566449735fbd53b82f16b7d9f9bc5a7c3ea40a4447ddc2ffba859d43cf15fd0dee8cf5216e5886a888ef807c6fd51f00e1aaef7e5819917ba0",
    ),
    (
        "ozono anís temor moho canica luz líquido rostro acoso regalo altar flota morsa burla imán paso freír asiento laico sutil tenaz roce dueño abrazo",
        "spanish",
        "segwit",
        "403ea62f522248b826a3bec79a0c5307a6b36669daf5f0d692acbeda5b67aacd06db951f62e30eefab0626079349d14fe930a7ae8c6c03d9fd9582606ebf9f5b",
    ),
    (
        "松 因 鼻 综 走 遇 欧 冒 们 橡 二 皮 纷 什 督 绳 激 结 零 疾 纶 悉 紧 和",
        "chinese-simplified",
        "standard",
        "6bb825fa611ef6cd223079d11ec0e26a7cd3240f82b39865c3da3151cce2aa6dae83900897187ef602999b5497075725d26eb31ca6893e476f7806b2901aeb0f",
    ),
    (
        "兰 由 鼻 综 走 遇 欧 冒 们 橡 二 皮 纷 什 督 绳 激 结 零 疾 纶 悉 紧 和",
        "chinese-simplified",
        "segwit",
        "d83f061a6f7151dfef8ffd58c9d863228815118f4f8d1ff3a5425cbcc15afaca20a85d403748972b0699e7ede1b65513119af587f4651c073c1879f653c96ed8",
    ),
];
const LEGACY_ENTROPY: &str = "e8f32e723decf4051aefac8e2c93c9c5b214313817cdb01a1494b917c8436b35";

fn nfkd(text: &str) -> String {
    text.nfkd().collect()
}

#[test]
fn test_electrum_v2_seeds_electrum_vectors() {
    for (mnemonic, passphrase, mnemonic_type, seed) in ELECTRUM_VECTORS {
        // However it is typed, it is the same wallet
        for text in [mnemonic.to_string(), nfkd(mnemonic), mnemonic.to_uppercase().replace(' ', "  ")] {
            assert_eq!(
                ElectrumV2Seed::from_mnemonic_phrase(&text, passphrase, mnemonic_type).unwrap(),
                seed
            );
        }
        if let Some(passphrase) = passphrase {
            for text in [nfkd(passphrase), passphrase.to_uppercase()] {
                assert_eq!(
                    ElectrumV2Seed::from_mnemonic_phrase(mnemonic, Some(&text), mnemonic_type)
                        .unwrap(),
                    seed
                );
            }
        }
    }
    assert_eq!(ElectrumV2Mnemonic::normalize_text("眼 悲 叛\u{3000}改"), "眼悲叛改");
    assert_eq!(ElectrumV2Mnemonic::normalize_text("  Pulmón   ÁSPERO "), "pulmon aspero");
}

#[test]
fn test_electrum_v2_seeds_legacy() {
    for (mnemonic, language, mnemonic_type, seed) in LEGACY_VECTORS {
        let generate = |legacy| {
            ElectrumV2Mnemonic::from_entropy_with_legacy(
                LEGACY_ENTROPY,
                language,
                mnemonic_type,
                50_000,
                legacy,
            )
            .unwrap()
            .mnemonic()
        };
        assert_eq!(generate(true), nfkd(mnemonic));
        assert_ne!(generate(false), nfkd(mnemonic));

        ElectrumV2Mnemonic::decode_phrase_with_legacy(mnemonic, mnemonic_type, true).unwrap();
        assert_eq!(
            ElectrumV2Seed::from_mnemonic_phrase_with_legacy(
                mnemonic,
                Some("Señor"),
                mnemonic_type,
                true,
            )
            .unwrap(),
            seed
        );
        // Without the option it is another wallet, or not a mnemonic of this type at all
        if let Ok(other) =
            ElectrumV2Seed::from_mnemonic_phrase(mnemonic, Some("Señor"), mnemonic_type)
        {
            assert_ne!(other, seed);
        }
    }
}
