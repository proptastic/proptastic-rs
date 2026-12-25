use crate::source_line::after_line;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use proptastic_files::choices::Choices;
use proptastic_files::{counterexamples, events, fuzz};

use super::armed::{Answers, Arming};
use super::probes::Probes;
use super::*;
use crate::checker::{Synchronous, now};
use crate::run::checked;
use crate::settings::Settings;
use crate::{Domain, for_all, integers, lists};

/// The magic bytes the planted bug waits behind, each compared in turn, as a header reader does.
const MAGIC: [u8; 4] = [0xCA, 0xFE, 0xBA, 0xBE];

/// A header reader with a bug behind its magic bytes, its branches and comparisons made by hand
/// as an instrumented build makes them: each byte matched takes the search one edge further.
fn read_header(bytes: &[u8]) {
    fake::hit(0);
    for (place, &expected) in MAGIC.iter().enumerate() {
        let Some(&byte) = bytes.get(place) else {
            fake::hit(9);
            return;
        };
        fake::compared(u64::from(expected), u64::from(byte));
        if byte != expected {
            fake::hit(10 + place);
            return;
        }
        fake::hit(1 + place);
    }
    panic!("a header of {} bytes", bytes.len());
}

/// A fresh directory for one test's files.
fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-search-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The settings `variables` give, the files going under `dir`, with no corpus unless they say.
fn settings(dir: &Path, variables: &[(&str, &str)]) -> Settings {
    let mut map: HashMap<String, String> = HashMap::from([
        (
            "PROPTASTIC_DIR".into(),
            dir.join("out").display().to_string(),
        ),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
    ]);
    map.extend(
        variables
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string())),
    );
    let lookup = |name: &str| map.get(name).cloned();
    Settings {
        fuzz: Arming::read(&lookup).unwrap(),
        ..Settings::read(&lookup).unwrap()
    }
}

/// The variables, borrowed.
fn borrowed<'a>(variables: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    variables.iter().map(|(k, v)| (*k, v.as_str())).collect()
}

/// A search armed from `seed`, making at most `tries`, with `counters` hand-made counters.
fn armed(dir: &Path, seed: u64, tries: u32, counters: usize) -> Armed {
    let tries = tries.to_string();
    let settings = settings(dir, &[("PROPTASTIC_TRIES", &tries)]);
    fake::said();
    fake::stop(false);
    fake::armed("a search", seed, &settings, counters, dir.join("fuzz"))
}

/// How a search armed so ended, running `check` on lists of bytes, from `seeds`.
fn searched(armed: &Armed, seeds: &[&str], mut check: impl FnMut(Vec<u8>)) -> Ended {
    let seeds: Vec<Choices> = seeds
        .iter()
        .map(|text| Choices::parse(text).unwrap())
        .collect();
    let domain = lists(integers::<u8>());
    let mut check = Synchronous(&mut check);
    let each = async |source: &mut Source, watch: &dyn Fn(bool)| {
        checked(source, &domain, &mut check, watch).await
    };
    now(Search::new(armed).run(&seeds, each))
}

/// The id the properties in these tests have.
fn id() -> String {
    let binary = crate::binary::binary_id(&crate::binary::Seen::here(), file!()).unwrap();
    format!("{binary} {}", std::thread::current().name().unwrap())
}

#[test]
fn a_guided_search_finds_a_bug_behind_four_compared_bytes_that_random_tries_miss() {
    let dir = scratch();
    let armed = armed(&dir, 0x5eed, 20_000, fake::COUNTERS);
    let ended = searched(&armed, &[], |bytes| read_header(&bytes));
    let (choices, failure) = ended.failed.unwrap();
    assert!(failure.message.starts_with("a header of"), "{failure:?}");
    let drawn = Source::replay(&choices).draw(lists(integers::<u8>()));
    assert_eq!(drawn[..4], MAGIC);
    assert!(ended.progress.tries < 5_000, "{:?}", ended.progress);
    // As many random tries find nothing: each byte matched is one chance in 256.
    let random = for_all(lists(integers::<u8>())).seed(0x5eed).tries(20_000);
    let settings = settings(&dir, &[("PROPTASTIC_EVENTS", "false")]);
    let ended = random.ran(Ok(settings), |bytes| read_header(&bytes));
    assert_eq!(ended, Ok(20_000));
}

