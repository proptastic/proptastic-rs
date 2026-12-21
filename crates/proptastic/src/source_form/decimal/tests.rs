use super::*;

/// `value` as every edition prints it, through the floats' `shown`.
fn shown(value: impl crate::SourceForm) -> String {
    value.shown().flat()
}

/// The contract's `scalars.printed.golden`: each value's scalar, bits and text.
fn goldens() -> Vec<(String, u64, String)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["scalars"]["printed"]["golden"]
        .as_array()
        .unwrap()
        .iter()
        .map(|golden| {
            let bits = golden["bits"].as_str().unwrap().trim_start_matches("0x");
            (
                golden["scalar"].as_str().unwrap().to_string(),
                u64::from_str_radix(bits, 16).unwrap(),
                golden["text"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn each_golden_prints_as_the_contract_says() {
    let goldens = goldens();
    assert!(goldens.len() >= 40, "{} goldens", goldens.len());
    for (scalar, bits, text) in goldens {
        let printed = if scalar == "f64" {
            shown(f64::from_bits(bits))
        } else {
            shown(f32::from_bits(u32::try_from(bits).unwrap()))
        };
        assert_eq!(printed, text, "{scalar} {bits:#x}");
    }
}

#[test]
fn what_debug_writes_its_own_way_is_written_as_java_writes_it() {
    assert_eq!(shown(1e-5_f64), "1.0E-5");
    assert_eq!(shown(0.0001_f64), "1.0E-4");
    assert_eq!(shown(1e7_f64), "1.0E7");
    assert_eq!(shown(f64::from_bits(0x14)), "9.9E-323");
    assert_eq!(shown(f64::from_bits(1)), "4.9E-324");
    assert_eq!(shown(f32::from_bits(0x3980_0000)), "2.4414062E-4");
    assert_eq!(shown(-1e-5_f32), "-1.0E-5");
    assert_eq!(shown(0.0_f64), "0.0");
    assert_eq!(shown(-0.0_f32), "-0.0");
    assert_eq!(shown(f64::NAN), "NaN");
}

#[test]
fn the_layout_turns_at_a_thousandth_and_ten_million() {
    assert_eq!(laid_out(&decimal(&[1], -3)), "0.001");
    assert_eq!(laid_out(&decimal(&[1], -4)), "1.0E-4");
    assert_eq!(laid_out(&decimal(&[9, 9, 9, 9, 9, 9, 9], 6)), "9999999.0");
    assert_eq!(laid_out(&decimal(&[1, 0], 7)), "1.0E7");
    assert_eq!(laid_out(&decimal(&[1, 2, 5], 0)), "1.25");
    assert_eq!(laid_out(&decimal(&[1, 2, 5], -1)), "0.125");
    assert_eq!(laid_out(&decimal(&[1, 2, 5], 3)), "1250.0");
    assert_eq!(laid_out(&decimal(&[1, 2, 5], 23)), "1.25E23");
}

#[test]
fn the_next_decimal_carries() {
    assert_eq!(decimal(&[9, 9], 0).next(), decimal(&[1, 0], 1));
    assert_eq!(decimal(&[1, 9], 0).next(), decimal(&[2, 0], 0));
}

#[test]
fn a_tie_takes_the_even_digit_and_a_half_and_more_rounds_up() {
    assert_eq!(rest_against_half(&[5]), std::cmp::Ordering::Equal);
    assert_eq!(rest_against_half(&[5, 0, 1]), std::cmp::Ordering::Greater);
    assert_eq!(rest_against_half(&[4, 9]), std::cmp::Ordering::Less);
    assert_eq!(rest_against_half(&[6]), std::cmp::Ordering::Greater);
    assert_eq!(rest_against_half(&[5, 0, 0]), std::cmp::Ordering::Equal);
    assert_eq!(rest_against_half(&[0, 0, 0]), std::cmp::Ordering::Less);
}

#[test]
fn a_tie_takes_the_even_digit_whichever_side_it_is_on() {
    assert_eq!(shown(f32::from_bits(0x3980_0000)), "2.4414062E-4");
    let halfway_above_even = f32::from_bits(0x4980_0006);
    assert_eq!(f64::from(halfway_above_even), 1_048_576.75);
    assert_eq!(shown(halfway_above_even), "1048576.8");
    assert_eq!(shown(-halfway_above_even), "-1048576.8");
}

/// A value whose shortest decimal is the midpoint with its neighbour takes it only when its
/// significand is even, as rounding to nearest gives a tie to the even one.
#[test]
fn a_midpoint_belongs_to_the_even_neighbour() {
    assert_eq!(shown(f64::from_bits(0x44AD_A56A_4B08_35C0)), "7.0E22");
    assert_eq!(
        shown(f64::from_bits(0x44AD_A56A_4B08_35BF)),
        "6.9999999999999996E22"
    );
    assert_eq!(shown(f32::from_bits(0x50DF_8476)), "3.0E10");
    assert_eq!(shown(f32::from_bits(0x50DF_8475)), "2.9999999E10");
}

/// Below a power of two the decimals that read back reach half as far as above it, so the nearer
/// of two can be the one that doesn't.
#[test]
fn every_power_of_two_prints_rust_s_shortest_digits_in_java_s_layout() {
    for bit in 0..52 + 2046 {
        let bits = if bit < 52 { 1 << bit } else { (bit - 51) << 52 };
        agrees_with_debug(f64::from_bits(bits));
    }
    for bit in 0..23 + 254 {
        let bits = if bit < 23 { 1 << bit } else { (bit - 22) << 23 };
        agrees_with_debug(f32::from_bits(bits));
    }
}

/// Every value printed reads back as itself, and its digits are Rust's own shortest, laid out as
/// Java lays them out, but where Java's rule parts from `Debug`'s: one digit, where Java may take
/// two that are closer, and a tie, which `Debug` rounds up and Java takes to the even digit.
#[test]
fn any_float_prints_rust_s_shortest_digits_in_java_s_layout() {
    let mut state = 0x5eed_u64;
    for _ in 0..20_000 {
        let bits = splitmix(&mut state);
        agrees_with_debug(f64::from_bits(bits));
        agrees_with_debug(f32::from_bits((bits >> 32) as u32));
    }
}

fn agrees_with_debug<F: Float + std::fmt::Debug + Into<f64> + std::ops::Neg<Output = F>>(value: F) {
    let magnitude: f64 = value.into();
    if !magnitude.is_finite() || magnitude == 0.0 {
        return;
    }
    let positive = if magnitude < 0.0 { -value } else { value };
    let printed = written(positive);
    assert_eq!(printed.parse::<F>().ok(), Some(positive), "{printed}");
    let ours = digits_of(&printed);
    let debug = digits_of(&format!("{positive:e}"));
    if debug.len() == 1 {
        assert!(ours.len() <= 2, "{printed} for {positive:e}");
    } else if ours != debug {
        assert_eq!(ours.len(), debug.len(), "{printed} for {positive:e}");
        assert!(
            ours.ends_with(['0', '2', '4', '6', '8']),
            "{printed} for {positive:e}"
        );
    }
    let decimal_value: f64 = printed.parse().unwrap();
    assert_eq!(
        !printed.contains('E'),
        (1e-3..1e7).contains(&decimal_value),
        "{printed}"
    );
}

/// The significant digits of a printed float, without its point, exponent or leading zeros.
fn digits_of(text: &str) -> String {
    let mantissa = text.split(['e', 'E']).next().unwrap_or(text);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0').trim_end_matches('0');
    if digits.is_empty() {
        "0".to_string()
    } else {
        digits.to_string()
    }
}

fn decimal(digits: &[u8], exponent: i32) -> Decimal {
    Decimal {
        digits: digits.to_vec(),
        exponent,
    }
}

/// SplitMix64: the next of a stream of well-spread bits.
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut bits = *state;
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    bits ^ (bits >> 31)
}
