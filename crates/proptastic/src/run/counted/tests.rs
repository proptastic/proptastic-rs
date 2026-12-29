use crate::source_line::after_line;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proptastic_files::choices::Choices;
use proptastic_files::corpus;
use proptastic_files::events::{self, Event, Leans};

use crate::checker::{Synchronous, now};
use crate::identity::Identity;
use crate::report::{ByValue, Through};
use crate::run::{Count, Run, Seeding};
use crate::settings::Settings;
use crate::visiting::{Keys, Search};
use crate::{
    Domain, Source, assume, at_least, booleans, classify, for_all, integers, lists, require,
    strings,
};

/// A fresh directory for one test's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-counted-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings `variables` give, the files going under `dir`, no corpus unless they say.
fn settings(dir: &Path, variables: &[(&str, &str)]) -> Result<Settings, String> {
    let mut map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
        ("PROPTASTIC_REPLAY".into(), "false".into()),
    ]);
    map.extend(
        variables
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string())),
    );
    Settings::read(&|name| map.get(name).cloned())
}

/// The test binary's id and the test's thread's name, which its property is known by.
fn id() -> String {
    let binary = crate::binary::binary_id(&crate::binary::Seen::here(), file!()).unwrap();
    format!("{binary} {}", std::thread::current().name().unwrap())
}

/// The test's own name, as a failure names its property.
fn name() -> String {
    id().rsplit("::").next().unwrap().to_string()
}

fn event(dir: &Path) -> Event {
    events::read(&dir.join("out"), &id()).unwrap().unwrap()
}

fn passed(dir: &Path) -> events::Passed {
    match event(dir) {
        Event::Passed(passed) => *passed,
        other => panic!("a pass: {other:?}"),
    }
}

/// The event of a property that failed with no counterexample, which says `failure` whole: why,
/// the names it's about, the tries that passed and those discarded.
fn inconclusive(dir: &Path, failure: &str) -> (String, Vec<String>, u64, u64) {
    let event = events::read_inconclusive(&dir.join("out"), &id())
        .unwrap()
        .unwrap();
    assert_eq!(event.rendered, failure);
    assert_eq!(
        event.stamp.edition,
        proptastic_files::manifest::Edition::Rust
    );
    assert!(id().ends_with(&event.stamp.property), "{event:?}");
    (event.why, event.names, event.tries, event.discarded)
}

/// A run of the property `p`, seeded 0x5eed, under `settings`.
fn run_of(settings: &Settings) -> Run {
    Run::new(
        Identity::of(Some("tests::p"), None, None, std::panic::Location::caller()).unwrap(),
        Seeding::of(Some(0x5eed), None),
        100,
        settings,
        String::new(),
    )
}

/// How a property over booleans seeded 0x5eed ended under `variables`, each try marking "one in
/// `every`" on every `every`th try; and how many tries it made.
fn one_in(dir: &Path, every: u32, variables: &[(&str, &str)]) -> (u32, Result<(), String>) {
    let tries = Cell::new(0);
    let label = format!("one in {every}");
    let ended = for_all(booleans())
        .seed(0x5eed)
        .allow("nondeterministic", "counts its checks")
        .run(settings(dir, variables), |_| {
            tries.set(tries.get() + 1);
            require(10, tries.get() % every == 0, &label);
        });
    (tries.get(), ended)
}

#[test]
fn a_share_at_least_the_one_asked_for_passes_once_it_s_sure() {
    // "two" comes up about one try in four: well clear of 10%, but 100 tries don't make that
    // sure to one in a billion, so the run draws on, and 200 do.
    let dir = scratch();
    let tries = Cell::new(0);
    let ended = for_all(1..=4_u32)
        .seed(0x5eed)
        .allow("nondeterministic", "counts its checks")
        .run(settings(&dir, &[]), |number| {
            tries.set(tries.get() + 1);
            require(10, number == 2, "two");
        });
    assert_eq!((tries.get(), ended), (200, Ok(())));
    let passed = passed(&dir);
    assert_eq!(passed.tries, 200);
    assert_eq!(passed.incomplete, None);
    assert_eq!(passed.statistics.len(), 1);
}

