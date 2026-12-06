//! Building the models before the tests, as a project runs it (E31): `proptastic::models::build`
//! and `proptastic::models::check` under the settings in the environment, each in a child process
//! running one of the ignored tests below, on a copy of the specs in `tests/models`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Runs the ignored test `name` alone in a child process, under `variables` and no other
/// `PROPTASTIC_*` setting, and gives whether it passed and what it printed.
// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn child(name: &str, variables: &[(&str, &str)]) -> (bool, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([
        name,
        "--exact",
        "--ignored",
        "--test-threads=1",
        "--nocapture",
    ]);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("PROPTASTIC_") {
            command.env_remove(key);
        }
    }
    command.envs(variables.iter().copied());
    let Output {
        status,
        stdout,
        stderr,
    } = command.output().unwrap();
    let printed = String::from_utf8_lossy(&stdout).into_owned() + &String::from_utf8_lossy(&stderr);
    (status.success(), printed)
}

/// A directory of the models' own, holding a copy of spec Counter, removed when it's dropped.
struct Models(PathBuf);

impl Models {
    #[cfg(test)]
    fn counter(name: &str) -> Self {
        let models =
            std::env::temp_dir().join(format!("proptastic-models-{name}-{}", std::process::id()));
        let tla = models.join("tla");
        std::fs::create_dir_all(&tla).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla");
        for file in ["Counter.tla", "Counter.cfg"] {
            std::fs::copy(fixture.join(file), tla.join(file)).unwrap();
        }
        Self(models)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap_or_default()
    }
}

impl Drop for Models {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "run by the build and check cases below, in a child process"]
fn builds_the_models() {
    proptastic::models::build();
}

#[test]
#[ignore = "run by the build and check cases below, in a child process"]
fn checks_the_models() {
    proptastic::models::check();
}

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

/// A `JAVA_HOME` of the test's own whose `java` dumps spec Counter's graph where TLC is told to,
/// as TLC would, so building and checking run end to end without starting a JVM.
#[cfg(test)]
#[cfg(unix)]
fn dumping_java(models: &Models) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let home = models.0.join("jdk");
    std::fs::create_dir_all(home.join("bin")).unwrap();
    let graph = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/models/tla/Counter.dot");
    let java = home.join("bin/java");
    let script = format!(
        "#!/bin/sh\n[ -n \"$PROPTASTIC_FAKE_PROBE\" ] && exit 0\nwhile [ \"$1\" != dot,actionlabels \
         ]; do shift; done; cp '{}' \"$2.dot\"\n",
        graph.display()
    );
    std::fs::write(&java, script).unwrap();
    std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Linux won't run a file another thread's fork still holds open for writing: wait until it
    // will.
    let probe = || {
        Command::new(&java)
            .env("PROPTASTIC_FAKE_PROBE", "1")
            .status()
    };
    while probe().is_err_and(|error| error.raw_os_error() == Some(26)) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    home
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
