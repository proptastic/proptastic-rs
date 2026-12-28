use proptastic_files::choices::Choices;

use super::*;
use crate::{Domain, IntoDomain, Source, integers, lists};

/// What `related` brings the choices `start` to, as a property drawing `domain` at its top draws
/// them, each candidate failing where `fails` says: the value it ends at, its runs and its steps.
fn related_from<T>(
    domain: &impl Domain<T>,
    start: &str,
    fails: &dyn Fn(&T) -> bool,
    budget: u32,
) -> (T, u32, u32) {
    let draw = |source: &mut Source| source.draw_in(Label::Draw, domain);
    let mut source = Source::spanned(Choices::parse(start).unwrap().choices());
    let value = draw(&mut source);
    assert!(fails(&value), "{start} fails");
    let start = source.drawn();
    let mut test = async |candidate: &[Choice]| {
        let mut source = Source::spanned(candidate);
        let failed = crate::attempt::caught(|| draw(&mut source)).is_ok_and(|value| fails(&value));
        failed.then(|| source.drawn())
    };
    let shrunk = crate::checker::now(related(start, &mut test, budget));
    let value = Source::replay(&shrunk.choices.kept()).draw_in(Label::Draw, domain);
    (value, shrunk.runs, shrunk.steps)
}

fn bytes() -> impl Domain<(u8, u8)> {
    (integers::<u8>(), integers::<u8>()).into_domain()
}

fn ints() -> impl Domain<(i32, i32)> {
    (integers::<i32>(), integers::<i32>()).into_domain()
}

/// The choices `values` of two `i32`s draw, as text.
fn ints_text(values: (i32, i32)) -> String {
    let choice = |value: i32| {
        (0..=200_u64)
            .find(|&choice| {
                let text = format!("{choice}/{}", u32::MAX);
                Source::replay(&Choices::parse(&text).unwrap()).draw(integers::<i32>()) == value
            })
            .unwrap()
    };
    format!(
        "{}/{max} {}/{max}",
        choice(values.0),
        choice(values.1),
        max = u32::MAX
    )
}

#[test]
fn the_higher_draw_is_set_equal_to_the_lower() {
    let fails = |&(a, b): &(u8, u8)| a == b || (a, b) == (3, 40);
    assert_eq!(
        related_from(&bytes(), "3/255 40/255", &fails, 100),
        ((3, 3), 1, 1)
    );
    // The earlier draw too, where it's the higher.
    let fails = |&(a, b): &(u8, u8)| a == b || (a, b) == (40, 3);
    assert_eq!(
        related_from(&bytes(), "40/255 3/255", &fails, 100),
        ((3, 3), 1, 1)
    );
}

#[test]
fn the_higher_is_set_one_or_two_above_the_lower() {
    let fails = |&(a, b): &(u8, u8)| b == a + 1 || (a, b) == (3, 40);
    assert_eq!(
        related_from(&bytes(), "3/255 40/255", &fails, 100).0,
        (0, 1)
    );
    let fails = |&(a, b): &(u8, u8)| b == a + 2 || (a, b) == (3, 40);
    assert_eq!(
        related_from(&bytes(), "3/255 40/255", &fails, 100).0,
        (0, 2)
    );
}

#[test]
fn a_draw_is_never_raised_past_where_it_was() {
    // 4 and 5: equal passes, and 6, two above, would be larger than 5.
    let fails = |&(a, b): &(u8, u8)| b > a && b - a <= 2 && a >= 4;
    assert_eq!(
        related_from(&bytes(), "4/255 5/255", &fails, 100),
        ((4, 5), 6, 0)
    );
}

#[test]
fn draws_a_choice_apart_are_lowered_together() {
    // A choice up is a number's other sign, so b = a + 1 is two choices up, and lowering both
    // by twos keeps it.
    let fails = |&(a, b): &(i32, i32)| b == a.wrapping_add(1);
    let start = ints_text((37, 38));
    assert_eq!(related_from(&ints(), &start, &fails, 100), ((0, 1), 8, 2));
    let fails = |&(a, b): &(i32, i32)| b == a.wrapping_add(1) && a >= 20;
    let (value, runs, _) = related_from(&ints(), &start, &fails, 100);
    assert_eq!(value, (20, 21));
    assert!(runs <= 20, "{runs}");
}

#[test]
fn draws_lowered_by_ones_where_twos_pass() {
    // Lowered by twos from 5 and 6 the pair passes, by one it fails.
    let fails = |&(a, b): &(u8, u8)| b == a + 1 && a % 2 == 1;
    assert_eq!(
        related_from(&bytes(), "5/255 6/255", &fails, 100),
        ((1, 2), 6, 1)
    );
}

