//! The tests here that start a process or wait on the clock: the end-to-end tier, which the
//! unit tier skips (`cargo xtask tiers`).

use super::*;

#[test]
fn a_command_model_is_run_and_asked() {
    let answers = script(HELLO, r#"{"outcome":"common","answer":1}"#);
    let mut running = command(["sh", "-c", &answers])
        .start(Path::new("models"))
        .unwrap();
    assert_eq!(running.kind, "command");
    assert_eq!(running.hello.name, "LeapYear");
    let answer = running.ask(&Json::Array(vec![whole("1")])).unwrap();
    assert_eq!(answer.answer, whole("1"));
    assert_eq!(answer.outcome, "common");
}

#[test]
fn a_model_that_won_t_stop_is_stopped_with_its_property() {
    // Its error stream is let go of, so a test stopped with it running isn't waited on.
    let stuck = "echo '{\"model\":\"Stuck\"}'; exec sleep 30 2>/dev/null";
    let running = command(["sh", "-c", stuck])
        .start(Path::new("models"))
        .unwrap();
    let id = running.child.as_ref().unwrap().id();
    let started = std::time::Instant::now();
    drop(running);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    // Stopped and reaped: no process of its id is left, not even one waiting to be.
    if cfg!(target_os = "linux") {
        assert!(!Path::new(&format!("/proc/{id}")).exists());
    }
}

#[test]
fn a_started_model_whose_first_line_isn_t_one_stops_the_property() {
    let refused = command(["sh", "-c", "echo hello"]).start(Path::new("models"));
    assert_eq!(
        refused.err().unwrap().said(),
        "proptastic: the model's first line, naming the model and its outcomes, isn't a \
             JSON object: hello"
    );
}

#[test]
fn a_lean_model_by_name_runs_where_models_go_and_is_versioned_by_its_package() {
    let models = scratch();
    let project = models.join("lean");
    built(&project, "trading-desk", r#"{"model":"TradingDesk"}"#);
    let lakefile = "name = \"desk\"\nversion = \"0.3.0\"\n";
    std::fs::write(project.join("lakefile.toml"), lakefile).unwrap();
    let running = lean("TradingDesk").start(&models).unwrap();
    assert_eq!(running.kind, "Lean");
    assert_eq!(running.named(), "model TradingDesk 0.3.0");
    let _ = std::fs::remove_dir_all(&models);
}

#[test]
fn a_lean_model_s_own_version_wins_and_one_with_no_lakefile_has_none() {
    let dir = scratch();
    built(&dir, "desk", r#"{"model":"Desk","version":"9"}"#);
    std::fs::write(dir.join("lakefile.toml"), "version = \"0.3.0\"\n").unwrap();
    let given = lean((dir.clone(), "desk")).start(Path::new("models"));
    assert_eq!(given.unwrap().named(), "model Desk 9");
    std::fs::remove_file(dir.join("lakefile.toml")).unwrap();
    built(&dir, "bare", r#"{"model":"Bare"}"#);
    let bare = lean((dir.clone(), "bare")).start(Path::new("models"));
    assert_eq!(bare.unwrap().version, None);
    let _ = std::fs::remove_dir_all(&dir);
}
