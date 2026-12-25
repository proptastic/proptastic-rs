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

/// A plan to search `chosen`, covering the ledger's modules.
fn plan(chosen: Vec<&Known>) -> Plan<'_> {
    Plan {
        chosen,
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
    }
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
    let plan = plan(known.iter().take(2).collect());
    let swift = SwiftPM {
        root: PathBuf::from("/w/ledger"),
        files: None,
    };
    let binaries = [
        "/w/ledger/.build/a".to_string(),
        "/w/ledger/.build/b".to_string(),
    ];
    let targets = targets(&plan, &swift, &binaries);
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].invocation.program, ["/w/ledger/.build/a"]);
    assert_eq!(targets[1].invocation.program, ["/w/ledger/.build/b"]);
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

/// Each property starts the binary of its own test target where Swift Build, from Swift 6.4,
/// makes one for each, and the package's one `….xctest` where SwiftPM's own build makes that; a
/// property with neither leaves fuzz to run rounds.
#[test]
fn each_property_starts_its_own_targets_test_binary_or_the_packages_one() {
    let root = std::env::temp_dir().join(format!("proptastic-fuzz-swift-{}", std::process::id()));
    let debug = root.join(swiftpm::COVERAGE).join("debug");
    std::fs::create_dir_all(&debug).unwrap();
    std::fs::write(debug.join("LedgerTests-test-runner"), "").unwrap();
    std::fs::write(debug.join("Plain-test-runner"), "").unwrap();
    let swift = SwiftPM {
        root: root.clone(),
        files: None,
    };
    let known = known();
    let runner = |module: &str| {
        debug
            .join(format!("{module}-test-runner"))
            .display()
            .to_string()
    };
    assert_eq!(
        binaries(&plan(known.iter().collect()), &swift),
        Some(vec![
            runner("LedgerTests"),
            runner("LedgerTests"),
            runner("Plain")
        ])
    );
    std::fs::remove_file(debug.join("Plain-test-runner")).unwrap();
    assert_eq!(binaries(&plan(known.iter().collect()), &swift), None);
    std::fs::remove_file(debug.join("LedgerTests-test-runner")).unwrap();
    std::fs::write(debug.join("ledgerPackageTests.xctest"), "").unwrap();
    let whole = debug
        .join("ledgerPackageTests.xctest")
        .display()
        .to_string();
    assert_eq!(
        binaries(&plan(known.iter().collect()), &swift),
        Some(vec![whole.clone(), whole.clone(), whole])
    );
    std::fs::remove_dir_all(root).ok();
}
