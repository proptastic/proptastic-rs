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
        known: 0,
        budget: None,
        tries: None,
        workers: 1,
        seed: 0x5eed,
        cover: "com/example/,org/x/".to_string(),
        records: true,
        before: Default::default(),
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
    searched.found = vec![("A#b()".into(), None)];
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
        known: 0,
        budget: None,
        tries: None,
        workers: 1,
        seed: 0x5eed,
        cover: "codec".to_string(),
        records: true,
        before: Default::default(),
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
        defaults: Default::default(),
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
fn the_others_go_on_past_a_find_under_for_or_tries_and_stop_at_it_without() {
    let plan = |budget: Option<Duration>, tries: Option<u64>| Plan {
        chosen: Vec::new(),
        known: 0,
        budget,
        tries,
        workers: 1,
        seed: 0x5eed,
        cover: String::new(),
        records: true,
        before: Default::default(),
        live: live::Style::None,
        tab: false,
    };
    let minute = Some(Duration::from_secs(60));
    assert!(plan(minute, None).goes_on());
    assert!(plan(None, Some(5)).goes_on());
    assert!(!plan(None, None).goes_on());
    assert_eq!(plan(None, None).seed_said(), " · seed 0x5eed");
    // Only a find ends it, never a failure the property already had.
    assert!(plan(None, None).ends_with(&came_to(1, 0)));
    assert!(!plan(None, None).ends_with(&came_to(0, 1)));
    assert!(!plan(minute, None).ends_with(&came_to(1, 0)));
}

/// A search that found `finds` counterexamples, of `failing` properties that already failed.
fn came_to(finds: usize, failing: usize) -> Searched {
    let names = ["a", "b", "c"];
    Searched {
        found: names[..finds]
            .iter()
            .map(|name| ((*name).to_string(), Some(format!("c{name}"))))
            .collect(),
        already: names[..failing]
            .iter()
            .map(|name| Already {
                id: (*name).to_string(),
                name: (*name).to_string(),
                said: String::new(),
            })
            .collect(),
        ..Searched::default()
    }
}

#[test]
fn the_exit_is_1_for_a_find_whatever_else_and_3_for_only_known_failures_or_a_hang() {
    assert_eq!(came_to(0, 0).exit(), 0);
    assert_eq!(came_to(1, 0).exit(), 1);
    assert_eq!(came_to(1, 2).exit(), 1);
    assert_eq!(came_to(0, 1).exit(), 3);
    let hung = |finds| Searched {
        hangs: vec![("h".to_string(), PathBuf::from("hang-1"))],
        ..came_to(finds, 0)
    };
    assert_eq!(hung(0).exit(), 3);
    assert_eq!(hung(1).exit(), 1);
    let stopped = |finds, failing| Searched {
        stopped: true,
        ..came_to(finds, failing)
    };
    assert_eq!(stopped(0, 1).exit(), 130);
    assert_eq!(stopped(1, 1).exit(), 1);
}

#[test]
fn the_summary_counts_the_finds_and_never_calls_a_known_failure_one() {
    assert_eq!(found_said(&came_to(0, 0)), "nothing found");
    assert_eq!(found_said(&came_to(1, 0)), "found ca");
    assert_eq!(found_said(&came_to(3, 1)), "found 3 counterexamples");
    assert_eq!(found_said(&came_to(0, 1)), "nothing new found");
    let plan = Plan {
        chosen: Vec::new(),
        known: 0,
        budget: None,
        tries: None,
        workers: 1,
        seed: 0x5eed,
        cover: String::new(),
        records: true,
        before: Default::default(),
        live: live::Style::None,
        tab: false,
    };
    assert!(said(&came_to(1, 1), &plan).ends_with(" · found ca · 1 property already failing"));
    assert!(said(&came_to(1, 2), &plan).ends_with(" · found ca · 2 properties already failing"));
}

#[test]
fn the_hosts_failure_is_the_answer_only_when_no_property_failed() {
    let failed = |finds, failing| Searched {
        host_failed: Some(("the build failed".to_string(), vec!["no space".to_string()])),
        ran: "./gradlew test".to_string(),
        ..came_to(finds, failing)
    };
    let mut alone = failed(0, 0);
    let answer = ("the build failed".to_string(), vec!["no space".to_string()]);
    assert_eq!(only_host_failed(&mut alone), Some(answer));
    assert_eq!(alone.notes, [""; 0]);
    for mut beside in [failed(1, 0), failed(0, 1)] {
        assert_eq!(only_host_failed(&mut beside), None);
        assert_eq!(
            beside.notes,
            [
                "the build failed, so the search ended there. To see why, run it as proptastic did: \
              ./gradlew test"
            ]
        );
    }
    assert_eq!(only_host_failed(&mut came_to(0, 0)), None);
}

#[test]
fn a_failed_build_says_its_fix_before_how_to_see_it() {
    let searched = Searched {
        ran: "dotnet test Bank.slnx".to_string(),
        ..came_to(0, 0)
    };
    let refused = "error : Testing with VSTest target is no longer supported by \
                   Microsoft.Testing.Platform on .NET 10 SDK and later.";
    let said = |line: &str| {
        host_failed(
            "the build failed in a round",
            &[line.to_string()],
            &searched,
        )
        .rendered()
    };
    assert!(said(refused).contains(
        "later.\nTo fix it, say in global.json, beside the solution or above it, that the tests \
         run on Microsoft.Testing.Platform:\n  { \"test\": { \"runner\": \
         \"Microsoft.Testing.Platform\" } }\nTo see why, run it as proptastic did:\n  dotnet test \
         Bank.slnx"
    ));
    assert!(said("no space").contains("  no space\nTo see why"));
}

#[test]
fn what_a_failure_said_follows_a_colon_and_nothing_follows_nothing() {
    assert_eq!(colon(" no\nat bank.rs:3"), ": no");
    assert_eq!(colon(""), "");
    assert_eq!(colon(" \nat bank.rs:3"), "");
}
