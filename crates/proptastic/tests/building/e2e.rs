//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn building_or_checking_a_spec_without_tlc_says_to_set_it() {
    let models = Models::counter("without");
    let refused = format!(
        "proptastic: set PROPTASTIC_TLC to TLC's tla2tools.jar, to check {}",
        models.0.join("tla").join("Counter.tla").display()
    );
    for name in ["builds_the_models", "checks_the_models"] {
        let (passed, printed) = child(name, &[("PROPTASTIC_MODELS", models.path())]);
        assert!(!passed, "{printed}");
        assert!(printed.contains(&refused), "{printed}");
    }
}

#[test]
fn a_bad_setting_is_said() {
    for name in ["builds_the_models", "checks_the_models"] {
        let (passed, printed) = child(name, &[("PROPTASTIC_TRIES", "many")]);
        assert!(!passed, "{printed}");
        assert!(
            printed.contains("proptastic: PROPTASTIC_TRIES is many"),
            "{printed}"
        );
    }
}

#[cfg(unix)]
#[test]
fn building_writes_each_graph_and_checking_then_passes() {
    let models = Models::counter("built");
    let home = dumping_java(&models);
    let home = home.to_str().unwrap_or_default();
    let settings = [
        ("PROPTASTIC_MODELS", models.path()),
        ("PROPTASTIC_TLC", "tla2tools.jar"),
        ("JAVA_HOME", home),
    ];
    let (passed, printed) = child("checks_the_models", &settings);
    assert!(!passed, "{printed}");
    let (passed, printed) = child("builds_the_models", &settings);
    assert!(passed, "{printed}");
    let graph = models.0.join("tla").join("Counter.dot");
    assert!(
        printed.contains(&format!("proptastic: wrote {}\n", graph.display())),
        "{printed}"
    );
    let (passed, printed) = child("checks_the_models", &settings);
    assert!(passed, "{printed}");
}
