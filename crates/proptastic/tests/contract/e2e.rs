//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

/// Each scenario fails, in a child process, with the report the contract gives once masked; its
/// header names the test's function (E2), its counterexample names no draw (E8), and the files
/// it leaves are the schemas'.
#[test]
fn each_scenario_reports_what_the_contract_says() {
    let contract = contract();
    let mut manifests = 0;
    for scenario in array(&contract["conformance"]["scenarios"]) {
        let id = text(&scenario["id"]);
        let test = conformance::SCENARIOS
            .iter()
            .find(|(said, _)| *said == id)
            .map(|(_, test)| *test)
            .unwrap();
        let dir = conformance::scratch(id);
        let report = conformance::reported(test, &dir);
        let name = test.rsplit("::").next().unwrap();
        assert!(report.starts_with(&format!("{name} failed ")), "{report}");
        assert!(!report.contains(" = "), "{id} names a draw: {report}");
        assert_eq!(
            conformance::masked(&report),
            strings_of(&scenario["report"]),
            "{id}: {report}"
        );
        manifests += usize::from(valid_files(id, &dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    assert_eq!(manifests, 6, "each scenario's manifest but the example's");
}

/// The docs the contract asks of every edition hold as Rust's adoption says (decision 184):
/// `contract/docs-check.mjs`, pinned beside the contract, run on this repository with its version
/// as the latest release. It fails on a requirement the adoption marks implemented that doesn't
/// hold; the README's code is held by the docs crate's `readme` tests. It needs node: where node
/// isn't installed it's skipped, saying so, but not under `CI`, which every CI job sets.
#[test]
fn the_docs_hold_what_rust_s_adoption_says() {
    let repository = crate_dir().join("../..");
    let run = std::process::Command::new("node")
        .arg(repository.join("contract/docs-check.mjs"))
        .args(["rust", "--latest", env!("CARGO_PKG_VERSION")])
        .arg("--repo")
        .arg(&repository)
        .output();
    let Ok(output) = run else {
        assert!(
            std::env::var_os("CI").is_none(),
            "node isn't installed, and CI must run docs-check"
        );
        eprintln!("the docs aren't checked: node isn't installed");
        return;
    };
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{printed}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(printed.contains("docs-check: D1 holds"), "{printed}");
}
