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
    limits: (usize, usize),
) -> Found {
    made(steps, state, limits, |_| true).0
}

/// What [`found`] gives, and whether each run made was followed; `may` says whether nothing else
/// needs a run, by how many came before it, to take one way.
fn made<S: 'static, K: Eq + std::hash::Hash + Debug + 'static>(
    steps: Steps<S>,
    state: impl Fn(&S) -> K + 'static,
    (most, after): (usize, usize),
    may: impl Fn(usize) -> bool,
) -> (Found, Vec<bool>) {
    let keys = Keys::new(state);
    let steps = steps.ending_at(keys.clone());
    let mut search = Search::of_at_most(keys, most).walking_after(after);
    let mut tries = 0;
    let mut runs = Vec::new();
    while let Some(choices) = search.next() {
        let source = Source::replay(&choices);
        runs.push(search.follows(may(runs.len())));
        let mut source = if runs.ends_with(&[true]) {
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
                    return (Found { said, tries }, runs);
                }
            },
            outcome => {
                tries += u32::from(outcome == Outcome::Passed);
                search.went(&drawn).map(|ways| tries += ways)
            }
        };
        if let Err(stopped) = went {
            let said = Err(stopped.message("p", 100));
            return (Found { said, tries }, runs);
        }
    }
    let said = Ok(search.passed("p"));
    (Found { said, tries }, runs)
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

/// A run of `steps` steps' first state on, 60 of them round, one way on from each.
fn ring(breaks: Option<u32>) -> Steps<u32> {
    let step = move |at: &mut u32, ()| {
        *at = (*at + 1) % 60;
        assert!(Some(*at) != breaks, "broke");
    };
    steps(|| 0).step("on", (), step)
}

#[test]
fn a_walk_is_as_long_as_the_longest_run_from_the_start() {
    for breaks in [None, Some(49), Some(50), Some(51)] {
        let search = |after| found(ring(breaks), |at| *at, (MOST, after)).said;
        assert_eq!(search(0), search(NEVER), "{breaks:?}");
    }
    // Two of no steps, and the 48 a walk took before it failed on the next, which is then run to.
    assert_eq!(found(ring(Some(49)), |at| *at, (MOST, 0)).tries, 2 + 48);
}

#[test]
fn walks_make_fewer_runs_and_once_one_has_every_run_is_followed() {
    let made = |after, may: fn(usize) -> bool| {
        let (found, runs) = made(switches(3), |set| *set, (MOST, after), may);
        let first = runs.iter().position(|followed| *followed);
        assert!(runs[first.unwrap_or(runs.len())..].iter().all(|on| *on));
        (found.tries, first, runs.len())
    };
    assert_eq!(made(NEVER, |_| true), (296, None, 296));
    // The two runs at the start aren't sent to a state.
    assert_eq!(made(0, |_| true), (296, Some(2), 256));
    assert_eq!(made(20, |_| true), (296, Some(20), 276));
    // From the first that may walk on, though none after may.
    assert_eq!(made(20, |run| run == 25), (296, Some(25), 296));
}

#[test]
fn a_walk_that_the_limit_stops_says_what_it_found() {
    let said = found(switches(5), |set| *set, (55, 0)).said.unwrap_err();
    let found = "states so far: 18\n   the furthest: 4 steps in";
    assert!(said.contains(found), "{said}");
}

#[test]
fn once_a_walk_failed_the_limit_ends_the_search_as_it_did() {
    let mut stopped = 0;
    for most in 1..80 {
        let failed = Rc::new(Cell::new(false));
        let fails = Rc::clone(&failed);
        let steps = steps(|| 0_u32).step(
            "add",
            integers::<u32>().at_most(2),
            move |at: &mut u32, by| {
                *at = (*at + by) % 20;
                fails.set(fails.get() || *at == 13);
                assert!(*at != 13, "unlucky");
            },
        );
        let said = found(steps, |at| *at, (most, 0)).said.unwrap_err();
        assert_eq!(failed.get(), said.starts_with("unlucky"), "{most}: {said}");
        stopped += u32::from(!failed.get());
    }
    assert!((5..60).contains(&stopped), "{stopped}");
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
    /// The ways the first step has, the second's coming after them.
    first: u32,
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
        let first = ways / 2;
        Self { to, first, trips }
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

    /// The state a shown run was at, `one(0), two(3), then one(2) → 7`, and where its last step led,
    /// where it took it.
    fn goes(&self, run: &str) -> (u32, Option<u32>) {
        let mut at = (0, 0);
        let mut take = |step: &str| {
            let (name, way) = step.trim_end_matches(')').split_once('(').unwrap();
            let way: u32 = way.parse().unwrap();
            self.take(&mut at, if name == "one" { way } else { self.first + way });
            at.0
        };
        let (before, then) = run.split_once(", then ").unwrap();
        let taken = before.split(", ").filter(|step| *step != "no steps");
        let state = taken.map(&mut take).last().unwrap_or(0);
        let last = then.split_once(" → ").map(|(step, _)| take(step));
        (state, last)
    }
}