#[test]
fn a_share_surely_below_the_one_asked_for_fails_with_no_counterexample() {
    let dir = scratch();
    let tries = Cell::new(0);
    let ended = for_all(integers::<u32>().at_least(1).at_most(1_000))
        .seed(0x5eed)
        .run(settings(&dir, &[]), |number| {
            tries.set(tries.get() + 1);
            classify(number < 10, "under ten");
            require(10, number == 500, "five hundred");
        });
    let failure = ended.unwrap_err();
    assert_eq!(tries.get(), 400);
    assert_eq!(
        inconclusive(&dir, &failure),
        ("coverage".into(), vec!["five hundred".into()], 400, 0)
    );
    assert_eq!(
        failure,
        format!(
            "{} covered too little in 400 tries (seed 0x5eed)\n  too rare: \"five hundred\" in 1 \
             of 400 tries (0.25%), needs 10%\n  ! draw it more often: weighted(…), .edges(…), \
             average_size(…) or a domain of its own\n    or check one input you know every run: \
             .example(…), in place of require\n\n{}",
            name(),
            table(&failure),
        )
    );
    assert!(
        failure.contains("\n  classify        tries\n  under ten "),
        "{failure}"
    );
    assert!(
        failure.ends_with("\n  five hundred        1    0.3%"),
        "{failure}"
    );
}

/// The `classify` table a failure ends with: its lines from the one that starts it.
fn table(failure: &str) -> String {
    let at = failure.find("  classify").unwrap();
    failure[at..].to_string()
}

#[test]
fn a_share_at_the_threshold_draws_up_to_the_cap_then_is_incomplete() {
    // One try in 11 is about 9.1%, a hair above the threshold of 9%.
    let dir = scratch();
    let (tries, ended) = one_in(&dir, 11, &[]);
    assert_eq!((tries, ended), (6_400, Ok(())));
    let passed = passed(&dir);
    assert_eq!(passed.tries, 6_400);
    let incomplete = passed.incomplete.unwrap();
    assert_eq!(incomplete.len(), 1);
    let label = &incomplete[0];
    assert_eq!(label.label, "one in 11");
    assert_eq!((label.held, label.tries, label.needs), (581, 6_400, 10.0));
    assert_eq!(
        (label.leans, label.chance, label.certainty),
        (Leans::Neither, 1.0, 1e-9)
    );
    assert_eq!(passed.statistics.get("one in 11"), Some(&581));
}

#[test]
fn an_incomplete_share_is_said_under_the_pass() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[]).unwrap());
    let unsure = [crate::coverage::Unsure {
        label: "one in 11".into(),
        held: 581,
        tries: 6_400,
        asked: 10.0,
        leans_short: false,
        chance: 1.0,
    }];
    assert_eq!(
        run.incomplete(&unsure, 6_400),
        Ok(
            "p passed, but its coverage is incomplete after 6,400 tries (seed 0x5eed)\n  \
            incomplete: \"one in 11\" in 581 of 6,400 tries (9.08%), needs 10%\n     leaning: \
            neither way yet; a call needs 1 in 1,000,000,000\n  ! more tries settle it, \
            .tries(…), and so does drawing it more often: weighted(…), .edges(…),\n    \
            average_size(…), or a share asked for that the tries clear\n  ! \
            PROPTASTIC_INCOMPLETE=fail fails the property on it, as for CI"
                .into()
        )
    );
}

#[test]
fn an_incomplete_share_fails_when_asked() {
    let dir = scratch();
    let (tries, ended) = one_in(&dir, 11, &[("PROPTASTIC_INCOMPLETE", "fail")]);
    assert_eq!(tries, 6_400);
    assert_eq!(
        inconclusive(&dir, ended.as_ref().unwrap_err()),
        ("coverage".into(), vec!["one in 11".into()], 6_400, 0)
    );
    assert_eq!(
        ended,
        Err(format!(
            "{} failed: its coverage is incomplete after 6,400 tries (seed 0x5eed)\n  incomplete: \
             \"one in 11\" in 581 of 6,400 tries (9.08%), needs 10%\n     leaning: neither way \
             yet; a call needs 1 in 1,000,000,000\n  ! more tries settle it, .tries(…), and so \
             does drawing it more often: weighted(…), .edges(…),\n    average_size(…), or a \
             share asked for that the tries clear\n\n  classify     tries\n  one in 11      581    \
             9.1%  █▉",
            name()
        ))
    );
}

