use std::panic::catch_unwind;

use super::*;
use crate::domains::{replayed, sampled};

/// The panic's message when `make` panics.
fn refused<T>(make: impl FnOnce() -> T + std::panic::UnwindSafe) -> String {
    let payload = catch_unwind(make).err().unwrap();
    payload.downcast_ref::<String>().unwrap().clone()
}

#[test]
fn integers_draw_minus_one_and_the_least_as_the_contract_says() {
    let pair = (integers::<i32>(), integers::<i32>());
    let text = "2/4294967295 4294967295/4294967295";
    assert_eq!(replayed(pair, text), ((-1, i32::MIN), text.into()));
}

#[test]
fn choice_zero_is_zero_then_out_the_positive_first() {
    let drawn: Vec<i32> = (0..5)
        .map(|index| replayed(integers::<i32>(), &format!("{index}/4294967295")).0)
        .collect();
    assert_eq!(drawn, [0, 1, -1, 2, -2]);
    assert_eq!(replayed(integers::<i32>(), "4294967293").0, i32::MAX);
    assert_eq!(replayed(integers::<i32>(), "4294967294").0, -i32::MAX);
}

#[test]
fn every_width_draws_its_ends_from_its_last_choices() {
    assert_eq!(
        replayed(integers::<i8>(), "253/255"),
        (127, "253/255".into())
    );
    assert_eq!(replayed(integers::<i8>(), "255/255").0, -128);
    assert_eq!(replayed(integers::<i16>(), "65535/65535").0, i16::MIN);
    assert_eq!(
        replayed(integers::<i64>(), "18446744073709551613").0,
        i64::MAX
    );
    assert_eq!(
        replayed(integers::<i64>(), "18446744073709551615").0,
        i64::MIN
    );
    assert_eq!(replayed(integers::<isize>(), "4").0, -2);
    assert_eq!(
        replayed(integers::<u8>(), "255/255"),
        (255, "255/255".into())
    );
    assert_eq!(replayed(integers::<u16>(), "7/65535").0, 7);
    assert_eq!(
        replayed(integers::<u32>(), "4294967295/4294967295").0,
        u32::MAX
    );
    assert_eq!(
        replayed(integers::<u64>(), "18446744073709551615").0,
        u64::MAX
    );
    assert_eq!(replayed(integers::<usize>(), "9").0, 9);
}

#[test]
fn a_platform_width_is_drawn_through_64_bits() {
    let (_, text) = replayed(integers::<isize>(), "0");
    let (_, unsigned) = replayed(integers::<usize>(), "0");
    let bound = (usize::MAX as u64).to_string();
    assert_eq!(text, format!("0/{bound}"));
    assert_eq!(unsigned, format!("0/{bound}"));
}

#[test]
fn a_128_bit_integer_takes_two_choices_the_most_significant_first() {
    let max = u64::MAX;
    assert_eq!(
        replayed(integers::<i128>(), "0 2"),
        (-1, format!("0/{max} 2/{max}"))
    );
    assert_eq!(
        replayed(integers::<i128>(), &format!("{max} {max}")).0,
        i128::MIN
    );
    assert_eq!(replayed(integers::<u128>(), "1 0").0, 1_u128 << 64);
    assert_eq!(replayed(integers::<u128>(), "0 0").0, 0);
}

#[test]
fn a_narrow_128_bit_range_takes_one_choice() {
    let small = integers::<i128>().at_least(-3).at_most(3);
    assert_eq!(replayed(small, "6"), (-3, "6/6".into()));
}

#[test]
fn bounds_narrow_the_range_each_word_replacing_its_side() {
    let digits = integers::<i32>().at_least(0).at_most(9);
    assert_eq!(replayed(digits.clone(), "9"), (9, "9/9".into()));
    assert_eq!(replayed(digits.at_least(5), "0").0, 5);
    let exclusive = integers::<i32>().greater_than(0).less_than(10);
    assert_eq!(replayed(exclusive.clone(), "0"), (1, "0/8".into()));
    assert_eq!(replayed(exclusive, "8").0, 9);
    let negative = integers::<i64>().at_most(-10);
    assert_eq!(replayed(negative, "0").0, -10);
}

#[test]
fn bounds_at_the_type_s_ends_leave_one_value() {
    assert_eq!(replayed(integers::<u8>().greater_than(254), "0").0, 255);
    assert_eq!(replayed(integers::<i8>().less_than(-127), "0").0, -128);
}

