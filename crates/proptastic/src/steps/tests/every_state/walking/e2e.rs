use super::*;
use crate::source::SplitMix64;

/// How a search ended: what a pass or a stop says, or what a run failed with; and its runs, each
/// way a walk took counted as one.
#[derive(Debug, PartialEq)]
struct Found {
    said: Result<String, String>,
    tries: u32,
}

/// Every run a search of at most `most` over `steps` asks for, walking on after `after` of them,
/// each made as a property's run makes it.
fn found<S: 'static, K: Eq + std::hash::Hash + Debug + 'static>(
    steps: Steps<S>,
    state: impl Fn(&S) -> K + 'static,
    (most, after): (usize, usize),
) -> Found {
    let keys = Keys::new(state);
    let steps = steps.ending_at(keys.clone());
    let mut search = Search::of_at_most(keys, most).walking_after(after);
    let mut tries = 0;
    while let Some(choices) = search.next() {
        let source = Source::replay(&choices);
        let mut source = if search.follows(true) {
            source.following()
        } else {
            source
        };
        let run = caught(|| steps.draw_for_check(&mut source));
        let lent = source.lent();
        let outcome = run.and_then(|run| caught(|| now(steps.play(run))));
        source.returned(lent);
        let outcome = search.broken(outcome.map_or_else(|ended| ended, |()| Outcome::Passed));
        let drawn = source.choices();
        let went = match outcome {
            Outcome::Failed(failure) => match search.failed(&drawn, &failure) {
                Some(ways) => {
                    tries += ways;
                    search.left()
                }
                None => {
                    let said = Err(format!("{} on {}", failure.message, drawn.text()));
                    return Found { said, tries };
                }
            },
            outcome => {
                tries += u32::from(outcome == Outcome::Passed);
                search.went(&drawn).map(|ways| tries += ways)
            }
        };
        if let Err(stopped) = went {
            let said = Err(stopped.message("p", 100));
            return Found { said, tries };
        }
    }
    Found {
        said: Ok(search.passed("p")),
        tries,
    }
}

const NEVER: usize = usize::MAX;

#[test]
fn walking_finds_the_same_states_in_as_many_tries() {
    for after in [0, 30, 60] {
        assert_eq!(
            found(switches(5), |set| *set, (MOST, after)),
            found(switches(5), |set| *set, (MOST, NEVER)),
        );
    }
}

/// Where a generated model's step leads.
#[derive(Clone, Copy)]
enum To {
    State(u32),
    Skipped,
    Broken,
    Panics,
}

/// A generated model's state: where it is, and how many steps it's taken, which its key hides.
type At = (u32, u32);

/// What a generated model's steps do.
struct Table {
    to: Vec<Vec<To>>,
    /// After how many steps it goes back to 0, whatever its key says; none where its key says all.
    trips: Option<u32>,
}

impl Table {
    /// A table of `states` with `ways` on from each.
    fn drawn(random: &mut SplitMix64, (states, ways): (u32, u32), hidden: bool) -> Self {
        let mut next = |bound: u32| (random.next() % u64::from(bound)) as u32;
        let mut way = |from: u32| match next(24) {
            0..=2 => To::Skipped,
            3..=9 => To::State((from + 1) % states),
            _ => To::State(next(states)),
        };
        let mut to: Vec<Vec<To>> = (0..states)
            .map(|from| (0..ways).map(|_| way(from)).collect())
            .collect();
        for _ in 0..next(4).saturating_sub(1) {
            let (state, way) = (next(states) as usize, next(ways) as usize);
            to[state][way] = [To::Broken, To::Panics][next(2) as usize];
        }
        let trips = hidden.then(|| 2 + next(6));
        Self { to, trips }
    }

    fn take(&self, at: &mut At, way: u32) {
        match self.to[at.0 as usize][way as usize] {
            To::State(to) => {
                *at = (to, at.1 + 1);
                if self.trips.is_some_and(|trips| at.1 % trips == 0) {
                    at.0 = 0;
                }
            }
            To::Skipped => assume(false),
            To::Broken => at.0 = u32::MAX,
            To::Panics => panic!("boom"),
        }
    }
}

