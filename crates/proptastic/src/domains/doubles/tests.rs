use std::panic::catch_unwind;

use super::*;
use crate::domains::{replayed, sampled};

/// Any 64-bit choice's bound.
const ANY: &str = "18446744073709551615";

fn refused<T>(make: impl FnOnce() -> T + std::panic::UnwindSafe) -> String {
    let payload = catch_unwind(make).err().unwrap();
    payload.downcast_ref::<String>().unwrap().clone()
}

#[test]
fn zero_is_a_whole_number_s_first_choices() {
    let (value, text) = replayed(doubles::<f64>(), "");
    assert_eq!(value.to_bits(), 0.0_f64.to_bits());
    assert_eq!(text, format!("0/2 0/{ANY} 0/1"));
    assert_eq!(replayed(doubles::<f64>(), "0 2").0, -1.0);
}

#[test]
fn the_second_kind_adds_sixteenths_away_from_zero() {
    assert_eq!(
        replayed(doubles::<f64>(), "1 1 3"),
        (1.1875, format!("1/2 1/{ANY} 3/15 0/1"))
    );
    assert_eq!(replayed(doubles::<f64>(), "1 2 3").0, -1.1875);
    assert_eq!(replayed(doubles::<f64>(), "1 0 3").0, 0.1875);
}

#[test]
fn the_third_kind_is_anything_in_range_by_its_fraction() {
    let unit = UNIT.to_string();
    let (least, text) = replayed(doubles::<f64>(), "2 0");
    assert_eq!(least, -f64::MAX);
    assert_eq!(text, format!("2/2 0/{unit} 0/1"));
    assert_eq!(replayed(doubles::<f64>(), &format!("2 {unit}")).0, f64::MAX);
    let half = (UNIT / 2).to_string();
    assert_eq!(
        replayed(
            doubles::<f64>().at_least(1.0).at_most(3.0),
            &format!("2 {half}")
        )
        .0,
        2.0
    );
}

