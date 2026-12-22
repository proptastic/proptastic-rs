use super::*;
use std::fmt::Debug;

use crate::attempt::CheckResult;
use crate::checker::{Synchronous, now};
use crate::{IntoDomain, assume, domain, integers, lists};

/// The places of `domain`'s draws that fail whatever their value under `check`, which fails as it
/// does on `shrunk`, drawn from the choices `text`, each draw drawn afresh `redraws` times from
/// seed `0x5eed`.
fn free_of<T: PartialEq + Debug, R: CheckResult>(
    domain: &impl Domain<T>,
    check: impl FnMut(T) -> R,
    (shrunk, text): (T, &str),
    redraws: u32,
) -> Vec<usize> {
    let choices = Choices::parse(text).unwrap();
    let drawn = Source::replay(&choices).draw(domain);
    assert_eq!(drawn, shrunk, "{text} draws the shrunk input");
    let mut check = Synchronous(check);
    let Outcome::Failed(failure) = now(check.attempt(drawn)) else {
        panic!("the shrunk input passes");
    };
    let property = Checked {
        domain,
        check: &mut check,
        bug: Bug::of(&failure),
    };
    now(free(property, &choices, 0x5eed, redraws))
}

#[test]
fn each_draw_s_own_choices_are_found_in_order() {
    let pair = (0..=1_000_u32, lists(0..=1_u8)).into_domain();
    let shrunk = Choices::parse("100/1000 1/1 1/1 1/1 0/1 0/1").unwrap();
    let segments: Vec<String> = segments(&pair, &shrunk)
        .iter()
        .map(|segment| segment.text().to_string())
        .collect();
    assert_eq!(segments, ["100/1000", "1/1 1/1 1/1 0/1 0/1"]);
    let one: Vec<String> = segments_text(&(0..=9_u8).into_domain(), "7/9");
    assert_eq!(one, ["7/9"]);
}

/// Each draw's own choices in `text`, as text.
fn segments_text<T>(domain: &impl Domain<T>, text: &str) -> Vec<String> {
    segments(domain, &Choices::parse(text).unwrap())
        .iter()
        .map(|segment| segment.text().to_string())
        .collect()
}

#[test]
fn a_draw_that_plays_no_part_is_named() {
    let pair = (0..=1_000_u32, 0..=1_000_u32).into_domain();
    let check = |(cents, _note): (u32, u32)| assert!(cents < 100, "too dear");
    assert_eq!(
        free_of(&pair, check, ((100, 0), "100/1000 0/1000"), 20),
        [1]
    );
}

#[test]
fn draws_that_each_matter_are_not_named() {
    let pair = (0..=9_u8, 0..=9_u8).into_domain();
    let check = |(first, second): (u8, u8)| assert_ne!(first, second);
    assert_eq!(
        free_of(&pair, check, ((0, 0), "0/9 0/9"), 20),
        Vec::<usize>::new()
    );
}

#[test]
fn another_kind_of_failure_means_the_draw_mattered() {
    let pair = (0..=1_000_u32, 0..=1_u32).into_domain();
    let check = |(cents, divisor): (u32, u32)| {
        assert!(divisor != 0, "no divisor");
        assert!(cents > 1_000, "too cheap");
    };
    assert_eq!(free_of(&pair, check, ((0, 1), "0/1000 1/1"), 20), [0]);
    // A check that returns its failure fails as one bug for each shape of error.
    #[derive(Debug)]
    enum Wrong {
        NoDivisor,
        TooCheap,
    }
    let returned = |(cents, divisor): (u32, u32)| {
        if divisor == 0 {
            return Err(Wrong::NoDivisor);
        }
        if cents <= 1_000 {
            return Err(Wrong::TooCheap);
        }
        Ok(())
    };
    assert_eq!(free_of(&pair, returned, ((0, 1), "0/1000 1/1"), 20), [0]);
}

