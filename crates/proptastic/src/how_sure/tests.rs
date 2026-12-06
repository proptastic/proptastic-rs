use std::sync::Arc;

use super::*;

/// The long form for 1,000 tries, as the Java edition printed it under `PROPTASTIC_EXPLAIN=1` in
/// the guide "How sure is a pass?", and as the CLI's `explain` holds it.
const THOUSAND_TRIES: &str =
    "    the tries: 1,000, drawn at random, and none failed. Examples and corpus
      entries were chosen, not drawn, so they aren't counted.
    the bound: if 0.299% of inputs drawn this way failed, all 1,000 tries would
      pass only 5% of the time, and less often if more failed. So, at 95%
      confidence, under 0.299% fail, shown rounded up as 0.3%. That's
      1 - 0.05^(1/1000), about 3/1000: the rule of three.
    drawn this way: from this property's domains, which draw small values and
      each domain's edges most often. The bound says nothing of inputs they
      never draw, nor of how often real use meets any input.
    edge cases: a value outside the domains, or one they seldom draw, may never
      have been tried: widen them, or add it with .edges(…) or .example(…).
    shrinking: only runs after a failure, so it has no part in a pass.";

#[test]
fn the_long_form_is_the_java_editions_word_for_word() {
    assert_eq!(explained(1_000, Unit::Tries).join("\n"), THOUSAND_TRIES);
}

#[test]
fn the_line_says_what_was_counted_and_the_bound_rounded_up() {
    assert_eq!(
        line(100, Unit::Tries).unwrap(),
        "  how sure: 0 of 100 tries failed, so under 3% of inputs drawn this way fail it (95% \
         confidence)"
    );
    assert_eq!(
        line(1, Unit::Runs).unwrap(),
        "  how sure: 0 of 1 run failed, so under 95% of runs drawn this way fail it (95% \
         confidence)"
    );
    assert_eq!(
        line(1_000, Unit::ThreadedRuns).unwrap(),
        "  how sure: 0 of 1,000 runs failed, so under 0.3% of runs drawn this way fail it (95% \
         confidence)"
    );
    assert_eq!(line(0, Unit::Tries), None);
}

#[test]
fn each_unit_has_its_name_in_the_event() {
    let names = [Unit::Tries, Unit::Runs, Unit::ThreadedRuns].map(Unit::json);
    assert_eq!(names, ["tries", "runs", "threadedRuns"]);
}

#[test]
fn the_bound_is_one_less_the_chance_all_would_pass() {
    assert!((bound(1) - 0.95).abs() < 1e-12);
    assert!((bound(100) - 0.029_513_05).abs() < 1e-8, "{}", bound(100));
}

#[test]
fn runs_of_steps_say_what_a_run_is_and_what_they_draw() {
    let runs = explained(100, Unit::Runs).join("\n");
    assert!(
        runs.starts_with(
            "    the runs: 100, drawn at random, each a whole sequence of steps, and none\n"
        ),
        "{runs}"
    );
    assert!(!runs.contains("the schedules:"), "{runs}");
    assert!(runs.contains("all 100 runs would pass"), "{runs}");
    assert!(
        runs.contains("    drawn this way: steps and their arguments as this property draws"),
        "{runs}"
    );
    assert!(
        runs.contains("    edge cases: a step or an argument the steps never draw"),
        "{runs}"
    );
    assert!(!runs.contains("inputs"), "{runs}");
}

#[test]
fn runs_on_threads_say_the_schedules_were_searched() {
    let lines = explained(5, Unit::ThreadedRuns).join("\n");
    assert!(
        lines.starts_with("    the runs: 5, drawn at random, each a sequence of steps for every"),
        "{lines}"
    );
    assert!(
        lines.contains("\n    the schedules: every schedule"),
        "{lines}"
    );
    assert!(lines.contains("all 5 runs would pass"), "{lines}");
    assert!(lines.contains("That's 1 - 0.05^(1/5)."), "{lines}");
    assert!(!lines.contains("rule of three"), "{lines}");
}

#[test]
fn the_rule_of_three_is_said_from_twenty_draws() {
    let words = |passed| explained(passed, Unit::Tries).join(" ");
    let nineteen = words(19).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(nineteen.contains("1 - 0.05^(1/19). drawn"), "{nineteen}");
    let twenty = words(20).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(twenty.contains("about 3/20: the rule of three"), "{twenty}");
}

#[test]
fn one_draw_is_the_one_try() {
    let one = explained(1, Unit::Tries).join(" ");
    assert!(one.contains("the one try would pass"), "{one}");
    assert!(one.contains("the tries: 1, drawn"), "{one}");
}

#[test]
fn a_fact_wraps_a_word_that_would_pass_eighty_columns() {
    // `    key: ` is nine columns, so 71 letters reach the 80th.
    let fits = fact("key", &"a".repeat(71));
    assert_eq!(fits, [format!("    key: {}", "a".repeat(71))]);
    let to_the_edge = fact("key", &format!("{} b", "a".repeat(69)));
    assert_eq!(to_the_edge, [format!("    key: {} b", "a".repeat(69))]);
    let one_more = fact("key", &format!("{} b c", "a".repeat(70)));
    assert_eq!(
        one_more,
        [
            format!("    key: {}", "a".repeat(70)),
            "      b c".to_string()
        ]
    );
}

#[test]
fn a_pass_tells_the_line_then_the_long_form_then_the_guide_once() {
    let pointed = Pointed::new();
    let first = told(1_000, Unit::Tries, true, &pointed);
    let line = line(1_000, Unit::Tries).unwrap();
    let why = "       why: https://docs.proptastic.io/concepts/how-sure-is-a-pass/";
    assert_eq!(first, format!("\n{line}\n{THOUSAND_TRIES}\n{why}"));
    let second = told(1_000, Unit::Tries, false, &pointed);
    assert_eq!(second, format!("\n{line}"));
}

#[test]
fn a_pass_with_no_random_try_tells_nothing_and_keeps_the_guide() {
    let pointed = Pointed::new();
    assert_eq!(told(0, Unit::ThreadedRuns, true, &pointed), "");
    assert!(told(3, Unit::ThreadedRuns, false, &pointed).ends_with(GUIDE));
}

#[test]
fn the_guide_is_pointed_to_once_whichever_thread_asks_first() {
    let pointed = Arc::new(Pointed::new());
    let asking: Vec<_> = (0..8)
        .map(|_| {
            let pointed = Arc::clone(&pointed);
            std::thread::spawn(move || pointed.once())
        })
        .collect();
    let said: Vec<String> = asking
        .into_iter()
        .filter_map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(said, [format!("       why: {GUIDE}")]);
}
