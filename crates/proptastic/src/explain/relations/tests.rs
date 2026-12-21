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
