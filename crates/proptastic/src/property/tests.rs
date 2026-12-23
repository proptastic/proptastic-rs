use crate::source_line::after_line;
use std::collections::{BTreeMap, HashMap};
use std::panic::{self, AssertUnwindSafe};
use std::thread;

use super::*;
use crate::assume;
use crate::run::{counted, failure, fnv1a, grouped, stream_seed};
use crate::source::mixed;
use crate::{Domain, Source};

/// A digit, one choice up to 9.
struct Digits;

impl Domain<u64> for Digits {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(9)
    }
}

/// Any 64-bit number, one choice.
struct Numbers;

impl Domain<u64> for Numbers {
    fn draw(&self, source: &mut Source) -> u64 {
        source.choice(u64::MAX)
    }
}

/// The settings `variables` give, the files going to a directory of the tests' own and no corpus
/// kept unless they say.
fn settings(variables: &[(&str, &str)]) -> Result<Settings, String> {
    let dir = std::env::temp_dir().join(format!("proptastic-property-{}", std::process::id()));
    let mut map: HashMap<String, String> = HashMap::from([
        ("PROPTASTIC_DIR".into(), dir.display().to_string()),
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

/// What a property over `Numbers` hands its check, under `variables`, and how it ended.
fn drawn(
    property: Property<u64, Numbers>,
    variables: &[(&str, &str)],
) -> (Vec<u64>, Result<(), String>) {
    let mut values = Vec::new();
    let property = property.allow("nondeterministic", "counts its checks");
    let ended = property.run(settings(variables), |value| values.push(value));
    (values, ended)
}

/// The values a property seeded `seed` draws on a thread named `name`.
fn drawn_on(name: &str, seed: u64) -> Vec<u64> {
    let property = for_all(Numbers).seed(seed).tries(20);
    let run = move || drawn(property, &[]).0;
    thread::Builder::new()
        .name(name.into())
        .spawn(run)
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn a_passing_property_makes_its_tries() {
    let (values, ended) = drawn(for_all(Numbers).tries(37), &[]);
    assert_eq!(ended, Ok(()));
    assert_eq!(values.len(), 37);
    let (values, _) = drawn(for_all(Numbers), &[]);
    assert_eq!(values.len(), 100);
}

#[test]
fn the_variable_s_tries_win_over_the_chain_s() {
    let (values, _) = drawn(for_all(Numbers).tries(37), &[("PROPTASTIC_TRIES", "5")]);
    assert_eq!(values.len(), 5);
    let (values, _) = drawn(for_all(Numbers).tries(37), &[("PROPTASTIC_PROFILE", "pr")]);
    assert_eq!(values.len(), 37);
}

#[test]
fn a_seed_draws_the_same_values_each_run() {
    let seeded = || drawn(for_all(Numbers).seed(0x5eed).tries(20), &[]).0;
    assert_eq!(seeded(), seeded());
    let other = drawn(for_all(Numbers).seed(0x5eee).tries(20), &[]).0;
    assert_ne!(seeded(), other);
    let fresh = || drawn(for_all(Numbers).tries(20), &[]).0;
    assert_ne!(fresh(), fresh());
}

#[test]
fn each_try_draws_afresh() {
    let (values, _) = drawn(for_all(Numbers).seed(1).tries(20), &[]);
    let mut distinct = values.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert!(distinct.len() > 15, "{values:?}");
}

#[test]
fn the_chain_s_seed_wins_over_the_variable_s() {
    let chain = drawn(for_all(Numbers).seed(1).tries(20), &[]).0;
    let both = drawn(
        for_all(Numbers).seed(1).tries(20),
        &[("PROPTASTIC_SEED", "0x2")],
    )
    .0;
    assert_eq!(chain, both);
    let variable = drawn(for_all(Numbers).tries(20), &[("PROPTASTIC_SEED", "0x2")]).0;
    let seeded = drawn(for_all(Numbers).seed(2).tries(20), &[]).0;
    assert_eq!(variable, seeded);
}

#[test]
fn the_stream_is_keyed_on_the_test_s_name_not_its_module() {
    let here = drawn_on("cart::tests::sorts", 7);
    assert_eq!(here, drawn_on("copy::cart::sorts", 7));
    assert_eq!(here, drawn_on("sorts", 7));
    assert_ne!(here, drawn_on("cart::tests::sums", 7));
}

#[test]
fn the_stream_mixes_the_seed_and_the_name() {
    assert_eq!(fnv1a(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(
        stream_seed(0, ""),
        mixed(mixed(0x012E_7177).wrapping_add(fnv1a("")))
    );
    assert_eq!(
        stream_seed(0x5eed, "sorts"),
        mixed(mixed(0x5eed ^ 0x012E_7177).wrapping_add(fnv1a("sorts")))
    );
}

#[test]
fn a_failure_says_its_message_then_the_property_tries_and_seed() {
    let mut calls = 0;
    // Not shrunk, so the message is the third call's.
    let unshrunk = settings(&[("PROPTASTIC_SHRINK", "false")]);
    let ended = for_all(Numbers).seed(0x5eed).run(unshrunk, |_| {
        calls += 1;
        assert!(calls < 3, "call {calls}");
    });
    assert_eq!(
        ended.map_err(|failure| headed(after_line(&failure, "tests.rs"))),
        Err(
            "call 3\n\na_failure_says_its_message_then_the_property_tries_and_seed failed after 3 \
             tries (seed 0x5eed)"
                .into()
        )
    );
    let ended = for_all(Numbers)
        .seed(0xabc)
        .run(settings(&[]), |_| fail("at once"));
    assert_eq!(
        ended.map_err(|failure| headed(after_line(&failure, "tests.rs"))),
        Err(
            "at once\n\na_failure_says_its_message_then_the_property_tries_and_seed failed after \
             1 try (seed 0xabc)"
                .into()
        )
    );
}

#[test]
fn a_failure_s_seed_is_the_variable_s_when_the_chain_has_none() {
    let ended = for_all(Numbers).run(settings(&[("PROPTASTIC_SEED", "0xF00D")]), |_| fail("no"));
    assert!(headed(&ended.unwrap_err()).ends_with("(seed 0xf00d)"));
}

#[test]
fn an_err_fails_the_property_with_its_debug_text() {
    let ended = for_all(Numbers)
        .seed(1)
        .run(settings(&[]), |n| if n > 0 { Err(n) } else { Ok(()) });
    let failure = ended.unwrap_err();
    assert!(failure.contains("\n\nan_err_fails_the_property_with_its_debug_text failed after"));
    let returned: u64 = failure.split("\n\n").next().unwrap().parse().unwrap();
    assert!(returned > 0);
}

#[test]
fn examples_run_first_in_order_and_don_t_count_as_tries() {
    let property = for_all(Numbers)
        .example(10_u64.pow(19))
        .examples([10_u64.pow(19) + 1, 10_u64.pow(19) + 2])
        .tries(4);
    let (values, ended) = drawn(property, &[]);
    assert_eq!(ended, Ok(()));
    assert_eq!(values.len(), 7);
    assert_eq!(
        values[..3],
        [10_u64.pow(19), 10_u64.pow(19) + 1, 10_u64.pow(19) + 2]
    );
}

#[test]
fn with_no_tries_only_the_examples_run() {
    let (values, _) = drawn(for_all(Numbers).example(3).tries(0), &[]);
    assert_eq!(values, [3]);
    let (values, _) = drawn(for_all(Numbers).example(3), &[("PROPTASTIC_TRIES", "0")]);
    assert_eq!(values, [3]);
}

#[test]
fn a_failing_example_says_which_and_where_it_came_from() {
    let property = for_all(Digits)
        .examples([1, 2, 3])
        .via("issue 12")
        .example(4);
    let ended = property.run(settings(&[]), |n| assert_ne!(n, 3, "three"));
    let failure = headed(&ended.unwrap_err());
    assert!(
        failure.ends_with(
            "\n\na_failing_example_says_which_and_where_it_came_from failed on example 3 of 4 \
             (via \"issue 12\")"
        ),
        "{failure}"
    );
    let ended = for_all(Digits)
        .example(5)
        .run(settings(&[]), |_| fail("five"));
    assert_eq!(
        ended.map_err(|failure| headed(after_line(&failure, "tests.rs"))),
        Err(
            "five\n\na_failing_example_says_which_and_where_it_came_from failed on example 1 of 1"
                .into()
        )
    );
}

#[test]
fn an_example_the_property_isn_t_about_is_skipped() {
    let mut checked = Vec::new();
    let ended = for_all(Digits)
        .examples([1, 2, 3])
        .tries(0)
        .run(settings(&[]), |n| {
            assume(n != 2);
            checked.push(n);
        });
    assert_eq!(ended, Ok(()));
    assert_eq!(checked, [1, 3]);
}

#[test]
fn a_discarded_try_isn_t_counted() {
    let mut calls = 0;
    let mut passed = 0;
    let ended = for_all(Numbers)
        .tries(10)
        .allow("nondeterministic", "counts its checks")
        .run(settings(&[]), |_| {
            calls += 1;
            assume(calls % 2 == 0);
            passed += 1;
        });
    assert_eq!(ended, Ok(()));
    assert_eq!((calls, passed), (20, 10));
}

#[test]
fn a_property_whose_tries_are_all_discarded_gives_up() {
    let mut calls = 0;
    let ended = for_all(Numbers).tries(3).run(settings(&[]), |_| {
        calls += 1;
        assume(false);
    });
    assert_eq!(calls, 31);
    assert_eq!(
        ended,
        Err(
            "proptastic: a_property_whose_tries_are_all_discarded_gives_up gave up after 31 \
             tries: assume rejected 100% of them (31), so only 0 were checked.\nBuild values \
             that meet it, in place of discarding the rest: combine domains so every value \
             qualifies, as in\n  for_all(domain_of((integers(), integers()), |(a, b)| \
             (a.min(b), a.max(b))))"
                .into()
        )
    );
}

#[test]
fn giving_up_counts_the_tries_checked() {
    let mut calls = 0;
    let ended = for_all(Numbers).tries(2).run(settings(&[]), |_| {
        calls += 1;
        assume(calls == 1);
    });
    let failure = ended.unwrap_err();
    assert!(
        failure.contains(
            "gave up after 22 tries: assume rejected 95% of them (21), so only 1 was checked."
        ),
        "{failure}"
    );
    // A run allowed to discard still gives up (decision 46).
    let mut calls = 0;
    let allowed = for_all(Numbers)
        .tries(200)
        .allow("filter", "it discards on purpose");
    let ended = allowed.run(settings(&[]), |_| {
        calls += 1;
        assume(calls <= 3);
    });
    let failure = ended.unwrap_err();
    assert!(
        failure.contains("gave up after 2,004 tries: assume rejected 100% of them (2,001), so only 3 were checked."),
        "{failure}"
    );
}

#[test]
fn a_property_given_up_on_rounds_its_share() {
    let run = crate::run::Run::new(
        Identity::of(Some("p"), None, None, Location::caller()).unwrap(),
        crate::run::Seeding::of(Some(0), None),
        3,
        &settings(&[]).unwrap(),
        String::new(),
    );
    let assumed = |count| BTreeMap::from([("assume", count)]);
    assert!(
        run.gave_up(&assumed(31), 3)
            .contains("rejected 91% of them (31), so only 3 were")
    );
    assert!(
        run.gave_up(&assumed(1), 1)
            .contains("after 2 tries: assume rejected 50% of them (1)")
    );
    assert!(
        run.gave_up(&assumed(2), 1)
            .contains("rejected 67% of them (2)")
    );
    let both = BTreeMap::from([("a filter", 6), ("assume", 3)]);
    assert!(
        run.gave_up(&both, 1)
            .contains("gave up after 10 tries: a filter rejected 60% of them (6), so only 1 was")
    );
    let tied = BTreeMap::from([("a filter", 3), ("assume", 3)]);
    assert!(run.gave_up(&tied, 0).contains("a filter rejected 50%"));
}

#[test]
fn a_bad_setting_stops_the_property_before_it_runs() {
    let mut calls = 0;
    let ended = for_all(Numbers).run(settings(&[("PROPTASTIC_TRIES", "many")]), |_| calls += 1);
    assert_eq!(calls, 0);
    assert!(
        ended
            .unwrap_err()
            .starts_with("proptastic: PROPTASTIC_TRIES is many")
    );
}

#[test]
fn a_property_on_a_thread_the_test_started_needs_an_id() {
    let unnamed = thread::spawn(|| for_all(Numbers).tries(3).run(settings(&[]), |_| ()));
    let ended = unnamed.join().unwrap();
    assert!(
        ended
            .unwrap_err()
            .starts_with("proptastic: this property runs on a thread the test started"),
    );
    let named = thread::spawn(|| {
        for_all(Numbers)
            .id("totals")
            .seed(7)
            .tries(20)
            .run(settings(&[]), |_| fail("bad"))
    });
    let failure = named.join().unwrap().unwrap_err();
    assert_eq!(
        headed(after_line(&failure, "tests.rs")),
        "bad\n\ntotals failed after 1 try (seed 0x7)"
    );
    let keyed = thread::spawn(|| drawn(for_all(Numbers).id("sorts").seed(7).tries(20), &[]).0);
    assert_eq!(keyed.join().unwrap(), drawn_on("cart::sorts", 7));
}

#[test]
fn a_property_keeps_where_it_was_started() {
    let line = line!() + 1;
    let property = for_all(Numbers);
    assert_eq!(property.at.file(), file!());
    assert_eq!(property.at.line(), line);
}

#[test]
fn via_before_any_example_is_refused() {
    let refused = panic::catch_unwind(|| for_all(Numbers).via("issue 12"))
        .err()
        .unwrap();
    assert_eq!(
        refused.downcast_ref::<&str>(),
        Some(&"proptastic: .via(…) says where an example came from: put it after .example(…)")
    );
}

#[test]
fn an_id_that_isn_t_one_is_refused() {
    let refused = panic::catch_unwind(|| for_all(Numbers).id("a b"))
        .err()
        .unwrap();
    let said = refused.downcast_ref::<String>().unwrap();
    assert!(
        said.starts_with("proptastic: .id(\"a b\") isn't an id"),
        "{said}"
    );
}

#[test]
fn a_property_built_to_abort_is_refused() {
    let property = for_all(Numbers);
    let refused = property.begun_built(true, settings(&[])).err().unwrap();
    assert!(refused.starts_with("proptastic: this test is built with panic = \"abort\""));
    assert!(property.begun_built(false, settings(&[])).is_ok());
    assert_eq!(unwinds(false), Ok(()));
    let refused = unwinds(true).unwrap_err();
    assert!(
        refused.starts_with("proptastic: this test is built with panic = \"abort\""),
        "{refused}"
    );
}

#[test]
fn check_panics_with_the_failure() {
    let failed = panic::catch_unwind(AssertUnwindSafe(|| {
        for_all(Numbers).seed(0x5eed).check(|_| fail("always"));
    }));
    let payload = failed.err().unwrap();
    // Plain, whatever colour the tests' own environment asks for.
    let plain = crate::colour::stripped(payload.downcast_ref::<String>().unwrap());
    // A refusal of the tests' own settings is proptastic's, with no source line.
    let said = &headed(if plain.starts_with("proptastic: ") {
        &plain
    } else {
        after_line(&plain, "tests.rs")
    });
    // After 1 try, or on the counterexample an earlier run of this test saved, as the settings in
    // the tests' own environment say.
    let failed = ["after 1 try", "on its saved counterexample"]
        .map(|how| format!("always\n\ncheck_panics_with_the_failure failed {how} (seed 0x5eed)"));
    assert!(
        failed.contains(said) || said.starts_with("proptastic: PROPTASTIC_"),
        "{said}"
    );
}

#[test]
fn a_failure_s_message_loses_only_its_blank_lines_at_the_ends() {
    assert_eq!(failure("boom", "h"), "boom\n\nh");
    assert_eq!(
        failure("\n \nboom\n\n  two\n\t\n", "h"),
        "boom\n\n  two\n\nh"
    );
    assert_eq!(failure("  indented  ", "h"), "  indented  \n\nh");
    assert_eq!(failure("", "h"), "h");
    assert_eq!(failure("\n  \n", "h"), "h");
}

#[test]
fn counts_read_as_a_person_would_say_them() {
    assert_eq!(counted(0, "try", "tries"), "0 tries");
    assert_eq!(counted(1, "try", "tries"), "1 try");
    assert_eq!(counted(2, "try", "tries"), "2 tries");
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1_000), "1,000");
    assert_eq!(grouped(123_456), "123,456");
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(grouped(u64::MAX), "18,446,744,073,709,551,615");
}

#[test]
fn a_fresh_seed_is_new_each_run() {
    assert_ne!(fresh_seed(), fresh_seed());
}

/// A failure's text up to its header: without the facts under it, each indented.
fn headed(failure: &str) -> String {
    let mut lines: Vec<&str> = failure.lines().collect();
    while lines.last().is_some_and(|line| line.starts_with(' ')) {
        lines.pop();
    }
    lines.join("\n")
}

/// Fails the try with `message`: a check that says it returns nothing, as a closure whose body is
/// only a `panic!` doesn't, its type falling back to `!` in edition 2024.
fn fail(message: &str) {
    panic!("{message}");
}

/// A bad seed's error, as a property started here reads it.
fn reseeded(property: &Property<u64, Numbers>, commands: Option<&str>) -> String {
    let refused = Refused::Seed {
        said: "5EED".into(),
        commands: commands.map(str::to_string),
        shaping: rerun::Shaping::default(),
    };
    property.reseeded(refused)
}

#[test]
fn a_bad_seed_suggests_the_property_s_own_rerun_line() {
    let property = for_all(Numbers);
    let seen = Seen::here();
    let identity = property.identity(&seen).unwrap();
    let command = rerun::command(&identity, None, seen.nextest.is_some()).unwrap();
    let said = reseeded(&property, None);
    assert!(
        said.ends_with(&format!("print them.\n  PROPTASTIC_SEED=0x5eed {command}")),
        "{said}"
    );
    assert!(said.contains(thread::current().name().unwrap()), "{said}");
    let cli = reseeded(&property, Some("proptastic"));
    assert!(
        cli.ends_with(&format!(
            "print them.\n  proptastic run --only='{}' --seed=0x5eed",
            identity.id
        )),
        "{cli}"
    );
    // Where the property can't be told, the seed's variable alone.
    let spawned = thread::spawn(move || reseeded(&property, Some("proptastic")));
    let alone = spawned.join().unwrap();
    assert!(
        alone.ends_with("print them.\n  PROPTASTIC_SEED=0x5eed"),
        "{alone}"
    );
    let said = for_all(Numbers).reseeded(Refused::Said("proptastic: no".into()));
    assert_eq!(said, "proptastic: no");
}

#[test]
fn its_own_id_leaves_the_binary_id_the_test_binary_s() {
    let seen = Seen::here();
    let plain = for_all(Numbers).identity(&seen).unwrap();
    let named = for_all(Numbers).id("numbers").identity(&seen).unwrap();
    assert!(plain.binary.is_some());
    assert_eq!(named.binary, plain.binary);
    assert_eq!(named.binary, binary_id(&seen, file!()));
    assert_eq!(named.class, plain.class);
}

#[test]
fn a_written_domain_s_shape_is_its_domain_s() {
    let plain = shape::<crate::domains::Integers<u8>>();
    let written = |n: &u8| n.to_string();
    let domain = crate::integers::<u8>().written_as(written);
    assert_eq!(shape_of(&domain), plain);
    let listed = crate::lists(crate::integers::<u8>().written_as(written));
    assert_eq!(
        shape_of(&listed),
        shape_of(&crate::lists(crate::integers::<u8>()))
    );
    let twice = crate::integers::<u8>()
        .written_as(written)
        .written_as(written);
    assert_eq!(shape_of(&twice), plain);
}

/// The shape of `domain`'s type.
fn shape_of<D>(_domain: &D) -> String {
    shape::<D>()
}

#[test]
fn a_written_domain_s_other_arguments_are_dropped_however_they_nest() {
    let name = "p::WrittenAs<p::Map<(u8, [u8; 2]), fn(u8) -> u8>, fn(&u8) -> String>";
    assert_eq!(unwritten(name), "p::Map<(u8, [u8; 2]), fn(u8) -> u8>");
    assert_eq!(
        unwritten("Vec<p::WrittenAs<u8, F<(a, b)>>, q::WrittenAs<i8, G>>"),
        "Vec<u8, i8>"
    );
    assert_eq!(unwritten("WrittenAs<u8>"), "u8");
    assert_eq!(unwritten("p_q::WrittenAs<u8, F, G>"), "u8");
    assert_eq!(unwritten("p::WrittenAs<u8, F"), "p::WrittenAs<u8, F");
    assert_eq!(unwritten("Lists<u8>"), "Lists<u8>");
}

mod asynchronous;
mod explained;
mod named;
mod written;

/// Decision 160: after a pass, up to 10 of its tries are run again from their own choices; the
/// first that fails then is warned of, once, and the run still passes.
#[test]
fn a_try_that_fails_when_run_again_is_warned_of_and_the_run_passes() {
    let _ = crate::health::warned();
    let comes_and_goes = |property: Property<u64, Numbers>| {
        let calls = std::cell::Cell::new(0);
        let ended = property.tries(20).run(settings(&[]), |_| {
            calls.set(calls.get() + 1);
            assert!(calls.get() <= 20, "call {}", calls.get());
        });
        (ended, crate::health::warned())
    };
    let (ended, warned) = comes_and_goes(for_all(Numbers));
    assert_eq!(ended, Ok(()));
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains(
            "\n  ! nondeterministic: try 2 passed, then failed when run again from the same choices\n"
        ),
        "{warned:?}"
    );
    let (_, warned) = comes_and_goes(for_all(Numbers).allow("slow", "another check"));
    assert_eq!(warned.len(), 1, "{warned:?}");
    let (_, warned) = comes_and_goes(for_all(Numbers).allow("nondeterministic", "it's fine"));
    assert!(warned.is_empty(), "{warned:?}");
}

/// Only tries that passed are run again: a discarded one isn't, though it would fail.
#[test]
fn a_discarded_try_is_not_run_again() {
    let _ = crate::health::warned();
    let ended = for_all(Numbers).tries(20).run(settings(&[]), |n| {
        if n % 2 == 1 {
            assert!(!crate::health::running_again(), "{n} run again");
            assume(false);
        }
    });
    assert_eq!(ended, Ok(()));
    assert!(crate::health::warned().is_empty());
}