/// The model `seed` generates: steps drawn ahead or from the state, some discarded, some not
/// allowed; `hidden` where its key leaves out what a step depends on.
fn generated(seed: u64, hidden: bool) -> Steps<At> {
    let mut random = SplitMix64(seed);
    let states = 1 + (random.next() % 40) as u32;
    let most = (random.next() % 6) as u32;
    let kind = random.next() % 4;
    let gated = (random.next() % u64::from(states)) as u32;
    let table = Table::drawn(&mut random, (states, 2 * most + 2), hidden);
    let (first, second) = (Rc::new(table), most + 1);
    let table = Rc::clone(&first);
    let args = move || integers::<u32>().at_most(most);
    let start = steps(|| (0, 0));
    let act = move |at: &mut At, way: u32| first.take(at, way);
    let one = match kind {
        0 => start.step("one", args(), act),
        1 => {
            let but_1 = args().map(|way| {
                assume(way != 1);
                way
            });
            start.step("one", but_1, act)
        }
        2 => {
            let drawn = move |at: &At| integers::<u32>().at_most(at.0 % (most + 1));
            start.step("one", from_state(drawn), act)
        }
        _ => start.step("one", args(), act).when(move |at| at.0 != gated),
    };
    one.step("two", args(), move |at: &mut At, way| {
        table.take(at, second + way)
    })
    .invariant("whole", |at| at.0 != u32::MAX)
}

#[test]
fn walking_ends_as_runs_from_the_start_do_on_generated_models() {
    let search = |seed, after| found(generated(seed, false), |at| at.0, (MOST, after));
    for seed in 0..300 {
        let from_the_start = search(seed, NEVER);
        for after in [0, 30] {
            let walked = search(seed, after);
            assert_eq!(
                walked.said, from_the_start.said,
                "model {seed} after {after}"
            );
            if walked.said.is_ok() {
                assert_eq!(
                    walked.tries, from_the_start.tries,
                    "model {seed} after {after}"
                );
            }
        }
    }
}

#[test]
fn walking_never_passes_a_model_whose_hidden_state_runs_from_the_start_find() {
    let search = |seed, after| found(generated(seed, true), |at| at.0, (MOST, after));
    let mut found = 0;
    for seed in 0..300 {
        for after in [0, 30] {
            let walked = search(seed, after);
            let missed = walked.said.is_ok() && search(seed, NEVER).said.is_err();
            assert!(!missed, "model {seed} after {after}: {walked:?}");
            let Err(said) = walked.said else {
                continue;
            };
            let Some((_, runs)) = said.split_once("  one run: ") else {
                continue;
            };
            let (one, another) = runs.split_once("\n  another: ").unwrap();
            assert_ne!(
                one,
                another.split_once('\n').unwrap().0,
                "model {seed}: {said}"
            );
            found += 1;
        }
    }
    assert!(found > 100, "{found} models told apart");
}

#[test]
fn a_search_stopped_early_still_fails_as_a_walk_did() {
    let keys = Keys::new(|at: &u32| *at);
    let steps = dial(|at, by| assert!((at, by) != (5, 0), "sticks")).ending_at(keys.clone());
    let mut search = Search::of_at_most(keys, MOST).walking_after(0);
    let made = |search: &mut Search| {
        let mut source = Source::replay(&search.next().unwrap());
        if search.follows(true) {
            source = source.following();
        }
        let run = caught(|| steps.draw_for_check(&mut source));
        let lent = source.lent();
        let ended = run.and_then(|run| caught(|| now(steps.play(run))));
        source.returned(lent);
        (ended, source.choices())
    };
    let mut left = false;
    while !left {
        assert!(!search.breaks());
        let (ended, drawn) = made(&mut search);
        if let Err(Outcome::Failed(failure)) = ended {
            left = search.failed(&drawn, &failure).is_some();
            search.left().unwrap();
        } else {
            search.went(&drawn).unwrap();
        }
    }
    assert!(search.breaks());
    let (ended, _) = made(&mut search);
    let ended = search.broken(ended.unwrap_err());
    assert!(matches!(ended, Outcome::Failed(_)));
    let Outcome::Failed(failure) = search.broken(Outcome::Passed) else {
        panic!("it passed");
    };
    assert_eq!(failure.message, "sticks");
}
