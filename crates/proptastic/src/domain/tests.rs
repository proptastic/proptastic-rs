use super::*;
use crate::domains::{replayed, sampled};
use crate::{booleans, integers, one_of, weighted};

/// A digit, one choice up to 9.
struct Digit;

impl Domain<u64> for Digit {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(9)
    }
}

#[test]
fn a_tuple_draws_each_part_in_order() {
    assert_eq!(replayed((Digit,), "3").0, (3,));
    assert_eq!(replayed((Digit, Digit), "1 2").0, (1, 2));
    let six = (Digit, Digit, Digit, Digit, Digit, Digit);
    assert_eq!(replayed(six, "1 2 3 4 5 6").0, (1, 2, 3, 4, 5, 6));
}

#[test]
fn a_domain_draws_by_reference_and_boxed() {
    let boxed: Box<dyn Domain<u64>> = Box::new(Digit);
    assert_eq!(replayed((&Digit, boxed), "7 8").0, (7, 8));
}

#[test]
fn a_tuple_takes_ranges_beside_domains() {
    let (value, text) = replayed((1..=6_u8, Digit, booleans()), "2/5 4/9 1/1");
    assert_eq!(value, (3, 4, true));
    assert_eq!(text, "2/5 4/9 1/1");
}

#[test]
fn an_inclusive_range_is_integers_between_its_ends() {
    assert_eq!(replayed(1..=6_u8, "5/5"), (6, "5/5".into()));
    assert_eq!(replayed(-2..=2_i32, "4/4"), (-2, "4/4".into()));
}

#[test]
fn a_half_open_range_leaves_out_its_end() {
    assert_eq!(replayed(0..10_u32, "9/9"), (9, "9/9".into()));
    assert_eq!(replayed(..10_i64, "9/18446744073709551615").0, 5);
    assert_eq!(replayed(..=-1_i8, "0/127"), (-1, "0/127".into()));
}

#[test]
fn an_open_range_runs_to_the_type_s_end() {
    assert_eq!(replayed(250_u8.., "5/5"), (255, "5/5".into()));
    assert_eq!(
        replayed(-1_i16.., "32768/32768"),
        (32767, "32768/32768".into())
    );
}

#[test]
fn a_range_of_floats_is_doubles_between_its_ends() {
    let (value, _) = replayed(1.0..=2.0_f64, "0/2 1/1");
    assert_eq!(value, 2.0);
    let (value, _) = replayed(0.0..1.0_f32, "0/1 0/0 15/15");
    assert_eq!(value, 0.9375);
    let below: Vec<f64> = sampled(..0.5_f64, 3, 500);
    assert!(below.iter().all(|x| *x < 0.5 && x.is_finite()), "{below:?}");
    let above: Vec<f32> = sampled(0.5_f32.., 3, 500);
    assert!(
        above.iter().all(|x| *x >= 0.5 && x.is_finite()),
        "{above:?}"
    );
    let most: Vec<f64> = sampled(..=0.5_f64, 4, 500);
    assert!(most.iter().all(|x| *x <= 0.5), "{most:?}");
}

#[test]
fn a_weight_reaches_through_a_reference_and_a_box() {
    let heavy = weighted(3, integers::<u8>());
    assert_eq!(Domain::weight(&&heavy), 3);
    let boxed: Box<dyn Domain<u8>> = Box::new(heavy);
    assert_eq!(boxed.weight(), 3);
    assert_eq!(Digit.weight(), 1);
    // A weighed part's share holds by reference too: the pick's bound is the weights' total.
    let (_, text) = replayed(one_of((&boxed, integers::<u8>())), "3/3 0/255");
    assert_eq!(text, "3/3 0/255");
}

#[test]
fn a_reference_or_a_box_says_its_domain_s_plain_choices() {
    let digits = crate::integers::<u8>().at_most(9);
    assert_eq!(Domain::plain_choices(&&digits, &4), Some(vec![4]));
    let boxed: Box<dyn Domain<u8>> = Box::new(digits);
    assert_eq!(boxed.plain_choices(&4), Some(vec![4]));
}

#[test]
fn a_tuple_of_domains_is_several_draws_through_a_reference_and_a_box() {
    let pair = (Digit, Digit).into_domain();
    assert!(pair.several());
    assert!(Domain::several(&&pair));
    let boxed: Box<dyn Domain<(u64, u64)>> = Box::new(pair);
    assert!(boxed.several());
    assert!(!Digit.several());
    assert!(!Domain::several(&&Digit));
    let one: Box<dyn Domain<u64>> = Box::new(Digit);
    assert!(!one.several());
}
