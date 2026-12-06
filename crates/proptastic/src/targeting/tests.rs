use super::*;
use proptastic_files::choices::Choice;

/// Choices from `(value, bound)` pairs.
fn choices(pairs: &[(u64, u64)]) -> Choices {
    Choices::from(
        pairs
            .iter()
            .map(|&(value, bound)| Choice { value, bound })
            .collect::<Vec<_>>(),
    )
}

/// Runs `run` as a try whose scores count: what it returned, and the scores it said.
fn scoring<T>(run: impl FnOnce() -> T) -> (T, Scores) {
    let mut scoring = Scoring::new();
    scoring.swap();
    let returned = run();
    scoring.swap();
    (returned, scoring.scores())
}

/// The choices' values.
fn values(choices: &Choices) -> Vec<u64> {
    choices
        .choices()
        .iter()
        .map(|choice| choice.value)
        .collect()
}

#[test]
fn a_try_s_score_for_a_label_is_the_most_it_said_in_the_order_first_said() {
    let ((), scores) = scoring(|| {
        target(3_u32);
        target((7_usize, "items"));
        target(-1.5);
        target((2_i64, "items"));
        target(9.5_f32);
    });
    let expected = vec![(String::new(), 9.5), ("items".to_string(), 7.0)];
    assert_eq!(scores, expected);
}

#[test]
fn every_number_type_is_a_score() {
    let ((), scores) = scoring(|| {
        target((1_i8, "i8"));
        target((2_i16, "i16"));
        target((3_i32, "i32"));
        target((4_i128, "i128"));
        target((5_isize, "isize"));
        target((6_u8, "u8"));
        target((7_u16, "u16"));
        target((8_u64, "u64"));
        target((9_u128, "u128"));
        target((10.0_f64, "f64"));
        target((11.0_f32, "f32"));
        target((12_u32, "u32"));
    });
    let said: Vec<f64> = scores.iter().map(|(_, score)| *score).collect();
    assert_eq!(said, (1..=12).map(f64::from).collect::<Vec<_>>());
    let ((), plain) = scoring(|| {
        target(1_i8);
        target(2_i16);
        target(3_i64);
        target(4_i128);
        target(5_isize);
        target(6_u8);
        target(7_u16);
        target(8_u64);
        target(9_u128);
        target(10_usize);
    });
    assert_eq!(plain, vec![(String::new(), 10.0)]);
}

#[test]
fn outside_a_try_a_score_does_nothing_and_a_try_inside_a_try_keeps_its_own() {
    target(5);
    let ((), outer) = scoring(|| {
        target(1);
        let ((), inner) = scoring(|| target(2));
        assert_eq!(inner, vec![(String::new(), 2.0)]);
        target(0);
    });
    assert_eq!(outer, vec![(String::new(), 1.0)]);
    assert!(SCORES.with(|scores| scores.borrow().is_none()));
}

#[test]
#[should_panic(expected = "proptastic: target(…) needs a score, not NaN")]
fn a_score_is_a_number() {
    target(f64::NAN);
}

#[test]
fn each_label_keeps_its_best_try_and_a_tie_keeps_the_first() {
    let mut targeting = Targeting::new(0x5eed);
    assert!(!targeting.started());
    assert_eq!(targeting.scores(), None);
    let first = choices(&[(1, 9)]);
    let second = choices(&[(2, 9)]);
    targeting.scored(vec![("a".into(), 5.0)], || first.clone());
    assert!(targeting.started());
    targeting.scored(vec![("a".into(), 5.0), ("b".into(), 1.0)], || {
        second.clone()
    });
    targeting.scored(vec![("b".into(), 0.5)], || first.clone());
    let best: Vec<_> = targeting
        .best
        .iter()
        .map(|best| (best.label.as_str(), best.score, values(&best.drawn)))
        .collect();
    assert_eq!(best, [("a", 5.0, vec![1]), ("b", 1.0, vec![2])]);
    targeting.scored(vec![("a".into(), 6.0)], || second.clone());
    assert_eq!(values(&targeting.best[0].drawn), [2]);
    let scores = BTreeMap::from([("a".to_string(), 6.0), ("b".to_string(), 1.0)]);
    assert_eq!(targeting.scores(), Some(scores));
}

#[test]
fn the_climb_changes_each_label_s_best_in_turn_as_java_s_does() {
    let mut targeting = Targeting::new(0x5eed);
    let a = choices(&[(5, 9), (0, 9), (1_000, 1_000)]);
    let b = choices(&[(3, 7), (1, 1)]);
    targeting.scored(vec![("a".into(), 1.0)], || a.clone());
    targeting.scored(vec![("b".into(), 1.0)], || b.clone());
    let next: Vec<Vec<u64>> = (0..6).map(|_| values(&targeting.next())).collect();
    // What the Java edition's Targeting gave from the same seed and the same two bests.
    let java = [
        vec![7, 0, 999],
        vec![3, 1],
        vec![9, 1, 1_000],
        vec![7, 0],
        vec![5, 1, 487],
        vec![3, 0],
    ];
    assert_eq!(next, java);
    let bounds: Vec<u64> = targeting
        .next()
        .choices()
        .iter()
        .map(|choice| choice.bound)
        .collect();
    assert_eq!(bounds, [9, 9, 1_000], "the bounds are kept");
}

#[test]
fn a_best_of_no_choices_climbs_to_no_choices() {
    let mut targeting = Targeting::new(1);
    targeting.scored(vec![(String::new(), 1.0)], || choices(&[]));
    assert!(targeting.next().choices().is_empty());
}
