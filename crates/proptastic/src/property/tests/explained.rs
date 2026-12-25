//! What the explain phase says of a shrunk counterexample beyond decision 60's draws: a part of a
//! value that didn't matter left out (decision 192), and a draw said by an earlier one it follows
//! (decision 193). The pin line keeps every value.

use super::settings;
use crate::{Domain, IntoDomain, domain_of, for_all, integers, lists, sets, strings};

/// What a property over `domain`, its draws named `names`, seeded `seed`, fails with where
/// `fails` says, under the variables `variables`.
fn failure<T: crate::report::Shows>(
    domain: impl Domain<T> + 'static,
    names: &[Option<&'static str>],
    variables: &[(&str, &str)],
    fails: impl Fn(&T) -> bool,
) -> String {
    for_all(domain)
        .draw_names(names)
        .seed(0x5eed)
        .run(settings(variables), |value| {
            assert!(!fails(&value), "failed")
        })
        .unwrap_err()
}

/// The counterexample line of `failure`, after its two spaces, or the line under it where it's
/// stacked.
fn counterexample(failure: &str) -> &str {
    let mut lines = failure.lines();
    while let Some(line) = lines.next() {
        if let Some((_, value)) = line.split_once("counterexample: ") {
            return value;
        }
        if line.ends_with("counterexample:") {
            return lines.next().unwrap_or_default().trim();
        }
    }
    panic!("no counterexample in {failure}")
}

/// The pin line of `failure`.
fn pin(failure: &str) -> &str {
    failure
        .lines()
        .find(|line| line.contains(".example("))
        .unwrap_or_else(|| panic!("no pin in {failure}"))
        .trim()
}

const AB: [Option<&str>; 2] = [Some("a"), Some("b")];

fn pair() -> impl Domain<(i32, i32)> {
    (integers::<i32>(), integers::<i32>()).into_domain()
}

const OFF: [(&str, &str); 1] = [("PROPTASTIC_REDRAWS", "0")];

#[test]
fn an_equal_draw_is_said_by_the_earlier() {
    let equal = |&(a, b): &(i32, i32)| a == b;
    let said = failure(pair(), &AB, &[], equal);
    assert_eq!(counterexample(&said), "a = 0, b = a", "{said}");
    assert!(
        pin(&said).contains("/* a */ 0_i32, /* b */ 0_i32"),
        "{said}"
    );
    let plain = failure(pair(), &AB, &OFF, equal);
    assert_eq!(counterexample(&plain), "a = 0, b = 0", "{plain}");
    assert_eq!(pin(&plain), pin(&said));
}

#[test]
fn a_draw_one_more_one_less_or_negated_is_said_by_the_earlier() {
    let next = failure(pair(), &AB, &[], |&(a, b)| b == a.wrapping_add(1));
    assert_eq!(counterexample(&next), "a = 0, b = a + 1", "{next}");
    let previous = failure(pair(), &AB, &[], |&(a, b)| b == a.wrapping_sub(1));
    // b = 0 is the lower and simplest already, and only the lower is zeroed (decision 193).
    assert_eq!(counterexample(&previous), "a = 1, b = a - 1", "{previous}");
    let negated = failure(pair(), &AB, &[], |&(a, b)| a != 0 && b == a.wrapping_neg());
    assert_eq!(counterexample(&negated), "a = 1, b = -a", "{negated}");
}

#[test]
fn a_relation_that_holds_only_for_some_values_is_not_said() {
    let big = |&(a, b): &(i32, i32)| a == b && a >= 1000;
    let said = failure(pair(), &AB, &[], big);
    assert_eq!(counterexample(&said), "a = 1000, b = 1000", "{said}");
}

#[test]
fn draws_without_names_or_of_other_types_are_not_related() {
    let equal = |&(a, b): &(i32, i32)| a == b;
    let unnamed = failure(pair(), &[], &[], equal);
    assert_eq!(counterexample(&unnamed), "0, 0", "{unnamed}");
    let one_named = failure(pair(), &[Some("a"), None], &[], equal);
    assert_eq!(counterexample(&one_named), "a = 0, 0", "{one_named}");
    let mixed = (integers::<i32>(), integers::<i64>()).into_domain();
    let other = failure(mixed, &AB, &[], |&(a, b)| i64::from(a) == b);
    assert_eq!(counterexample(&other), "a = 0, b = 0", "{other}");
}

#[test]
fn text_is_related_only_when_equal() {
    let texts = (strings(), strings()).into_domain();
    let equal = failure(texts, &AB, &[], |(a, b): &(String, String)| a == b);
    assert_eq!(counterexample(&equal), "a = \"\", b = a", "{equal}");
}

#[test]
fn a_draw_is_said_by_an_earlier_one_past_a_draw_that_didn_t_matter() {
    // Small, so a try finds `c = a + 1` at all.
    let small = || integers::<i32>().at_least(-3).at_most(3);
    let three = (small(), small(), small()).into_domain();
    let names = [Some("a"), Some("b"), Some("c")];
    let fails = |&(a, _, c): &(i32, i32, i32)| c == a.wrapping_add(1);
    let said = failure(three, &names, &[], fails);
    assert_eq!(counterexample(&said), "a = 0, b = 0, c = a + 1", "{said}");
    assert!(said.contains("fails for any: b\n"), "{said}");
}

#[test]
fn a_draw_that_didn_t_matter_is_not_related() {
    let three = (integers::<i32>(), integers::<i32>(), integers::<i32>()).into_domain();
    let names = [Some("a"), Some("b"), Some("c")];
    let said = failure(three, &names, &[], |&(a, _, _)| a == 0);
    assert_eq!(counterexample(&said), "a = 0, b = 0, c = 0", "{said}");
    assert!(said.contains("fails for any: b, c\n"), "{said}");
}

#[test]
fn elements_that_didn_t_matter_are_left_out() {
    let last = |xs: &Vec<u16>| xs.len() >= 3 && xs[2] == 0;
    let said = failure(lists(integers::<u16>()), &[], &[], last);
    assert_eq!(counterexample(&said), "[_, _, 0]", "{said}");
    assert!(pin(&said).contains("vec![0_u16, 0_u16, 0_u16]"), "{said}");
    let plain = failure(lists(integers::<u16>()), &[], &OFF, last);
    assert_eq!(counterexample(&plain), "[0, 0, 0]", "{plain}");
}

#[test]
fn an_element_that_matters_is_kept() {
    let has_ten = |xs: &Vec<u16>| xs.len() >= 2 && xs[1] >= 10;
    let said = failure(lists(integers::<u16>()), &[], &[], has_ten);
    assert_eq!(counterexample(&said), "[_, 10]", "{said}");
}

#[test]
fn a_tuple_s_field_that_didn_t_matter_is_left_out() {
    let inner = (integers::<u8>(), integers::<u8>()).into_domain();
    let said = failure(lists(inner), &[], &[], |xs: &Vec<(u8, u8)>| {
        xs.first().is_some_and(|&(_, b)| b >= 6)
    });
    assert_eq!(counterexample(&said), "[(_, 6)]", "{said}");
}

/// A version, `1.0`, made from two numbers that it shows as one item.
fn versions() -> impl Domain<String> {
    let part = || integers::<u8>().at_most(5);
    domain_of((part(), part()), |(major, minor)| {
        format!("{major}.{minor}")
    })
}

#[test]
fn an_item_made_from_a_part_that_mattered_is_kept() {
    // Only the minor didn't matter, but `[_]` would say that `["0.0"]` fails too (decision 217).
    let above_0 = |all: &Vec<String>| all.iter().any(|each| !each.starts_with('0'));
    let said = failure(lists(versions()), &[], &[], above_0);
    assert_eq!(counterexample(&said), "[\"1.0\"]", "{said}");
    // The same with another draw beside it.
    let two = (lists(versions()), integers::<u8>()).into_domain();
    let said = failure(two, &AB, &[], |(all, _): &(Vec<String>, u8)| above_0(all));
    assert_eq!(counterexample(&said), "a = [\"1.0\"], b = 0", "{said}");
}

#[test]
fn an_item_made_from_parts_that_all_didn_t_matter_is_left_out() {
    let two = (lists(versions()), integers::<u8>()).into_domain();
    let any = |(all, _): &(Vec<String>, u8)| !all.is_empty();
    let said = failure(two, &AB, &[], any);
    assert_eq!(counterexample(&said), "a = [_], b = 0", "{said}");
}

#[test]
fn another_draw_is_not_beside_an_item() {
    // Nearly every fresh `b` is rejected. Only its own draw's parts could change an item of `a`,
    // so `b` isn't drawn afresh to ask whether `a`'s element is its alone.
    let zero = integers::<i32>().at_least(0).at_most(9).map(|b| {
        crate::assume(b == 0);
        b
    });
    let two = (lists(integers::<i32>()), zero).into_domain();
    let any = |(all, _): &(Vec<i32>, i32)| !all.is_empty();
    let said = failure(two, &AB, &[], any);
    assert_eq!(counterexample(&said), "a = [_], b = 0", "{said}");
}

#[test]
fn parts_that_only_don_t_matter_one_at_a_time_are_kept() {
    // Either element may be anything, but not both: one of them has to be 0.
    let one_zero = |xs: &Vec<u16>| xs.len() == 2 && (xs[0] == 0 || xs[1] == 0);
    let said = failure(lists(integers::<u16>()), &[], &[], one_zero);
    assert_eq!(counterexample(&said), "[0, 0]", "{said}");
}

#[test]
fn a_set_s_elements_are_not_left_out() {
    let said = failure(
        sets(integers::<u8>()),
        &[],
        &[],
        |xs: &std::collections::HashSet<u8>| xs.len() >= 2,
    );
    assert!(!counterexample(&said).contains('_'), "{said}");
}

#[test]
fn a_draw_that_didn_t_matter_has_no_parts_left_out() {
    let said = failure(lists(integers::<u16>()).non_empty(), &[], &[], |_| true);
    assert_eq!(counterexample(&said), "[0]", "{said}");
    assert!(said.contains("fails for any: the value\n"), "{said}");
}

#[test]
fn a_part_is_left_out_beside_a_draw_that_didn_t_matter() {
    let two = (
        lists(integers::<u16>()).non_empty(),
        lists(integers::<u16>()),
    )
        .into_domain();
    let said = failure(two, &AB, &[], |(_, b): &(Vec<u16>, Vec<u16>)| {
        b.len() >= 2 && b[1] >= 10
    });
    assert_eq!(counterexample(&said), "a = [0], b = [_, 10]", "{said}");
    assert!(said.contains("fails for any: a\n"), "{said}");
}

#[test]
fn at_most_four_relations_are_checked() {
    // Three equal pairs: b = a is checked and holds, then c against a and b, and d against a,
    // which don't, and that's four: d = c, which would hold, is never checked.
    let bit = || integers::<i32>().at_least(0).at_most(1);
    let six = (bit(), bit(), bit(), bit(), bit(), bit()).into_domain();
    let names = ["a", "b", "c", "d", "e", "f"].map(Some);
    let fails = |&(a, b, c, d, e, f): &(i32, i32, i32, i32, i32, i32)| a == b && c == d && e == f;
    let said = failure(six, &names, &[], fails);
    assert_eq!(
        counterexample(&said),
        "a = 0, b = a, c = 0, d = 0, e = 0, f = 0",
        "{said}"
    );
}

#[test]
fn a_relation_that_fails_another_way_is_not_said() {
    // Equal draws fail one way below 1000 and another from there, which a redraw reaches.
    let wide = || integers::<i32>().at_least(0).at_most(2000);
    let equal = |&(a, b): &(i32, i32)| {
        assert!(a != b || a < 1000, "another bug");
        a == b
    };
    let said = failure((wide(), wide()).into_domain(), &AB, &[], equal);
    assert_eq!(counterexample(&said), "a = 0, b = 0", "{said}");
}

#[test]
fn a_set_s_element_is_kept_where_the_rest_are_in_place() {
    // {0, 1} shows as such whatever its second element, but a set's elements aren't parts.
    let said = failure(
        sets(integers::<u8>()),
        &[],
        &[],
        |xs: &std::collections::HashSet<u8>| xs.len() >= 2 && xs.contains(&0),
    );
    assert!(!counterexample(&said).contains('_'), "{said}");
}

#[test]
fn a_relation_that_holds_only_for_some_earlier_values_is_not_said() {
    // Equal draws fail only below 5: a second try, a drawn afresh, passes.
    let wide = || integers::<i32>().at_least(0).at_most(2000);
    let low_and_equal = |&(a, b): &(i32, i32)| a == b && a < 5;
    for redraws in ["1", "20"] {
        let variables = [("PROPTASTIC_REDRAWS", redraws)];
        let said = failure(
            (wide(), wide()).into_domain(),
            &AB,
            &variables,
            low_and_equal,
        );
        assert_eq!(counterexample(&said), "a = 0, b = 0", "{said}");
    }
}

#[test]
fn a_draw_is_said_only_by_one_before_it() {
    // c = b, never b = c.
    let small = || integers::<i32>().at_least(0).at_most(3);
    let three = (small(), small(), small()).into_domain();
    let names = [Some("a"), Some("b"), Some("c")];
    let said = failure(three, &names, &[], |&(_, b, c): &(i32, i32, i32)| b == c);
    assert_eq!(counterexample(&said), "a = 0, b = 0, c = b", "{said}");
}

#[test]
fn a_string_s_characters_are_never_parts() {
    // Sixteen characters that don't matter, before a list's element that doesn't: were they
    // parts, they would fill the sixteen checked, and the element would be shown.
    let draws = (strings(), lists(integers::<i32>())).into_domain();
    let names = [Some("s"), Some("xs")];
    let fails = |(s, xs): &(String, Vec<i32>)| s.chars().count() >= 16 && xs.len() == 1;
    let said = failure(draws, &names, &[], fails);
    assert!(counterexample(&said).ends_with(", xs = [_]"), "{said}");
}

#[test]
fn a_relation_is_tried_once_at_the_simplest_then_once_for_each_redraw() {
    // Equal draws other than 0 are what the relation's fresh tries make, b following a.
    use std::sync::atomic::{AtomicU32, Ordering};
    let wide = || integers::<i32>().at_least(0).at_most(2000);
    for (redraws, tries) in [("1", 1), ("3", 3)] {
        let fresh = AtomicU32::new(0);
        let equal = |&(a, b): &(i32, i32)| {
            if a == b && a != 0 {
                fresh.fetch_add(1, Ordering::Relaxed);
            }
            a == b
        };
        let variables = [("PROPTASTIC_REDRAWS", redraws)];
        let said = failure((wide(), wide()).into_domain(), &AB, &variables, equal);
        assert_eq!(counterexample(&said), "a = 0, b = a", "{said}");
        assert_eq!(fresh.load(Ordering::Relaxed), tries, "{said}");
    }
}

#[test]
fn a_relation_too_few_tries_count_for_is_not_said() {
    // Equal draws other than 0 are discarded, so few fresh tries count, fewer than the half of
    // 20 needed.
    let digits = || integers::<i32>().at_least(0).at_most(9);
    let equal = |&(a, b): &(i32, i32)| {
        crate::assume(a == 0 || a != b);
        a == b
    };
    let said = failure((digits(), digits()).into_domain(), &AB, &[], equal);
    assert_eq!(counterexample(&said), "a = 0, b = 0", "{said}");
}

/// A pair whose first field, past 5, moves what's shown as `past` says.
fn shown_past_five(past: fn(i32, i32) -> (i32, i32)) -> impl Domain<(i32, i32)> + 'static {
    let digit = || integers::<i32>().at_least(0).at_most(9);
    (digit(), digit())
        .into_domain()
        .map(move |(a, b)| if a > 5 { past(a, b) } else { (a, b) })
}

