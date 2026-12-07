use super::*;
use crate::handles::handle;
use crate::{handles, integers};

/// What `argument` draws from `seed`, and how many choices it drew.
fn drawn<S, M, X: Argument<S, M>>(argument: &X, seed: u64) -> (X::Drawn, usize) {
    let mut source = Source::random(seed);
    let drawn = argument.drawn(&mut source, None);
    (drawn, source.choices().len())
}

#[test]
fn a_domain_draws_as_itself_and_is_taken_as_drawn() {
    let domain = integers::<u8>().at_most(9);
    for seed in 0..10 {
        let (value, _) = drawn::<(), _, _>(&domain, seed);
        assert_eq!(
            value,
            Source::random(seed).draw(integers::<u8>().at_most(9))
        );
        let resolved =
            <crate::domains::Integers<u8> as Argument<(), _>>::resolved(value, &Pool::default());
        assert_eq!(resolved, Some(value));
    }
    assert!(!Argument::<(), _>::as_it_goes(&domain));
}

#[test]
fn each_range_draws_as_the_domain_it_becomes() {
    for seed in 0..10 {
        let same = |argument: &dyn Fn(&mut Source) -> i64, domain: Integers| {
            let mut one = Source::random(seed);
            assert_eq!(argument(&mut one), Source::random(seed).draw(domain));
        };
        same(
            &|s| (1..=5_i64).drawn(s, None::<&Drawing<'_, ()>>),
            integers().at_least(1).at_most(5),
        );
        same(
            &|s| (1..5_i64).drawn(s, None::<&Drawing<'_, ()>>),
            integers().at_least(1).less_than(5),
        );
        same(
            &|s| (1_i64..).drawn(s, None::<&Drawing<'_, ()>>),
            integers().at_least(1),
        );
        same(
            &|s| (..5_i64).drawn(s, None::<&Drawing<'_, ()>>),
            integers().less_than(5),
        );
        same(
            &|s| (..=5_i64).drawn(s, None::<&Drawing<'_, ()>>),
            integers().at_most(5),
        );
    }
    let resolved = <std::ops::Range<i64> as Argument<(), _>>::resolved(3, &Pool::default());
    assert_eq!(resolved, Some(3));
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "an empty range is what's refused"
)]
fn a_backward_range_is_refused_as_written() {
    let refused = std::panic::catch_unwind(|| {
        (10..=1_i64).drawn(&mut Source::random(1), None::<&Drawing<'_, ()>>)
    })
    .unwrap_err();
    assert_eq!(
        refused.downcast_ref::<String>().unwrap(),
        "proptastic: 10..=1 has no values, because 10 is above 1.\nSwap the bounds, or drop \
         one:\n  1..=10"
    );
}

/// The domain of `i64`s.
type Integers = crate::domains::Integers<i64>;

#[test]
fn handles_draw_one_of_the_live_ones_the_first_the_simplest() {
    let pool = Pool::default();
    let accounts = handles::<u8>("account");
    pool.taking(|| {
        for value in [1, 2, 3] {
            accounts.keep(value);
        }
        accounts.drop(&2);
    });
    let drawing = Drawing {
        state: &(),
        pool: &pool,
    };
    let mut picked = std::collections::HashSet::new();
    for seed in 0..40 {
        let mut source = Source::random(seed);
        let kept = accounts.drawn(&mut source, Some(&drawing));
        assert_eq!(source.choices().choices()[0].bound, 1);
        picked.insert(kept);
    }
    let live: std::collections::HashSet<Kept> = [handle("account", 1), handle("account", 3)].into();
    assert_eq!(picked, live);
    let mut first = Source::replay(&crate::Choices::from(vec![crate::Choice {
        value: 0,
        bound: 1,
    }]));
    assert_eq!(
        accounts.drawn(&mut first, Some(&drawing)),
        handle("account", 1)
    );
    assert!(Argument::<(), _>::as_it_goes(&accounts));
}

#[test]
fn handles_with_none_live_draw_one_that_names_none() {
    let accounts = handles::<u8>("account");
    let (kept, choices) = drawn::<(), _, _>(&accounts, 1);
    assert_eq!((kept.clone(), choices), (handle("account", 0), 1));
    let resolved = <Handles<u8> as Argument<(), _>>::resolved(kept, &Pool::default());
    assert_eq!(resolved, None);
}

#[test]
fn an_argument_from_the_state_draws_from_the_domain_the_state_gives() {
    let below = from_state(|most: &u8| integers::<u8>().at_most(*most));
    let pool = Pool::default();
    for most in [0, 3] {
        let drawing = Drawing {
            state: &most,
            pool: &pool,
        };
        for seed in 0..20 {
            let value = below.drawn(&mut Source::random(seed), Some(&drawing));
            assert!(value <= most, "{value} > {most}");
        }
    }
    assert!(Argument::<u8, _>::as_it_goes(&below.clone()));
    let resolved = <FromState<u8, u8> as Argument<u8, _>>::resolved(2, &pool);
    assert_eq!(resolved, Some(2));
    let refused = crate::attempt::caught(|| below.drawn(&mut Source::random(1), None));
    match refused {
        Err(crate::attempt::Outcome::Failed(failure)) => assert_eq!(
            failure.message,
            "proptastic: from_state(…) draws as the run reaches its step, on its state"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tuple_draws_its_parts_as_a_tuple_of_domains_and_resolves_each() {
    let pool = Pool::default();
    let accounts = handles::<u8>("account");
    pool.taking(|| accounts.keep(5));
    let drawing = Drawing {
        state: &(),
        pool: &pool,
    };
    let pair = (accounts.clone(), integers::<u8>().at_most(9));
    let mut source = Source::random(2);
    let pair_drawn = pair.drawn(&mut source, Some(&drawing));
    assert_eq!(pair_drawn.0, handle("account", 1));
    let resolved = <(Handles<u8>, crate::domains::Integers<u8>) as Argument<(), _>>::resolved(
        pair_drawn.clone(),
        &pool,
    );
    assert_eq!(resolved, Some((5, pair_drawn.1)));
    let gone = (handle("account", 2), pair_drawn.1);
    let unresolved =
        <(Handles<u8>, crate::domains::Integers<u8>) as Argument<(), _>>::resolved(gone, &pool);
    assert_eq!(unresolved, None);
    assert!(Argument::<(), _>::as_it_goes(&pair));
    let plain = (integers::<u8>(), integers::<u8>());
    assert!(!Argument::<(), _>::as_it_goes(&plain));
    let later = (integers::<u8>(), accounts);
    assert!(Argument::<(), _>::as_it_goes(&later));
    let domains = (integers::<u8>().at_most(9), integers::<u8>().at_most(9));
    for seed in 0..10 {
        let (value, _) = drawn::<(), _, _>(&domains, seed);
        let tuple =
            Source::random(seed).draw((integers::<u8>().at_most(9), integers::<u8>().at_most(9)));
        assert_eq!(value, tuple);
    }
}

/// A purse paid amounts past `i32`'s reach, so a range drawn as `i32` couldn't hold them.
#[crate::step_builder]
trait Paying {
    fn pay(&mut self, cents: i64);
}

/// What was paid, in order.
#[derive(Debug, Default)]
struct Paid(Vec<i64>);

impl Paying for Paid {
    fn pay(&mut self, cents: i64) {
        self.0.push(cents);
    }
}

/// Whether every amount paid is from 3,000,000,000 to 3,000,000,005, past `i32::MAX`.
fn past_i32(paid: &Paid) -> bool {
    paid.0
        .iter()
        .all(|cents| (3_000_000_000..=3_000_000_005).contains(cents))
}

#[test]
fn a_step_builder_s_range_takes_its_type_from_the_step_s_parameter() {
    let paid = PayingSteps::steps(Paid::default)
        .pay(3_000_000_000..=3_000_000_005)
        .invariant("each pay is in the range", past_i32);
    crate::for_all(paid).tries(20).check();
}

#[test]
fn a_step_s_range_takes_its_type_from_its_closure_s_parameter() {
    let paid = crate::steps(Paid::default)
        .step(
            "pay",
            3_000_000_000..3_000_000_006,
            |paid: &mut Paid, cents: i64| paid.0.push(cents),
        )
        .invariant("each pay is in the range", past_i32);
    crate::for_all(paid).tries(20).check();
}

#[test]
fn a_range_nothing_types_is_i32_as_rust_s_literals_are() {
    let (narrow, _) = drawn::<(), _, _>(&(1..=5), 1);
    assert_eq!(std::any::type_name_of_val(&narrow), "i32");
    let (wide, _) = drawn::<(), _, _>(&(1..=5_i64), 1);
    assert_eq!(std::any::type_name_of_val(&wide), "i64");
}
