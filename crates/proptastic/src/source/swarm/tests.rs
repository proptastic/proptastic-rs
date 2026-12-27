use std::collections::BTreeSet;

use super::*;

/// The steps, of `count`, that a run of 200 from `seed` picks.
fn picked(seed: u64, count: usize) -> BTreeSet<usize> {
    let mut source = Source::random(seed);
    source.swarming();
    (0..200).map(|_| source.which_step(count)).collect()
}

#[test]
fn three_runs_in_four_keep_every_step() {
    let whole = (0..2_000)
        .filter(|&seed| picked(seed, 6).len() == 6)
        .count();
    // Three quarters, and the 1 in 64 of the rest whose coins all fell one way.
    assert!((1_440..1_580).contains(&whole), "{whole}");
}

#[test]
fn the_fourth_keeps_each_as_a_coin_falls_and_one_at_least() {
    let runs: Vec<_> = (0..4_000).map(|seed| picked(seed, 3)).collect();
    let sets: BTreeSet<_> = runs.iter().cloned().collect();
    assert_eq!(sets.len(), 7, "every set of steps but none: {sets:?}");
    let alone = runs.iter().filter(|run| run.len() == 1).count();
    // Of 8 falls, three keep one step, and the one that keeps none is given one: half the quarter.
    assert!((420..580).contains(&alone), "{alone}");
}

#[test]
fn no_step_is_picked_more_for_where_it_is_declared() {
    let mut times = [0_u32; 12];
    for seed in 0..12_000 {
        let mut source = Source::random(seed);
        source.swarming();
        (0..8).for_each(|_| times[source.which_step(12)] += 1);
    }
    for (at, times) in times.iter().enumerate() {
        assert!((7_500..8_500).contains(times), "step {at}: {times}");
    }
}

#[test]
fn a_run_replays_whatever_it_left_out() {
    for seed in 0..200 {
        let mut source = Source::random(seed);
        source.swarming();
        let drawn: Vec<usize> = (0..20).map(|_| source.which_step(5)).collect();
        assert!(source.choices().choices().iter().all(|c| c.bound == 4));
        let mut replay = Source::replay(&source.choices());
        replay.swarming();
        let again: Vec<usize> = (0..20).map(|_| replay.which_step(5)).collect();
        assert_eq!(again, drawn, "seed {seed}");
    }
}

/// Cases that weigh 1, 4 and 1: the picks 0, 1 to 4, and 5.
fn case(source: &mut Source) -> u64 {
    source.case(3, |at| [1, 4, 1][at])
}

#[test]
fn a_step_given_as_a_value_picks_among_the_cases_kept_by_their_weights() {
    let mut alone = 0;
    let mut middle = 0;
    for seed in 0..2_000 {
        let mut source = Source::random(seed);
        source.swarming();
        let picks: Vec<u64> = (0..100)
            .map(|_| {
                source.step_is_next(3);
                case(&mut source)
            })
            .collect();
        assert!(picks.iter().all(|&pick| pick <= 5));
        let kinds: BTreeSet<bool> = picks.iter().map(|pick| (1..=4).contains(pick)).collect();
        if kinds.len() == 1 {
            alone += 1;
        } else {
            middle += picks.iter().filter(|pick| (1..=4).contains(*pick)).count();
        }
    }
    // The middle case alone, or left out: 2 and 3 of 8 falls, and a third of the fall that keeps
    // none, in a quarter of the runs.
    assert!((280..410).contains(&alone), "{alone}");
    // With others, 4 in 6 of its picks, or 4 in 5 beside one of them.
    let share = middle as f64 / (100.0 * f64::from(2_000 - alone));
    assert!((0.66..0.72).contains(&share), "{share}");
}

#[test]
fn only_a_step_s_first_pick_among_cases_leaves_any_out() {
    let seeds = (0..200).filter(|&seed| {
        let mut source = Source::random(seed);
        source.swarming();
        let picks: BTreeSet<u64> = (0..100)
            .map(|_| {
                source.step_is_next(2);
                source.case(2, |_| 1);
                source.case(2, |_| 1)
            })
            .collect();
        picks.len() == 1
    });
    assert_eq!(seeds.count(), 0, "a pick inside a step is among them all");
}

/// How many of 200 seeds `pick` picks one of two cases alone from, in 100 picks.
fn narrowed(pick: impl Fn(&mut Source) -> u64) -> usize {
    let seeds = (0..200).filter(|&seed| {
        let mut source = Source::random(seed);
        source.swarming();
        let picks: BTreeSet<u64> = (0..100).map(|_| pick(&mut source)).collect();
        picks.len() == 1
    });
    seeds.count()
}

#[test]
fn a_step_of_one_case_leaves_none_of_what_it_holds_out() {
    let inside = narrowed(|source| {
        source.step_is_next(1);
        source.case(2, |_| 1)
    });
    assert_eq!(inside, 0);
}

#[test]
fn a_pick_of_one_case_isn_t_the_step_s() {
    let after_it = narrowed(|source| {
        source.step_is_next(2);
        source.case(1, |_| 1);
        source.case(2, |_| 1)
    });
    assert!(after_it > 0);
}

#[test]
fn cases_that_change_from_step_to_step_are_picked_from_all() {
    for seed in 0..200 {
        let mut source = Source::random(seed);
        source.swarming();
        source.step_is_next(2);
        source.case(2, |_| 1);
        let picks: BTreeSet<u64> = (0..200)
            .map(|_| {
                source.step_is_next(3);
                source.case(3, |_| 1)
            })
            .collect();
        assert_eq!(picks.len(), 3, "seed {seed}");
    }
}
