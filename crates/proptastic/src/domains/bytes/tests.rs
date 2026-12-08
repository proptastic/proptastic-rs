use proptastic_files::choices::Choices;

use super::*;
use crate::domains::{replayed, sampled};
use crate::{at_least, at_most};

/// Whether `bytes` are more than two, each `value`.
fn long_and_all(bytes: &[u8], value: u8) -> bool {
    bytes.len() > 2 && bytes.iter().all(|byte| *byte == value)
}

#[test]
fn a_byte_string_is_no_edge_then_a_flag_before_each_byte_then_a_zero() {
    let text = "0/0 1/1 0/255 1/1 255/255 0/1";
    assert_eq!(replayed(bytes(), text), (vec![0x00, 0xff], text.into()));
    assert_eq!(replayed(bytes(), ""), (vec![], "0/0 0/1".into()));
}

#[test]
fn its_least_bytes_take_no_flag_and_its_most_ends_it() {
    let sized = bytes().of_size((at_least(2), at_most(3)));
    assert_eq!(
        replayed(sized, "0 7 9 0"),
        (vec![7, 9], "0/0 7/255 9/255 0/1".into())
    );
    let (full, text) = replayed(sized, "0 1 2 1 4 1 4");
    assert_eq!(full, vec![1, 2, 4]);
    assert_eq!(text, "0/0 1/255 2/255 1/1 4/255");
    assert_eq!(replayed(bytes().non_empty(), "").0, vec![0]);
    assert_eq!(replayed(bytes().of_size(2), "0 1 2 3").0, vec![1, 2]);
}

#[test]
fn an_edge_is_empty_all_zero_or_all_0xff() {
    assert_eq!(replayed(bytes(), "1 0"), (vec![], "1/1 0/8".into()));
    assert_eq!(
        replayed(bytes(), "1 1 1 1 0"),
        (vec![0, 0], "1/1 1/8 1/1 1/1 0/1".into())
    );
    assert_eq!(replayed(bytes(), "1 2 1 1 1 0").0, vec![0xff; 3]);
    let sized = bytes().of_size((at_least(2), at_most(3)));
    assert_eq!(replayed(sized, "1 0").0, vec![0, 0]);
    assert_eq!(
        replayed(sized, "1 2 1 1"),
        (vec![0xff; 3], "1/1 2/6 1/1".into())
    );
}

/// Decision 148: after those three, the invalid UTF-8 a decoder must refuse, in the contract's
/// order, each where the size bounds allow its length, and each refused by `str::from_utf8` but
/// the byte-order mark.
#[test]
fn an_edge_is_also_invalid_utf8_where_the_size_allows_it() {
    let fixed: Vec<Vec<u8>> = (3..9)
        .map(|kind| replayed(bytes(), &format!("1 {kind}")).0)
        .collect();
    assert_eq!(
        fixed,
        [
            vec![0xC0, 0xAF],
            vec![0xED, 0xA0, 0x80],
            vec![0xE2, 0x82],
            vec![0x80],
            vec![0xEF, 0xBB, 0xBF],
            vec![0xF4, 0x90, 0x80, 0x80],
        ]
    );
    let refused = fixed
        .iter()
        .filter(|bytes| std::str::from_utf8(bytes).is_err());
    assert_eq!(refused.count(), 5);
    assert_eq!(replayed(bytes(), "1 8").1, "1/1 8/8");
    let three = bytes().of_size(3);
    assert_eq!(
        replayed(three, "1 3"),
        (vec![0xED, 0xA0, 0x80], "1/1 3/4".into())
    );
    assert_eq!(replayed(three, "1 4").0, vec![0xEF, 0xBB, 0xBF]);
    let long = bytes().of_size(at_least(5));
    assert_eq!(replayed(long, "1 9").1, "1/1 2/2 0/1");
}

/// A fixed edge says the plain choices it's drawn from, so it shrinks byte by byte.
#[test]
fn a_fixed_edge_shrinks_as_its_bytes_drawn_plainly() {
    let mut source = Source::replay(&Choices::parse("1 3").unwrap());
    source.draw(bytes());
    let plain = source.drawn().plain.map(Choices::from);
    assert_eq!(
        plain.map(|choices| choices.text().to_string()).as_deref(),
        Some("0/0 1/1 192/255 1/1 175/255 0/1")
    );
}