#[test]
fn a_looser_certainty_is_told_sooner() {
    let dir = scratch();
    let (tries, ended) = one_in(&dir, 5, &[("PROPTASTIC_CERTAINTY", "0.05")]);
    assert_eq!((tries, ended), (100, Ok(())));
    // One in five is 20%: at one in a billion, 400 tries aren't quite sure, and 800 are.
    let (tries, _) = one_in(&dir, 5, &[]);
    assert_eq!(tries, 800);
}

#[test]
fn a_share_unsure_at_the_tries_asked_for_draws_no_more_with_no_tries() {
    // With no tries asked for, as a replay asks, the corpus entries run and nothing new is drawn.
    let dir = scratch();
    let kept = corpus::dir(&dir.join("corpus"), &id());
    let shape = std::any::type_name::<crate::domains::Booleans>();
    let choices = Choices::parse("1/1").unwrap();
    corpus::add(&kept, &choices, "", &corpus::fingerprint(shape)).unwrap();
    let corpus = dir.join("corpus").display().to_string();
    let variables = [
        ("PROPTASTIC_TRIES", "0"),
        ("PROPTASTIC_CORPUS", corpus.as_str()),
    ];
    let (tries, ended) = one_in(&dir, 2, &variables);
    assert_eq!((tries, ended), (1, Ok(())));
    let incomplete = passed(&dir).incomplete.unwrap();
    assert_eq!((incomplete[0].held, incomplete[0].tries), (0, 1));
}

#[test]
fn a_share_surely_too_rare_fails_at_once_though_another_is_unsure() {
    let dir = scratch();
    let tries = Cell::new(0);
    let ended = for_all(booleans()).seed(0x5eed).run(
        settings(&dir, &[("PROPTASTIC_CERTAINTY", "0.05")]),
        |_| {
            tries.set(tries.get() + 1);
            require(50, true, "always");
            require(20, tries.get() % 11 == 0, "one in eleven");
            require(10, false, "never");
        },
    );
    assert_eq!(tries.get(), 100);
    let failure = ended.unwrap_err();
    // "never" is surely too rare at 100 tries, so the run draws no more for the label still unsure.
    assert!(
        failure.contains(
            " covered too little in 100 tries (seed 0x5eed)\n  too rare: \"never\" in 0 of 100 \
             tries (0%), needs 10%\n"
        ),
        "{failure}"
    );
}

#[test]
fn a_failure_while_drawing_more_for_a_share_fails_the_property() {
    let dir = scratch();
    let tries = Cell::new(0);
    let ended = for_all(booleans())
        .seed(0x5eed)
        .run(settings(&dir, &[]), |_| {
            tries.set(tries.get() + 1);
            require(10, tries.get() % 11 == 0, "one in eleven");
            assert!(tries.get() < 150, "try 150");
        });
    let failure = ended.unwrap_err();
    assert!(
        after_line(&failure, "tests.rs").starts_with("try 150\n\n"),
        "{failure}"
    );
    assert!(failure.contains(" failed after 150 tries "), "{failure}");
}

#[test]
fn every_label_counts_the_tries_that_ran_and_a_pass_records_them() {
    let dir = scratch();
    let ended = for_all(0..=9_u32)
        .seed(0x5eed)
        .tries(50)
        .run(settings(&dir, &[]), |digit| {
            classify(digit == 0, "zero");
            classify(digit == 9, "nine");
            assume(digit != 9);
            classify(digit % 2 == 0, "even");
        });
    assert_eq!(ended, Ok(()));
    let passed = passed(&dir);
    let statistics = passed.statistics;
    // A discarded try isn't counted, so "nine" never held on one that was.
    assert_eq!(statistics.len(), 3);
    assert_eq!(statistics["nine"], 0);
    let (zero, even) = (statistics["zero"], statistics["even"]);
    assert!(zero > 0 && even > zero && even < 50, "{zero} {even}");
    assert!(passed.discarded > 0);
}

