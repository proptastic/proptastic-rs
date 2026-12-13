use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use super::*;
use crate::attempt::{Outcome, caught};
use crate::domains::{replayed, sampled};
use crate::settings::Settings;
use crate::{booleans, elements, for_all, integers, strings};

/// What each golden's choices draw from `domain`, as Java's edition printed them.
fn draws<T: std::fmt::Display>(domain: impl Domain<T> + Clone, goldens: &[(&str, &str)]) {
    for (choices, wanted) in goldens {
        let choices = choices.replace("max", &u64::MAX.to_string());
        let drawn = replayed(domain.clone(), &choices).0;
        assert_eq!(drawn.to_string(), *wanted, "{choices}");
    }
}

/// What Java's `Whole.without` and `Elements.without` draw from each text's choices, printed by
/// Java's edition: the values left out are stepped over by their index.
#[test]
fn a_value_left_out_is_stepped_over_as_java_s_edition_does() {
    draws(
        integers::<i32>().excluding([0]),
        &[
            ("", "1"),
            ("1", "-1"),
            ("2", "2"),
            ("3", "-2"),
            ("max", "-2147483648"),
        ],
    );
    draws(
        integers::<i32>().excluding([0, 1, -1]),
        &[("", "2"), ("1", "-2"), ("2", "3")],
    );
    let one_to_ten = || integers::<i32>().at_least(1).at_most(10);
    draws(
        one_to_ten().excluding([1, 10]),
        &[("", "2"), ("1", "3"), ("7", "9"), ("max", "9")],
    );
    let from_minus_three = || integers::<i32>().at_least(-3).at_most(10);
    draws(
        from_minus_three().excluding([-3]),
        &[("", "0"), ("5", "3"), ("6", "4"), ("7", "5"), ("max", "10")],
    );
    draws(
        from_minus_three().excluding([-3, -2]),
        &[("", "0"), ("4", "3"), ("5", "4"), ("6", "5"), ("max", "10")],
    );
    draws(
        elements(["buy", "sell", "hold", "sell"]).excluding(["sell"]),
        &[("", "buy"), ("1", "hold"), ("2", "hold")],
    );
    assert_eq!(replayed(one_to_ten().excluding([1, 10]), "").1, "0/7");
}

#[test]
fn a_value_left_out_is_never_drawn_and_a_value_out_of_range_is_no_matter() {
    let drawn = sampled(integers::<i8>().excluding([0, -128, 127]), 0x5eed, 5_000);
    assert!(!drawn.iter().any(|n| [0, -128, 127].contains(n)));
    assert!(drawn.contains(&-127) && drawn.contains(&126));
    let small = integers::<u8>().at_most(3).excluding([2, 200]);
    let drawn: BTreeSet<u8> = sampled(small, 1, 500).into_iter().collect();
    assert_eq!(drawn, BTreeSet::from([0, 1, 3]));
    let words = elements(["a", "b", "c"]).excluding(["b", "z"]);
    let drawn: BTreeSet<&str> = sampled(words, 1, 200).into_iter().collect();
    assert_eq!(drawn, BTreeSet::from(["a", "c"]));
    let repeated = integers::<u8>().at_most(3).excluding([1, 1]);
    assert_eq!(
        replayed(repeated, &u64::MAX.to_string()),
        (3, "2/2".to_string())
    );
    let twice = integers::<i32>().excluding([0]).excluding([1]);
    assert_eq!(replayed(twice, "").0, -1);
}

/// What a property over `domain` that fails on every value shrinks to.
fn smallest<T: PartialEq + std::fmt::Debug + crate::SourceForm>(
    domain: impl Writes<T>,
    id: &str,
) -> String {
    let dir =
        std::env::temp_dir().join(format!("proptastic-excluding-{}-{id}", std::process::id()));
    let variables = HashMap::from([
        ("PROPTASTIC_DIR", dir.display().to_string()),
        ("PROPTASTIC_CORPUS", "off".to_string()),
        ("PROPTASTIC_REPLAY", "false".to_string()),
    ]);
    let settings = Settings::read(&|name| variables.get(name).cloned());
    let ended = for_all(domain)
        .id(id)
        .seed(0x5eed)
        .run(settings, |value: T| {
            assert_eq!(format!("{value:?}"), "", "fails")
        });
    let _ = std::fs::remove_dir_all(dir);
    ended.unwrap_err()
}

