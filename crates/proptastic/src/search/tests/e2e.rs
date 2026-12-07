//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_search_ends_when_its_budget_is_spent_and_says_how_it_goes_each_second() {
    let dir = scratch();
    let settings = settings(&dir, &[("PROPTASTIC_BUDGET", "1500ms")]);
    fake::said();
    fake::stop(false);
    let armed = fake::armed("a search", 3, &settings, fake::COUNTERS, dir.join("fuzz"));
    assert_eq!(armed.most, None);
    let ended = searched(&armed, &[], |_| {
        fake::hit(0);
        std::thread::sleep(Duration::from_millis(5));
    });
    let said = fake::said();
    assert_eq!(said.len(), 1, "{said:?}");
    let counts: Vec<&str> = said[0].split('\t').collect();
    assert_eq!(counts[0], "PROGRESS");
    assert_eq!(counts[2], counts[1], "every try was valid");
    assert_eq!(counts[3..], ["1", "1", "1", "60"]);
    // A sleep runs long on some systems, so only that it ran on, not how far.
    assert!(ended.progress.tries > 10, "{:?}", ended.progress);
}

#[test]
fn stdio_stops_on_a_stop_line_its_thread_reads_and_starts_its_first_answer_on_a_line() {
    let stdio = armed::Stdio::listening_to(std::io::Cursor::new(b"STOP\n".to_vec()));
    let clock = std::time::Instant::now();
    while !stdio.stopping() && clock.elapsed() < Duration::from_secs(10) {
        std::thread::yield_now();
    }
    assert!(stdio.stopping());
    let unstopped = armed::Stdio::listening_to(std::io::Cursor::new(Vec::new()));
    std::thread::sleep(Duration::from_millis(20));
    assert!(!unstopped.stopping());
    assert_eq!(armed::answer(true, &["A", "b"]), "\nA\tb\n");
    assert_eq!(armed::answer(false, &["A", "b"]), "A\tb\n");
}