/// The model `seed` generates: steps drawn ahead or from the state, some discarded, some not
/// allowed; `hidden` where its key leaves out what a step depends on.
pub(super) fn generated(seed: u64, hidden: bool) -> Steps<At> {
    model(seed, hidden).0
}

/// That model, and what its steps do.
fn model(seed: u64, hidden: bool) -> (Steps<At>, Rc<Table>) {
    let mut random = SplitMix64(seed);
    let states = 1 + (random.next() % 40) as u32;
    let most = (random.next() % 6) as u32;
    let kind = random.next() % 4;
    let gated = (random.next() % u64::from(states)) as u32;
    let table = Table::drawn(&mut random, (states, 2 * most + 2), hidden);
    let given = Rc::new(table);
    let (first, table) = (Rc::clone(&given), Rc::clone(&given));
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
    let steps = one
        .step("two", args(), move |at: &mut At, way| {
            table.take(at, table.first + way)
        })
        .invariant("whole", |at| at.0 != u32::MAX);
    (steps, given)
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
            // Each is on its key's line, or on those after it.
            let words: Vec<&str> = said.split_whitespace().collect();
            let words = words.join(" ");
            let Some((before, runs)) = words.split_once(" one run: ") else {
                continue;
            };
            let (one, another) = runs.split_once(" another: ").unwrap();
            let another = another.split_once(" ! ").unwrap().0;
            assert_ne!(one, another, "model {seed}: {said}");
            // Both do as they're said to.
            let table = model(seed, true).1;
            for run in [one, another] {
                let (state, last) = table.goes(run);
                assert!(
                    before.ends_with(&format!("state: {state}")),
                    "{seed}: {said}"
                );
                let to = run.split_once(" → ").map(|(_, to)| to.parse().unwrap());
                assert_eq!(last, to, "model {seed}: {said}");
            }
            found += 1;
        }
    }
    assert!(found > 100, "{found} models told apart");
}

#[test]
fn the_run_shown_is_the_shortest_where_that_goes_on_so() {
    let shown = |seed| {
        let said = found(generated(seed, true), |at| at.0, (MOST, 0)).said;
        let said = said.unwrap_err();
        let words: Vec<&str> = said.split_whitespace().collect();
        let words = words.join(" ");
        let (_, runs) = words.split_once("one run: ").unwrap();
        runs.split_once(" ! ").unwrap().0.to_owned()
    };
    // The walk that took it had gone `one(2), one(0), one(0), one(4)`.
    assert_eq!(
        shown(4),
        "one(4), then one(0) → 6 another: one(2), one(1), then one(0) → 0"
    );
    // The shortest, `one(0), two(0)`, went on to 3, as the other does.
    assert_eq!(
        shown(0),
        "one(0), one(0), one(0), one(0), one(0), one(0), two(0), two(0), one(0), one(0), two(0), \
         then two(0) → 0 another: one(0), two(0), then two(0) → 3"
    );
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

/// A ring of six states, two ways on from each to the next, whose `odd`th step, of all the runs',
/// stays where it is.
fn sticking(odd: u32) -> Steps<u32> {
    let taken = Rc::new(Cell::new(0));
    steps(|| 0).step("on", booleans(), move |at: &mut u32, _| {
        taken.set(taken.get() + 1);
        if taken.get() != odd {
            *at = (*at + 1) % 6;
        }
    })
}

#[test]
fn a_run_that_strays_once_is_sent_again() {
    // How many of the 149 end as with no stray, and the runs they took to find it did: with a
    // limit for them all, with one that's soon reached, and with as many as visiting takes.
    for (most, passes, more) in [(MOST, 123, 310), (20, 117, 268), (19, 99, 142), (14, 68, 0)] {
        let steady = found(sticking(0), |at| *at, (most, 3));
        let strayed = (1..150).map(|odd| found(sticking(odd), |at| *at, (most, 3)));
        let same: Vec<Found> = strayed
            .filter(|strayed| strayed.said == steady.said)
            .collect();
        let runs: u32 = same
            .iter()
            .map(|strayed| strayed.tries - steady.tries)
            .sum();
        assert_eq!((same.len(), runs), (passes, more), "of {most}");
    }
}
