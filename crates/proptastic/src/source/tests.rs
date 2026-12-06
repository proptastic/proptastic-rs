use super::*;

fn parsed(text: &str) -> Choices {
    Choices::parse(text).unwrap()
}

/// How many of `count` draws `draw` makes satisfy `test`.
fn share(count: u32, mut draw: impl FnMut() -> u64, test: impl Fn(u64) -> bool) -> f64 {
    let held = (0..count).filter(|_| test(draw())).count();
    held as f64 / f64::from(count)
}

#[test]
fn a_replay_draws_what_the_random_try_drew() {
    let mut first = Source::random(42);
    let drawn: Vec<u64> = (0..50).map(|i| first.choice(i * 7)).collect();
    let mut again = Source::replay(&first.choices());
    let replayed: Vec<u64> = (0..50).map(|i| again.choice(i * 7)).collect();
    assert_eq!(drawn, replayed);
    assert_eq!(again.choices(), first.choices());
}

#[test]
fn the_same_seed_draws_the_same_choices_and_another_seed_others() {
    let draws = |seed| {
        let mut source = Source::random(seed);
        (0..20).map(|_| source.choice(u64::MAX)).collect::<Vec<_>>()
    };
    assert_eq!(draws(7), draws(7));
    assert_ne!(draws(7), draws(8));
}

#[test]
fn each_choice_is_kept_with_its_bound() {
    let mut source = Source::random(7);
    source.choice(9);
    source.flag(0.5);
    source.even(4);
    let bounds: Vec<u64> = source.choices().choices().iter().map(|c| c.bound).collect();
    assert_eq!(bounds, [9, 1, 4]);
}

#[test]
fn random_choices_stay_within_their_bounds() {
    let mut source = Source::random(3);
    for bound in [0, 1, 2, 3, 4, 10, 255, 256, 1000, u64::MAX - 1] {
        for _ in 0..500 {
            assert!(source.choice(bound) <= bound, "{bound}");
            assert!(source.even(bound) <= bound, "{bound}");
        }
    }
}

#[test]
fn a_replay_past_its_choices_draws_zero() {
    let mut source = Source::replay(&parsed("5/9"));
    assert_eq!(source.choice(9), 5);
    assert_eq!(source.choice(9), 0);
    assert!(!source.flag(0.5));
    assert_eq!(source.even(9), 0);
    assert_eq!(source.choices().text(), "5/9 0/9 0/1 0/9");
}

#[test]
fn a_replayed_value_past_its_bound_is_clamped_to_it() {
    let mut source = Source::replay(&parsed("13/20 7 3/3 2/2"));
    assert_eq!(source.choice(9), 9);
    assert!(source.flag(0.0));
    assert_eq!(source.even(1), 1);
    assert_eq!(source.even(5), 2);
    assert_eq!(source.choices().text(), "9/9 1/1 1/1 2/5");
}

#[test]
fn random_choices_lean_to_the_bound_and_to_small_values() {
    let mut source = Source::random(11);
    let mut draw = || source.choice(u64::MAX);
    let tries = 32_000;
    // The bound one time in 16; up to 3 five times in 16; up to 255 five times; any five times.
    let largest = share(tries, &mut draw, |v| v == u64::MAX);
    assert!((0.05..0.075).contains(&largest), "{largest}");
    let tiny = share(tries, &mut draw, |v| v <= 3);
    assert!((0.29..0.335).contains(&tiny), "{tiny}");
    let small = share(tries, &mut draw, |v| (4..=255).contains(&v));
    assert!((0.29..0.335).contains(&small), "{small}");
    let rest = share(tries, &mut draw, |v| (256..u64::MAX).contains(&v));
    assert!((0.29..0.335).contains(&rest), "{rest}");
}

#[test]
fn a_leaning_choice_under_a_small_bound_takes_every_value() {
    let mut source = Source::random(5);
    let mut seen = [0_u32; 6];
    for _ in 0..6000 {
        seen[source.choice(5) as usize] += 1;
    }
    assert!(seen.iter().all(|&count| count > 300), "{seen:?}");
    // The bound comes up more often than its share, as the edge it is.
    assert!(seen[5] > seen[4], "{seen:?}");
}

#[test]
fn an_even_choice_takes_every_value_alike() {
    let mut source = Source::random(9);
    let mut seen = [0_u32; 4];
    for _ in 0..8000 {
        seen[source.even(3) as usize] += 1;
    }
    assert!(
        seen.iter().all(|&count| (1800..2200).contains(&count)),
        "{seen:?}"
    );
    let mut wide = Source::random(10);
    let halves = share(4000, || wide.even(u64::MAX), |v| v > u64::MAX / 2);
    assert!((0.45..0.55).contains(&halves), "{halves}");
}

#[test]
fn an_even_choice_has_no_bias_toward_small_values() {
    // A bound just past half of 2^64 is where a remainder would draw the low half twice as often.
    let bound = u64::MAX / 2 + u64::MAX / 4;
    let mut source = Source::random(12);
    let low = share(8000, || source.even(bound), |v| v <= bound / 2);
    assert!((0.47..0.53).contains(&low), "{low}");
}

#[test]
fn an_even_choice_is_redrawn_where_a_product_would_favour_some_values() {
    // Under 3 * 2^62 values, a draw kept without redrawing gives every third value two of the 64
    // bits' patterns where the rest get one: half the draws would be a multiple of 3.
    let bound = 3 * (1_u64 << 62) - 1;
    let mut source = Source::random(13);
    let thirds = share(9000, || source.even(bound), |v| v % 3 == 0);
    assert!((0.30..0.37).contains(&thirds), "{thirds}");
}

#[test]
fn a_flag_comes_up_true_with_its_chance() {
    let mut source = Source::random(1);
    let mut flags = |p| share(4000, || u64::from(source.flag(p)), |v| v == 1);
    assert_eq!(flags(0.0), 0.0);
    assert_eq!(flags(1.0), 1.0);
    let half = flags(0.5);
    assert!((0.45..0.55).contains(&half), "{half}");
    let tenth = flags(0.1);
    assert!((0.08..0.12).contains(&tenth), "{tenth}");
}

#[test]
fn a_unit_is_below_one_and_spread_from_zero() {
    let mut random = SplitMix64(4);
    let units: Vec<f64> = (0..4000).map(|_| random.unit()).collect();
    assert!(units.iter().all(|u| (0.0..1.0).contains(u)));
    let mean = units.iter().sum::<f64>() / units.len() as f64;
    assert!((0.48..0.52).contains(&mean), "{mean}");
}

#[test]
fn splitmix_walks_from_its_seed_as_published() {
    // The first outputs of SplitMix64 from seed 0, as its reference implementation gives them.
    let mut random = SplitMix64(0);
    assert_eq!(random.next(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(random.next(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(mixed(0), 0);
    assert_eq!(mixed(1), 0x5692_161D_100B_05E5);
}

#[test]
fn a_domain_draws_through_its_source() {
    struct Pair;
    impl Domain<(u64, bool)> for Pair {
        fn draw(&self, source: &mut Source) -> (u64, bool) {
            (source.choice(9), source.flag(0.5))
        }
    }
    let mut source = Source::replay(&parsed("4/9 1/1"));
    assert_eq!(source.draw(&Pair), (4, true));
}