#[test]
fn an_empty_range_is_refused_in_the_person_s_words() {
    let message = refused(|| integers::<i32>().at_least(10).at_most(1));
    assert_eq!(
        message,
        "proptastic: integers::<i32>().at_least(10).at_most(1) has no values, because 10 is \
         above 1.\nSwap the bounds, or drop one:\n  integers::<i32>().at_least(1).at_most(10)"
    );
    let message = refused(|| integers::<u8>().greater_than(5).less_than(6));
    assert!(message.starts_with("proptastic: integers::<u8>().greater_than(5).less_than(6) has no values, because 6 is above 5."), "{message}");
    let message = refused(|| integers::<i8>().at_least(0).at_most(-1));
    assert!(message.contains("because 0 is above -1"), "{message}");
}

#[test]
fn a_bound_past_the_type_s_end_is_refused() {
    assert_eq!(
        refused(|| integers::<i8>().greater_than(127)),
        "proptastic: integers::<i8>().greater_than(127) has no values, because no i8 is greater \
         than 127."
    );
    assert_eq!(
        refused(|| integers::<u16>().at_most(9).less_than(0)),
        "proptastic: integers::<u16>().at_most(9).less_than(0) has no values, because no u16 is \
         less than 0."
    );
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "an empty range is what's refused"
)]
fn an_empty_range_literal_is_refused_as_written() {
    let drawn = |range| refused(|| crate::Source::random(1).draw(range));
    assert_eq!(
        refused(|| crate::Source::random(1).draw(10..=1_i32)),
        "proptastic: 10..=1 has no values, because 10 is above 1.\nSwap the bounds, or drop \
         one:\n  1..=10"
    );
    assert_eq!(
        drawn(10..1_i32),
        "proptastic: 10..1 has no values, because 10 is above 1.\nSwap the bounds, or drop \
         one:\n  1..10"
    );
    assert_eq!(
        drawn(3..3_i32),
        "proptastic: 3..3 has no values, because it stops before 3, where it starts.\nTake its \
         end in:\n  3..=3"
    );
    assert_eq!(
        refused(|| crate::Source::random(1).draw(..0_u8)),
        "proptastic: ..0 has no values, because no u8 is below 0.\nTake its end in:\n  ..=0"
    );
}

#[test]
fn a_range_open_at_one_end_always_has_values() {
    let mut source = crate::Source::random(1);
    assert_eq!(source.draw(i8::MAX..), i8::MAX);
    assert_eq!(source.draw(..=u8::MIN), 0);
    assert_eq!(source.draw(..1_u8), 0);
}

#[test]
fn at_random_values_stay_in_range_and_reach_both_ends() {
    let drawn = sampled(integers::<i32>().at_least(-50).at_most(1000), 7, 2000);
    assert!(drawn.iter().all(|n| (-50..=1000).contains(n)));
    assert!(drawn.contains(&-50) && drawn.contains(&1000));
    assert!(drawn.contains(&0));
    let wide = sampled(integers::<i128>(), 1, 2000);
    assert!(wide.contains(&i128::MIN) && wide.contains(&i128::MAX));
    let unsigned = sampled(integers::<u128>(), 2, 2000);
    assert!(unsigned.contains(&u128::MAX) && unsigned.contains(&0));
}

#[test]
fn at_random_a_wide_index_reaches_past_64_bits() {
    let wide = sampled(integers::<u128>(), 3, 600);
    let past = wide.iter().filter(|n| **n > u128::from(u64::MAX)).count();
    assert!(past > 100, "{past}");
    let lean = wide.iter().filter(|n| **n <= 255).count();
    assert!(lean > 150, "{lean}");
}

#[test]
fn a_wide_choice_past_its_bound_s_first_limb_is_bounded_by_any() {
    let range = integers::<u128>().at_most((1 << 64) + 5);
    let max = u64::MAX;
    assert_eq!(replayed(range.clone(), "0 7"), (7, format!("0/1 7/{max}")));
    assert_eq!(replayed(range, "1 7"), ((1 << 64) + 5, "1/1 5/5".into()));
}

#[test]
fn at_random_a_wide_index_stays_within_its_bound() {
    let bound = (1_u128 << 127) + 1;
    let drawn = sampled(integers::<u128>().at_most(bound), 4, 3000);
    assert!(drawn.iter().all(|n| *n <= bound));
    let high = drawn.iter().filter(|n| **n > u128::from(u64::MAX)).count();
    assert!(high > 500, "{high}");
    // The bound one try in 16, and no more: a draw past it is drawn again, never cut to it.
    let at_bound = drawn.iter().filter(|n| **n == bound).count();
    assert!((120..280).contains(&at_bound), "{at_bound}");
}

