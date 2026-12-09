use std::collections::HashMap;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering as Counting};

use super::*;
use crate::domains::replayed;
use crate::{doubles, for_all, integers, strings};

/// A fresh directory for one run's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-laws-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Counting::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Settings that write to `dir`, replay nothing and keep no corpus.
fn settings(dir: &Path) -> Result<Settings, String> {
    let map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
    ]);
    Settings::read(&|name| map.get(name).cloned())
}

/// `laws` run over `property`'s three draws, from `dir`: what they failed with, if they did,
/// and the first warning.
fn ran<T: Debug, D: Writes<T>, L: Lawful<T>>(
    property: Property<T, D>,
    laws: L,
    dir: &Path,
) -> (Result<(), String>, Option<String>) {
    property
        .three("check_ord_by(…)")
        .run_laws(settings(dir), &laws)
}

/// What `laws` over `property`'s draws failed with, run from a fresh directory.
fn failed<T: Debug, D: Writes<T>, L: Lawful<T>>(property: Property<T, D>, laws: L) -> String {
    let dir = scratch();
    let failure = ran(property.seed(0x5eed).tries(1_000), laws, &dir)
        .0
        .unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);
    failure
}

/// Whether `laws` over `property`'s draws pass, run from a fresh directory.
fn passed<T: Debug, D: Writes<T>, L: Lawful<T>>(property: Property<T, D>, laws: L) -> bool {
    let dir = scratch();
    let (ended, _) = ran(property.seed(0x5eed).tries(400), laws, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    ended.is_ok()
}

/// An order by `<` and `>` alone, which calls NaN level with everything.
fn by_less_and_greater(x: &f64, y: &f64) -> Ordering {
    if x < y {
        Ordering::Less
    } else if x > y {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

#[test]
fn a_total_order_keeps_every_law() {
    assert!(passed(for_all(integers::<i64>()), Order(Ord::cmp)));
    assert!(passed(for_all(strings()), Order(String::cmp)));
    assert!(passed(for_all(doubles::<f64>()), Order(f64::total_cmp)));
    assert!(passed(for_all(strings()), Equality));
    assert!(passed(for_all(integers::<u8>()), Equality));
}

/// Decision 150: NaN, from `doubles()`'s own edges, breaks an order by `<` and `>`: level with
/// `b`, `a` is put another way from `c`.
#[test]
fn an_order_by_less_and_greater_breaks_on_nan() {
    let failure = failed(for_all(doubles::<f64>()), Order(by_less_and_greater));
    assert!(failure.starts_with("transitive: "), "{failure}");
    assert!(failure.contains("NaN"), "{failure}");
    assert!(failure.contains("a = "), "{failure}");
    assert!(failure.contains(", b = "), "{failure}");
    assert!(failure.contains(", c = "), "{failure}");
}

#[test]
fn each_order_law_is_named_where_it_breaks() {
    let always_less = |_: &u8, _: &u8| Ordering::Less;
    let failure = failed(for_all(integers::<u8>()), Order(always_less));
    assert!(
        failure.starts_with("reflexive: compare(a, a) is Less, not Equal"),
        "{failure}"
    );
    let same_or_less = |x: &u8, y: &u8| {
        if x == y {
            Ordering::Equal
        } else {
            Ordering::Less
        }
    };
    let failure = failed(for_all(integers::<u8>()), Order(same_or_less));
    assert!(failure.starts_with("antisymmetric: compare("), "{failure}");
    assert!(failure.contains(" is Less and compare("), "{failure}");
    // Every pair either way: none of these is transitive, but each is antisymmetric.
    let rock_paper_scissors = |x: &u8, y: &u8| match (x % 3 + 3 - y % 3) % 3 {
        0 => Ordering::Equal,
        1 => Ordering::Greater,
        _ => Ordering::Less,
    };
    let failure = failed(for_all(integers::<u8>()), Order(rock_paper_scissors));
    assert!(
        failure.starts_with("transitive: compare(a, b) is "),
        "{failure}"
    );
}

/// An order that calls values a step apart level, so 1 ~ 2 and 2 ~ 3 but 1 < 3, found over all
/// of `i32`'s values, not a range picked to make it likely: what `Comparator`'s contract asks,
/// that values level with each other compare the same way with any third.
#[test]
fn an_order_that_ties_neighbours_breaks_transitivity() {
    let ties_neighbours = |x: &i32, y: &i32| {
        if (i64::from(*x) - i64::from(*y)).abs() <= 1 {
            Ordering::Equal
        } else {
            x.cmp(y)
        }
    };
    let failure = failed(for_all(integers::<i32>()), Order(ties_neighbours));
    assert!(
        failure.starts_with("transitive: compare(a, b) is Equal, but compare(a, c) is "),
        "{failure}"
    );
}

#[test]
fn each_order_law_says_what_broke_it() {
    let values = [&1_u8, &2, &3];
    assert_eq!(reflexive(u8::cmp, values), None);
    let never_equal = |x: &u8, y: &u8| {
        if x < y {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    };
    assert_eq!(
        reflexive(never_equal, values),
        Some("reflexive: compare(a, a) is Greater, not Equal".to_string())
    );
    let lopsided = |x: &u8, y: &u8| if *x == 2 { Ordering::Less } else { x.cmp(y) };
    assert_eq!(
        antisymmetric(lopsided, values),
        Some("antisymmetric: compare(a, b) is Less and compare(b, a) is Less".to_string())
    );
    assert_eq!(antisymmetric(u8::cmp, values), None);
}

#[test]
fn transitivity_says_which_comparisons_broke_it() {
    let values = [&1_u8, &2, &3];
    let cycle = |x: &u8, y: &u8| match (x, y) {
        (1, 3) => Ordering::Greater,
        (3, 1) => Ordering::Less,
        _ => x.cmp(y),
    };
    assert_eq!(
        transitive(cycle, values),
        Some(
            "transitive: compare(a, b) is Less and compare(b, c) is Less, but compare(a, c) is Greater"
                .into()
        )
    );
    let down = [&3_u8, &2, &1];
    let flat = |x: &u8, y: &u8| {
        if (x, y) == (&3, &1) {
            Ordering::Equal
        } else {
            x.cmp(y)
        }
    };
    assert_eq!(
        transitive(flat, down),
        Some(
            "transitive: compare(a, b) is Greater and compare(b, c) is Greater, but compare(a, c) is Equal"
                .into()
        )
    );
    assert_eq!(transitive(u8::cmp, [&1_u8, &1, &2]), None);
    let parity = |x: &u8, y: &u8| (x % 2).cmp(&(y % 2)).then(Ordering::Equal);
    let odd_level = [&1_u8, &3, &2];
    let by_value_from_c = |x: &u8, y: &u8| match (x, y) {
        (1, 2) => Ordering::Less,
        (3, 2) => Ordering::Greater,
        _ => parity(x, y),
    };
    assert_eq!(
        transitive(by_value_from_c, odd_level),
        Some(
            "transitive: compare(a, b) is Equal, but compare(a, c) is Less and compare(b, c) is Greater"
                .into()
        )
    );
}

/// The fourth law only warns, naming the pair, and the run passes: an order by length tells apart
/// less than `==`.
#[test]
fn consistent_with_equals_only_warns() {
    let by_length = |x: &String, y: &String| x.len().cmp(&y.len());
    let order = Order(by_length);
    let (ab, ba) = ("ab".to_string(), "ba".to_string());
    let warning = order.warned(&ab, &ba, &ab).unwrap();
    assert_eq!(
        warning,
        "! consistent with equals: compare(a, b) is Equal, but a == b is false, with a = \"ab\" and b = \"ba\": a BTreeSet or BTreeMap ordered so keeps only one of them"
    );
    assert_eq!(order.broken(&ab, &ba, &ab), None);
    let one = "a".to_string();
    assert_eq!(order.warned(&one, &one, &one), None);
    let apart = Order(|_: &String, _: &String| Ordering::Less);
    let warning = apart.warned(&one, &one, &one).unwrap();
    assert!(
        warning.contains("compare(a, b) isn't Equal, but a == b is true")
            && warning.ends_with(": a BTreeSet or BTreeMap ordered so keeps both as different"),
        "{warning}"
    );
    let dir = scratch();
    let (ab, ba) = ("ab".to_string(), "ba".to_string());
    let property = for_all(strings())
        .example_abc(ab.clone(), ba, ab)
        .seed(0x5eed);
    let (ended, warning) = ran(property, Order(by_length), &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(ended, Ok(()));
    let warning = warning.unwrap();
    assert!(
        // The first warned of, the example's, which runs first.
        warning.starts_with(
            "! consistent with equals: compare(a, b) is Equal, but a == b is false, with a = \"ab\" and b = \"ba\""
        ),
        "{warning}"
    );
    assert!(
        warning.ends_with(": a BTreeSet or BTreeMap ordered so keeps only one of them"),
        "{warning}"
    );
}

/// `a` level with `b` and `b` with `c`, but `a` before `c`: transitivity's level case, not its
/// chain's, which needs `a` before `b` or after it.
#[test]
fn a_chain_of_levels_that_ends_apart_is_level_s_failure() {
    let values = [&1_u8, &2, &3];
    let level_neighbours = |x: &u8, y: &u8| {
        if x.abs_diff(*y) <= 1 {
            Ordering::Equal
        } else {
            x.cmp(y)
        }
    };
    assert_eq!(
        transitive(level_neighbours, values),
        Some(
            "transitive: compare(a, b) is Equal, but compare(a, c) is Less and compare(b, c) is Equal"
                .into()
        )
    );
}

#[derive(Debug, PartialEq, crate::Arbitrary, crate::SourceForm)]
struct Cents(u8);

/// The three are drawn as one part of a tuple; written as a tuple, each by the domain's own writing,
/// and a type whose source names no fields is said for each.
#[test]
fn the_three_are_one_record_and_written_as_a_tuple() {
    let choices =
        proptastic_files::choices::Choices::parse("7/255 1/1 0/1 0/1 9/255 5/255").unwrap();
    let mut source = Source::spanned(choices.choices());
    let pair = crate::IntoDomain::into_domain((Triples(integers::<u8>()), integers::<u8>()));
    let drawn = source.draw_in(crate::spans::Label::Draw, &pair);
    assert_eq!(drawn, ((7, 7, 9), 5));
    let triples = Triples(integers::<u8>());
    assert_eq!(
        triples.source(&(1, 2, 3)).unwrap().flat(),
        "(1_u8, 2_u8, 3_u8)"
    );
    assert_eq!(triples.shown(&(1, 2, 3)).flat(), "(1, 2, 3)");
    let mut shapes = Vec::new();
    let cents = Triples(crate::any::<Cents>());
    cents.unnamed(&(Cents(1), Cents(2), Cents(3)), &mut shapes);
    assert!(!shapes.is_empty(), "{shapes:?}");
    assert!(
        shapes.iter().all(|shape| shape.contains("Cents")),
        "{shapes:?}"
    );
}

/// A value that equals any other, but hashes as itself: equal values, two hashes.
#[derive(Debug)]
struct Loose(u8);

impl PartialEq for Loose {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Loose {}

impl Hash for Loose {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u8(self.0);
    }
}

/// A value whose `==` looks only one way: it equals any larger.
#[derive(Debug, Hash)]
#[expect(
    clippy::derived_hash_with_manual_eq,
    reason = "a value that breaks equality's laws on purpose"
)]
struct Leaning(u8);

impl PartialEq for Leaning {
    fn eq(&self, other: &Self) -> bool {
        self.0 <= other.0
    }
}

impl Eq for Leaning {}

/// A value that equals itself only when it's even.
#[derive(Debug, Hash)]
#[expect(
    clippy::derived_hash_with_manual_eq,
    reason = "a value that breaks equality's laws on purpose"
)]
struct Odd(u8);

impl PartialEq for Odd {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.0 % 2 == 0
    }
}

