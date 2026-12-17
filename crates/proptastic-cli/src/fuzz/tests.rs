use super::*;

#[test]
fn a_duration_is_read_in_its_unit() {
    assert_eq!(duration("500ms"), Duration::from_millis(500));
    assert_eq!(duration("90s"), Duration::from_secs(90));
    assert_eq!(duration("30m"), Duration::from_secs(1_800));
    assert_eq!(duration("2h"), Duration::from_secs(7_200));
    assert_eq!(duration("PT30M"), Duration::from_secs(1_800));
    assert_eq!(duration("pt1m30.5s"), Duration::from_millis(90_500));
    assert_eq!(duration("soon"), Duration::ZERO);
}

#[test]
fn cover_is_written_as_the_agent_takes_it() {
    assert_eq!(covered("com.example, org/x/,"), "com/example/,org/x/");
    assert_eq!(covered(""), "");
}

#[test]
fn what_was_searched_is_said_never_a_pass() {
    let plan = Plan {
        chosen: Vec::new(),
        budget: None,
        tries: None,
        workers: 1,
        seed: 0x5eed,
        cover: "com/example/,org/x/".to_string(),
        live: live::Style::None,
        tab: false,
    };
    let mut searched = Searched {
        tries: 2_100_000,
        reached: Some(1_204),
        loaded: Some(3_977),
        elapsed: Duration::from_secs(31 * 60),
        ..Searched::default()
    };
    assert_eq!(
        said(&searched, &plan),
        "searched 31m · 2.1M tries · 1,204 of 3,977 branches in com/example, org/x · seed 0x5eed · \
         nothing found"
    );
    searched.found = Some(("A#b()".into(), None));
    searched.loaded = Some(0);
    searched.tries = 1;
    assert_eq!(
        said(&searched, &plan),
        "searched 31m · 1 try · seed 0x5eed · found a counterexample of A#b()"
    );
}

#[test]
fn branches_counted_in_the_whole_test_binary_say_so() {
    let plan = Plan {
        chosen: Vec::new(),
        budget: None,
        tries: None,
        workers: 1,
        seed: 0x5eed,
        cover: "codec".to_string(),
        live: live::Style::None,
        tab: false,
    };
    let searched = Searched {
        tries: 18_921,
        reached: Some(219),
        loaded: Some(20_219),
        elapsed: Duration::from_secs(4),
        whole_binaries: true,
        ..Searched::default()
    };
    assert_eq!(
        said(&searched, &plan),
        "searched 4.0s · 18,921 tries · 219 of 20,219 branches in codec's test binary · seed \
         0x5eed · nothing found"
    );
}

#[test]
fn where_the_branches_are_is_the_crates_or_their_test_binaries() {
    assert_eq!(counted_in("codec", false), "codec");
    assert_eq!(counted_in("codec", true), "codec's test binary");
    assert_eq!(counted_in("bank,teller", false), "bank, teller");
    assert_eq!(
        counted_in("bank,teller", true),
        "the test binaries of bank, teller"
    );
}

#[test]
fn the_covered_packages_or_crates_read_as_a_person_reads_them() {
    assert_eq!(crates("com/example/,org/x/"), "com/example, org/x");
    assert_eq!(crates("bank,teller"), "bank, teller");
    assert_eq!(crates("bank,,teller/"), "bank, teller");
    assert_eq!(crates(""), "");
}

#[test]
fn on_rust_the_crates_counted_are_the_workspaces_but_proptastics_own() {
    use proptastic_hosts::cargo::{Cargo, Package, Workspace};
    let root = std::path::PathBuf::from("/w");
    let package = |name: &str| Package {
        name: name.to_string(),
        dir: root.join(name),
        targets: Vec::new(),
    };
    let cargo = Cargo {
        workspace: Workspace {
            root: root.clone(),
            target: root.join("target"),
            proptastic: true,
            packages: ["proptastic", "docs", "proptastic-probes", "proptastic-cli"]
                .map(package)
                .to_vec(),
        },
        scope: root.clone(),
        files: None,
        nextest: false,
    };
    assert_eq!(crate_names(&cargo), "docs,proptastic-cli");
}

#[test]
fn each_property_is_searched_once_under_for_or_tries_and_round_after_round_without() {
    let plan = |budget: Option<Duration>, tries: Option<u64>| Plan {
        chosen: Vec::new(),
        budget,
        tries,
        workers: 1,
        seed: 0x5eed,
        cover: String::new(),
        live: live::Style::None,
        tab: false,
    };
    let minute = Some(Duration::from_secs(60));
    assert!(plan(minute, None).once());
    assert!(plan(None, Some(5)).once());
    assert!(!plan(None, None).once());
    // `--for` is shared among the searches; `--tries` alone has none; neither, a slice each.
    assert_eq!(plan(minute, Some(5)).each(4), Some(Duration::from_secs(15)));
    assert_eq!(plan(minute, None).each(0), minute);
    assert_eq!(plan(None, Some(5)).each(4), None);
    assert_eq!(plan(None, None).each(4), Some(SLICE));
    assert_eq!(plan(None, None).seed_said(), " · seed 0x5eed");
}