#[test]
fn an_integer_s_plain_choices_draw_it() {
    let digits = integers::<i8>().at_least(-5).at_most(3);
    assert_eq!(digits.plain_choices(&-5), Some(vec![8]));
    assert_eq!(digits.plain_choices(&2), Some(vec![3]));
    assert_eq!(digits.plain_choices(&4), None);
    assert_eq!(integers::<i128>().plain_choices(&0), Some(vec![0, 0]));
}

/// The widths a domain draws, in the contract's order: each in range that isn't an end and wasn't
/// left out (decision 149).
fn widths<T: Integer>(domain: &Integers<T>) -> Vec<T> {
    domain
        .whole
        .widths()
        .into_iter()
        .map(|index| replayed(domain, &index_text(index)).0)
        .collect()
}

/// The choices that draw `index`, one 64-bit choice or two.
fn index_text(index: u128) -> String {
    if index >> 64 == 0 {
        index.to_string()
    } else {
        format!("{} {}", index >> 64, index as u64)
    }
}

/// Decision 149: `integers::<i32>()` the first twelve, `i64` all of them, `u8` 127 and 128, and a
/// bound or `.excluding` only those it leaves in.
#[test]
fn a_domain_s_widths_are_those_in_its_range_that_aren_t_its_ends() {
    assert_eq!(
        widths(&integers::<i32>()),
        [
            127, 128, -128, -129, 255, 256, 32_767, 32_768, -32_768, -32_769, 65_535, 65_536
        ]
    );
    assert_eq!(widths(&integers::<i64>()).len(), 24);
    assert_eq!(
        widths(&integers::<i64>())[18..],
        [
            9_007_199_254_740_991,
            -9_007_199_254_740_991,
            9_007_199_254_740_992,
            -9_007_199_254_740_992,
            9_007_199_254_740_993,
            -9_007_199_254_740_993
        ]
    );
    assert_eq!(widths(&integers::<u8>()), [127, 128]);
    assert_eq!(widths(&integers::<i8>()), Vec::<i8>::new());
    assert_eq!(
        widths(&integers::<u16>()),
        [127, 128, 255, 256, 32_767, 32_768]
    );
    assert_eq!(
        widths(&integers::<i32>().at_least(0).at_most(256)),
        [127, 128, 255]
    );
    assert_eq!(
        widths(
            &integers::<i32>()
                .at_least(0)
                .at_most(300)
                .excluding([128, 255])
        ),
        [127, 256]
    );
    assert_eq!(widths(&integers::<u128>()).len(), 15);
    assert_eq!(widths(&integers::<u8>().without_widths()), Vec::<u8>::new());
}

/// A bound after `.excluding(…)` keeps the widths it left out left out (decisions 92 and 149).
#[test]
fn a_bound_after_excluding_draws_no_width_it_left_out() {
    let domain = integers::<i32>()
        .excluding([128, 255])
        .at_least(0)
        .at_most(300);
    assert_eq!(widths(&domain), [127, 256]);
}

/// A width is only where the random draw lands: one try in 16, each as likely, and the near end
/// keeps its own one in 16.
#[test]
fn at_random_a_width_comes_up_one_try_in_16_and_the_near_end_keeps_its_share() {
    let drawn = sampled(integers::<i32>(), 0x5eed, 32_000);
    let count = |wanted: i32| drawn.iter().filter(|&&value| value == wanted).count();
    // One in 16 for the twelve, about 167 each, and 65,536 nothing else draws.
    assert!((110..230).contains(&count(65_536)), "{}", count(65_536));
    assert!(
        (1_800..2_200).contains(&count(i32::MAX)),
        "{}",
        count(i32::MAX)
    );
    let plain = sampled(integers::<i32>().without_widths(), 0x5eed, 2_000);
    assert!(!plain.contains(&65_536));
}

/// A width is the plain choice its number always takes, so it replays and shrinks as any.
#[test]
fn a_width_is_the_plain_choice_its_number_takes() {
    let i32s = integers::<i32>();
    assert_eq!(i32s.plain_choices(&128), Some(vec![255]));
    assert_eq!(replayed(&i32s, "255"), (128, "255/4294967295".into()));
}

/// The near end is no width either way round: below the origin where the range reaches further
/// above, above it where the range reaches further below.
#[test]
fn the_near_end_is_never_a_width_on_either_side() {
    assert_eq!(
        widths(&integers::<i32>().at_least(-128).at_most(300)),
        [127, 128, 255, 256]
    );
    assert_eq!(
        widths(&integers::<i32>().at_least(-300).at_most(128)),
        [127, -128, -129]
    );
}