#[test]
fn a_part_whose_redraws_change_another_item_is_kept() {
    // Past 5, the first field moves the second item too.
    let said = failure(
        shown_past_five(|a, b| (a, b + 1)),
        &[Some("pair")],
        &[],
        |&(_, b): &(i32, i32)| b <= 1,
    );
    assert_eq!(counterexample(&said), "pair = (0, 0)", "{said}");
}

#[test]
fn a_part_whose_redraws_change_different_items_is_kept_alone() {
    // Past 5, the first number is shown second, so its redraws change one item, then another: it's
    // kept, as is the second item, which the first number can change too (decision 217). The
    // third, its number's alone, is left out.
    let digit = || integers::<i32>().at_least(0).at_most(9);
    let swapped = (digit(), digit(), digit())
        .into_domain()
        .map(|(a, b, c)| if a > 5 { (b, a, c) } else { (a, b, c) });
    let zero = |&(a, b, _): &(i32, i32, i32)| a.min(b) == 0;
    let said = failure(swapped, &[Some("three")], &[], zero);
    assert_eq!(counterexample(&said), "three = (0, 0, _)", "{said}");
}

/// Five waits of 0 to 100 ms and a count of retries.
fn waits_and_retries() -> impl Domain<(Vec<u32>, u32)> {
    (
        lists(integers::<u32>().at_most(100)).of_size(5),
        integers::<u32>().at_most(1_000),
    )
        .into_domain()
}

