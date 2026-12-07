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
