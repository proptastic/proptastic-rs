use proptastic_files::choices::Choices;

use super::*;

#[test]
fn whole_numbers_relate_by_more_less_or_negation_and_any_value_by_equality() {
    assert_eq!(Relation::between("7", "7", false), Some(Relation::Same));
    assert_eq!(Relation::between("7", "8", true), Some(Relation::Next));
    assert_eq!(Relation::between("7", "6", true), Some(Relation::Previous));
    assert_eq!(Relation::between("7", "-7", true), Some(Relation::Negated));
    // Only whole numbers are one more: text that reads as one isn't.
    assert_eq!(Relation::between("7", "8", false), None);
    assert_eq!(Relation::between("7", "9", true), None);
}

#[test]
fn a_relation_applies_only_where_it_says_something() {
    assert_eq!(Relation::Next.applied("x"), None);
    assert_eq!(Relation::Same.applied("x"), Some("x".into()));
    assert_eq!(Relation::Negated.applied("0"), None);
    assert_eq!(Relation::Next.applied(&i128::MAX.to_string()), None);
    assert_eq!(Relation::Previous.applied(&i128::MIN.to_string()), None);
}

#[test]
fn a_relation_is_said_by_the_earlier_draw_s_name() {
    let said: Vec<String> = [
        Relation::Same,
        Relation::Next,
        Relation::Previous,
        Relation::Negated,
    ]
    .into_iter()
    .map(|relation| relation.said("a"))
    .collect();
    assert_eq!(said, ["a", "a + 1", "a - 1", "-a"]);
}

fn whole(value: &str) -> Form {
    Form::whole(value.into(), value.into())
}

#[test]
fn only_two_open_named_draws_of_one_type_relate() {
    let names = [Some("a".to_string()), Some("b".to_string()), None];
    let raws = ["1".to_string(), "2".to_string(), "2".to_string()];
    let forms = [whole("1"), whole("2"), whole("2")];
    let draws = |kinds: &'static [&'static str], kept: [bool; 3]| Draws {
        names: &names,
        kinds,
        raws: &raws,
        forms: &forms,
        kept: kept.to_vec(),
    };
    let alike: &[&str] = &["i32", "i32", "i32"];
    assert_eq!(
        draws(alike, [false; 3]).relation(0, 1),
        Some(Relation::Next)
    );
    // Kept as they are, the earlier or the later.
    assert_eq!(draws(alike, [true, false, false]).relation(0, 1), None);
    assert_eq!(draws(alike, [false, true, false]).relation(0, 1), None);
    // Without a name.
    assert_eq!(draws(alike, [false; 3]).relation(0, 2), None);
    assert_eq!(draws(alike, [false; 3]).relation(2, 1), None);
    // Of another type.
    let unlike: &[&str] = &["i32", "i64", "i32"];
    assert_eq!(draws(unlike, [false; 3]).relation(0, 1), None);
    // With no names at all.
    let none = Draws {
        names: &[],
        ..draws(alike, [false; 3])
    };
    assert_eq!(none.relation(0, 1), None);
}

#[test]
fn draws_shown_other_than_as_whole_numbers_relate_only_by_equality() {
    let names = [Some("a".to_string()), Some("b".to_string())];
    let raws = ["1".to_string(), "2".to_string()];
    let kinds: &[&str] = &["i32", "i32"];
    for forms in [[Form::text("1"), whole("2")], [whole("1"), Form::text("2")]] {
        let draws = Draws {
            names: &names,
            kinds,
            raws: &raws,
            forms: &forms,
            kept: vec![false; 2],
        };
        assert_eq!(draws.relation(0, 1), None);
    }
}

#[test]
fn each_pair_has_a_stream_of_its_own_keyed_on_the_seed() {
    let base = mixed(0x5eed ^ RELATIONS);
    assert_eq!(stream(0x5eed, (0, 1), 3).0, base.wrapping_add(1));
    assert_eq!(stream(0x5eed, (1, 2), 3).0, base.wrapping_add(5));
    assert_eq!(stream(0x5eed, (2, 4), 5).0, base.wrapping_add(14));
}

fn choice(value: u64, bound: u64) -> Choice {
    Choice { value, bound }
}

#[test]
fn a_nudge_moves_the_last_choice_within_its_bound() {
    let choices = [choice(9, 9), choice(3, 4)];
    assert_eq!(nudged(&choices, 1), Some(vec![choice(9, 9), choice(4, 4)]));
    assert_eq!(nudged(&choices, -3), Some(vec![choice(9, 9), choice(0, 4)]));
    assert_eq!(nudged(&choices, 2), None);
    assert_eq!(nudged(&choices, -4), None);
    assert_eq!(nudged(&[], 0), None);
}

#[test]
fn a_try_counts_once_half_the_redraws_did() {
    assert!(super::enough(10, 20));
    assert!(super::enough(1, 1));
    assert!(!super::enough(9, 20));
    assert!(!super::enough(0, 1));
}

