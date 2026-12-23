use super::{names_numbers, raw};
use crate::SourceForm;

/// `value` as people read it, and as source, each on one line.
fn written(value: impl SourceForm) -> (String, String) {
    (value.shown().flat(), value.source_form().unwrap().flat())
}

/// The pair `written` gives: `shown` and `source`.
fn pair(shown: &str, source: &str) -> (String, String) {
    (shown.to_string(), source.to_string())
}

#[test]
fn a_number_at_its_bound_is_its_name() {
    assert_eq!(written(u64::MAX), pair("u64::MAX", "u64::MAX"));
    assert_eq!(written(i32::MIN), pair("i32::MIN", "i32::MIN"));
    assert_eq!(written(i32::MAX), pair("i32::MAX", "i32::MAX"));
    assert_eq!(written(i64::MAX), pair("i64::MAX", "i64::MAX"));
    assert_eq!(written(i64::MIN), pair("i64::MIN", "i64::MIN"));
    assert_eq!(written(usize::MAX), pair("usize::MAX", "usize::MAX"));
    assert_eq!(written(isize::MIN), pair("isize::MIN", "isize::MIN"));
    assert_eq!(written(i128::MIN), pair("i128::MIN", "i128::MIN"));
    assert_eq!(written(i128::MAX), pair("i128::MAX", "i128::MAX"));
    assert_eq!(written(u128::MAX), pair("u128::MAX", "u128::MAX"));
    assert_eq!(written(u32::MAX), pair("u32::MAX", "u32::MAX"));
}

#[test]
fn a_number_near_its_bound_is_its_name_and_how_far() {
    assert_eq!(written(u64::MAX - 1), pair("u64::MAX - 1", "u64::MAX - 1"));
    assert_eq!(
        written(u32::MAX - 99),
        pair("u32::MAX - 99", "u32::MAX - 99")
    );
    assert_eq!(written(i64::MIN + 2), pair("i64::MIN + 2", "i64::MIN + 2"));
    assert_eq!(
        written(i32::MIN + 99),
        pair("i32::MIN + 99", "i32::MIN + 99")
    );
    assert_eq!(written(i32::MAX - 1), pair("i32::MAX - 1", "i32::MAX - 1"));
    assert_eq!(
        written(i32::MAX - 100),
        pair("2147483547", "2147483547_i32")
    );
    assert_eq!(
        written(i32::MIN + 100),
        pair("-2147483548", "-2147483548_i32")
    );
}

#[test]
fn an_unsigned_number_s_least_is_zero() {
    assert_eq!(written(u64::MIN), pair("0", "0_u64"));
    assert_eq!(written(1_u32), pair("1", "1_u32"));
    assert_eq!(written(99_usize), pair("99", "99_usize"));
}

#[test]
fn a_number_within_one_of_a_power_of_two_is_in_hex() {
    let cases = [
        (written((1_u64 << 32) - 1), "0xFFFF_FFFF", "0xFFFF_FFFF_u64"),
        (written(1_u64 << 32), "0x1_0000_0000", "0x1_0000_0000_u64"),
        (written(1_u64 << 31), "0x8000_0000", "0x8000_0000_u64"),
        (
            written(1_u64 << 63),
            "0x8000_0000_0000_0000",
            "0x8000_0000_0000_0000_u64",
        ),
        (
            written(-(1_i64 << 31) - 1),
            "-0x8000_0001",
            "-0x8000_0001_i64",
        ),
        (
            written(1_i64 << 62),
            "0x4000_0000_0000_0000",
            "0x4000_0000_0000_0000_i64",
        ),
        (
            written((1_i64 << 53) + 1),
            "0x20_0000_0000_0001",
            "0x20_0000_0000_0001_i64",
        ),
        (written(131_071_i32), "0x1_FFFF", "0x1_FFFF_i32"),
        (written(131_072_u32), "0x2_0000", "0x2_0000_u32"),
        (written(131_073_i64), "0x2_0001", "0x2_0001_i64"),
        (written(-131_071_i32), "-0x1_FFFF", "-0x1_FFFF_i32"),
        (
            written(1_u128 << 100),
            "0x10_0000_0000_0000_0000_0000_0000",
            "0x10_0000_0000_0000_0000_0000_0000_u128",
        ),
        (written(1_usize << 20), "0x10_0000", "0x10_0000_usize"),
    ];
    for (written, shown, source) in cases {
        assert_eq!(written, pair(shown, source));
    }
}

