use super::*;
use crate::domains::{MORE, replayed, sampled};
use crate::{at_least, at_most, booleans, integers};

#[test]
fn a_list_is_a_flag_before_each_element_then_a_zero() {
    let text = "1/1 0/4294967295 1/1 0/4294967295 0/1";
    assert_eq!(
        replayed(lists(integers::<i32>()), text),
        (vec![0, 0], text.into())
    );
    assert_eq!(
        replayed(lists(integers::<i32>()), ""),
        (vec![], "0/1".into())
    );
}

#[test]
fn a_list_s_least_elements_take_no_flag_and_its_most_ends_it() {
    let sized = lists(booleans()).of_size((at_least(2), at_most(3)));
    assert_eq!(
        replayed(sized.clone(), "1 0"),
        (vec![true, false], "1/1 0/1 0/1".into())
    );
    let (full, text) = replayed(sized, "1 1 1 1 1 1 1");
    assert_eq!(full, vec![true, true, true]);
    assert_eq!(text, "1/1 1/1 1/1 1/1");
    let exact = lists(booleans()).of_size(2);
    assert_eq!(
        replayed(exact, "1 1 1"),
        (vec![true, true], "1/1 1/1".into())
    );
    let one = lists(booleans()).non_empty();
    assert_eq!(replayed(one, ""), (vec![false], "0/1 0/1".into()));
}

#[test]
fn an_unsized_list_is_at_most_100_long_and_usually_short() {
    let (long, _) = replayed(lists(booleans()), &vec!["1"; 300].join(" "));
    assert_eq!(long.len(), 100);
    let drawn = sampled(lists(booleans()), 5, 2000);
    let mean = drawn.iter().map(Vec::len).sum::<usize>() as f64 / 2000.0;
    assert!((6.0..8.0).contains(&mean), "{mean}");
}

#[test]
fn a_set_drops_a_value_drawn_again() {
    let digits = sets(integers::<u8>().at_most(9));
    let (set, text) = replayed(digits, "1 3 1 3 1 4 0");
    assert_eq!(set, HashSet::from([3, 4]));
    assert_eq!(text, "1/1 3/9 1/1 3/9 1/1 4/9 0/1");
}

#[test]
fn a_set_draws_until_it_has_its_least() {
    let pairs = sets(integers::<u8>().at_most(9)).of_size(at_least(2));
    let (set, text) = replayed(pairs, "5 5 6 0");
    assert_eq!(set, HashSet::from([5, 6]));
    assert_eq!(text, "5/9 5/9 6/9 0/1");
    let most = sets(integers::<u8>()).of_size(at_most(1)).non_empty();
    assert_eq!(replayed(most, "7 1 8").0, HashSet::from([7]));
}

#[test]
fn a_set_that_can_t_reach_its_least_discards_the_try() {
    let bits = sets(booleans()).of_size(3);
    let outcome = crate::attempt::attempt(|| {
        let mut source = Source::random(1);
        source.draw(&bits);
    });
    assert_eq!(outcome, crate::attempt::Outcome::Discarded("sets(…)"));
}

#[test]
fn giving_up_comes_after_ten_draws_for_each_and_a_hundred_more() {
    let reached = |drawn| crate::attempt::attempt(|| give_up_past(drawn, 2, "sets(…)"));
    assert_eq!(reached(120), crate::attempt::Outcome::Passed);
    assert_eq!(reached(121), crate::attempt::Outcome::Discarded("sets(…)"));
}

#[test]
fn a_map_draws_each_key_then_its_value_and_keeps_a_key_s_first() {
    let ages = maps(integers::<u8>().at_most(9), booleans());
    let (map, text) = replayed(ages, "1 2 1 1 2 0 1 3 0 0");
    assert_eq!(map, HashMap::from([(2, true), (3, false)]));
    assert_eq!(text, "1/1 2/9 1/1 1/1 2/9 0/1 1/1 3/9 0/1 0/1");
}