#[test]
fn a_draw_that_fails_from_a_threshold_up_mattered() {
    // Five waits that must add up to less than 9 ms shrink to [0, 0, 0, 0, 9], and hardly a fresh
    // five adds up to less, so fresh draws alone said the waits didn't matter. Five 0s pass, and
    // are tried first (decision 197): they mattered, and their parts are checked instead.
    let said = failure(
        waits_and_retries(),
        &[Some("waits"), Some("retries")],
        &[],
        |(waits, _): &(Vec<u32>, u32)| waits.iter().sum::<u32>() >= 9,
    );
    assert_eq!(
        counterexample(&said),
        "waits = [_, _, _, _, 9], retries = 0",
        "{said}"
    );
    // stacked, as the pin line passes the width
    assert!(said.contains("  fails for any:\n    retries\n"), "{said}");
}

#[test]
fn the_simplest_value_is_a_try_more() {
    // With one fresh try, a draw that fails at its simplest value and passes at its fresh one
    // mattered: the simplest value's try comes before the fresh ones, not in place of one.
    let digits = (
        integers::<u32>().at_most(1_000),
        integers::<u32>().at_most(1_000),
    )
        .into_domain();
    let said = failure(
        digits,
        &[Some("low"), Some("high")],
        &[("PROPTASTIC_REDRAWS", "1")],
        |&(low, high): &(u32, u32)| low >= 1 && high == 0,
    );
    assert_eq!(counterexample(&said), "low = 1, high = 0", "{said}");
    assert!(!said.contains("fails for any"), "{said}");
}