#[test]
fn the_lower_is_set_to_its_simplest_where_lowering_both_can_t_reach_it() {
    // Lowered together, 1 and 3 keep their distance; 0 and 1, from the simplest, fail too.
    let fails = |&(a, b): &(u8, u8)| (a, b) == (1, 3) || (a, b) == (0, 1);
    assert_eq!(
        related_from(&bytes(), "1/255 3/255", &fails, 100),
        ((0, 1), 5, 1)
    );
}

#[test]
fn draws_drawn_alike_only_are_related() {
    // Different bounds: nothing tried.
    let mixed = (integers::<u8>(), integers::<u16>()).into_domain();
    let fails = |_: &(u8, u16)| true;
    assert_eq!(
        related_from(&mixed, "3/255 40/65535", &fails, 100),
        ((3, 40), 0, 0)
    );
    // The same already: nothing tried.
    let fails = |_: &(u8, u8)| true;
    assert_eq!(
        related_from(&bytes(), "3/255 3/255", &fails, 100),
        ((3, 3), 0, 0)
    );
    // One draw: nothing to relate.
    let one = integers::<u8>();
    let fails = |_: &u8| true;
    assert_eq!(related_from(&one, "3/255", &fails, 100), (3, 0, 0));
}

#[test]
fn a_last_choice_at_its_bound_is_not_raised() {
    assert_eq!(
        raised(
            &[Choice {
                value: 255,
                bound: 255
            }],
            0,
            0
        )
        .map(|c| c[0].value),
        Some(255)
    );
    assert_eq!(
        raised(
            &[Choice {
                value: 254,
                bound: 255
            }],
            0,
            1
        )
        .map(|c| c[0].value),
        Some(255)
    );
    assert_eq!(
        raised(
            &[Choice {
                value: 255,
                bound: 255
            }],
            0,
            1
        ),
        None
    );
    assert_eq!(
        raised(
            &[Choice {
                value: u64::MAX,
                bound: u64::MAX
            }],
            0,
            1
        ),
        None
    );
    assert_eq!(raised(&[], 0, 1), None);
}

#[test]
fn relating_stops_when_its_budget_is_spent() {
    let fails = |&(a, b): &(u8, u8)| b == a + 1;
    let (value, runs, _) = related_from(&bytes(), "100/255 101/255", &fails, 1);
    assert_eq!(runs, 1);
    assert_ne!(value, (0, 1));
}

#[test]
fn the_higher_is_never_zeroed() {
    // b = 0 is the lower and already simplest, so only a is moved: equal to it, 0, then a choice
    // or two above, -1 and 1. Neither fails but the 1 it is, so a = 0, b = -1 isn't reached.
    let fails = |&(a, b): &(i32, i32)| b == a.wrapping_sub(1);
    let start = ints_text((1, 0));
    assert_eq!(related_from(&ints(), &start, &fails, 100), ((1, 0), 3, 0));
}

#[test]
fn the_lower_is_zeroed_where_only_some_of_its_choices_are_simplest() {
    // a = (3, 0) and b = (3, 1): a is lower, and not at its simplest, so it's zeroed, (0, 0), and
    // b one above it, where zeroing b would find nothing.
    let pairs = (
        (integers::<u8>(), integers::<u8>()).into_domain(),
        (integers::<u8>(), integers::<u8>()).into_domain(),
    )
        .into_domain();
    let fails = |&((a, x), (b, y)): &((u8, u8), (u8, u8))| a == b && y == x + 1;
    assert_eq!(
        related_from(&pairs, "3/255 0/255 3/255 1/255", &fails, 100),
        (((0, 0), (0, 1)), 4, 1)
    );
}

#[test]
fn draws_are_lowered_together_at_the_choice_where_they_differ() {
    // (5, 10) and (5, 13) differ at their second choices, three apart: too far for the higher to
    // be raised to from the lower, so only lowering those two together reaches (5, 0) and (5, 3).
    let pairs = (
        (integers::<u8>(), integers::<u8>()).into_domain(),
        (integers::<u8>(), integers::<u8>()).into_domain(),
    )
        .into_domain();
    let fails = |&((a, x), (b, y)): &((u8, u8), (u8, u8))| (a, b) == (5, 5) && y == x + 3;
    assert_eq!(
        related_from(&pairs, "5/255 10/255 5/255 13/255", &fails, 100).0,
        ((5, 0), (5, 3))
    );
}

#[test]
fn bringing_many_draws_together_stops_when_its_budget_is_spent() {
    let three = (integers::<u8>(), integers::<u8>(), integers::<u8>()).into_domain();
    let fails = |&(a, b, c): &(u8, u8, u8)| b == a + 1 && c == b + 1;
    let (_, runs, _) = related_from(&three, "100/255 101/255 102/255", &fails, 2);
    assert_eq!(runs, 2);
}