#[test]
fn a_failure_shrinks_to_the_simplest_value_left() {
    let integer = smallest(integers::<i32>().excluding([0]), "integer");
    assert!(integer.contains("counterexample: 1\n"), "{integer}");
    let text = smallest(strings().excluding([String::new()]), "text");
    assert!(text.contains("counterexample: \"a\"\n"), "{text}");
}

/// A label said before `.excluding(…)` names the draw still, as Java's does (decision 141).
#[test]
fn a_label_said_before_is_kept() {
    let note = strings().named("note").excluding([String::new()]);
    assert_eq!(note.labels(), [Some("note".to_string())]);
    let text = smallest(note, "labelled");
    assert!(text.contains("counterexample: note = \"a\"\n"), "{text}");
    assert!(text.contains("fails for any: note\n"), "{text}");
}

/// Any other domain rejects a value left out as a filter rejects one, and a try that finds none
/// to keep is discarded, saying why.
#[test]
fn any_other_domain_rejects_a_value_left_out() {
    let drawn = sampled(booleans().excluding([false]), 0x5eed, 200);
    assert!(drawn.iter().all(|value| *value));
    let never = booleans().excluding(vec![false, true]);
    let mut source = Source::random(1);
    let refused = caught(|| never.draw(&mut source));
    assert_eq!(refused, Err(Outcome::Discarded("`.excluding(…)`")));
    let mut replayed_false =
        Source::replay(&proptastic_files::choices::Choices::parse("0 1").unwrap());
    assert!(booleans().excluding([false]).draw(&mut replayed_false));
}

/// The message `build` is refused with.
fn refused<T>(build: impl FnOnce() -> T) -> String {
    match caught(build) {
        Err(Outcome::Failed(failure)) => failure.message,
        _ => panic!("not refused"),
    }
}

#[test]
fn a_domain_left_with_no_value_is_refused_when_it_s_built() {
    assert_eq!(
        refused(|| integers::<u8>().at_most(1).excluding([0, 1])),
        "proptastic: integers::<u8>().at_most(1).excluding(…) leaves no value to draw"
    );
    assert_eq!(
        refused(|| elements(["a", "a"]).excluding(["a"])),
        "proptastic: elements(…).excluding(…) leaves no value to draw"
    );
    let last = integers::<u8>().at_most(1).excluding([0]);
    assert_eq!(replayed(last, "").0, 1);
}

/// A bound after `.excluding(…)` keeps every value it left out, one outside the range before as
/// well, and none of them is drawn (decision 92, amended 13 Dec 2026).
#[test]
fn a_bound_after_excluding_keeps_what_it_left_out() {
    let divisors = integers::<i32>().excluding([0]).at_least(-5);
    assert!(!sampled(divisors.clone(), 0x5eed, 5_000).contains(&0));
    assert_eq!(divisors.plain_choices(&0), None);
    let small = integers::<i8>().excluding([0]).at_least(-5).at_most(5);
    let drawn: BTreeSet<i8> = (0..=9)
        .map(|index| replayed(small.clone(), &index.to_string()).0)
        .collect();
    assert_eq!(drawn, (-5..=5).filter(|n| *n != 0).collect());
    assert_eq!(replayed(small, "10"), (-5, "9/9".to_string()));
    let widened = integers::<i8>().at_least(0).excluding([-1]).at_least(-5);
    assert!(!sampled(widened, 0x5eed, 2_000).contains(&-1));
}

/// Whether bounds come before `.excluding(…)` or after it, the domain draws the same values from
/// the same choices, at random and by index, ends and widths included.
#[test]
fn a_bound_after_excluding_draws_as_a_bound_before_it() {
    let pairs = [
        (
            integers::<i32>()
                .excluding([0, -5])
                .at_least(-5)
                .at_most(300),
            integers::<i32>()
                .at_least(-5)
                .at_most(300)
                .excluding([0, -5]),
        ),
        (
            integers::<i32>()
                .excluding([1, 128])
                .greater_than(-3)
                .less_than(256),
            integers::<i32>()
                .greater_than(-3)
                .less_than(256)
                .excluding([1, 128]),
        ),
        (
            integers::<i32>()
                .excluding([3, -3])
                .at_least(-3)
                .at_most(10),
            integers::<i32>()
                .at_least(-3)
                .at_most(10)
                .excluding([3, -3]),
        ),
    ];
    for (after, before) in pairs {
        assert_eq!(
            sampled(after.clone(), 0x5eed, 2_000),
            sampled(before.clone(), 0x5eed, 2_000)
        );
        for index in (0..20)
            .map(|index| index.to_string())
            .chain(["max".to_string()])
        {
            let index = index.replace("max", &u64::MAX.to_string());
            assert_eq!(
                replayed(after.clone(), &index),
                replayed(before.clone(), &index)
            );
        }
    }
}