#[test]
fn unbounded_a_flag_after_the_number_draws_a_special() {
    let special = |index: u64| replayed(doubles::<f64>(), &format!("0 0 1 {index}"));
    assert!(special(0).0.is_nan());
    assert_eq!(special(0).1, format!("0/2 0/{ANY} 1/1 0/4"));
    assert_eq!(special(1).0, f64::INFINITY);
    assert_eq!(special(2).0, f64::NEG_INFINITY);
    assert_eq!(special(3).0.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(special(4).0, f64::from_bits(1));
    assert_eq!(replayed(doubles::<f32>(), "0 0 1 4").0, f32::from_bits(1));
}

#[test]
fn finite_and_bounded_numbers_draw_no_special() {
    assert_eq!(
        replayed(doubles::<f64>().finite(), "0 5 1").1,
        format!("0/2 5/{ANY}")
    );
    let bounded = doubles::<f64>().at_least(-10.0);
    assert_eq!(replayed(bounded, "0 5 1").1, "0/2 5/9223372036854775817");
}

#[test]
fn a_range_of_one_whole_number_draws_it_with_sixteenths() {
    let around_one = doubles::<f64>().at_least(0.5).at_most(1.5);
    assert_eq!(
        replayed(around_one.clone(), "0 0 8"),
        (1.5, "0/1 0/0 8/15".into())
    );
    assert_eq!(replayed(around_one.clone(), "0 0 2").0, 1.125);
    assert_eq!(replayed(around_one.clone(), "1 0").0, 0.5);
    // Past the range, it draws by its fraction instead.
    let half = (UNIT / 2).to_string();
    let (value, text) = replayed(around_one, &format!("0 0 12 {half}"));
    assert_eq!(value, 1.0);
    assert_eq!(text, format!("0/1 0/0 12/15 {half}/{UNIT}"));
}

#[test]
fn a_range_with_no_whole_number_draws_by_its_fraction_alone() {
    let (value, text) = replayed(doubles::<f64>().at_least(0.25).at_most(0.75), "0");
    assert_eq!(value, 0.25);
    assert_eq!(text, format!("0/{UNIT}"));
}

#[test]
fn a_whole_number_past_the_range_draws_by_its_fraction() {
    let short = doubles::<f64>().at_least(-0.5).at_most(2.5);
    let (value, _) = replayed(short, &format!("1 3 15 {UNIT}"));
    assert_eq!(value, 2.5);
}

#[test]
fn f32_draws_by_the_same_laws_in_its_own_range() {
    assert_eq!(
        replayed(doubles::<f32>(), "1 1 3"),
        (1.1875, format!("1/2 1/{ANY} 3/15 0/1"))
    );
    assert_eq!(replayed(doubles::<f32>(), &format!("2 {UNIT}")).0, f32::MAX);
}

#[test]
fn floats_draws_the_choices_and_values_doubles_of_f32_does() {
    for seed in 0..64 {
        let mut by_floats = crate::Source::random(seed);
        let mut by_doubles = crate::Source::random(seed);
        let floats: Vec<u32> = (0..32)
            .map(|_| by_floats.draw(floats()).to_bits())
            .collect();
        let doubles: Vec<u32> = (0..32)
            .map(|_| by_doubles.draw(doubles::<f32>()).to_bits())
            .collect();
        assert_eq!(floats, doubles, "seed {seed}");
        assert_eq!(by_floats.choices(), by_doubles.choices(), "seed {seed}");
    }
    assert_eq!(
        replayed(floats(), "1 1 3"),
        replayed(doubles::<f32>(), "1 1 3")
    );
}

#[test]
fn exclusive_bounds_are_the_next_number_in() {
    let above = doubles::<f64>().greater_than(0.0);
    assert_eq!(replayed(above.clone(), "2 0").0, f64::from_bits(1));
    assert_eq!(replayed(above, "0").0, 1.0);
    let below = doubles::<f64>().less_than(0.0).at_least(-1.0);
    assert_eq!(replayed(below, &format!("2 {UNIT}")).0, -f64::from_bits(1));
    let near_one = doubles::<f64>().greater_than(-1.0).less_than(1.0);
    let half = UNIT.to_string();
    assert_eq!(
        replayed(near_one.clone(), &format!("2 {half}")).0,
        1.0 - f64::EPSILON / 2.0
    );
    assert_eq!(replayed(near_one, "2 0").0, -1.0 + f64::EPSILON / 2.0);
    let float = doubles::<f32>().greater_than(1.0).at_most(2.0);
    assert_eq!(replayed(float, "2 0").0, 1.0 + f32::EPSILON);
    let negative = doubles::<f32>().greater_than(-2.0).at_most(-1.5);
    assert_eq!(replayed(negative, "2 0").0, -2.0 + f32::EPSILON);
}

#[test]
fn an_empty_range_is_refused_in_the_person_s_words() {
    assert_eq!(
        refused(|| doubles::<f64>().at_least(2.0).at_most(1.0)),
        "proptastic: doubles::<f64>().at_least(2.0).at_most(1.0) has no values, because 2.0 is \
         above 1.0.\nSwap the bounds, or drop one:\n  doubles::<f64>().at_least(1.0).at_most(2.0)"
    );
    let finite = refused(|| doubles::<f32>().finite().at_least(f32::NAN));
    assert!(finite.starts_with("proptastic: doubles::<f32>().finite().at_least(NaN) has no values, because NaN is above 3.4028235e38."), "{finite}");
    let nan = refused(|| doubles::<f64>().at_most(f64::NAN));
    assert!(
        nan.contains("because -1.7976931348623157e308 is above NaN"),
        "{nan}"
    );
    let point = refused(|| doubles::<f64>().greater_than(1.0).less_than(1.0));
    assert!(point.contains("has no values"), "{point}");
}

#[test]
fn an_empty_range_literal_is_refused_as_written() {
    let drawn = |range| refused(|| crate::Source::random(1).draw(range));
    assert_eq!(
        drawn(2.0..=1.0_f64),
        "proptastic: 2.0..=1.0 has no values, because 2.0 is above 1.0.\nSwap the bounds, or \
         drop one:\n  1.0..=2.0"
    );
    assert_eq!(
        refused(|| crate::Source::random(1).draw(1.5..1.5_f32)),
        "proptastic: 1.5..1.5 has no values, because it stops before 1.5, where it starts.\nTake \
         its end in:\n  1.5..=1.5"
    );
    assert_eq!(
        refused(|| crate::Source::random(1).draw(..f64::MIN)),
        "proptastic: ..-1.7976931348623157e308 has no values, because no f64 is below \
         -1.7976931348623157e308.\nTake its end in:\n  ..=-1.7976931348623157e308"
    );
    assert_eq!(
        refused(|| crate::Source::random(1).draw(f64::INFINITY..)),
        "proptastic: inf.. has no values, because no f64 is between its bounds."
    );
    assert_eq!(
        refused(|| crate::Source::random(1).draw(..=f64::NAN)),
        "proptastic: ..=NaN has no values, because no f64 is between its bounds."
    );
    assert_eq!(
        refused(|| crate::Source::random(1).draw(f64::NAN..1.0)),
        "proptastic: NaN..1.0 has no values, because no f64 is between its bounds."
    );
}

#[test]
fn at_random_specials_come_up_about_one_try_in_16() {
    let drawn = sampled(doubles::<f64>(), 21, 4000);
    let special = |x: &&f64| x.is_nan() || x.is_infinite() || **x == f64::from_bits(1);
    let specials = drawn.iter().filter(special).count();
    assert!((150..350).contains(&specials), "{specials}");
    let finite = sampled(doubles::<f64>().finite(), 21, 2000);
    assert!(finite.iter().all(|x| x.is_finite()));
    let unit = sampled(doubles::<f32>().at_least(0.0).less_than(1.0), 22, 2000);
    assert!(unit.iter().all(|x| (0.0..1.0).contains(x)));
    // The fraction's ends come up often, one try in 8 that draws by the fraction.
    let ends = unit.iter().filter(|x| **x == 0.0).count();
    assert!(ends > 100, "{ends}");
}

#[test]
fn a_range_of_one_number_draws_it() {
    let one = doubles::<f64>().at_least(1.5).at_most(1.5);
    assert_eq!(replayed(one, &format!("{UNIT}")).0, 1.5);
}

#[test]
fn at_random_a_fraction_is_mostly_between_its_ends() {
    let inside = sampled(doubles::<f64>().at_least(0.25).at_most(0.75), 23, 2000);
    let between = inside.iter().filter(|x| **x > 0.25 && **x < 0.75).count();
    assert!(between > 1500, "{between}");
}