#[test]
fn lists_are_worked_at_the_last_choice_where_they_differ() {
    // [5] and [6] differ at their element, not at the flag that ends each.
    let pair = (lists(integers::<u8>()), lists(integers::<u8>())).into_domain();
    let fails = |(xs, ys): &(Vec<u8>, Vec<u8>)| match (xs.as_slice(), ys.as_slice()) {
        ([x], [y]) => *y == x.wrapping_add(1),
        _ => false,
    };
    let start = "1/1 5/255 0/1 1/1 6/255 0/1";
    assert_eq!(
        related_from(&pair, start, &fails, 100).0,
        (vec![0], vec![1])
    );
    // Raised at the element, not past the end of the zeroed list.
    let start = "1/1 1/255 0/1 1/1 3/255 0/1";
    let fails = |(xs, ys): &(Vec<u8>, Vec<u8>)| match (xs.as_slice(), ys.as_slice()) {
        ([x], [y]) => *y == x + 2 && *x <= 1,
        _ => false,
    };
    assert_eq!(
        related_from(&pair, start, &fails, 100).0,
        (vec![0], vec![2])
    );
}

#[test]
fn a_raise_past_the_last_choice_is_none() {
    let choice = Choice { value: 0, bound: 1 };
    assert_eq!(raised(&[choice], 1, 1), None);
}

#[test]
fn a_lower_draw_at_its_bound_where_they_differ_is_not_raised() {
    // (0, 255) and (1, 0) differ last at 255, which can't go a choice higher.
    let pairs = (
        (integers::<u8>(), integers::<u8>()).into_domain(),
        (integers::<u8>(), integers::<u8>()).into_domain(),
    )
        .into_domain();
    let fails = |(one, two): &((u8, u8), (u8, u8))| one != two;
    let (value, _, _) = related_from(&pairs, "0/255 255/255 1/255 0/255", &fails, 100);
    assert_eq!(value, ((0, 0), (0, 1)));
}

/// The first two draws, under unlike bounds, go down a step a round whatever the turns do, and the
/// third gives each turn something to try, so the runs count the turns. A round ends on 500 runs
/// exactly here, and has its turn; the next comes 500 runs after that one ends.
#[test]
fn each_turn_comes_500_runs_after_the_last() {
    let lower = || integers::<i32>().at_least(0).at_most(1000);
    let three = (
        lower(),
        integers::<i32>().at_least(0).at_most(1001),
        lower(),
    )
        .into_domain();
    let fails = |(a, b, c): (i32, i32, i32)| (a - b).abs() == 1 && c >= 16;
    let ends = |budget: u32| {
        let mut source = Source::spanned(
            Choices::parse("130/1000 131/1001 64/1000")
                .unwrap()
                .choices(),
        );
        assert!(fails(source.draw_in(Label::Draw, &three)));
        let start = source.drawn();
        let mut test = async |candidate: &[Choice]| {
            let mut source = Source::spanned(candidate);
            fails(source.draw_in(Label::Draw, &three)).then(|| source.drawn())
        };
        let shrunk = crate::checker::now(crate::shrink::shrink_relating(start, &mut test, budget));
        let value = Source::replay(&shrunk.choices.kept()).draw_in(Label::Draw, &three);
        (value, shrunk.runs, shrunk.steps)
    };
    assert_eq!(ends(511), ((120, 119, 16), 511, 23));
    assert_eq!(ends(2000), ((86, 87, 16), 2000, 90));
}

/// From [1] and [2], lists all 0 are empty, so the element alone is zeroed: [0] and [1].
#[test]
fn a_lists_element_is_set_to_its_simplest() {
    let pair = (lists(integers::<i32>()), lists(integers::<i32>())).into_domain();
    let fails = |(xs, ys): &(Vec<i32>, Vec<i32>)| match (xs.as_slice(), ys.as_slice()) {
        ([x], [y]) => *y == x.wrapping_add(1),
        _ => false,
    };
    let start = "1/1 1/4294967295 0/1 1/1 3/4294967295 0/1";
    assert_eq!(
        related_from(&pair, start, &fails, 100),
        ((vec![0], vec![1]), 8, 1)
    );
}

/// From (4, 4) and (4, 5) all four numbers must drop at once: a record's are, to (0, 0).
#[test]
fn a_records_choices_are_all_set_to_their_simplest() {
    let record = || (integers::<u8>(), integers::<u8>()).into_domain();
    let pairs = (record(), record()).into_domain();
    let fails = |&((a, x), (b, y)): &((u8, u8), (u8, u8))| {
        a == x && b == x && u16::from(y) == u16::from(x) + 1
    };
    assert_eq!(
        related_from(&pairs, "4/255 4/255 4/255 5/255", &fails, 100),
        (((0, 0), (0, 1)), 7, 1)
    );
}