impl Eq for Odd {}

/// A value equal to the next number up or down.
#[derive(Debug, Hash)]
#[expect(
    clippy::derived_hash_with_manual_eq,
    reason = "a value that breaks equality's laws on purpose"
)]
struct Near(u8);

impl PartialEq for Near {
    fn eq(&self, other: &Self) -> bool {
        self.0.abs_diff(other.0) <= 1
    }
}

impl Eq for Near {}

#[test]
fn each_equality_law_is_named_where_it_breaks() {
    fn broken<T: Debug + Eq + Hash>(a: T, b: T, c: T) -> Option<String> {
        Equality.broken(&a, &b, &c)
    }
    assert_eq!(
        broken(Odd(2), Odd(3), Odd(2)),
        Some("reflexive: b == b is false".to_string())
    );
    assert_eq!(
        broken(Leaning(1), Leaning(2), Leaning(2)),
        Some("symmetric: a == b is true, but b == a is false".to_string())
    );
    assert_eq!(
        broken(Leaning(2), Leaning(2), Leaning(1)),
        Some("symmetric: b == c is false, but c == b is true".to_string())
    );
    assert_eq!(
        broken(Near(1), Near(2), Near(3)),
        Some("transitive: a == b and b == c, but a == c is false".to_string())
    );
    let hash = broken(Loose(1), Loose(1), Loose(2)).unwrap();
    assert!(hash.starts_with("hash: b == c, but b hashes to "), "{hash}");
    assert!(hash.contains(" and c to "), "{hash}");
    assert_eq!(broken(Near(1), Near(1), Near(1)), None);
    assert_eq!(hashed(&"x"), hashed(&"x"));
}