/// A check that waits for two bytes, each compared with its constant in turn, and discards every
/// input that doesn't start with both: one in 65,536 at random.
fn two_bytes_or_discarded(bytes: &[u8]) {
    fake::hit(0);
    for (place, expected) in [0xC7, 0x3A].into_iter().enumerate() {
        let byte = bytes.get(place).copied().unwrap_or_default();
        fake::compared(u64::from(expected), u64::from(byte));
        // A discard ends the check with a panic, its comparisons made and still armed.
        crate::assume(byte == expected);
        fake::hit(1 + place);
    }
    panic!("both bytes");
}

#[test]
fn the_search_keeps_the_comparisons_a_check_makes_whether_it_returns_or_is_discarded() {
    let dir = scratch();
    let first = armed(&dir, 0x5eed, 2_000, fake::COUNTERS);
    let ended = searched(&first, &[], |bytes| two_bytes_or_discarded(&bytes));
    let (choices, failure) = ended.failed.unwrap();
    assert_eq!(failure.message, "both bytes");
    let drawn = Source::replay(&choices).draw(lists(integers::<u8>()));
    assert_eq!(drawn[..2], [0xC7, 0x3A]);
    // Comparisons made outside the check, as a try's own futures make them, aren't kept.
    let dir = scratch();
    let second = armed(&dir, 0x5eed, 2_000, fake::COUNTERS);
    let mut check = Synchronous(|bytes: Vec<u8>| {
        fake::hit(0);
        assert!(!bytes.starts_with(&[0xC7, 0x3A]), "both bytes");
    });
    let domain = lists(integers::<u8>());
    let each = async |source: &mut Source, watch: &dyn Fn(bool)| {
        let outside = |checking| {
            watch(checking);
            fake::compared(0xC7, 0);
            fake::compared(0x3A, 0);
        };
        checked(source, &domain, &mut check, &outside).await
    };
    let ended = now(Search::new(&second).run(&[], each));
    assert!(ended.failed.is_none(), "{:?}", ended.progress);
}

#[test]
fn proptastics_own_edges_never_guide_the_search_nor_are_counted() {
    let dir = scratch();
    let armed = armed(&dir, 3, 200, fake::COUNTERS);
    let theirs = fake::COUNTERS - fake::OWN;
    let ended = searched(&armed, &["0/1"], |bytes| {
        fake::hit(0);
        // proptastic's own code, compiled into the crate, takes another way for a longer input,
        // as it may for where its memory falls.
        if bytes.len() == 2 {
            fake::hit(theirs);
        }
    });
    let progress = ended.progress;
    assert_eq!(progress.edges, 1);
    assert_eq!(progress.loaded, theirs as u64);
    assert_eq!((progress.features, progress.kept), (1, 1), "{progress:?}");
}

#[test]
fn a_check_of_an_address_is_counted_but_never_guides_the_search() {
    let dir = scratch();
    let armed = armed(&dir, 3, 200, fake::COUNTERS);
    let check = fake::COUNTERS - fake::OWN - fake::ADDRESS_CHECKS;
    let ended = searched(&armed, &["0/1"], |bytes| {
        fake::hit(0);
        // core's check of whether two ranges overlap goes one way or the other as memory falls.
        fake::hit(check + bytes.len() % 2);
    });
    let progress = ended.progress;
    assert_eq!(progress.edges, 3, "{progress:?}");
    assert_eq!((progress.features, progress.kept), (1, 1), "{progress:?}");
}

