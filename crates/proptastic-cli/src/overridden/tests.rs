use super::*;
use crate::line::{self, Asked};
use proptastic_files::manifest::Profile;

fn line(words: &str) -> Line {
    let args: Vec<String> = words.split_whitespace().map(str::to_string).collect();
    match line::read(&args).unwrap() {
        Asked::Command(line) => line,
        _ => panic!("not a command: {words}"),
    }
}

fn ran(method: &str, seed: &str, seeded: Seeded, tries: u64) -> Property {
    Property {
        id: format!("SortTest#{method}()"),
        class: "SortTest".into(),
        method: method.into(),
        signature: format!("{method}()"),
        key: String::new(),
        domains: String::new(),
        seed: seed.into(),
        seeded,
        tries,
        budget: None,
        profile: Profile::Local,
        at: None,
        task: None,
    }
}

#[test]
fn what_was_asked_and_ran_says_nothing() {
    let a = ran("a", "0x5eed", Seeded::Setting, 50);
    let asked = line("run --seed=0x05EED --tries=50 --profile=local");
    assert!(overridden(&asked, &[(&a, false)]).is_empty());
    assert!(overridden(&line("run"), &[(&a, false)]).is_empty());
}

#[test]
fn the_builds_tries_beat_the_option_for_every_property() {
    let a = ran("a", "0x1", Seeded::Random, 1000);
    let b = ran("b", "0x2", Seeded::Random, 1000);
    let found = overridden(&line("run --tries=50"), &[(&a, false), (&b, false)]);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].said(),
        "the build sets proptastic.tries=1000, which wins over --tries=50"
    );
    assert_eq!(found[0].event()["by"], "build");
    assert_eq!(found[0].event()["properties"][1], "SortTest#b()");
    let replay = overridden(
        &line("run --replay"),
        &[(&a, false), (&ran("c", "0x3", Seeded::Random, 0), false)],
    );
    assert_eq!(
        replay[0].said(),
        "the build sets proptastic.tries=1000 for SortTest#a(), which wins over --replay"
    );
    // A token asks for its one input, and no tries of its own.
    let one = line("run --replay=pt1_50f2b393_1_z3 --only=a");
    assert!(overridden(&one, &[(&a, false)]).is_empty());
}

#[test]
fn a_chains_seed_and_the_builds_profile_are_said_apart() {
    let chained = ran("a", "0x77", Seeded::Chain, 100);
    let mut nightly = ran("b", "0x5eed", Seeded::Setting, 100);
    nightly.profile = Profile::Nightly;
    let asked = line("run --seed=0x5eed --profile=pr");
    let found = overridden(&asked, &[(&chained, false), (&nightly, false)]);
    let said: Vec<String> = found.iter().map(Overridden::said).collect();
    assert_eq!(
        said,
        [
            "SortTest#a() fixes its seed in the chain, .seed(0x77), which wins over --seed=0x5eed",
            "the build sets proptastic.profile=local for SortTest#a(), which wins over --profile=pr",
            "the build sets proptastic.profile=nightly for SortTest#b(), which wins over \
             --profile=pr",
        ]
    );
    let both = overridden(
        &line("run --seed=0x1"),
        &[
            (&chained, false),
            (&ran("c", "0x77", Seeded::Chain, 1), false),
        ],
    );
    assert_eq!(
        both[0].said(),
        "SortTest#a() and SortTest#c() fix their seed in the chain, .seed(0x77), which wins over \
         --seed=0x1"
    );
    assert_eq!(both[0].event()["by"], "chain");
}

#[test]
fn a_saved_counterexample_failing_again_ran_from_its_own_seed() {
    let saved = ran("a", "0x1b86", Seeded::Setting, 100);
    assert!(overridden(&line("run --seed=0x5eed"), &[(&saved, true)]).is_empty());
    assert_eq!(
        overridden(&line("run --seed=0x5eed"), &[(&saved, false)]).len(),
        1
    );
}