#[test]
fn a_pass_prints_its_statistics_only_when_asked() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[("PROPTASTIC_STATISTICS", "on")]).unwrap());
    let count = Count {
        tried: 4,
        discarded: 1,
        ..Count::default()
    };
    assert_eq!(run.pass_statistics(&count), None);
    run.labels
        .borrow_mut()
        .add(vec![("small".into(), true), ("big".into(), false)]);
    assert_eq!(
        run.pass_statistics(&count),
        Some(
            "p passed 4 tries · 1 discarded\n  classify    tries\n  small           1   25.0%  \
             █████\n  big             0    0.0%"
                .into()
        )
    );
    let off = Run {
        statistics: false,
        ..run
    };
    assert_eq!(off.pass_statistics(&count), None);
}

#[test]
fn a_failure_ends_with_what_its_tries_counted() {
    let dir = scratch();
    let ended = for_all(0..=9_u32)
        .seed(0x5eed)
        .run(settings(&dir, &[]), |digit| {
            classify(digit < 5, "low");
            classify(digit == 7, "seven");
            assert!(digit != 7, "seven");
        });
    let failure = ended.unwrap_err();
    let Event::Failed(failed) = event(&dir) else {
        panic!("a failure");
    };
    let statistics = failed.statistics.unwrap();
    // The failing try's labels are counted too.
    assert_eq!(statistics["seven"], 1);
    let low = statistics["low"];
    let tries = failed.tries.unwrap();
    let share = crate::shares::one_place(100.0 * low as f64 / tries as f64);
    let line = format!("\n\n  classify    tries\n  low         {low:>5} {share:>6}%  ");
    assert!(failure.contains(&line), "{failure}");
    assert!(failed.rendered.contains(&line), "{}", failed.rendered);
}

#[test]
fn a_failure_with_no_labels_has_no_table() {
    let dir = scratch();
    let ended = for_all(0..=9_u32)
        .seed(0x5eed)
        .run(settings(&dir, &[]), |digit| assert!(digit != 7, "seven"));
    assert!(!ended.unwrap_err().contains("classify"));
}

#[test]
fn most_tries_discarded_fail_the_filter_check() {
    let dir = scratch();
    let ended = for_all(integers::<u32>())
        .seed(0x5eed)
        .run(settings(&dir, &[]), |number| assume(number % 64 == 0));
    let failure = ended.unwrap_err();
    let (why, names, tries, discarded) = inconclusive(&dir, &failure);
    assert_eq!(
        (why.as_str(), names),
        ("healthCheck", vec!["filter".into()])
    );
    assert_eq!(tries + discarded, 99, "the draws before the one judged on");
    let header = format!("{} failed a health check (seed 0x5eed)\n  filter: ", name());
    assert!(failure.starts_with(&header), "{failure}");
    assert!(
        failure.ends_with(
            " of the first 100 tries were discarded, over 3 in 4\n  ! build values that meet \
             the filter, in place of discarding the rest\n  ! or say why it's fine: \
             .allow(\"filter\", \"…\")"
        ),
        "{failure}"
    );
}

#[test]
fn a_filter_rejecting_most_values_fails_the_filter_check() {
    let dir = scratch();
    let tens = integers::<u32>()
        .at_least(1)
        .at_most(1_000)
        .filter(|number| number % 10 == 0);
    let ended = for_all(tens).seed(0x5eed).run(settings(&dir, &[]), |_| {});
    let failure = ended.unwrap_err();
    assert!(
        failure.contains("\n  filter: filters rejected "),
        "{failure}"
    );
}

#[test]
fn draws_of_too_many_choices_fail_the_large_check() {
    let dir = scratch();
    let ended = for_all(lists(booleans()).of_size(at_least(10_001)))
        .seed(0x5eed)
        .tries(30)
        .run(settings(&dir, &[]), |_| {});
    let failure = ended.unwrap_err();
    assert!(
        failure.contains(
            "\n  large: 30 of the first 30 draws took over 10,000 choices each, over 1 in 4\n  ! \
             bound the sizes: .of_size(at_most(…)), .of_length(at_most(…)) or average_size(…)\n  \
             ! or say why it's fine: .allow(\"large\", \"…\")"
        ),
        "{failure}"
    );
}