#[test]
fn asked_for_decimal_every_number_is_in_decimal() {
    names_numbers(false);
    let decimal = [
        written(u64::MAX),
        written(i32::MIN),
        written((1_u64 << 32) - 1),
        written(50_i64),
    ];
    names_numbers(true);

    let expected = [
        pair("18446744073709551615", "18446744073709551615_u64"),
        pair("-2147483648", "-2147483648_i32"),
        pair("4294967295", "4294967295_u64"),
        pair("50", "50_i64"),
    ];
    assert_eq!(decimal, expected);
    assert_eq!(written(u64::MAX), pair("u64::MAX", "u64::MAX"));
}

#[test]
fn a_bound_wins_over_hex() {
    assert_eq!(written(i64::MAX - 1), pair("i64::MAX - 1", "i64::MAX - 1"));
    assert_eq!(written(i32::MIN + 1), pair("i32::MIN + 1", "i32::MIN + 1"));
    assert_eq!(written(u64::MAX - 2), pair("u64::MAX - 2", "u64::MAX - 2"));
}

#[test]
fn any_other_number_is_in_decimal() {
    let cases = [
        (written(65_535_u32), "65535", "65535_u32"),
        (written(65_536_u32), "65536", "65536_u32"),
        (written(99_999_i64), "99999", "99999_i64"),
        (written(-99_999_i64), "-99999", "-99999_i64"),
        (written(100_000_u64), "100000", "100000_u64"),
        (written(-32_768_i32), "-32768", "-32768_i32"),
        (written(131_070_u32), "131070", "131070_u32"),
        (written(131_074_u32), "131074", "131074_u32"),
        (written((1_u64 << 32) - 2), "4294967294", "4294967294_u64"),
        (written(123_456_789_i32), "123456789", "123456789_i32"),
        (written(u8::MAX), "255", "255_u8"),
        (written(i8::MIN), "-128", "-128_i8"),
        (written(i8::MAX), "127", "127_i8"),
        (written(u16::MAX), "65535", "65535_u16"),
        (written(i16::MIN), "-32768", "-32768_i16"),
        (written(i16::MAX), "32767", "32767_i16"),
    ];
    for (written, shown, source) in cases {
        assert_eq!(written, pair(shown, source));
    }
}

#[test]
fn raw_shows_every_number_in_decimal() {
    let numbers = vec![u32::MAX, 1 << 31, 7];
    let shown = raw(|| numbers.shown().flat());
    assert_eq!(shown, "[4294967295, 2147483648, 7]");
    assert_eq!(numbers.shown().flat(), "[u32::MAX, 0x8000_0000, 7]");
    assert_eq!(raw(|| i64::MIN.source_form().unwrap().flat()), "i64::MIN");
}

#[test]
fn raw_ends_when_what_it_shows_panics() {
    let panicked = std::panic::catch_unwind(|| raw(|| panic!("in show")));
    assert!(panicked.is_err());
    assert_eq!(u64::MAX.shown().flat(), "u64::MAX");
}

#[test]
fn a_plain_number_stays_as_it_is() {
    assert_eq!(
        u64::MAX.plain(),
        Some(super::super::Plain::Whole("18446744073709551615".into()))
    );
}

