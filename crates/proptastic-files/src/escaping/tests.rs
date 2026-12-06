use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;

/// The general categories escaped, as the contract's `escaping.categories` lists them.
const CATEGORIES: [&str; 7] = ["Cc", "Cf", "Cs", "Co", "Cn", "Zl", "Zp"];

/// The contract's `escaping`.
fn contract() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["escaping"].clone()
}

/// Unicode's data the table is written from.
fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("unicode")
        .join(format!("DerivedGeneralCategory-{UNICODE}.txt"))
}

/// Each range of escaped code points, as Unicode's data assigns the categories: a code point it
/// doesn't list is unassigned, Cn, as its `@missing` line says.
fn ranges_from_data() -> Vec<(u32, u32)> {
    let text = std::fs::read_to_string(data()).unwrap();
    let mut escaped = vec![true; 0x11_0000];
    for line in text.lines() {
        let data = line.split('#').next().unwrap().trim();
        if data.is_empty() {
            continue;
        }
        let (points, category) = data.split_once(';').unwrap();
        let (first, last) = match points.trim().split_once("..") {
            Some((first, last)) => (first, last),
            None => (points.trim(), points.trim()),
        };
        let (first, last) = (
            usize::from_str_radix(first, 16).unwrap(),
            usize::from_str_radix(last, 16).unwrap(),
        );
        let is = CATEGORIES.contains(&category.trim());
        escaped[first..=last].iter_mut().for_each(|e| *e = is);
    }
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for (point, &is) in escaped.iter().enumerate() {
        let point = point as u32;
        match ranges.last_mut() {
            Some((_, last)) if is && *last + 1 == point => *last = point,
            _ if is => ranges.push((point, point)),
            _ => {}
        }
    }
    ranges
}

/// The table's source, as `ranges` writes it.
fn source(ranges: &[(u32, u32)]) -> String {
    let mut out = format!(
        "//! Written from Unicode {UNICODE}'s `DerivedGeneralCategory.txt` by\n\
         //! `BLESS=1 cargo test -p proptastic-files escaping`: the code points escaped, each \
         range's\n\
         //! first and last, ascending.\n\
         \n\
         /// The Unicode version the table is, as the contract's `escaping.unicode` says.\n\
         pub const UNICODE: &str = \"{UNICODE}\";\n\
         \n\
         /// Each range of escaped code points, its first and its last, ascending and apart.\n\
         pub(super) const RANGES: [(u32, u32); {}] = [\n",
        ranges.len()
    );
    for (first, last) in ranges {
        out.push_str(&format!("    (0x{first:04X}, 0x{last:04X}),\n"));
    }
    out.push_str("];\n");
    out
}

#[test]
fn the_table_is_written_from_unicode_s_data() {
    let ranges = ranges_from_data();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/escaping/table.rs");
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, source(&ranges)).unwrap();
        return;
    }
    assert_eq!(table::RANGES.as_slice(), ranges.as_slice());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source(&ranges));
}

#[test]
fn the_data_and_the_categories_are_the_contract_s() {
    let escaping = contract();
    assert_eq!(escaping["unicode"], UNICODE);
    let categories: Vec<&str> = escaping["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|category| category.as_str().unwrap())
        .collect();
    assert_eq!(categories, CATEGORIES);
    let text = std::fs::read_to_string(data()).unwrap();
    let first = text.lines().next().unwrap();
    assert_eq!(first, format!("# DerivedGeneralCategory-{UNICODE}.txt"));
}

#[test]
fn every_golden_point_is_escaped_as_the_contract_says() {
    let golden = contract()["golden"].as_array().unwrap().clone();
    assert!(golden.len() >= 15, "{}", golden.len());
    let mut checked = 0;
    for entry in golden {
        let point = u32::from_str_radix(entry["point"].as_str().unwrap(), 16).unwrap();
        // A lone surrogate is no `char`: Rust's strings can't hold one, so none is drawn or shown.
        let Some(c) = char::from_u32(point) else {
            let held = table::RANGES
                .iter()
                .any(|&(first, last)| (first..=last).contains(&point));
            assert!(held, "{point:X}");
            continue;
        };
        assert_eq!(escaped(c), entry["escaped"] == true, "{point:X}: {entry}");
        checked += 1;
    }
    assert_eq!(checked, 14);
}

#[test]
fn each_range_s_ends_are_escaped_and_the_points_beside_them_aren_t() {
    for &(first, last) in &table::RANGES {
        for (point, is) in [(first, true), (last, true), (last + 1, false)] {
            if let Some(c) = char::from_u32(point) {
                assert_eq!(escaped(c), is, "{point:X}");
            }
        }
        if first > 0 {
            if let Some(c) = char::from_u32(first - 1) {
                assert!(!escaped(c), "{:X}", first - 1);
            }
        }
    }
    assert!(escaped('\0'));
    assert!(escaped(char::MAX), "U+10FFFF is a noncharacter, unassigned");
}

#[test]
fn json_escapes_what_can_t_be_seen_as_utf_16_units() {
    assert_eq!(json_escaped("a\u{202e}b"), "a\\u202eb");
    assert_eq!(json_escaped("\u{7f}\u{85}\u{ad}"), "\\u007f\\u0085\\u00ad");
    assert_eq!(json_escaped("\u{e0001}"), "\\udb40\\udc01");
    assert_eq!(json_escaped("\u{10ffff}"), "\\udbff\\udfff");
    assert_eq!(json_escaped("é 😀 \u{a0}"), "é 😀 \u{a0}");
    assert_eq!(json_escaped(""), "");
}