#[test]
fn an_allowed_check_isn_t_made() {
    let dir = scratch();
    let tens = integers::<u32>()
        .at_least(1)
        .at_most(1_000)
        .filter(|number| number % 10 == 0);
    let ended = for_all(tens)
        .seed(0x5eed)
        .allow("filter", "the test says so")
        .run(settings(&dir, &[]), |number| assert_eq!(number % 10, 0));
    assert_eq!(ended, Ok(()));
}

#[test]
fn a_healthy_run_passes() {
    let dir = scratch();
    let even = integers::<u32>().filter(|number| number % 2 == 0);
    let ended = for_all(even).seed(0x5eed).run(settings(&dir, &[]), |_| {});
    assert_eq!(ended, Ok(()));
}

#[test]
fn fewer_draws_than_the_window_are_judged_once_the_tries_are_done() {
    let dir = scratch();
    let discarding = |tries: u32| {
        let seen = Cell::new(0);
        let ended = for_all(integers::<u32>())
            .seed(0x5eed)
            .tries(tries)
            .allow("nondeterministic", "counts its checks")
            .run(settings(&dir, &[]), |_| {
                seen.set(seen.get() + 1);
                assume(seen.get() % 5 == 0);
            });
        (seen.get(), ended)
    };
    // Four tries in five discarded: 20 draws are judged, 15 aren't.
    let (seen, ended) = discarding(4);
    assert_eq!(seen, 20);
    let failure = ended.unwrap_err();
    assert!(
        failure.contains("\n  filter: 16 of the first 20 tries were discarded"),
        "{failure}"
    );
    let (seen, ended) = discarding(3);
    assert_eq!((seen, ended), (15, Ok(())));
}

#[test]
fn corpus_entries_and_examples_aren_t_health_checked() {
    let dir = scratch();
    let seen = Cell::new(0);
    let ended = for_all(integers::<u32>())
        .seed(0x5eed)
        .examples(0..200)
        .tries(0)
        .run(settings(&dir, &[]), |number| {
            seen.set(seen.get() + 1);
            assume(number % 64 == 0);
        });
    assert_eq!((seen.get(), ended), (200, Ok(())));
}

/// A number, one choice up to 99.
struct Hundred;

impl Domain<u64> for Hundred {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(99)
    }
}

#[test]
fn corpus_entries_aren_t_health_checked() {
    // Ninety entries, each discarded, run first: were they counted, the window's first 100 draws
    // would be nine tenths discarded.
    let dir = scratch();
    let kept = corpus::dir(&dir.join("corpus"), &id());
    let shape = std::any::type_name::<Hundred>();
    for number in 0..90 {
        let choices = Choices::parse(&format!("{number}/99")).unwrap();
        corpus::add(&kept, &choices, "", &corpus::fingerprint(shape)).unwrap();
    }
    let corpus = dir.join("corpus").display().to_string();
    let seen = Cell::new(0);
    let ended = for_all(Hundred)
        .seed(0x5eed)
        .allow("nondeterministic", "counts its checks")
        .run(settings(&dir, &[("PROPTASTIC_CORPUS", &corpus)]), |_| {
            seen.set(seen.get() + 1);
            assume(seen.get() > 90);
        });
    assert_eq!((seen.get(), ended), (190, Ok(())));
}

/// A digit, one choice up to 9, drawn in 1.1 seconds the first time.
struct Slow(Cell<bool>);

impl Domain<u64> for Slow {
    fn draw(&self, source: &mut Source) -> u64 {
        if !self.0.replace(true) {
            std::thread::sleep(std::time::Duration::from_millis(1_100));
        }
        source.choice(9)
    }
}

#[test]
#[should_panic(
    expected = "proptastic: .allow(…) names a health check, one of filter, large, slow or nondeterministic, not fast"
)]
fn only_the_checks_can_be_allowed() {
    let _ = for_all(booleans()).allow("fast", "why");
}