#[test]
fn an_input_is_kept_when_it_reaches_a_feature_none_before_it_did() {
    let dir = scratch();
    let armed = armed(&dir, 3, 200, fake::COUNTERS);
    let before = fake::resets();
    let three = "1/1 5/255 1/1 6/255 1/1 7/255 0/1";
    let ended = searched(&armed, &["0/1", "0/1", three], |bytes| {
        fake::hit(0);
        // An edge for each byte up to three, and another for three.
        (0..bytes.len().min(3)).for_each(|_| fake::hit(1));
        if bytes.len() == 3 {
            fake::hit(2);
        }
    });
    assert!(ended.failed.is_none());
    assert_eq!(ended.kept[0].text(), "0/1");
    assert_eq!(ended.kept[1].text(), three);
    assert_eq!(ended.reached[..2], [1, 2]);
    assert_eq!(ended.reached.len(), ended.kept.len());
    let progress = ended.progress;
    assert_eq!((progress.tries, progress.valid), (200, 200));
    assert_eq!(progress.kept, ended.kept.len() as u64);
    assert_eq!((progress.edges, progress.loaded), (3, 60));
    let features: usize = ended.reached.iter().sum();
    assert_eq!(progress.features, features as u64);
    // Each input ran after the counters were reset.
    assert_eq!(fake::resets() - before, 200);
}

#[test]
fn an_input_a_filter_rejected_is_kept_for_what_it_reached_but_isnt_valid() {
    let dir = scratch();
    let armed = armed(&dir, 3, 50, fake::COUNTERS);
    let domain = integers::<u8>().filter(|byte| *byte > 200);
    let each = async |source: &mut Source, watch: &dyn Fn(bool)| {
        fake::hit(0);
        checked(source, &domain, &mut Synchronous(|_| ()), watch).await
    };
    let ended = now(Search::new(&armed).run(&[], each));
    let progress = ended.progress;
    assert_eq!(progress.tries, 50);
    assert!(progress.valid < 50, "{progress:?}");
    assert_eq!(ended.kept.len(), 1);
}

#[test]
fn a_search_leaves_comparisons_disarmed_after_a_check_that_was_discarded() {
    // A discard ends its check with a panic while comparisons are still armed: the search
    // disarms them once each try is over, so nothing after it is kept as a check's.
    let dir = scratch();
    let armed = armed(&dir, 0x5eed, 10, fake::COUNTERS);
    let ended = searched(&armed, &[], |_| crate::assume(false));
    assert_eq!(ended.progress.tries, 10, "{:?}", ended.progress);
    fake::compared(0xC7, 0);
    assert!(armed.probes.take_compares().is_empty());
}

#[test]
fn the_inputs_before_run_first_and_one_that_fails_ends_the_search() {
    let dir = scratch();
    let armed = armed(&dir, 3, 1_000, fake::COUNTERS);
    let ended = searched(&armed, &["0/1", "1/1 7/255 0/1"], |bytes| {
        assert!(bytes.is_empty(), "seven");
    });
    let (choices, failure) = ended.failed.unwrap();
    assert_eq!(choices.text(), "1/1 7/255 0/1");
    assert_eq!(failure.message, "seven");
    assert_eq!((ended.progress.tries, ended.progress.valid), (2, 1));
}

#[test]
fn what_was_kept_before_counts_toward_the_tries() {
    let dir = scratch();
    let armed = armed(&dir, 3, 2, fake::COUNTERS);
    let mut seen = Vec::new();
    let ended = searched(
        &armed,
        &["0/1", "1/1 7/255 0/1", "1/1 9/255 0/1"],
        |bytes| {
            seen.push(bytes);
        },
    );
    assert!(ended.failed.is_none());
    assert_eq!(ended.progress.tries, 2);
    assert_eq!(seen, [vec![], vec![7]]);
}

#[test]
fn a_stopped_search_ends_as_if_its_time_were_up() {
    let dir = scratch();
    let armed = armed(&dir, 3, 1_000, fake::COUNTERS);
    fake::stop(true);
    let ended = searched(&armed, &["0/1"], |_| fake::hit(0));
    fake::stop(false);
    assert!(ended.failed.is_none());
    // What was kept before, it still runs.
    assert_eq!(ended.progress.tries, 1);
}

#[test]
fn the_same_seed_searches_the_same_inputs() {
    let dir = scratch();
    let tried_from = |seed| {
        let mut seen = Vec::new();
        let armed = armed(&dir, seed, 300, fake::COUNTERS);
        searched(&armed, &[], |bytes| {
            fake::hit(bytes.len().min(fake::COUNTERS - 1));
            seen.push(bytes);
        });
        seen
    };
    let first = tried_from(9);
    assert_eq!(first.len(), 300);
    assert_eq!(tried_from(9), first);
    assert_ne!(tried_from(10), first);
}