#[test]
fn draws_with_no_forms_or_types_to_go_by_are_kept() {
    let names = [Some("a".to_string()), Some("b".to_string())];
    let raws = ["1".to_string(), "1".to_string()];
    let forms = [whole("1"), whole("1")];
    let draws = Draws {
        names: &names,
        kinds: &["i32", "i32"],
        raws: &raws,
        forms: &forms,
        kept: Vec::new(),
    };
    assert_eq!(draws.relation(0, 1), None);
    let draws = Draws {
        kinds: &[],
        kept: vec![false; 2],
        ..draws
    };
    assert_eq!(draws.relation(0, 1), None);
}

fn pair(earlier: usize, later: usize, relation: Relation) -> Pair {
    Pair {
        earlier,
        later,
        relation,
        field: Field {
            from: 0,
            to: 0,
            depth: 0,
        },
    }
}

/// The spans `domain` draws from `text`'s choices.
fn spans_of<T>(domain: &impl crate::Domain<T>, text: &str) -> Spans {
    let choices = Choices::parse(text).unwrap();
    let mut source = Source::spanned(choices.choices());
    source.draw_in(Label::Draw, domain);
    source.drawn().spans
}

#[test]
fn a_pair_s_places_are_found_only_where_both_draws_are() {
    use crate::{IntoDomain, integers};
    let two = (integers::<u8>(), integers::<u8>()).into_domain();
    let spans = spans_of(&two, "3/255 4/255");
    let places = Places::of(&spans, &pair(0, 1, Relation::Same)).unwrap();
    assert_eq!((places.earlier, places.later), (0..1, 1..2));
    assert!(Places::of(&spans, &pair(2, 1, Relation::Same)).is_none());
    assert!(Places::of(&spans, &pair(0, 2, Relation::Same)).is_none());
    // One draw, no record of draws.
    let one = spans_of(&integers::<u8>(), "3/255");
    assert!(Places::of(&one, &pair(0, 1, Relation::Same)).is_none());
}

#[test]
fn what_a_later_draw_is_to_be_follows_the_earlier_where_it_can() {
    let raws = Raws(vec!["1".into(), "5".into()]);
    let want = raws.wanted(&pair(0, 1, Relation::Next)).unwrap();
    assert_eq!((want.earlier.as_str(), want.later.as_str()), ("1", "2"));
    assert!(!raws.follows(&pair(0, 1, Relation::Next), &want));
    let follows = Raws(vec!["1".into(), "2".into()]);
    assert!(follows.follows(&pair(0, 1, Relation::Next), &want));
    // The earlier drawn otherwise isn't followed.
    let moved = Raws(vec!["3".into(), "2".into()]);
    assert!(!moved.follows(&pair(0, 1, Relation::Next), &want));
    assert!(raws.wanted(&pair(2, 1, Relation::Next)).is_none());
    assert!(
        Raws(vec!["0".into(), "0".into()])
            .wanted(&pair(0, 1, Relation::Negated))
            .is_none()
    );
}

#[test]
fn draws_that_don_t_draw_have_no_fields() {
    use crate::report::{ByValue, Through};
    use crate::{Domain, IntoDomain, integers};
    let two = (high(), high()).into_domain();
    let choices = Choices::parse("0/255 0/255").unwrap();
    assert!(fields(&Through::<_, ByValue>::new(&two), choices.choices(), 2).is_none());
    let choices = Choices::parse("255/255 255/255").unwrap();
    let drawn = fields(&Through::<_, ByValue>::new(&two), choices.choices(), 2);
    assert_eq!(drawn.map(|fields| fields.len()), Some(2));
}

/// Draws of `u8` that panic, as a drawing domain can, for 200 and below.
fn high() -> impl crate::Domain<u8> {
    use crate::{Domain, integers};
    integers::<u8>().map(|n: u8| {
        assert!(n > 200, "not drawn");
        n
    })
}

#[test]
fn a_later_draw_follows_only_where_both_draw() {
    use crate::report::{ByValue, Through};
    use crate::{IntoDomain, integers};
    let shrunk = Choices::parse("255/255 255/255").unwrap();
    // The earlier draw at its simplest, 0, panics.
    let both = (high(), high()).into_domain();
    let both = Through::<_, ByValue>::new(&both);
    let fields = fields(&both, shrunk.choices(), 2).unwrap();
    let same = |field| Pair {
        field,
        ..pair(0, 1, Relation::Same)
    };
    assert_eq!(
        following(&both, shrunk.choices(), &same(fields[0]), None),
        None
    );
    // The earlier draws 0, but the later can't follow it.
    let later = (integers::<u8>(), high()).into_domain();
    let later = Through::<_, ByValue>::new(&later);
    assert_eq!(
        following(&later, shrunk.choices(), &same(fields[0]), None),
        None
    );
    // Where it can, it does.
    let plain = (integers::<u8>(), integers::<u8>()).into_domain();
    let plain = Through::<_, ByValue>::new(&plain);
    let followed = following(&plain, shrunk.choices(), &same(fields[0]), None).unwrap();
    assert_eq!(
        followed
            .iter()
            .map(|choice| choice.value)
            .collect::<Vec<_>>(),
        [0, 0]
    );
    assert!(raws(&both, shrunk.choices()).is_some());
    assert!(raws(&both, &followed).is_none());
}
