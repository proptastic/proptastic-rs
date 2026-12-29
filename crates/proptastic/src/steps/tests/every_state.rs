//! `.in_every_state(…)`: every state a small model reaches (decision 223).

use super::*;
use crate::checker::now;
use crate::exhaustive::MOST;
use crate::visiting::{Keys, Search, Stopped};
use crate::{booleans, from_state};

/// Ten switches, or `count`, each set on or off.
fn switches(count: u32) -> Steps<u32> {
    steps(|| 0_u32).step(
        "set",
        (integers::<u32>().at_most(count - 1), booleans()),
        |set: &mut u32, (at, on)| {
            *set = if on {
                *set | 1 << at
            } else {
                *set & !(1 << at)
            }
        },
    )
}

/// Every run a search over `steps`, of at most `most` runs, asks for, made: what it found.
fn searched<S: 'static, K: Eq + std::hash::Hash + Debug + 'static>(
    steps: Steps<S>,
    state: impl Fn(&S) -> K + 'static,
    most: usize,
) -> Result<Search, Stopped> {
    let keys = Keys::new(state);
    let steps = steps.ending_at(keys.clone());
    search(&steps, Search::of_at_most(keys, most))
}

/// Every run `search` asks for of `steps`, made: what it found.
fn search<S: 'static>(steps: &Steps<S>, mut search: Search) -> Result<Search, Stopped> {
    while let Some(choices) = search.next() {
        let source = Source::replay(&choices);
        let mut source = if search.follows(true) {
            source.following()
        } else {
            source
        };
        let run = caught(|| steps.draw_for_check(&mut source));
        let lent = source.lent();
        let _ = run.and_then(|run| caught(|| now(steps.play(run))));
        source.returned(lent);
        search.went(&source.choices())?;
    }
    Ok(search)
}

fn stopped<T>(ended: Result<T, Stopped>) -> String {
    match ended {
        Ok(_) => panic!("it visited every state"),
        Err(stopped) => stopped.message("p", 100),
    }
}

#[test]
fn the_first_failure_takes_the_fewest_steps_there_are() {
    let message = failure(
        switches(4).invariant("not all on", |set| *set != 0b1111),
        |property| property.in_every_state(|set| *set),
    );
    assert!(message.starts_with("invariant \"not all on\" broke after step 4: set("));
    let two = failure(purse(), |property| {
        property.in_every_state(|purse| purse.cents)
    });
    assert!(two.contains("broke after step 1: spend(1)"), "{two}");
}

#[test]
fn a_pass_drew_nothing_at_random_and_counts_its_runs() {
    let dir = scratch();
    let passed = for_all(switches(2))
        .in_every_state(|set| *set)
        .played(settings(&dir));
    let event = events::read(&dir.join("out"), &id()).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    passed.unwrap();
    let Event::Passed(event) = event else {
        panic!("a pass: {event:?}");
    };
    assert_eq!(event.how_sure, None);
    // Two runs of no steps; four ways on from each of four states; then four from each of the
    // thirteen other runs that reached one.
    assert_eq!(event.tries, 2 + 4 * 4 + 13 * 4);
}

#[test]
fn a_property_checked_twice_searches_twice() {
    let mut property = for_all(switches(2)).seed(1).omnistatewise(|set| *set);
    property.check();
    property.check();
}

#[test]
fn a_failure_only_another_run_to_a_state_reaches_is_found() {
    // A third put breaks it, though how many there were isn't in the state.
    let puts = steps(|| 0_u8)
        .step("put", (), |puts: &mut u8, ()| *puts += 1)
        .invariant("holds two", |puts| *puts < 3);
    let message = failure(puts, |property| property.in_every_state(|puts| *puts > 0));
    assert!(message.contains("broke after step 3: put()"), "{message}");
}