#[test]
fn an_armed_property_searches_in_place_of_its_tries_and_claims_no_pass() {
    let dir = scratch();
    let variables = [
        ("PROPTASTIC_FUZZ", id()),
        ("PROPTASTIC_TRIES", "300".to_string()),
    ];
    fake::said();
    let mut seen = 0;
    let ended = for_all(lists(integers::<u8>())).tries(5).ran_armed(
        Ok(settings(&dir, &borrowed(&variables))),
        fake::arming,
        |bytes| {
            seen += 1;
            fake::hit(bytes.len().min(fake::COUNTERS - 1));
        },
    );
    assert_eq!(ended, Ok(0));
    assert_eq!(seen, 300);
    let said = fake::said();
    assert_eq!(said[0], format!("STARTED\t{}\t60", id()));
    let last: Vec<&str> = said.last().unwrap().split('\t').collect();
    assert_eq!(last[..3], ["SEARCHED", "300", "300"]);
    assert_eq!(last[5], "60");
    // No pass's event: a search never says a property passed.
    let event = events::read(&dir.join("out"), &id());
    assert!(
        !matches!(event, Ok(Some(events::Event::Passed(_)))),
        "{event:?}"
    );
    let kept = fuzz::read(&fuzz::dir(&dir.join("out/fuzz"), &id())).unwrap();
    assert_eq!(kept.len().to_string(), last[3]);
}

#[test]
fn a_failure_a_search_finds_is_shrunk_and_saved_and_its_header_counts_a_search() {
    let dir = scratch();
    let variables = [
        ("PROPTASTIC_FUZZ", id()),
        ("PROPTASTIC_FUZZ_SEED", "0x5eed".to_string()),
    ];
    fake::said();
    let failed = for_all(lists(integers::<u8>()))
        .ran_armed(
            Ok(settings(&dir, &borrowed(&variables))),
            fake::arming,
            |bytes| read_header(&bytes),
        )
        .unwrap_err();
    let said = fake::said();
    let found: Vec<&str> = said.last().unwrap().split('\t').collect();
    assert_eq!(found[0], "FOUND");
    // How far it got, said just before, as a find inside the first second says no other PROGRESS.
    let reached: Vec<&str> = said[said.len() - 2].split('\t').collect();
    assert_eq!((reached[0], reached[1]), ("PROGRESS", found[2]));
    let started: Vec<&str> = said[0].split('\t').collect();
    assert_eq!((started[0], reached[6]), ("STARTED", started[2]));
    assert_eq!(said.len(), 3, "{said:?}");
    let saved = counterexamples::read(&dir.join("out"), &id())
        .unwrap()
        .unwrap();
    assert_eq!(saved.id.as_deref(), Some(found[1]));
    let magic = "1/1 202/255 1/1 254/255 1/1 186/255 1/1 190/255 0/1";
    assert_eq!(saved.choices.text(), magic);
    let tries = crate::run::grouped(found[2].parse().unwrap());
    let header = format!("failed after {tries} tries of a search (seed 0x5eed)");
    assert!(failed.contains(&header), "{failed}");
}

#[test]
fn a_property_that_fails_before_its_search_says_so() {
    let dir = scratch();
    let variables = [("PROPTASTIC_FUZZ", id())];
    fake::said();
    let failed = for_all(integers::<u8>())
        .example(3)
        .ran_armed(
            Ok(settings(&dir, &borrowed(&variables))),
            fake::arming,
            |byte| assert!(byte < 3, "three or more"),
        )
        .unwrap_err();
    assert!(
        after_line(&failed, "tests.rs").starts_with("three or more"),
        "{failed}"
    );
    let thread = std::thread::current();
    let name = thread.name().unwrap().rsplit("::").next().unwrap();
    let said = fake::said();
    let error = format!("ERROR\t{name} failed before its search: three or more");
    assert_eq!(said[1..], [error]);
}