#[test]
fn an_edge_says_the_choices_its_plain_path_draws_it_from() {
    let plain = |domain: Bytes, text: &str| {
        let mut source = Source::replay(&Choices::parse(text).unwrap());
        source.draw(domain);
        let plain = source.drawn().plain.map(Choices::from);
        plain.map(|choices| choices.text().to_string())
    };
    assert_eq!(
        plain(bytes(), "1 2 1 0").as_deref(),
        Some("0/0 1/1 255/255 0/1")
    );
    assert_eq!(plain(bytes(), "1 0").as_deref(), Some("0/0 0/1"));
    let full = bytes().of_size((at_least(1), at_most(2)));
    assert_eq!(plain(full, "1 1 1").as_deref(), Some("0/0 0/255 1/1 0/255"));
    assert_eq!(plain(bytes(), "0 1 5 0"), None);
}

#[test]
fn plain_choices_are_none_outside_the_size() {
    let sized = bytes().of_size((at_least(1), at_most(2)));
    assert_eq!(sized.plain_choices(&vec![]), None);
    assert_eq!(sized.plain_choices(&vec![1, 2, 3]), None);
    assert_eq!(sized.plain_choices(&vec![7]), Some(vec![0, 7, 0]));
    assert_eq!(sized.plain_choices(&vec![7, 9]), Some(vec![0, 7, 1, 9]));
}

#[test]
fn at_random_bytes_keep_their_size_and_come_up_at_each_edge() {
    let drawn = sampled(bytes().of_size(at_most(16)), 0x5eed, 2000);
    assert!(drawn.iter().all(|each| each.len() <= 16));
    assert!(drawn.iter().any(Vec::is_empty));
    assert!(drawn.iter().any(|each| long_and_all(each, 0xff)));
    assert!(drawn.iter().any(|each| long_and_all(each, 0)));
    let edges = (0..4000)
        .filter(|seed| {
            let mut source = Source::random(*seed);
            source.draw(bytes());
            source.choices().choices()[0].value == 1
        })
        .count();
    let share = edges as f64 / 4000.0;
    assert!((0.11..0.14).contains(&share), "{share}");
}

#[test]
fn a_byte_string_and_its_bytes_have_spans() {
    let mut source = Source::spanned(Choices::parse("0 1 7 1 9 0 1").unwrap().choices());
    source.draw(bytes());
    source.flag(0.5);
    let spans = source.drawn().spans.text();
    assert_eq!(spans, "bytes[0,6){element[1,3) element[3,5)}");
    let mut edge = Source::spanned(Choices::parse("1 0").unwrap().choices());
    edge.draw(bytes());
    assert_eq!(edge.drawn().spans.text(), "bytes[0,2)");
}

#[test]
fn exhaustively_each_byte_string_is_drawn_once_by_its_plain_path() {
    let short = bytes().of_size(at_most(1));
    let every = crate::exhaustive::every(&short, crate::exhaustive::MOST).unwrap();
    let drawn: Vec<Vec<u8>> = every
        .iter()
        .map(|choices| Source::replay(choices).draw(short))
        .collect();
    assert_eq!(drawn.len(), 257);
    assert_eq!(drawn[0], Vec::<u8>::new());
    let distinct: std::collections::HashSet<&Vec<u8>> = drawn.iter().collect();
    assert_eq!(distinct.len(), 257);
}

#[test]
fn an_average_size_sets_the_bytes_drawn_on_average() {
    let averaged = bytes().average_size(20.0).of_size(..=1000);
    assert_eq!(averaged.sizing.average, Some(20.0));
    let drawn = sampled(averaged, 7, 2000);
    let mean = drawn.iter().map(Vec::len).sum::<usize>() as f64 / 2000.0;
    assert!((17.0..23.0).contains(&mean), "{mean}");
    // An average isn't a bound, so the fixed edges still come up; every other draw is empty.
    let empty = sampled(bytes().average_size(0.0), 3, 50);
    assert!(
        empty
            .iter()
            .all(|drawn| drawn.is_empty() || INVALID_UTF8.contains(&drawn.as_slice())),
        "{empty:?}"
    );
    let refused = std::panic::catch_unwind(|| bytes().average_size(-1.0))
        .err()
        .unwrap();
    assert_eq!(
        refused.downcast_ref::<String>().unwrap(),
        "proptastic: average_size() needs a size of 0 or more, not -1."
    );
}

#[test]
fn a_byte_string_says_its_size() {
    let mut source = crate::Source::random(5);
    let drawn = source.draw(bytes().of_size(3));
    assert_eq!(drawn.len(), 3);
    let sizes = source.sizes();
    assert_eq!(sizes.len(), 1, "{sizes:?}");
    let mut counted = crate::statistics::sizes::Sizes::default();
    counted.add(sizes, 1);
    assert_eq!(counted.rows()[0].0, "the value");
    assert_eq!(counted.rows()[0].1.p50, 3);
}