/// Decision 171: `b` is drawn again from `a`'s own choices after a set flag, and `c` from `b`'s,
/// a set flag taking no choices of the value's own; two clear flags draw the value alone.
#[test]
fn a_flag_draws_the_next_value_again_from_the_one_before() {
    let triples = Triples(integers::<u8>());
    assert_eq!(
        replayed(&triples, "7 1 0 0 9"),
        ((7, 7, 9), "7/255 1/1 0/1 0/1 9/255".into())
    );
    assert_eq!(
        replayed(&triples, "7 1 1"),
        ((7, 7, 7), "7/255 1/1 1/1".into())
    );
    // `c` from `b`'s own choices, where `b` took some.
    assert_eq!(
        replayed(&triples, "7 0 0 8 1"),
        ((7, 8, 8), "7/255 0/1 0/1 8/255 1/1".into())
    );
    assert_eq!(
        replayed(&triples, "7 0 0 8 0 0 9"),
        ((7, 8, 9), "7/255 0/1 0/1 8/255 0/1 0/1 9/255".into())
    );
    assert!(triples.several());
    assert_eq!(triples.draws(), 3);
    assert_eq!(
        triples.labels(),
        [Some("a".to_string()), Some("b".into()), Some("c".into())]
    );
}

/// At random, about one try in 4 draws `b` from `a`'s own choices, so equal, and one in 4 near
/// them: over integers, which have no neighbour of their own, one choice moved.
#[test]
fn at_random_equal_and_near_values_are_common() {
    let drawn = crate::domains::sampled(Triples(integers::<u64>()), 0x5eed, 4_000);
    let equal = drawn.iter().filter(|(a, b, _)| a == b).count();
    assert!((900..1_300).contains(&equal), "{equal}");
    let near = drawn
        .iter()
        .filter(|&&(a, b, _)| a != b && (a ^ b).count_ones() <= 2)
        .count();
    assert!((800..1_300).contains(&near), "{near}");
}