#[test]
fn a_property_that_fails_whatever_its_input_names_every_draw() {
    let triple = (0..=9_u8, lists(0..=9_u8), integers::<i64>()).into_domain();
    let check = |_: (u8, Vec<u8>, i64)| -> () { panic!("always") };
    assert_eq!(
        free_of(
            &triple,
            check,
            ((0, vec![], 0), "0/9 0/1 0/18446744073709551615"),
            20
        ),
        [0, 1, 2]
    );
    let one = (0..=9_u8).into_domain();
    assert_eq!(
        free_of(&one, |_| -> () { panic!("always") }, (0, "0/9"), 20),
        [0]
    );
}

#[test]
fn no_redraws_say_nothing() {
    let pair = (0..=9_u8, 0..=9_u8).into_domain();
    let check = |_: (u8, u8)| -> () { panic!("always") };
    assert_eq!(
        free_of(&pair, check, ((0, 0), "0/9 0/9"), 0),
        Vec::<usize>::new()
    );
    // One redraw counted is half of one, rounded up.
    assert_eq!(free_of(&pair, check, ((0, 0), "0/9 0/9"), 1), [0, 1]);
}

#[test]
fn rejected_tries_aren_t_counted_and_fewer_than_half_counted_say_nothing() {
    let pair = (0..=1_000_u32, 0..=1_000_u32).into_domain();
    // Drawn afresh, the first is under 4 about one try in three, so too few tries are counted to
    // name it, though each that counts fails.
    let check = |(first, _): (u32, u32)| -> () {
        assume(first < 4);
        panic!("always");
    };
    assert_eq!(free_of(&pair, check, ((0, 0), "0/1000 0/1000"), 20), [1]);
    // Under 501 about two tries in three: enough to name it.
    let check = |(first, _): (u32, u32)| -> () {
        assume(first < 501);
        panic!("always");
    };
    assert_eq!(free_of(&pair, check, ((0, 0), "0/1000 0/1000"), 20), [0, 1]);
}

#[test]
fn a_draw_that_fails_or_is_rejected_as_it_s_drawn_is_judged_too() {
    // Drawn afresh, a big number fails as it's drawn: another bug, so the draw mattered.
    let digits = domain(|source| {
        let digit = source.draw(0..=255_u8);
        assert!(digit < 10, "not a digit");
        digit
    });
    let pair = (digits, 0..=9_u8).into_domain();
    let check = |_: (u8, u8)| -> () { panic!("always") };
    assert_eq!(free_of(&pair, check, ((0, 0), "0/255 0/9"), 20), [1]);
    // A filter that rejects most of what it draws is a try not counted.
    let rare = integers::<u64>().filter(|n| *n == 7);
    let pair = (rare, 0..=9_u8).into_domain();
    let check = |_: (u64, u8)| -> () { panic!("always") };
    assert_eq!(
        free_of(&pair, check, ((7, 0), "7/18446744073709551615 0/9"), 20),
        [1]
    );
}

#[test]
fn each_draw_has_a_stream_of_its_own_keyed_on_the_seed() {
    let first: Vec<u64> = (0..2).map(|place| stream(0x5eed, place).next()).collect();
    assert_eq!(first, [0x8f6a_70ad_f435_7987, 0x3e25_0e35_b7e4_12c7]);
    assert_ne!(stream(0x5eef, 0).next(), first[0]);
}

#[test]
fn only_as_many_redraws_as_asked_are_made() {
    // The shrunk input's run is the first call, the first draw's simplest value and its one redraw
    // the second and third (decision 197); a fourth call would pass.
    let mut calls = 0;
    let check = |_: (u8, u8)| {
        calls += 1;
        assert!(calls > 3, "early");
    };
    let pair = (0..=9_u8, 0..=9_u8).into_domain();
    assert_eq!(free_of(&pair, check, ((0, 0), "0/9 0/9"), 1), [0]);
}

