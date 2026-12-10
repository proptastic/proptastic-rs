use std::collections::HashMap;

use super::super::bytes;
use super::*;
use crate::domains::{replayed, sampled};
use crate::for_all;
use crate::settings::Settings;

const STANDARD_PADDED: Base64 = Base64 {
    url_safe: false,
    padded: true,
};

/// Lenient decoding, as many decoders do: each digit's six bits, pad bits and `=` ignored, so what
/// it gives back is the bytes a lenient decoder reads from `text`.
fn leniently(text: &str, base64: Base64) -> Vec<u8> {
    let alphabet = base64.alphabet();
    let digits: Vec<u32> = text
        .bytes()
        .filter_map(|digit| alphabet.iter().position(|each| *each == digit))
        .map(|index| index as u32)
        .collect();
    let bits = digits.len() * 6;
    (0..bits / 8)
        .map(|at| {
            let value = (0..8).fold(0_u32, |byte, bit| {
                let place = at * 8 + bit;
                byte << 1 | (digits[place / 6] >> (5 - place % 6)) & 1
            });
            value as u8
        })
        .collect()
}

#[test]
fn base64_is_rfc_4648_s_in_either_alphabet_padded_or_not() {
    let cases = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (bytes, text) in cases {
        assert_eq!(STANDARD_PADDED.encoded(bytes.as_bytes()), text);
    }
    let edges = [0xfb, 0xff];
    assert_eq!(STANDARD_PADDED.encoded(&edges), "+/8=");
    let url_safe = Base64 {
        url_safe: true,
        padded: false,
    };
    assert_eq!(url_safe.encoded(&edges), "-_8");
    assert_eq!(url_safe.encoded(&[0xfb, 0xff, 0xbf]), "-_-_");
}

#[test]
fn in_base64_encodes_the_bytes_drawn_and_draws_nothing_more() {
    let text = "0/0 1/1 102/255 1/1 111/255 0/1";
    assert_eq!(
        replayed(bytes().in_base64(), text),
        ("Zm8=".into(), text.into())
    );
    let words = bytes().in_base64().url_safe().unpadded();
    assert_eq!(replayed(words, "0 1 251 1 255 0").0, "-_8");
    assert_eq!(
        replayed(bytes().in_base64().url_safe(), "0 1 251 0").0,
        "-w=="
    );
    assert_eq!(
        replayed(bytes().in_base64().unpadded(), "0 1 251 0").0,
        "+w"
    );
}

#[test]
fn in_hex_is_two_digits_a_byte_lower_case_the_simplest() {
    let lower = "0/0 1/1 202/255 1/1 254/255 0/1 0/1";
    assert_eq!(
        replayed(bytes().in_hex(), lower),
        ("cafe".into(), lower.into())
    );
    assert_eq!(replayed(bytes().in_hex(), "0 1 202 1 254 0 1").0, "CAFE");
    assert_eq!(replayed(bytes().in_hex(), "0 1 10 0").0, "0a");
}

#[test]
fn drawn_text_is_always_the_canonical_encoding() {
    for base64 in [
        bytes().in_base64(),
        bytes().in_base64().url_safe().unpadded(),
    ] {
        for text in sampled(base64, 0x5eed, 500) {
            let decoded = leniently(&text, base64.base64);
            assert_eq!(base64.base64.encoded(&decoded), text);
        }
    }
    let hex = sampled(bytes().in_hex(), 0x5eed, 500);
    assert!(hex.iter().any(|text| text.contains(char::is_uppercase)));
    for text in hex {
        assert_eq!(text.len() % 2, 0);
        let lower = text.to_lowercase();
        assert!(text == lower || text == lower.to_uppercase(), "{text}");
        assert!(text.chars().all(|digit| digit.is_ascii_hexdigit()));
    }
}