#[test]
fn a_map_draws_until_it_has_its_least() {
    let one = maps(booleans(), booleans()).of_size(1..=1);
    assert_eq!(replayed(one, "1 1").0, HashMap::from([(true, true)]));
    let three = maps(booleans(), booleans()).of_size(3);
    let outcome = crate::attempt::attempt(|| {
        Source::random(2).draw(&three);
    });
    assert_eq!(outcome, crate::attempt::Outcome::Discarded("maps(…)"));
    let two = maps(booleans(), integers::<u8>()).of_size(2);
    let (map, text) = replayed(two, "0 4 0 5 1 6 1 1");
    assert_eq!(map, HashMap::from([(false, 4), (true, 6)]));
    assert_eq!(text, "0/1 4/255 0/1 5/255 1/1 6/255");
}

#[test]
fn an_optional_is_none_first_then_some() {
    assert_eq!(
        replayed(optionals(integers::<u8>()), ""),
        (None, "0/1".into())
    );
    assert_eq!(
        replayed(optionals(integers::<u8>()), "1 9"),
        (Some(9), "1/1 9/255".into())
    );
    let drawn = sampled(optionals(booleans()), 8, 4000);
    let some = drawn.iter().filter(|value| value.is_some()).count();
    assert!((2800..3200).contains(&some), "{some}");
}

#[test]
fn collections_take_ranges_for_their_elements() {
    assert_eq!(replayed(lists(1..=3_u8), "1 2 0").0, vec![3]);
    assert_eq!(replayed(sets(1..=3_u8), "1 2 0").0, HashSet::from([3]));
    assert_eq!(
        replayed(maps(0..2_u8, 5..=6_u8), "1 1 1 0").0,
        HashMap::from([(1, 6)])
    );
    assert_eq!(replayed(optionals(1..=3_u8), "1 1").0, Some(2));
}

#[test]
fn an_average_size_sets_each_collection_s_chance_of_one_more() {
    assert_eq!(lists(booleans()).sizing.more(), MORE);
    assert_eq!(lists(booleans()).average_size(3.0).sizing.more(), 0.75);
    let past_the_least = sets(integers::<u8>())
        .of_size(at_least(2))
        .average_size(5.0);
    assert_eq!(past_the_least.sizing.more(), 0.75);
    let below_the_least = maps(booleans(), booleans())
        .of_size(at_least(4))
        .average_size(2.0);
    assert_eq!(below_the_least.sizing.more(), 0.0);
    assert_eq!(
        lists(booleans())
            .non_empty()
            .average_size(1.0)
            .sizing
            .more(),
        0.0
    );
    let kept = lists(booleans())
        .average_size(9.0)
        .of_size(at_most(50))
        .non_empty();
    assert_eq!(kept.sizing.average, Some(9.0));
}

#[test]
fn an_average_size_is_the_mean_within_the_bounds() {
    let averaged = lists(booleans()).average_size(20.0).of_size(..=1000);
    let drawn = sampled(averaged, 7, 2000);
    let mean = drawn.iter().map(Vec::len).sum::<usize>() as f64 / 2000.0;
    assert!((18.0..22.0).contains(&mean), "{mean}");
    let empty = sampled(lists(booleans()).average_size(0.0), 3, 50);
    assert!(empty.iter().all(Vec::is_empty), "{empty:?}");
}

#[test]
fn an_average_size_must_be_a_size() {
    for n in [-1.0, f64::NAN, f64::INFINITY] {
        let refused = std::panic::catch_unwind(|| lists(booleans()).average_size(n));
        let panic = refused.err().unwrap();
        assert_eq!(
            panic.downcast_ref::<String>().unwrap(),
            &format!("proptastic: average_size() needs a size of 0 or more, not {n}.")
        );
    }
    assert_eq!(lists(booleans()).average_size(0.0).sizing.more(), 0.0);
}