#[test]
fn a_binary_without_coverage_says_so_and_runs_its_tries_as_a_round() {
    let dir = scratch();
    let variables = [("PROPTASTIC_FUZZ", id())];
    fake::said();
    let ended = for_all(integers::<u8>()).tries(7).ran_armed(
        Ok(settings(&dir, &borrowed(&variables))),
        fake::uncovered,
        |_| (),
    );
    assert_eq!(ended, Ok(7));
    assert_eq!(fake::said(), [format!("NOT-READY\t{}", armed::NO_COUNTERS)]);
    let event = events::read(&dir.join("out"), &id()).unwrap();
    assert!(matches!(event, Some(events::Event::Passed(_))), "{event:?}");
}

#[test]
fn a_search_armed_for_another_property_leaves_this_one_as_it_was() {
    let dir = scratch();
    let settings = settings(&dir, &[("PROPTASTIC_FUZZ", "elsewhere other")]);
    fake::said();
    let ended = for_all(integers::<u8>())
        .tries(7)
        .ran_armed(Ok(settings), fake::arming, |_| ());
    assert_eq!(ended, Ok(7));
    assert_eq!(fake::said(), Vec::<String>::new());
}

#[test]
fn the_next_search_starts_from_what_the_last_kept_and_a_cap_of_0_keeps_none() {
    let dir = scratch();
    let variables = [
        ("PROPTASTIC_FUZZ", id()),
        ("PROPTASTIC_TRIES", "40".to_string()),
    ];
    let run = |seen: &mut Vec<Vec<u8>>, settings| {
        for_all(lists(integers::<u8>())).ran_armed(Ok(settings), fake::arming, |bytes| {
            fake::hit(bytes.len().min(fake::COUNTERS - 1));
            seen.push(bytes);
        })
    };
    run(&mut Vec::new(), settings(&dir, &borrowed(&variables))).unwrap();
    let kept = fuzz::read(&fuzz::dir(&dir.join("out/fuzz"), &id())).unwrap();
    assert!(!kept.is_empty());
    let mut second = Vec::new();
    run(&mut second, settings(&dir, &borrowed(&variables))).unwrap();
    let replayed: Vec<Vec<u8>> = kept
        .iter()
        .map(|choices| Source::replay(choices).draw(lists(integers::<u8>())))
        .collect();
    assert_eq!(second[..kept.len()], replayed);

    let none = scratch();
    let mut keep_none = borrowed(&variables);
    keep_none.push(("PROPTASTIC_FUZZ_KEEP", "0"));
    run(&mut Vec::new(), settings(&none, &keep_none)).unwrap();
    assert!(!none.join("out/fuzz").exists());
}

#[test]
fn the_search_taken_from_the_environment_is_for_its_property_once() {
    let dir = scratch();
    let identity = crate::identity::Identity::of(
        Some("tests::armed"),
        None,
        Some("bank"),
        std::panic::Location::caller(),
    )
    .unwrap();
    let elsewhere = settings(&dir, &[("PROPTASTIC_FUZZ", "bank other")]);
    assert!(Armed::taken(&elsewhere, &identity).is_none());
    assert!(Armed::taken(&settings(&dir, &[]), &identity).is_none());
    let here = settings(
        &dir,
        &[
            ("PROPTASTIC_FUZZ", &identity.id),
            ("PROPTASTIC_BUDGET", "2s"),
        ],
    );
    let armed = Armed::taken(&here, &identity).unwrap();
    assert_eq!(armed.property, identity.id);
    assert_eq!(armed.budget, Some(Duration::from_secs(2)));
    assert_eq!((armed.most, armed.keep), (None, 1_000));
    assert_eq!(armed.root, PathBuf::from(".proptastic/fuzz"));
    // This test binary has no counters, as no coverage wrapper built it.
    assert_eq!(armed.probes.counters(), 0);
    assert!(!armed.answers.stopping());
    assert!(Armed::taken(&here, &identity).is_none(), "taken twice");
}