#[test]
fn a_pad_bit_is_the_first_unused_bit_of_the_last_digit() {
    let padded = bytes().in_base64().non_canonical();
    assert_eq!(
        replayed(padded, "0 1 0 0 0"),
        ("AI==".into(), "0/0 1/1 0/255 0/1 0/2".into())
    );
    assert_eq!(replayed(padded, "0 1 255 0 0").0, "/4==");
    assert_eq!(replayed(padded, "0 1 0 1 0 0 0").0, "AAC=");
    assert_eq!(replayed(padded, "0 1 0 1 255 0 0").0, "AP+=");
    let unpadded = bytes().in_base64().url_safe().unpadded().non_canonical();
    assert_eq!(replayed(unpadded, "0 1 251 0 0").0, "-4");
}

#[test]
fn wrong_padding_is_one_short_or_one_where_none_belongs() {
    let padded = bytes().in_base64().non_canonical();
    assert_eq!(replayed(padded, "0 1 0 0 1").0, "AA=");
    assert_eq!(replayed(padded, "0 1 0 1 0 0 1").0, "AAA");
    assert_eq!(replayed(padded, ""), ("=".into(), "0/0 0/1 0/1".into()));
    assert_eq!(replayed(padded, "0 1 0 1 0 1 0 0").0, "AAAA=");
    let unpadded = bytes().in_base64().unpadded().non_canonical();
    assert_eq!(replayed(unpadded, "0 1 0 0 1").0, "AA=");
    assert_eq!(replayed(unpadded, "0 1 0 1 0 0 1").0, "AAA==");
    assert_eq!(replayed(unpadded, "").0, "=");
}

#[test]
fn a_group_is_cut_off_after_its_first_digit() {
    for base64 in [bytes().in_base64(), bytes().in_base64().unpadded()] {
        let cut = base64.non_canonical();
        // one byte, 0x00, then the third way, then each padding
        assert_eq!(
            replayed(cut, "0 1 0 0 2 0"),
            ("A".into(), "0/0 1/1 0/255 0/1 2/2 0/2".into())
        );
        assert_eq!(replayed(cut, "0 1 0 0 2 1").0, "A=");
        assert_eq!(replayed(cut, "0 1 0 0 2 2").0, "A===");
        // two bytes, of which the first digit's six bits stay
        assert_eq!(replayed(cut, "0 1 255 1 0 0 2 0").0, "/");
        // whole groups, then one digit more
        assert_eq!(replayed(cut, "0 0 1 0").0, "A");
        assert_eq!(replayed(cut, "0 1 0 1 0 1 0 0 1 1").0, "AAAAA=");
    }
}

#[test]
fn a_decoder_that_drops_a_digit_left_over_fails_on_one_digit() {
    let id = "left-over";
    let dir = std::env::temp_dir().join(format!("proptastic-encoded-{}-{id}", std::process::id()));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let ended = for_all(bytes().in_base64().non_canonical())
        .id(id)
        .seed(0x5eed)
        .run(
            Settings::read(&|name| variables.get(name).cloned()),
            |text: String| assert_ne!(text.trim_end_matches('=').len() % 4, 1),
        );
    let _ = std::fs::remove_dir_all(dir);
    let failure = ended.unwrap_err();
    assert!(
        failure.contains("shrunk counterexample: \"A\"\n"),
        "{failure}"
    );
}

#[test]
fn non_canonical_text_is_never_the_canonical_encoding() {
    for base64 in [
        bytes().in_base64(),
        bytes().in_base64().url_safe().unpadded(),
    ] {
        let wrong = sampled(base64.non_canonical(), 0x5eed, 500);
        for text in &wrong {
            let decoded = leniently(text, base64.base64);
            assert_ne!(&base64.base64.encoded(&decoded), text);
        }
    }
    for text in sampled(bytes().in_hex().non_canonical(), 0x5eed, 500) {
        assert_eq!(text.len() % 2, 1, "{text}");
        assert!(text.ends_with('0'));
    }
    assert_eq!(
        replayed(bytes().in_hex().non_canonical(), "0 1 171 0 1").0,
        "AB0"
    );
}