/// The tries of a run that made `tried` of them and discarded `discarded`, over `every` value when
/// it says.
fn made(tried: u32, discarded: u32, every: Option<Vec<Choices>>) -> crate::run::Tries {
    crate::run::Tries {
        stream: crate::source::SplitMix64(0),
        count: Count {
            tried,
            discarded,
            ..Count::default()
        },
        next: 0,
        health: crate::health::Health::new(Vec::new()),
        every,
        of_every: 0,
        visiting: None,
        targeting: crate::targeting::Targeting::new(0),
        targeted: 0,
        ran_out: false,
        passed: crate::health::Passed::default(),
        ran: Vec::new(),
    }
}

/// A byte or one of its ends is 256 values drawn 258 ways: the hint counts the ways, each a try
/// `.exhaustively()` runs, so it never says there are more values than there are (decision 196).
#[test]
fn the_hint_counts_the_ways_the_draws_go_not_their_values() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[]).unwrap());
    let byte_or_an_end = crate::one_of((integers::<u8>(), crate::elements([0u8, 255])));
    assert_eq!(
        run.pass_line(&made(300, 0, None), &byte_or_an_end)
            .as_deref(),
        Some("p passed 300 tries · this draws 258 ways: .exhaustively() checks them all")
    );
}

/// [`made`]'s tries, of `limit`, when the budget ran out first.
fn ran_out(tried: u32, limit: u32, every: Option<Vec<Choices>>) -> crate::run::Tries {
    let mut tries = made(tried, 0, every);
    tries.count.limit = limit;
    tries.ran_out = true;
    tries
}

#[test]
fn a_pass_says_it_ran_every_value_or_how_to_check_them_all() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[]).unwrap());
    let every = Some(Vec::new());
    assert_eq!(
        run.pass_line(&made(3, 1, every), &booleans()).as_deref(),
        Some("p passed all 3 ways it draws · 1 discarded")
    );
    let one = integers::<u8>().at_most(0);
    assert_eq!(run.pass_line(&made(0, 0, None), &one), None);
    assert_eq!(
        run.pass_line(&made(1, 0, None), &one).as_deref(),
        Some("p passed 1 try · this draws 1 way: .exhaustively() checks them all")
    );
    let digits = integers::<u8>().at_most(9);
    assert_eq!(run.pass_line(&made(9, 0, None), &digits), None);
    assert_eq!(
        run.pass_line(&made(10, 0, None), &digits).as_deref(),
        Some("p passed 10 tries · this draws 10 ways: .exhaustively() checks them all")
    );
    // Nor past the most `.exhaustively()` runs, however many it tried.
    let most = |most| integers::<u32>().at_least(1).at_most(most);
    assert_eq!(
        run.pass_line(&made(100_001, 0, None), &most(100_000))
            .as_deref(),
        Some("p passed 100,001 tries · this draws 100,000 ways: .exhaustively() checks them all")
    );
    assert_eq!(run.pass_line(&made(100_001, 0, None), &most(100_001)), None);
    // A stateful test's runs are never hinted to run exhaustively, as Java's aren't.
    let stateful = run_of(&settings(&dir, &[]).unwrap()).stateful(true);
    assert_eq!(stateful.pass_line(&made(10, 0, None), &digits), None);
}

#[test]
fn a_pass_whose_budget_ran_out_says_how_many_of_its_tries_it_made() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[("PROPTASTIC_BUDGET", "2s")]).unwrap());
    let digits = integers::<u8>().at_most(9);
    assert_eq!(
        run.budget_line(&ran_out(40, 1_000, None)),
        "proptastic: p passed 40 of 1,000 tries before its budget of 2s ran out\n"
    );
    assert_eq!(
        run.budget_line(&ran_out(0, 1, None)),
        "proptastic: p passed 0 of 1 try before its budget of 2s ran out\n"
    );
    assert_eq!(run.budget_line(&made(40, 0, None)), "");
    // It made fewer than it meant to, so it never says it ran every value, or hints to.
    assert_eq!(run.pass_line(&ran_out(10, 20, None), &digits), None);
    assert_eq!(
        run.pass_line(&ran_out(3, 20, Some(Vec::new())), &digits),
        None
    );
    let unbudgeted = run_of(&settings(&dir, &[]).unwrap());
    assert_eq!(unbudgeted.budget_line(&ran_out(40, 1_000, None)), "");
}