#[test]
fn a_reference_or_a_box_is_as_many_draws_as_its_domain() {
    let pair = (0..=9_u8, 0..=9_u8).into_domain();
    assert_eq!(Domain::<(u8, u8)>::draws(&&pair), 2);
    let boxed = Box::new(pair);
    assert_eq!(Domain::<(u8, u8)>::draws(&boxed), 2);
}

#[test]
fn draws_are_named_by_name_else_by_place_or_as_the_value() {
    assert_eq!(named(&[0, 2], &[], 3), ["value 1 of 3", "value 3 of 3"]);
    assert_eq!(named(&[0], &[], 1), ["the value"]);
    assert_eq!(named(&[], &[], 2), Vec::<String>::new());
    let names = [Some("cents".to_string()), None, Some("flags".to_string())];
    assert_eq!(
        named(&[0, 1, 2], &names, 3),
        ["cents", "value 2 of 3", "flags"]
    );
    assert_eq!(named(&[11], &[], 1_200), ["value 12 of 1200"]);
    assert_eq!(named(&[0], &[None], 1), ["the value"]);
    assert_eq!(named(&[0], &names[..1], 1), ["cents"]);
}

#[test]
fn the_line_names_the_first_draw_with_no_name() {
    let line = |place: &str| place.to_string();
    let cents = Some("cents".to_string());
    let flags = Some("flags".to_string());
    assert_eq!(unnamed(&[], &[], 2), Some(line("value 1 of 2")));
    assert_eq!(
        unnamed(&[], &[cents.clone(), None, None], 3),
        Some(line("value 2 of 3"))
    );
    assert_eq!(
        unnamed(&[], std::slice::from_ref(&cents), 3),
        Some(line("value 2 of 3"))
    );
    assert_eq!(
        unnamed(&[], &[cents.clone(), flags.clone(), None], 3),
        Some(line("value 3 of 3"))
    );
    assert_eq!(unnamed(&[], &[cents.clone(), flags], 2), None);
    assert_eq!(unnamed(&[], &[], 1), None);
    assert_eq!(unnamed(&[], &[None], 1), None);
    assert_eq!(unnamed(&[], &[], 0), None);
}

#[test]
fn the_line_names_the_first_bare_draw_fails_for_any_names_else_the_first() {
    let line = |place: &str| place.to_string();
    let cents = Some("cents".to_string());
    let names = [cents.clone(), None, None];
    assert_eq!(unnamed(&[2], &names, 3), Some(line("value 3 of 3")));
    assert_eq!(unnamed(&[0, 2], &names, 3), Some(line("value 3 of 3")));
    assert_eq!(unnamed(&[2, 1], &names, 3), Some(line("value 2 of 3")));
    assert_eq!(unnamed(&[0], &names, 3), Some(line("value 2 of 3")));
    assert_eq!(unnamed(&[1, 2], &[], 3), Some(line("value 2 of 3")));
    assert_eq!(unnamed(&[7], &[], 3), Some(line("value 1 of 3")));
    assert_eq!(unnamed(&[3], &[], 3), Some(line("value 1 of 3")));
    assert_eq!(unnamed(&[0], &[cents.clone(), cents], 2), None);
}

#[test]
fn the_line_says_to_put_the_attribute_unless_it_read_each_draw() {
    let cents = Some("cents".to_string());
    let names = [cents, None, None];
    let (fails_for_any, line) = said(&[1, 2], &names, 3, false);
    assert_eq!(fails_for_any, ["value 2 of 3", "value 3 of 3"]);
    assert_eq!(
        line.as_deref(),
        Some(
            "value 2 of 3 has no name: put #[proptastic::property] beside #[test] to name each by \
             the check's parameters, or name its domain with .named(\"…\")"
        )
    );
    let (_, line) = said(&[2], &names, 3, true);
    assert_eq!(
        line.as_deref(),
        Some(
            "value 3 of 3 has no name: name it in the check's parameters, or name its domain with \
             .named(\"…\")"
        )
    );
    assert_eq!(said(&[], &names[..1], 1, true).1, None);
}