#[test]
fn a_stop_line_on_stdin_stops_the_search() {
    let stop = std::sync::atomic::AtomicBool::new(false);
    armed::stopped("PROGRESS\n STOP \nSTOP\n".as_bytes(), &stop);
    assert!(stop.load(Ordering::Relaxed));
    let unstopped = std::sync::atomic::AtomicBool::new(false);
    armed::stopped("HALT\nstop\n".as_bytes(), &unstopped);
    assert!(!unstopped.load(Ordering::Relaxed));
}

#[test]
fn progress_counts_are_said_in_the_protocol_s_order() {
    let dir = scratch();
    let armed = armed(&dir, 1, 1, fake::COUNTERS);
    let progress = Progress {
        tries: 6,
        valid: 5,
        kept: 4,
        features: 3,
        edges: 2,
        loaded: 1,
    };
    armed.progress(&progress);
    armed.searched(&progress);
    armed.found("c0ffee", 6);
    assert_eq!(
        fake::said(),
        [
            "PROGRESS\t6\t5\t4\t3\t2\t1",
            "SEARCHED\t6\t5\t4\t2\t1",
            "FOUND\tc0ffee\t6"
        ]
    );
}

#[test]
fn a_binary_built_without_coverage_has_no_counters_and_no_comparisons() {
    let probes = probes::Sancov;
    assert_eq!((probes.counters(), probes.loaded()), (0, 0));
    probes.reset();
    let mut counts = vec![7];
    probes.snapshot_into(&mut counts);
    assert_eq!(counts, Vec::<u8>::new());
    probes.arm_compares(true);
    assert_eq!(probes.take_compares(), Vec::new());
    probes.arm_compares(false);
    // Its PC table is empty, so nothing reached is known to be proptastic's: every edge counts.
    let mut features = proptastic_probes::Features::new();
    features.add(&[1, 0, 3]);
    assert_eq!(probes.edges(&features), 2);
}

#[test]
fn an_integer_drawn_in_two_choices_has_no_encoding() {
    let mut source = Source::random(3);
    integers::<u128>().draw(&mut source);
    assert!(source.encodings().is_empty());
    integers::<u64>().draw(&mut source);
    assert_eq!(source.encodings().len(), 1);
    assert_eq!(source.encodings()[0].0, 2);
}

#[test]
fn once_an_input_is_kept_the_search_changes_it_but_one_in_sixteen_is_fresh() {
    let dir = scratch();
    let armed = armed(&dir, 3, 64, fake::COUNTERS);
    let mut seen = Vec::new();
    searched(&armed, &["1/1 7/255 1/1 7/255 0/1"], |bytes| {
        if seen.is_empty() {
            fake::hit(0);
        }
        seen.push(bytes);
    });
    let sevens = |bytes: &Vec<u8>| bytes.contains(&7);
    // The input before is try 0; the search's own start at try 1, fresh at 16, 32 and 48.
    for fresh in [16, 32, 48] {
        assert!(!sevens(&seen[fresh]), "{fresh}: {:?}", seen[fresh]);
    }
    let changed = seen[1..].iter().filter(|bytes| sevens(bytes)).count();
    assert!(changed > 40, "{changed} of 63: {seen:?}");
}

#[test]
fn the_comparisons_are_armed_only_while_the_check_runs() {
    let dir = scratch();
    let armed = armed(&dir, 3, 20, fake::COUNTERS);
    let mut armed_in_checks = Vec::new();
    searched(&armed, &[], |_| armed_in_checks.push(fake::comparing()));
    assert_eq!(armed_in_checks, [true; 20]);
    assert!(!fake::comparing());
}

#[test]
fn the_search_s_stream_is_pinned_by_its_seed() {
    let dir = scratch();
    let armed = armed(&dir, 0x5eed, 400, fake::COUNTERS);
    let mut seen = Vec::new();
    searched(&armed, &[], |bytes| {
        read_header(&bytes);
        fake::hit(20 + bytes.len().min(30));
        seen.push(bytes);
    });
    let lengths: usize = seen.iter().map(Vec::len).sum();
    let sum: u64 = seen.iter().flatten().map(|&byte| u64::from(byte)).sum();
    let headers = seen
        .iter()
        .filter(|bytes| bytes.first() == Some(&0xCA))
        .count();
    assert_eq!((lengths, sum, headers), PINNED);
}

