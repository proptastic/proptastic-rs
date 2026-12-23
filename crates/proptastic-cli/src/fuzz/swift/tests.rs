use std::path::PathBuf;

use proptastic_files::manifest::{Profile, Property, Seeded};
use proptastic_hosts::Module;

use super::*;
use crate::fuzz::live;
use crate::select::Known;

/// A property of the manifest's, by its id: its class the id's part before the `/`.
fn property(id: &str) -> Property {
    Property {
        id: id.into(),
        class: id.rsplit_once('/').unwrap().0.into(),
        method: id.rsplit_once('/').unwrap().1.into(),
        signature: id.rsplit_once('/').unwrap().1.into(),
        key: id.into(),
        domains: String::new(),
        seed: "0x1".into(),
        seeded: Seeded::Random,
        tries: 100,
        budget: None,
        profile: Profile::Local,
        at: None,
        task: None,
    }
}

/// The ledger package's properties, each with its module.
fn known() -> Vec<Known> {
    let module = Module {
        dir: PathBuf::from("/w/ledger"),
        files: PathBuf::from("/w/ledger/.build/proptastic"),
        path: String::new(),
    };
    [
        "LedgerTests.Balances/sharesAreFair()",
        "LedgerTests.LedgerCase/testTotalOfOne",
        "Plain.Suite/plain()",
    ]
    .map(|id| (module.clone(), property(id).into()))
    .to_vec()
}

#[test]
fn a_search_covers_each_test_module_and_the_module_it_tests() {
    let known = known();
    let chosen: Vec<&Known> = known.iter().collect();
    assert_eq!(modules(&chosen), "LedgerTests,Ledger,Plain");
    assert_eq!(modules(&[]), "");
}

#[test]
fn each_property_runs_alone_in_the_test_binary_covering_the_plans_modules() {
    let known = known();
    let plan = Plan {
        chosen: known.iter().take(2).collect(),
        known: 0,
        budget: None,
        tries: None,
        workers: 1,
        seed: 0x5eed,
        cover: "LedgerTests,Ledger".to_string(),
        records: true,
        before: Default::default(),
        live: live::Style::None,
        tab: false,
    };
    let swift = SwiftPM {
        root: PathBuf::from("/w/ledger"),
        files: None,
    };
    let targets = targets(&plan, &swift, "/w/ledger/.build/t.xctest");
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].invocation.program, ["/w/ledger/.build/t.xctest"]);
    assert_eq!(
        targets[0].invocation.args,
        swiftpm::alone("LedgerTests.Balances/sharesAreFair()")
    );
    assert_eq!(
        targets[1].invocation.args,
        ["LedgerTests.LedgerCase/testTotalOfOne"]
    );
    assert_eq!(targets[1].invocation.dir, PathBuf::from("/w/ledger"));
    assert!(targets[0].armed.is_empty());
    assert_eq!(
        targets[0].runner,
        [Variable::Set(
            "PROPTASTIC_FUZZ_COVER".into(),
            "LedgerTests,Ledger".into()
        )]
    );
}