/// The hint whose bit 61 is set, or the one no leaf takes, moves one choice: the place, the way
/// and the power, each a choice; up to the bound where it passes it, down to 0 where it passes 0.
#[test]
fn a_near_draw_moves_one_choice_by_a_power_of_two() {
    let triples = Triples(integers::<u8>());
    // A hint of 0 no integer takes: choice 0 up by 2^3; `c` a copy of `b`.
    assert_eq!(
        replayed(&triples, "7 0 1 0 0 1 3 1"),
        (
            (7, 15, 15),
            "7/255 0/1 1/1 0/9223372036854775807 0/0 1/1 3/7 1/1".into()
        )
    );
    let nudge = 1_u64 << 61;
    assert_eq!(
        replayed(&triples, &format!("250 0 1 {nudge} 0 1 3 1")).0,
        (250, 255, 255)
    );
    assert_eq!(
        replayed(&triples, &format!("7 0 1 {nudge} 0 0 7 1")).0,
        (7, 0, 0)
    );
    // A value that took no choices has none to move.
    let mut source = Source::random(1);
    assert!(moved(&mut source, Vec::new()).is_empty());
    assert_eq!(source.mark(), 0);
}

/// A near draw's hint goes to the first leaf drawn with a neighbour, the string after the integer
/// here, and a copy of a value drawn near replays its hints, so equals it.
#[test]
fn a_hint_goes_to_the_first_leaf_with_a_neighbour() {
    let pair = (integers::<u8>(), strings().from(crate::alphabets::LETTERS));
    let domain = Triples(crate::IntoDomain::into_domain(pair));
    let drawn = crate::domains::sampled(domain, 0x5eed, 4_000);
    let swapped = |x: &(u8, String), y: &(u8, String)| {
        x.0 == y.0 && x.1 != y.1 && x.1.to_lowercase() == y.1.to_lowercase()
    };
    let near = drawn.iter().filter(|(a, b, _)| swapped(a, b)).count();
    assert!((250..750).contains(&near), "{near}");
    assert!(drawn.iter().any(|(a, b, c)| swapped(a, b) && b == c));
    assert!(drawn.iter().any(|(_, b, c)| swapped(b, c)));
}