/// What the 400 inputs of `the_search_s_stream_is_pinned_by_its_seed` were: their bytes, their sum,
/// and how many started with the first magic byte.
const PINNED: (usize, u64, usize) = (3_271, 252_223, 53);

#[test]
fn the_corpus_runs_in_a_search_after_what_the_last_search_kept() {
    let dir = scratch();
    let corpus = dir.join("corpus");
    let variables = [
        ("PROPTASTIC_FUZZ", id()),
        ("PROPTASTIC_TRIES", "1".to_string()),
        ("PROPTASTIC_CORPUS", corpus.display().to_string()),
    ];
    let property = for_all(lists(integers::<u8>()));
    let mut seen = Vec::new();
    // A first run finds the corpus's key in its directory's description.
    let ended = property.ran_armed(
        Ok(settings(&dir, &borrowed(&variables))),
        fake::arming,
        |bytes| seen.push(bytes),
    );
    assert_eq!(ended, Ok(0));
    let kept = std::fs::read_dir(&corpus)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let entry = Choices::parse("1/1 9/255 0/1").unwrap();
    proptastic_files::corpus::add(&kept, &entry, "[9]", "any").unwrap();
    let mut second = Vec::new();
    for_all(lists(integers::<u8>()))
        .ran_armed(
            Ok(settings(&dir, &borrowed(&variables))),
            fake::arming,
            |bytes| second.push(bytes),
        )
        .unwrap();
    assert_eq!(second[0], [9]);
}

/// The corpus's entries of the only property that has one under `corpus`.
fn entries(corpus: &Path) -> Vec<proptastic_files::corpus::Entry> {
    let kept = std::fs::read_dir(corpus).unwrap().next().unwrap().unwrap();
    proptastic_files::corpus::read_kept(&kept.path())
        .unwrap()
        .entries
}

/// Whether the failure's event under `dir` says a corpus entry failed; and its counterexample's id.
fn failed_event(dir: &Path) -> (Option<bool>, Option<String>) {
    match events::read(&dir.join("out"), &id()).unwrap() {
        Some(events::Event::Failed(failed)) => (failed.from_corpus, failed.id),
        other => panic!("{other:?}"),
    }
}

/// The nightly loop on a fresh machine, which has the corpus and what the last search kept, and no
/// saved counterexample: a find is recorded, the next search says it came from the corpus, and
/// once the bug is fixed the property is searched as any other, its entry kept, and passing.
#[test]
fn a_find_goes_into_the_corpus_and_the_next_search_says_its_from_there_until_its_fixed() {
    let dir = scratch();
    let corpus = dir.join("corpus");
    let variables = [
        ("PROPTASTIC_FUZZ", id()),
        ("PROPTASTIC_FUZZ_SEED", "0x5eed".to_string()),
        ("PROPTASTIC_TRIES", "200000".to_string()),
        ("PROPTASTIC_CORPUS", corpus.display().to_string()),
        ("PROPTASTIC_CORPUS_RECORD", "true".to_string()),
    ];
    let fresh = || std::fs::remove_dir_all(dir.join("out/counterexamples")).unwrap();
    let search = || {
        for_all(lists(integers::<u8>())).ran_armed(
            Ok(settings(&dir, &borrowed(&variables))),
            fake::arming,
            |bytes| read_header(&bytes),
        )
    };
    search().unwrap_err();
    let (from_corpus, first) = failed_event(&dir);
    assert_eq!(from_corpus, Some(false), "a new find");
    let recorded = entries(&corpus);
    assert_eq!(recorded.len(), 1);
    fresh();
    search().unwrap_err();
    assert_eq!(failed_event(&dir), (Some(true), first));
    fresh();
    let mut fixed = borrowed(&variables);
    fixed[2].1 = "30";
    let mut seen = 0;
    let ended = for_all(lists(integers::<u8>())).ran_armed(
        Ok(settings(&dir, &fixed)),
        fake::arming,
        |bytes| seen += u32::from(bytes == MAGIC),
    );
    assert_eq!(ended, Ok(0), "searched, and nothing found");
    assert!(seen >= 1, "its entry ran, and passed");
    assert_eq!(entries(&corpus), recorded);
}

