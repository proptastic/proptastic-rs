//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[cfg(unix)]
#[test]
fn a_worker_that_cant_search_is_halted_before_it_says_why() {
    // The worker writes the line it's sent next: a worker that isn't ready is told to halt,
    // and waited for, whether it said why or said nothing at all.
    let heard = "read line; printf '%s' \"$line\" > heard";
    for (name, first, why) in [
        (
            "not-ready",
            "printf 'NOT-READY\\tno agent\\n'",
            "no agent".to_string(),
        ),
        (
            "silent",
            "exec 1>&-",
            format!(
                "the worker said nothing within 120s; its log is {}",
                std::env::temp_dir()
                    .join(format!("proptastic-guided-{}-silent", std::process::id()))
                    .join("files/fuzz/worker.log")
                    .display()
            ),
        ),
    ] {
        let (group, dir) = group_of(name, &format!("{first}; {heard}"));
        let Err(said) = Worker::start(&group, 0) else {
            panic!("{name}: the worker started");
        };
        assert_eq!(said, why);
        assert_eq!(std::fs::read_to_string(dir.join("heard")).unwrap(), "HALT");
        std::fs::remove_dir_all(dir).ok();
    }
}

/// `ids` searched in turn by workers that run `script`: what they came to, and how many workers
/// started. In `script`, `$id` is the property a search is of.
#[cfg(unix)]
fn searched_in_turn(name: &str, ids: &[&str], script: &str) -> (Searched, usize) {
    let (group, dir) = group_of(
        name,
        &format!(
            "echo started >> starts; printf 'READY\\t1.1.0\\t1\\t25\\tcoverage\\ttries\\n'; \
             while read -r command id rest; do [ \"$command\" = FUZZ ] || exit 0; {script}; done"
        ),
    );
    let jobs: Vec<Job> = ids
        .iter()
        .map(|id| Job {
            id: (*id).to_string(),
            test: (*id).to_string(),
            name: (*id).to_string(),
            group: 0,
        })
        .collect();
    let groups = [group];
    let slot = Slot {
        index: 0,
        jobs: &jobs,
        groups: &groups,
        time: Time::Counted,
        tries: Some(5),
    };
    let shared = Shared::new(Searched::default(), 1, true);
    run_slot(&slot, None, &shared, &mut Stream::of(1, 0));
    let starts = std::fs::read_to_string(dir.join("starts")).unwrap();
    std::fs::remove_dir_all(dir).ok();
    let searched = shared.searched.into_inner().unwrap();
    (searched, starts.lines().count())
}

#[cfg(unix)]
const SEARCHED: &str = "printf 'SEARCHED\\t5\\t5\\t1\\t3\\t40\\n'";

#[cfg(unix)]
#[test]
fn one_worker_searches_each_in_turn_and_one_that_ended_is_replaced() {
    let (searched, starts) = searched_in_turn("in-turn", &["a", "b", "c"], SEARCHED);
    assert_eq!((searched.tries, starts), (15, 1));
    let ends = format!("[ $id = a ] && exit 1; {SEARCHED}");
    let (searched, starts) = searched_in_turn("replaced", &["a", "b", "c"], &ends);
    assert_eq!((searched.tries, starts), (10, 2));
    assert_eq!(
        searched.notes,
        ["the worker ended in the middle of a, and left no input behind"]
    );
}

/// A worker that closes its input as it answers can't be sent the next search.
#[cfg(unix)]
#[test]
fn a_worker_that_takes_no_more_is_replaced_for_the_one_after() {
    let once = format!("[ $id = a ] && exec 0<&-; {SEARCHED}");
    let (searched, starts) = searched_in_turn("no-more", &["a", "b", "c"], &once);
    assert_eq!((searched.tries, starts), (10, 2));
    assert_eq!(
        searched.notes,
        ["the worker ended in the middle of b, and left no input behind"]
    );
}