/// A failure over a bound after `.excluding(…)` shrinks past what it left out.
#[test]
fn a_bound_after_excluding_never_shrinks_to_what_it_left_out() {
    let integer = smallest(integers::<i32>().excluding([0]).at_least(-5), "bounded");
    assert!(integer.contains("counterexample: 1\n"), "{integer}");
    let below = smallest(integers::<i32>().excluding([0, -1]).at_most(0), "below");
    assert!(below.contains("counterexample: -2\n"), "{below}");
}

/// A bound after `.excluding(…)` that leaves no value is refused, naming the domain as written.
#[test]
fn a_bound_after_excluding_that_leaves_no_value_is_refused() {
    assert_eq!(
        refused(|| integers::<u8>().excluding([5]).at_least(5).at_most(5)),
        "proptastic: integers::<u8>().excluding(…).at_least(5).at_most(5) leaves no value to draw"
    );
    assert_eq!(
        refused(|| integers::<i64>()
            .excluding([4, 5])
            .greater_than(3)
            .less_than(6)),
        "proptastic: integers::<i64>().excluding(…).greater_than(3).less_than(6) leaves no value \
         to draw"
    );
}

/// Each shape `.excluding(…)` takes leaves out the same values.
#[test]
fn each_shape_leaves_out_its_values() {
    let out = [1, 2];
    let shapes: [Excluded<i32>; 5] = [
        out.into_excluded(),
        out.as_slice().into_excluded(),
        out.to_vec().into_excluded(),
        HashSet::from(out).into_excluded(),
        BTreeSet::from(out).into_excluded(),
    ];
    for shape in shapes {
        assert!(shape.leaves(&1) && shape.leaves(&2) && !shape.leaves(&3));
        let mut shape = shape.values("");
        shape.sort_unstable();
        assert_eq!(shape, [1, 2]);
    }
}

/// A value of a domain that doesn't draw by index keeps how its domain writes it.
#[test]
fn a_value_left_after_another_is_written_as_its_domain_writes_it() {
    let domain = strings().excluding([String::new()]);
    assert_eq!(
        domain.source(&"a".to_string()),
        strings().source(&"a".to_string())
    );
    assert_eq!(domain.shown(&"a".to_string()).flat(), "\"a\"");
}

/// Odd numbers, as a rule: the shape a date's closure takes, here on numbers.
struct Odd;

impl IntoExcluding<i32> for Odd {
    fn into_excluded(self) -> Excluded<i32> {
        Excluded::Named(Rc::new(|n: &i32| n % 2 != 0))
    }
}

/// A rule leaves out what it names wherever values are told apart by drawing them, and a domain
/// that steps over values by their index refuses one.
#[test]
fn a_rule_leaves_out_what_it_names_and_integers_take_values_only() {
    let kept = elements([1, 2, 3, 4]).excluding(Odd);
    assert_eq!(
        sampled(kept, 0x5eed, 50)
            .into_iter()
            .collect::<BTreeSet<_>>(),
        [2, 4].into()
    );
    let filtered = sampled(integers::<i32>().map(|n| n).excluding(Odd), 0x5eed, 200);
    assert!(filtered.iter().all(|n| n % 2 == 0));
    let refused = std::panic::catch_unwind(|| integers::<i32>().excluding(Odd)).unwrap_err();
    assert_eq!(
        refused.downcast_ref::<String>().unwrap(),
        "proptastic: integers::<i32>().excluding(…) steps over the values it leaves out, so it \
         takes them as values, not a rule: an array, a slice, a `Vec` or a set"
    );
}
