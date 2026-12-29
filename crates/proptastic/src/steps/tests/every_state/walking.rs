//! Runs that walk on, which past [`MOST`] runs find what runs from the start do.

use super::*;

/// A dial of 400 places turned by up to 299: 120,000 ways, so the last 20,000 are walked, and the
/// places from 300 on are two turns in. `turned` is told the place before each turn, and by how
/// much.
fn dial(turned: impl Fn(u32, u32) + 'static) -> Steps<u32> {
    steps(|| 0_u32).step(
        "turn",
        integers::<u32>().at_most(299),
        move |at: &mut u32, by| {
            turned(*at, by);
            *at = (*at + by) % 400;
        },
    )
}

/// The dial's search in full, by its event's tries and statistics where it passes.
fn dialled(steps: Steps<u32>) -> Result<(u64, std::collections::BTreeMap<String, u64>), String> {
    let dir = scratch();
    let property = for_all(steps).in_every_state(|at| *at).limit(200_000);
    let ended = property.played(settings(&dir));
    let event = events::read(&dir.join("out"), &id()).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    ended?;
    let Event::Passed(event) = event else {
        panic!("a pass: {event:?}");
    };
    Ok((event.tries, event.statistics))
}

/// Two runs of no steps, each way on, and the runs that go on from 334 others, the last begun
/// before there had been 100,000.
const DIALLED: u64 = 2 + 120_000 + 334 * 300;

#[test]
fn a_run_that_walks_counts_as_one_for_each_way_and_a_far_failure_is_shown_in_the_fewest_steps() {
    let taken = Rc::new(Cell::new(0_u64));
    let count = Rc::clone(&taken);
    let passed = dialled(dial(move |_, _| count.set(count.get() + 1)));
    assert_eq!(passed.unwrap().0, DIALLED);
    // Each run from the start, 570,000: few ways are left past 100,000, and none far in.
    assert_eq!(taken.get(), 565_584);
    let failed = dialled(dial(|at, by| assert!((at, by) != (398, 7), "sticks")));
    let failed = failed.unwrap_err();
    assert!(failed.starts_with("sticks"), "{failed}");
    let steps = "steps:\n    1. turn(99)\n    2. turn(299)\n    3. turn(7)\n  pin it:";
    assert!(failed.contains(steps), "{failed}");
}

#[test]
fn a_label_first_marked_by_a_walk_is_counted_run_by_run() {
    let (tries, labels) = dialled(dial(|at, by| {
        if at >= 398 {
            crate::classify(by < 100, "far");
        }
    }))
    .unwrap();
    // Each way on from the last two places, which no run compared passes.
    assert_eq!((tries, labels["far"]), (DIALLED, 200));
}

#[test]
fn a_run_isn_t_walked_on_once_one_has_marked_a_label() {
    let taken = Rc::new(Cell::new(0_u64));
    let count = Rc::clone(&taken);
    let (tries, _) = dialled(dial(move |at, by| {
        count.set(count.get() + 1);
        if at == 1 {
            crate::classify(by >= 100, "far");
        }
    }))
    .unwrap();
    assert_eq!((tries, taken.get()), (DIALLED, 570_000));
}

#[test]
fn a_walk_s_failure_waits_for_the_shortest_run_to_it() {
    let dir = scratch();
    let sticks = dial(|at, by| assert!((at, by) != (398, 7), "sticks"));
    let property = for_all(sticks).in_every_state(|at| *at).limit(200_000);
    property.played(settings(&dir)).unwrap_err();
    let event = events::read(&dir.join("out"), &id()).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let Event::Failed(event) = event else {
        panic!("a failure: {event:?}");
    };
    // The 398 places before it take 119,400 ways, and it 7: the rest walks took past it.
    assert_eq!(event.tries, Some(119_476));
}

#[test]
fn a_label_the_state_marks_is_counted_for_a_run_that_ends_there_not_one_that_passes() {
    let turn = |at: &mut u32, by| {
        *at = if (*at, by) == (398, 7) {
            999
        } else {
            (*at + by) % 400
        }
    };
    let steps = steps(|| 0_u32).step("turn", integers::<u32>().at_most(299), turn);
    let dir = scratch();
    let property = for_all(steps).in_every_state(|at| {
        if *at == 999 {
            crate::classify(true, "off the dial");
        }
        *at
    });
    property.limit(200_000).played(settings(&dir)).unwrap();
    let event = events::read(&dir.join("out"), &id()).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let Event::Passed(event) = event else {
        panic!("a pass: {event:?}");
    };
    // One way leads there, a walk's, and the 300 on from there pass through.
    assert_eq!(event.statistics["off the dial"], 1);
}

#[test]
fn a_walk_s_failure_no_shorter_run_meets_still_fails() {
    let failed = Rc::new(Cell::new(false));
    let once = Rc::clone(&failed);
    let sticks = dial(move |at, by| {
        let sticks = (at, by) == (398, 7) && !once.replace(once.get() || (at, by) == (398, 7));
        assert!(!sticks, "sticks once");
    });
    let said = dialled(sticks).unwrap_err();
    assert!(failed.get());
    assert!(said.starts_with("sticks once"), "{said}");
}

#[test]
fn a_saved_run_isn_t_one_of_the_search_s() {
    let dir = scratch();
    let out = dir.join("out").display().to_string();
    let map: HashMap<String, String> = HashMap::from([
        ("PROPTASTIC_DIR".into(), out),
        (
            "PROPTASTIC_CORPUS".into(),
            dir.join("corpus").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS_RECORD".into(), "true".into()),
    ]);
    let played = |breaks: u32| {
        let steps = steps(|| 0_u32).step("add", integers::<u32>().at_most(2), move |at, by| {
            *at = (*at + by) % 9;
            assert!(*at != breaks, "broke");
        });
        let property = for_all(steps).in_every_state(|at| *at);
        property.played(Settings::read(&|name| map.get(name).cloned()))
    };
    played(5).unwrap_err();
    played(9).unwrap();
    let event = events::read(&dir.join("out"), &id()).unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let Event::Passed(event) = event else {
        panic!("a pass: {event:?}");
    };
    // The corpus's, two of no steps, 27 ways, and the 3 on from 19 others.
    assert_eq!(event.tries, 1 + 2 + 27 + 19 * 3);
}

/// A state that says whether a run is on one.
struct Playing(Rc<Cell<bool>>, u32);

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

#[test]
fn a_run_that_isn_t_followed_draws_its_steps_before_it_takes_any() {
    let playing = Rc::new(Cell::new(false));
    let drawing = Rc::clone(&playing);
    let start = move || {
        playing.set(true);
        Playing(Rc::clone(&playing), 0)
    };
    let by = integers::<u32>().at_most(2).map(move |by| {
        assert!(!drawing.get(), "drawn on a state");
        by
    });
    let steps = steps(start).step("add", by, |at: &mut Playing, by| at.1 = (at.1 + by) % 9);
    let dir = scratch();
    let property = for_all(steps).in_every_state(|at| at.1);
    property.played(settings(&dir)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_search_that_finds_runs_apart_with_its_last_runs_still_shows_them() {
    let dir = scratch();
    // As many runs as visiting takes, so as many compare.
    for (seed, most) in [(130, 18), (197, 22), (225, 34), (245, 14)] {
        let property = for_all(e2e::generated(seed, true)).in_every_state(|at| at.0);
        let said = property.limit(most).played(settings(&dir)).unwrap_err();
        assert!(said.contains("then go on differently"), "{seed}: {said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tests that play steps themselves, as a followed spec's start TLC: the end-to-end tier.
mod e2e;