/// A double's neighbour, in the double's own type: the next one either way, or 2^k added either
/// way, held to the bounds; NaN and the infinities have none, and leave the hint.
#[test]
fn a_double_s_neighbour_is_the_next_or_a_power_of_two_away() {
    let all = doubles::<f64>();
    let one = 1.0_f64.to_bits();
    assert_eq!(all.near(1.0, 0), f64::from_bits(one + 1));
    assert_eq!(all.near(1.0, 1), f64::from_bits(one - 1));
    assert_eq!(all.near(1.0, 482), 2.0);
    assert_eq!(all.near(1.0, 483), 0.0);
    assert_eq!(all.near(f64::MAX, 0), f64::MAX);
    let unit = doubles::<f64>().at_least(0.0).at_most(1.0);
    assert_eq!(unit.near(1.0, 482), 1.0);
    assert_eq!(unit.near(0.0, 1).to_bits(), 0.0_f64.to_bits());
    // 0.0 is above a bound of -0.0, by the total order, as by Java's `Math.min(-0.0, 0.0)`: held
    // to it, never kept.
    let negative = doubles::<f64>().at_least(-1.0).at_most(-0.0);
    let tiny = f64::from_bits((1023 - 60) << 52);
    assert_eq!(negative.near(-tiny, 2).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(negative.near(-0.0, 0).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(negative.near(-1.0, 1), -1.0);
    let floats = doubles::<f32>();
    assert_eq!(floats.near(1.0, 0), f32::from_bits(1.0_f32.to_bits() + 1));
    assert_eq!(floats.near(1.0, 482), 2.0);
    // 2^-60, k's least, added in float arithmetic: a normal float.
    assert_eq!(floats.near(0.0, 2), f32::from_bits((127 - 60) << 23));
    for seed in 0..200 {
        let mut source = Source::random(seed);
        let plain = Domain::<f64>::draw(&all, &mut source);
        let mut near = Source::replaying(&source.drawn_since(0), vec![0]);
        let drawn = Domain::<f64>::draw(&all, &mut near);
        assert_eq!(near.took_every_hint(), plain.is_finite(), "{plain}");
        if !plain.is_finite() {
            assert_eq!(drawn.to_bits(), plain.to_bits());
        }
    }
}

/// Measured for decision 171: an email equal ignoring case, hashed as written, over letters,
/// digits, `@` and `.`, is found within 100 tries.
#[test]
fn check_eq_finds_an_email_equal_ignoring_case() {
    #[derive(Debug, crate::SourceForm)]
    struct Email(String);
    impl PartialEq for Email {
        fn eq(&self, other: &Self) -> bool {
            self.0.eq_ignore_ascii_case(&other.0)
        }
    }
    impl Eq for Email {}
    // The bug: hashed as written.
    impl std::hash::Hash for Email {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.0.hash(state);
        }
    }
    let emails = strings()
        .from([crate::alphabets::LETTERS, crate::alphabets::DIGITS, "@."])
        .map(Email);
    let dir = scratch();
    let (ended, _) = ran(for_all(emails).tries(100), Equality, &dir);
    let failure = ended.unwrap_err();
    assert!(failure.contains("hash: "), "{failure}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A three-value example pins `a`, `b` and `c`, and the chain's settings work on the laws.
#[test]
fn the_property_s_words_work_on_the_laws() {
    let always_less = |_: &u8, _: &u8| Ordering::Less;
    let pinned = for_all(integers::<u8>())
        .example_abc(1, 2, 3)
        .via("issue 9");
    let failure = failed(pinned, Order(always_less));
    assert!(failure.contains("issue 9"), "{failure}");
    let shrunk = failed(for_all(integers::<u8>()), Order(always_less));
    assert!(
        shrunk.contains("pin it: .example_abc(/* a */ 0_u8, /* b */ 0_u8, /* c */ 0_u8)"),
        "{shrunk}"
    );
    let dir = scratch();
    let property = for_all(integers::<u8>())
        .tries(0)
        .id("no_tries")
        .allow("filter", "nothing is filtered");
    let none = ran(property, Order(always_less), &dir);
    assert_eq!(none, (Ok(()), None));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What `run` panics with.
fn refusal(run: impl FnOnce()) -> String {
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_err();
    match panic.downcast_ref::<String>() {
        Some(message) => message.clone(),
        None => panic.downcast_ref::<&str>().unwrap().to_string(),
    }
}

/// Decision 172: a three-value example before a check of one value, and a one-value example
/// before the laws, fail before any try, saying which example the check takes.
#[test]
fn each_check_refuses_the_other_s_examples() {
    let three = || for_all(integers::<u8>()).example_abc(1, 2, 3);
    let for_one = "an example of three values, .example_abc(a, b, c), is for check_eq(), \
                   check_ord() and check_ord_by(…): ";
    assert_eq!(
        refusal(|| three().check(|_| ())),
        format!("{for_one}.check(…) draws one, pinned as .example(a)")
    );
    assert_eq!(
        refusal(|| drop(three().check_async(async |_| ()))),
        format!("{for_one}.check_async(…) draws one, pinned as .example(a)")
    );
    // A value only its domain writes, which another `.check(…)` runs.
    #[derive(Debug)]
    struct Cents(u8);
    let cents = || {
        let written = integers::<u8>()
            .map(Cents)
            .written_as(|cents| cents.0.to_string());
        for_all(written).example_abc(Cents(1), Cents(2), Cents(3))
    };
    assert_eq!(
        refusal(|| cents().check(|_| ())),
        format!("{for_one}.check(…) draws one, pinned as .example(a)")
    );
    assert_eq!(
        refusal(|| drop(cents().check_async(async |_| ()))),
        format!("{for_one}.check_async(…) draws one, pinned as .example(a)")
    );
    let one = || for_all(integers::<u8>()).example(1);
    assert_eq!(
        refusal(|| one().check_eq()),
        "check_eq() draws three values, a, b and c: pin them as .example_abc(a, b, c)"
    );
    assert_eq!(
        refusal(|| one().check_ord()),
        "check_ord() draws three values, a, b and c: pin them as .example_abc(a, b, c)"
    );
    assert_eq!(
        refusal(|| one().check_ord_by(u8::cmp)),
        "check_ord_by(…) draws three values, a, b and c: pin them as .example_abc(a, b, c)"
    );
}

/// The chain's domain draws each of the three, its filters too.
#[test]
fn the_laws_draw_from_the_chain_s_domain() {
    let even = for_all(integers::<u8>().filter(|x| x % 2 == 0)).seed(1);
    let dir = scratch();
    let odd_is_less = |x: &u8, y: &u8| {
        assert!(x % 2 == 0 && y % 2 == 0, "{x} or {y} is odd");
        x.cmp(y)
    };
    let (ended, _) = ran(even, Order(odd_is_less), &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(ended, Ok(()));
}

mod e2e;