#[test]
fn a_search_makes_as_many_runs_as_it_s_given() {
    let checked = |most: Option<u32>| {
        let dir = scratch();
        let mut property = for_all(switches(2)).in_every_state(|set| *set);
        if let Some(most) = most {
            property = property.limit(most);
        }
        let ended = property.played(settings(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        ended
    };
    // Two runs of no steps, and four ways on from each of four states.
    assert_eq!(checked(Some(18)), Ok(()));
    let failed = checked(Some(17)).unwrap_err();
    assert!(
        failed.contains("failed: 17 runs didn't reach every state"),
        "{failed}"
    );
    assert_eq!(checked(None), Ok(()));
    let refused = checked(Some(0)).unwrap_err();
    assert!(
        refused.ends_with(": .limit(n) takes at least 1 run: 0"),
        "{refused}"
    );
}

#[test]
fn a_limit_without_every_state_is_refused() {
    let dir = scratch();
    let refused = for_all(switches(2)).limit(9).played(settings(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    let refused = refused.unwrap_err();
    assert!(refused.contains(".limit(…) is how many"), "{refused}");
}

#[test]
fn every_state_wins_over_every_value() {
    let property = for_all(switches(2)).exhaustively();
    let dir = scratch();
    let passed = property.in_every_state(|set| *set).played(settings(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(passed, Ok(()));
}

#[test]
fn a_failure_in_the_longest_run_is_said_before_the_limit_it_reached() {
    let count = steps(|| (0_u64, false))
        .step("add", booleans(), |at: &mut (u64, bool), on| {
            *at = (at.0 + 1, on && at.0 == 49)
        })
        .invariant("keeps going", |at| !at.1);
    let message = failure(count, |property| property.in_every_state(|at| at.0));
    assert!(
        message.contains("broke after step 50: add(true)"),
        "{message}"
    );
}

#[test]
fn a_stopped_search_s_event_says_why() {
    let dir = scratch();
    let count = steps(|| 0_u64).step("add", (), |n: &mut u64, ()| *n += 1);
    let failed = for_all(count).in_every_state(|n| *n).played(settings(&dir));
    let event = events::read_inconclusive(&dir.join("out"), &id())
        .unwrap()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(event.why, "states");
    assert_eq!(event.rendered, failed.unwrap_err());
}

/// The guides' desk: a reservation held while an order is out, and a fill as late as two ticks.
#[derive(Clone, Default, Debug)]
struct Desk {
    position: u32,
    leases: std::collections::BTreeMap<&'static str, u32>,
    out: std::collections::BTreeMap<&'static str, u32>,
    closed: u32,
}

/// The desk on three orders, closed after it reopens for as long as an old fill may take when it
/// `waits`, as without that a fill it forgot takes it past its limit.
fn desk(waits: bool) -> Steps<Desk> {
    let orders = || crate::elements(["A", "B", "C"]);
    steps(|| Desk {
        position: 70,
        ..Desk::default()
    })
    .step("reserve", orders(), |desk: &mut Desk, order| {
        let held = desk.position + 15 * desk.leases.len() as u32;
        if desk.closed == 0 && !desk.out.contains_key(order) && held + 15 <= 100 {
            desk.leases.insert(order, 3);
            desk.out.insert(order, 2);
        }
    })
    .step("execute", orders(), |desk: &mut Desk, order| {
        if desk.out.remove(order).is_some() {
            desk.leases.remove(order);
            desk.position += 15;
        }
    })
    .step("tick", (), |desk: &mut Desk, ()| {
        desk.closed = desk.closed.saturating_sub(1);
        for ticking in [&mut desk.leases, &mut desk.out] {
            ticking.retain(|_, left| {
                *left -= 1;
                *left > 0
            });
        }
    })
    .step("reopen", (), move |desk: &mut Desk, ()| {
        desk.leases.clear();
        desk.closed = if waits { 3 } else { 0 };
    })
    .invariant("within the limit", |desk| desk.position <= 100)
}

mod walking;

/// The tests that play steps themselves, as a followed spec's start TLC: the end-to-end tier.
#[path = "every_state/e2e.rs"]
mod e2e;