/// The sizes a pass's or a failure's event records, as `(row, p50, p90, p99)`.
fn sized(
    recorded: Option<std::collections::BTreeMap<String, events::Sizes>>,
) -> Vec<(String, u64, u64, u64)> {
    recorded
        .unwrap_or_default()
        .into_iter()
        .map(|(row, said)| (row, said.p50, said.p90, said.p99))
        .collect()
}

#[test]
fn a_pass_records_the_sizes_of_each_draw_and_what_s_inside_it() {
    let dir = scratch();
    let draws = (
        lists(strings().of_length(2)).of_size(3),
        strings().of_length(4),
        booleans(),
    );
    let ended = for_all(draws)
        .seed(0x5eed)
        .tries(20)
        .run(settings(&dir, &[]), |_| {});
    assert_eq!(ended, Ok(()));
    assert_eq!(
        sized(passed(&dir).sizes),
        [
            ("strings in value 1 of 3".into(), 2, 2, 2),
            ("value 1 of 3".into(), 3, 3, 3),
            ("value 2 of 3".into(), 4, 4, 4),
        ]
    );
}

#[test]
fn a_pass_with_nothing_sized_records_no_sizes() {
    let dir = scratch();
    let ended = for_all(booleans())
        .seed(0x5eed)
        .run(settings(&dir, &[]), |_| {});
    assert_eq!(ended, Ok(()));
    assert_eq!(passed(&dir).sizes, None);
}

#[test]
fn only_the_tries_that_ran_count_their_sizes() {
    let dir = scratch();
    let ended = for_all(lists(booleans()).of_size(..=1).average_size(0.5))
        .seed(0x5eed)
        .run(settings(&dir, &[]), |list| assume(list.is_empty()));
    assert_eq!(ended, Ok(()));
    let passed = passed(&dir);
    assert!(passed.discarded > 0);
    assert_eq!(sized(passed.sizes), [("the value".into(), 0, 0, 0)]);
}

#[test]
fn a_pass_prints_its_sizes_under_its_labels_only_when_asked() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[("PROPTASTIC_STATISTICS", "on")]).unwrap());
    let count = Count {
        tried: 1,
        ..Count::default()
    };
    let mut source = Source::random(1);
    let _ = source.draw(lists(booleans()).of_size(2));
    run.sizes.borrow_mut().add(source.sizes(), 1);
    let sizes = "  sizes          p50   p90   p99\n  the value        2     2     2";
    assert_eq!(
        run.pass_statistics(&count),
        Some(format!("p passed 1 try\n{sizes}"))
    );
    run.labels.borrow_mut().add(vec![("pair".into(), true)]);
    assert_eq!(
        run.pass_statistics(&count),
        Some(format!(
            "p passed 1 try\n  classify    tries\n  pair            1  100.0%  \
             ████████████████████\n{sizes}"
        ))
    );
    let off = Run {
        statistics: false,
        ..run
    };
    assert_eq!(off.pass_statistics(&count), None);
}

#[test]
fn a_failure_s_sizes_go_under_its_classify_table() {
    let dir = scratch();
    let ended =
        for_all(lists(booleans()).of_size(3))
            .seed(0x5eed)
            .run(settings(&dir, &[]), |list| {
                classify(list[0], "first true");
                assert!(!list[0], "first true");
            });
    let failure = ended.unwrap_err();
    let sizes = "\n\n  sizes          p50   p90   p99\n  the value        3     3     3";
    assert!(failure.ends_with(sizes), "{failure}");
    assert!(failure.contains("\n\n  classify "), "{failure}");
    let Event::Failed(failed) = event(&dir) else {
        panic!("a failure");
    };
    assert_eq!(sized(failed.sizes), [("the value".into(), 3, 3, 3)]);
}

#[test]
fn a_failure_with_no_labels_prints_no_sizes_but_records_them() {
    let dir = scratch();
    let ended = for_all(lists(booleans()).of_size(3))
        .seed(0x5eed)
        .run(settings(&dir, &[]), |list| assert!(!list[0], "first true"));
    let failure = ended.unwrap_err();
    assert!(!failure.contains("  sizes "), "{failure}");
    let Event::Failed(failed) = event(&dir) else {
        panic!("a failure");
    };
    assert_eq!(sized(failed.sizes), [("the value".into(), 3, 3, 3)]);
}