#[test]
fn a_search_is_armed_by_its_property_alone_and_its_seed_is_checked_as_a_seed_is() {
    let read = |variables: &[(&str, &str)]| {
        let map: HashMap<&str, &str> = variables.iter().copied().collect();
        Arming::read(&|name| map.get(name).map(|value| (*value).to_string()))
    };
    let arming = Arming {
        property: "bank::transfers keeps_the_total".into(),
        seed: None,
        limit: Duration::from_secs(1),
    };
    let armed = read(&[("PROPTASTIC_FUZZ", " bank::transfers keeps_the_total ")]);
    assert_eq!(armed, Ok(Some(arming)));
    let seeded = read(&[
        ("PROPTASTIC_FUZZ", "a b"),
        ("PROPTASTIC_FUZZ_SEED", "0xF00D"),
    ]);
    assert_eq!(seeded.unwrap().unwrap().seed, Some(0xf00d));
    let limited = read(&[
        ("PROPTASTIC_FUZZ", "a b"),
        ("PROPTASTIC_FUZZ_INPUT_LIMIT", "250"),
    ]);
    let limit = limited.unwrap().unwrap().limit;
    assert_eq!(limit, Duration::from_millis(250));
    // A seed with nothing armed arms nothing, and a blank one is none.
    assert_eq!(read(&[("PROPTASTIC_FUZZ_SEED", "0x1")]), Ok(None));
    assert_eq!(read(&[("PROPTASTIC_FUZZ", " ")]), Ok(None));
    let blank = read(&[("PROPTASTIC_FUZZ", "a b"), ("PROPTASTIC_FUZZ_SEED", " ")]);
    assert_eq!(blank.unwrap().unwrap().seed, None);
    assert_eq!(
        read(&[("PROPTASTIC_FUZZ", "a"), ("PROPTASTIC_FUZZ_SEED", "12")]),
        Err(
            "proptastic: PROPTASTIC_FUZZ_SEED is 12, which isn't a seed. Seeds are 0x and hex \
             digits, as failures print them.\n  PROPTASTIC_FUZZ_SEED=0x5eed"
                .to_string()
        )
    );
}

/// What a search's watchdog sees: the input its check is running, whether it was kept before, drawn
/// afresh or a kept one changed, and none once the check is done or panicked.
#[test]
fn the_input_its_check_runs_is_the_one_that_would_be_named() {
    let dir = scratch();
    let watched = std::sync::Arc::new(hang::Watched::default());
    let armed = Armed {
        watched: Some(watched.clone()),
        ..armed(&dir, 0x5eed, 60, fake::COUNTERS)
    };
    let mut runs = 0;
    let ended = searched(&armed, &["1/1 7/255 0/1"], |bytes| {
        fake::hit(bytes.len().min(fake::COUNTERS - 1));
        let named = watched.overdue(Duration::ZERO).unwrap();
        let drawn = Source::replay(&named).draw(lists(integers::<u8>()));
        assert_eq!(drawn, bytes, "try {runs}");
        runs += 1;
        assert!(runs < 60, "the last fails");
    });
    assert_eq!(runs, 60, "{:?}", ended.failed.map(|(_, failure)| failure));
    assert_eq!(watched.overdue(Duration::ZERO), None);
}

#[test]
fn a_search_with_nothing_compared_draws_its_changes_alone() {
    let dir = scratch();
    let armed = armed(&dir, 0x5eed, 400, fake::COUNTERS);
    let mut seen = Vec::new();
    searched(&armed, &[], |bytes| {
        fake::hit(bytes.len().min(fake::COUNTERS - 1));
        seen.push(bytes);
    });
    let lengths: usize = seen.iter().map(Vec::len).sum();
    let sum: u64 = seen.iter().flatten().map(|&byte| u64::from(byte)).sum();
    assert_eq!((lengths, sum), UNCOMPARED);
}

/// What the 400 inputs of `a_search_with_nothing_compared_draws_its_changes_alone` were: their
/// bytes, and their sum.
const UNCOMPARED: (usize, u64) = (4_646, 374_990);

/// The tests that start a process or wait on the clock: the end-to-end tier.
mod e2e;
