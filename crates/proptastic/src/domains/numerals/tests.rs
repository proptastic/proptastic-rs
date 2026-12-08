use super::*;
use crate::domains::{replayed, sampled};

const ANY: &str = "18446744073709551615";

/// Decision 154: a plain numeral is a whole number as `i64` draws it, then a point flag, and one
/// to three digits after it; choice 0 is `"0"`.
#[test]
fn a_plain_numeral_is_a_whole_number_and_perhaps_a_fraction() {
    assert_eq!(
        replayed(numerals(), ""),
        ("0".into(), format!("0/0 0/{ANY} 0/1"))
    );
    assert_eq!(replayed(numerals(), "0 2").0, "-1");
    assert_eq!(
        replayed(numerals(), "0 3 1 2 5 0 9"),
        ("2.509".into(), format!("0/0 3/{ANY} 1/1 2/2 5/9 0/9 9/9"))
    );
    assert_eq!(replayed(numerals(), "0 1 1 0 7").0, "1.7");
    assert_eq!(replayed(numerals(), "0 4 1 0 9").0, "-2.9");
}

/// Each edge, in the contract's order, after a set flag: one even choice over the eighteen.
#[test]
fn the_edges_are_the_contract_s_in_order() {
    let edges: Vec<String> = (0..18)
        .map(|at| replayed(numerals(), &format!("1 {at}")).0)
        .collect();
    assert_eq!(
        edges,
        [
            "-",
            "+",
            ".",
            "1.",
            ".5",
            "-0",
            "00",
            "1e5",
            "0x1F",
            "0X80000000",
            "1L",
            "NaN",
            "Infinity",
            " 1 ",
            "1_000",
            "١٢٣",
            "１",
            "²"
        ]
    );
    assert_eq!(replayed(numerals(), "1 99").1, "1/1 17/17");
    // Most break `i64`'s own parse: `-0` and `00` it reads, which a stricter parser may not.
    let parsed: Vec<&String> = edges
        .iter()
        .filter(|edge| edge.parse::<i64>().is_ok())
        .collect();
    assert_eq!(parsed, ["-0", "00"]);
}

/// An edge the plain path draws says so, so it shrinks on as plain text; one it doesn't draw
/// stays an edge.
#[test]
fn only_text_the_plain_path_draws_has_plain_choices() {
    let domain = numerals();
    assert_eq!(domain.plain_choices(&"0".into()), Some(vec![0, 0, 0]));
    assert_eq!(domain.plain_choices(&"-1".into()), Some(vec![0, 2, 0]));
    assert_eq!(
        domain.plain_choices(&"2.509".into()),
        Some(vec![0, 3, 1, 2, 5, 0, 9])
    );
    for text in EDGES
        .iter()
        .chain(&["+5", "1.2345", "1.x", "1.2x", "007", "1.", ""])
    {
        assert_eq!(domain.plain_choices(&(*text).to_string()), None, "{text:?}");
    }
    let mut source = Source::replay(&proptastic_files::choices::Choices::parse("1 5").unwrap());
    assert_eq!(source.draw(numerals()), "-0");
    assert!(source.drawn().plain.is_none());
}

/// At random, about one numeral in 8 is an edge, and about one plain numeral in 4 has a fraction.
#[test]
fn at_random_edges_come_up_one_try_in_8() {
    let drawn = sampled(numerals(), 0x5eed, 16_000);
    let edges = drawn
        .iter()
        .filter(|text| EDGES.contains(&text.as_str()))
        .count();
    assert!((1_800..2_250).contains(&edges), "{edges}");
    let fractions = drawn
        .iter()
        .filter(|text| text.contains('.') && !EDGES.contains(&text.as_str()))
        .count();
    assert!((3_200..3_800).contains(&fractions), "{fractions}");
}