#[test]
fn a_coverage_failure_ends_with_the_sizes() {
    let dir = scratch();
    let sizes = "\n\n  sizes          p50   p90   p99\n  the value        1     1     1";
    let too_rare = for_all(lists(booleans()).of_size(1))
        .seed(0x5eed)
        .run(settings(&dir, &[]), |_| require(10, false, "never"));
    let failure = too_rare.unwrap_err();
    assert!(failure.ends_with(sizes), "{failure}");
    let tries = Cell::new(0);
    let incomplete = for_all(lists(booleans()).of_size(1)).seed(0x5eed).run(
        settings(&dir, &[("PROPTASTIC_INCOMPLETE", "fail")]),
        |_| {
            tries.set(tries.get() + 1);
            require(10, tries.get() % 11 == 0, "one in 11");
        },
    );
    let failure = incomplete.unwrap_err();
    assert!(failure.ends_with(sizes), "{failure}");
}

#[test]
fn a_budget_that_ran_out_draws_no_more_tries_for_a_share_still_unsure() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[]).unwrap());
    {
        let mut labels = run.labels.borrow_mut();
        labels.required.push(("half".into(), 50.0));
        for held in [true, false].repeat(5) {
            labels.add(vec![("half".into(), held)]);
        }
    }
    let mut tries = ran_out(10, 100, None);
    let mut checked = 0;
    let booleans = booleans();
    let shown = Through::<_, ByValue>::new(&booleans);
    let mut check = Synchronous(|_| checked += 1);
    let incomplete = now(run.covered(&mut tries, &shown, &[], &mut check));
    assert_eq!(incomplete.unwrap().unwrap().len(), 1);
    assert_eq!((tries.count.limit, checked), (100, 0));
}

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;

#[test]
fn a_property_that_gives_up_says_what_discarded_the_most() {
    let dir = scratch();
    let ended = for_all(integers::<u32>())
        .tries(3)
        .allow("filter", "this is the run that gives up")
        .run(settings(&dir, &[]), |_| assume(false));
    assert_eq!(
        inconclusive(&dir, &ended.unwrap_err()),
        ("gaveUp".into(), vec!["assume".into()], 0, 31)
    );
}

#[test]
fn a_failure_with_no_counterexample_is_written_plain_with_its_rerun_line() {
    let dir = scratch();
    let variables = [
        ("PROPTASTIC_COLOR", "always"),
        ("PROPTASTIC_COMMANDS", "proptastic"),
    ];
    let ended = for_all(integers::<u32>())
        .seed(0x5eed)
        .run(settings(&dir, &variables), |number| {
            assume(number % 64 == 0)
        });
    assert!(ended.unwrap_err().contains('\u{1b}'));
    let event = events::read_inconclusive(&dir.join("out"), &id())
        .unwrap()
        .unwrap();
    assert!(!event.rendered.contains('\u{1b}'), "{}", event.rendered);
    assert_eq!(event.seed, "0x5eed");
}

#[test]
fn a_pass_in_every_state_says_how_many_or_how_many_so_far() {
    let dir = scratch();
    let run = run_of(&settings(&dir, &[("PROPTASTIC_BUDGET", "2s")]).unwrap());
    let one = || {
        let mut tries = made(4, 0, None);
        tries.visiting = Some(Search::of_at_most(Keys::new(|n: &u8| *n), 10));
        tries
    };
    assert_eq!(
        run.pass_line(&one(), &booleans()).as_deref(),
        Some("p passed in every state: 1, the furthest 0 steps in")
    );
    assert_eq!(run.budget_line(&one()), "");
    let mut ran_out = one();
    ran_out.ran_out = true;
    assert_eq!(run.pass_line(&ran_out, &booleans()), None);
    assert_eq!(
        run.budget_line(&ran_out),
        "proptastic: p passed in 1 state so far, before its budget of 2s ran out\n"
    );
}