/// Each number of type `$integer` a pin is checked for: 101 either side of each bound, and 2 either
/// side of each power of two from 2^16, both signs where the type has them.
macro_rules! checked {
    ($integer:ident) => {{
        let mut numbers = std::collections::BTreeSet::new();
        for from in 0..=101 {
            numbers.insert($integer::MAX - from);
            numbers.insert($integer::MIN + from);
        }
        for power in (0..$integer::BITS)
            .filter(|k| *k >= 16)
            .map(|k| (1 as $integer) << k)
        {
            let near = (0..=2).flat_map(|by| [power.checked_sub(by), power.checked_add(by)]);
            for number in near.flatten() {
                numbers.insert(number);
                numbers.extend((0 as $integer).checked_sub(number));
            }
        }
        let rows: Vec<String> = numbers
            .iter()
            .map(|number| {
                format!(
                    "    ({}, \"{number}\"),\n",
                    number.source_form().unwrap().flat()
                )
            })
            .collect();
        (
            stringify!($integer),
            format!(
                "pub const {}: &[({}, &str)] = &[\n{}];\n",
                stringify!($integer).to_uppercase(),
                stringify!($integer),
                rows.concat()
            ),
        )
    }};
}

/// The table `tests/pins.rs` compiles: each number's pin, in an array of its type, beside the
/// number as it is.
fn pins_table() -> String {
    let tables = [
        checked!(i8),
        checked!(i16),
        checked!(i32),
        checked!(i64),
        checked!(i128),
        checked!(isize),
        checked!(u8),
        checked!(u16),
        checked!(u32),
        checked!(u64),
        checked!(u128),
        checked!(usize),
    ];
    let tuple = (
        u64::MAX - 1,
        -(1_i32 << 17) - 1,
        1_usize << 40,
        i64::MIN + 7,
    );
    let list = vec![0_i64, i64::MAX, -(1 << 31) - 1, 1 << 53, 123_456_789];
    let mut table = String::from(
        "// The pins a failure prints for whole numbers, each beside the number it pinned (decision\n\
         // 188), which tests/pins.rs compiles and checks. Written by the library's unit test\n\
         // `the_pins_table_is_what_the_pins_print`: `BLESS=1 cargo test -p proptastic --lib pins`.\n\n",
    );
    for (_, rows) in &tables {
        table.push_str(rows);
        table.push('\n');
    }
    table.push_str(&format!(
        "pub const TUPLE: ((u64, i32, usize, i64), &str) = ({}, \"{tuple:?}\");\n\n",
        tuple.source_form().unwrap().flat()
    ));
    table.push_str(&format!(
        "pub fn list() -> (Vec<i64>, &'static str) {{\n    ({}, \"{list:?}\")\n}}\n\n",
        list.source_form().unwrap().flat()
    ));
    table.push_str("/// Each pin as its value's `Debug`, beside the number it pinned.\n");
    table.push_str(
        "pub fn pinned() -> Vec<(String, &'static str)> {\n    let mut rows = Vec::new();\n",
    );
    for (name, _) in &tables {
        table.push_str(&format!(
            "    rows.extend({}.iter().map(|(pin, number)| (format!(\"{{pin:?}}\"), *number)));\n",
            name.to_uppercase()
        ));
    }
    table.push_str("    rows.push((format!(\"{:?}\", TUPLE.0), TUPLE.1));\n");
    table.push_str(
        "    let (list, number) = list();\n    rows.push((format!(\"{list:?}\"), number));\n",
    );
    table.push_str("    rows\n}\n");
    table
}

#[test]
fn the_pins_table_is_what_the_pins_print() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pins/table.rs");
    let table = pins_table();
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, &table).unwrap();
    }
    let held = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        held == table,
        "tests/pins/table.rs isn't what the pins print: BLESS=1 cargo test -p proptastic --lib pins"
    );
}

#[test]
fn a_map_s_key_is_written_as_it_is_while_raw_however_long_after_it_was_shown() {
    use std::collections::HashMap;

    use crate::{Writes, integers, maps};

    let map = HashMap::from([(u32::MAX, 1_u8)]);
    // shown as a step's argument is, when it's drawn, and written out later
    let by_type = map.shown();
    let by_domain = maps(integers::<u32>(), integers::<u8>()).shown(&map);
    for shown in [by_type, by_domain] {
        assert_eq!(shown.flat(), "{u32::MAX: 1}");
        assert_eq!(raw(|| shown.flat()), "{4294967295: 1}");
    }
}
