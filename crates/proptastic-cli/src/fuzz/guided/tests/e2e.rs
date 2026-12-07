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
