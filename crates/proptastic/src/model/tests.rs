use std::cell::RefCell;
use std::io::Cursor;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// What a model was sent, kept where the test can read it after the model has it.
#[derive(Clone, Default)]
struct Sent(Rc<RefCell<Vec<u8>>>);

impl Write for Sent {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sent {
    fn text(&self) -> String {
        String::from_utf8(self.0.borrow().clone()).unwrap()
    }
}

/// A writer that's always refused, as a pipe to a model that stopped is.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A writer that takes every byte but can't flush them.
struct Unflushed;

impl Write for Unflushed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

/// A reader that fails, as one whose bytes aren't UTF-8 does.
struct Unreadable;

impl std::io::Read for Unreadable {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::InvalidData.into())
    }
}

pub(crate) const HELLO: &str = r#"{"model":"LeapYear","outcomes":[{"name":"leap","about":"divisible by 4"},{"name":"common"}],"proved":["leap_iff"],"version":"1.2.0"}"#;

/// A command model that says `lines`, whatever it's sent, and what it was sent.
fn talking(lines: &str) -> (Result<Running, String>, Sent) {
    let sent = Sent::default();
    let from = Box::new(Cursor::new(lines.as_bytes().to_vec()));
    (
        Running::talking("command", Box::new(sent.clone()), from),
        sent,
    )
}

/// A command model that greets with [`HELLO`] and is written to `to`.
fn writing_to(to: impl Write + 'static) -> Running {
    let from = Box::new(Cursor::new(format!("{HELLO}\n").into_bytes()));
    Running::talking("command", Box::new(to), from).unwrap()
}

fn whole(digits: &str) -> Json {
    Json::Whole(digits.to_string())
}

#[test]
fn a_command_is_its_executable_then_its_arguments() {
    let model = command(["python3", "model.py"]);
    let program = Program::Command {
        program: "python3".into(),
        arguments: vec!["model.py".into()],
    };
    assert_eq!(model, Model { program });
    assert_eq!(command(vec![String::from("model")]), command(["model"]));
}

#[test]
fn a_command_needs_its_executable() {
    let refused = std::panic::catch_unwind(|| command(Vec::<String>::new())).unwrap_err();
    let said = refused.downcast_ref::<&str>().unwrap();
    assert!(
        said.starts_with("proptastic: command(…) needs the executable to run"),
        "{said}"
    );
}

#[test]
fn a_lean_model_by_name_is_the_program_lake_names_for_it() {
    let program = Program::Lean {
        project: None,
        executable: "trading-desk".into(),
    };
    assert_eq!(lean("TradingDesk"), Model { program });
    assert_eq!(lean(String::from("Trading")), lean("Trading"));
    let at = Program::Lean {
        project: Some("lean".into()),
        executable: "banking".into(),
    };
    assert_eq!(lean(("lean", "banking")), Model { program: at });
}

#[test]
fn lake_names_a_program_with_a_hyphen_where_lower_case_meets_a_capital() {
    assert_eq!(executable_for("Trading"), "trading");
    assert_eq!(executable_for("TradingDesk"), "trading-desk");
    assert_eq!(executable_for("Desk2Book"), "desk2-book");
    assert_eq!(executable_for("HTTPServer"), "httpserver");
    assert_eq!(executable_for("lower"), "lower");
    assert_eq!(executable_for("A_B"), "a_b");
}

#[test]
fn a_model_s_first_line_names_it_its_outcomes_what_it_proved_and_its_version() {
    let hello = hello(HELLO).unwrap();
    let outcomes = vec![
        Outcome {
            name: "leap".into(),
            about: Some("divisible by 4".into()),
        },
        Outcome {
            name: "common".into(),
            about: None,
        },
    ];
    let expected = Hello {
        name: "LeapYear".into(),
        outcomes,
        proved: vec!["leap_iff".into()],
        version: Some("1.2.0".into()),
    };
    assert_eq!(hello, expected);
}

#[test]
fn a_first_line_may_leave_out_all_but_the_model() {
    let hello = hello(r#"{"model":"Bare","version":null}"#).unwrap();
    assert_eq!(hello.name, "Bare");
    assert!(hello.outcomes.is_empty());
    assert!(hello.proved.is_empty());
    assert_eq!(hello.version, None);
    let unnamed = super::hello(r#"{"outcomes":[{"about":null}],"version":2}"#).unwrap();
    assert_eq!(unnamed.name, "null");
    assert_eq!(unnamed.outcomes[0].name, "");
    assert_eq!(unnamed.outcomes[0].about, None);
    assert_eq!(unnamed.version, Some("2".into()));
}

#[test]
fn a_first_line_that_isn_t_an_object_is_refused() {
    let said = "the model's first line, naming the model and its outcomes, isn't a JSON object: ";
    assert_eq!(hello("[1]").unwrap_err(), format!("{said}[1]"));
    assert_eq!(hello("hello").unwrap_err(), format!("{said}hello"));
}

#[test]
fn a_model_is_asked_with_a_line_of_values_and_answers_with_one() {
    let lines = format!("{HELLO}\n{{\"outcome\":\"leap\",\"answer\":true}}\r\n");
    let (running, sent) = talking(&lines);
    let mut running = running.unwrap();
    assert_eq!(running.kind, "command");
    assert_eq!(running.version, Some("1.2.0".into()));
    assert_eq!(running.named(), "model LeapYear 1.2.0");
    let answer = running.ask(&Json::Array(vec![whole("2024")])).unwrap();
    assert_eq!(sent.text(), "[2024]\n");
    let leap = Answer {
        outcome: "leap".into(),
        answer: Json::Bool(true),
    };
    assert_eq!(answer, leap);
}

#[test]
fn an_answer_with_no_outcome_or_answer_is_empty_and_null() {
    let (running, _) = talking(&format!("{HELLO}\n{{}}\n"));
    let answer = running.unwrap().ask(&Json::Array(Vec::new())).unwrap();
    let empty = Answer {
        outcome: String::new(),
        answer: Json::Null,
    };
    assert_eq!(answer, empty);
}

#[test]
fn a_model_without_a_version_is_named_without_one() {
    let (running, _) = talking("{\"model\":\"Desk\"}\n");
    let running = running.unwrap();
    assert_eq!(running.version, None);
    assert_eq!(running.named(), "model Desk");
}

/// What asking a model that greets with [`HELLO`] then says `lines` fails with.
fn refused_after(lines: &str) -> String {
    let (running, _) = talking(&format!("{HELLO}\n{lines}"));
    running.unwrap().ask(&Json::Null).unwrap_err()
}

#[test]
fn what_goes_wrong_with_a_model_s_answer_says_which() {
    assert_eq!(
        refused_after("{\"error\":\"ArithmeticException: / by zero\"}\n"),
        "the model LeapYear said: ArithmeticException: / by zero"
    );
    assert_eq!(
        refused_after(""),
        "the model LeapYear stopped without a word"
    );
    assert_eq!(
        refused_after("leap\n"),
        "the model's an answer isn't a JSON object: leap"
    );
}

#[test]
fn a_model_that_stopped_or_can_t_be_read_says_so() {
    let (running, _) = talking("");
    assert_eq!(running.err().unwrap(), "the model stopped without a word");
    let unreadable = Box::new(BufReader::new(Unreadable));
    let refused = Running::talking("command", Box::new(Sent::default()), unreadable);
    let said = refused.err().unwrap();
    assert!(said.starts_with("the model couldn't be read ("), "{said}");
    let stopped = writing_to(Closed).ask(&Json::Null).unwrap_err();
    assert!(
        stopped.starts_with("the model LeapYear stopped ("),
        "{stopped}"
    );
    let unflushed = writing_to(Unflushed).ask(&Json::Null).unwrap_err();
    assert!(
        unflushed.starts_with("the model LeapYear stopped ("),
        "{unflushed}"
    );
    let mut gone = writing_to(Sent::default());
    gone.from = Box::new(BufReader::new(Unreadable));
    let unread = gone.ask(&Json::Null).unwrap_err();
    assert!(
        unread.starts_with("the model LeapYear couldn't be read ("),
        "{unread}"
    );
}

#[test]
fn a_bad_first_line_stops_the_property() {
    let (running, _) = talking("not json\n");
    assert_eq!(
        running.err().unwrap(),
        "proptastic: the model's first line, naming the model and its outcomes, isn't a JSON \
         object: not json"
    );
}

/// A fresh directory of this test's own.
pub(crate) fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "proptastic-model-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_model_that_can_t_start_says_how_to_build_it() {
    let models = scratch();
    let refused = lean("TradingDesk").start(&models).err().unwrap();
    let lean = models.join("lean");
    let program = lean.join(".lake/build/bin").join("trading-desk");
    let starts = format!(
        "proptastic: couldn't start the model {} (",
        program.display()
    );
    assert!(refused.starts_with(&starts), "{refused}");
    let ends = format!("): run `lake build` in {}", lean.display());
    assert!(refused.ends_with(&ends), "{refused}");
    let missing = command(["no-such-model-anywhere", "--flag"]).start(&models);
    let said = missing.err().unwrap();
    assert!(
        said.starts_with("proptastic: couldn't start the model no-such-model-anywhere --flag ("),
        "{said}"
    );
    assert!(said.ends_with(')'), "{said}");
    let _ = std::fs::remove_dir_all(&models);
}

#[cfg(unix)]
mod processes {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A model that greets with `hello`, then answers every line with `answer`.
    fn script(hello: &str, answer: &str) -> String {
        format!("echo '{hello}'; while read -r line; do echo '{answer}'; done")
    }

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
            refused.err().unwrap(),
            "proptastic: the model's first line, naming the model and its outcomes, isn't a \
             JSON object: hello"
        );
    }

    /// A Lake project in `project`, its program `executable` greeting with `hello`.
    fn built(project: &Path, executable: &str, hello: &str) {
        let bin = project.join(".lake/build/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let program = bin.join(executable);
        let text = format!("#!/bin/sh\n{}\n", script(hello, "{}"));
        std::fs::write(&program, text).unwrap();
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&program, executable).unwrap();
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
}

#[test]
fn a_lakefile_toml_s_package_version_comes_before_its_first_table() {
    let toml = |text: &str| version::from_toml(text);
    assert_eq!(
        toml("name = \"desk\"\nversion = \"0.1.0\"\n"),
        Some("0.1.0".into())
    );
    assert_eq!(toml("version=\"2\" # the package's\n"), Some("2".into()));
    assert_eq!(
        toml("name = \"desk\"\n[[lean_lib]]\nversion = \"0.1.0\"\n"),
        None
    );
    assert_eq!(toml("versioned = \"1\"\n"), None);
    assert_eq!(toml("version = \"\"\n"), None);
    assert_eq!(toml("version = 1\n"), None);
    assert_eq!(toml("  version = \"1\"\n"), None);
    assert_eq!(toml("version = \"1\n"), None);
}

#[test]
fn a_lakefile_lean_s_version_is_a_v_literal() {
    let lakefile = "package desk where\n  version := v!\"0.2.0\"\n";
    assert_eq!(version::from_lean(lakefile), Some("0.2.0".into()));
    assert_eq!(version::from_lean("version:=v!\"3\""), Some("3".into()));
    assert_eq!(version::from_lean("myversion := v!\"1\""), None);
    assert_eq!(version::from_lean("my_version := v!\"1\""), None);
    assert_eq!(version::from_lean("2version := v!\"1\""), None);
    assert_eq!(
        version::from_lean("-- version\nversion := v!\"4\""),
        Some("4".into())
    );
    assert_eq!(version::from_lean("version := \"1\""), None);
    assert_eq!(version::from_lean("version = v!\"1\""), None);
}

#[test]
fn a_lake_project_without_a_package_version_is_versioned_by_its_sources() {
    let dir = scratch();
    let write = |path: &str, text: &str| std::fs::write(dir.join(path), text).unwrap();
    std::fs::create_dir_all(dir.join("Desk/.lake")).unwrap();
    std::fs::create_dir_all(dir.join(".lake/build")).unwrap();
    write("lakefile.lean", "package desk where\n");
    write("Desk.lean", "def fits := true\n");
    write("Desk/Rule.lean", "theorem t : True := trivial\n");
    write("Desk/.lake/Old.lean", "ignored");
    write(".lake/build/Out.lean", "ignored");
    write("README.md", "ignored");
    let first = version::lake(&dir).unwrap();
    assert_eq!(first.len(), "sha256:".len() + 8, "{first}");
    assert!(first.starts_with("sha256:"), "{first}");
    write("README.md", "still ignored");
    write(".lake/build/Out.lean", "still ignored");
    write("Desk/.lake/Old.lean", "still ignored");
    assert_eq!(version::lake(&dir).unwrap(), first);
    write("lean-toolchain", "leanprover/lean4:v4.20.0\n");
    let toolchain = version::lake(&dir).unwrap();
    assert_ne!(toolchain, first);
    write("lake-manifest.json", "{}");
    let manifest = version::lake(&dir).unwrap();
    assert_ne!(manifest, toolchain);
    write("Desk/Rule.lean", "theorem u : True := trivial\n");
    assert_ne!(version::lake(&dir).unwrap(), manifest);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lake_project_s_toml_wins_over_its_lean_lakefile() {
    let dir = scratch();
    std::fs::write(dir.join("lakefile.toml"), "version = \"1\"\n").unwrap();
    std::fs::write(dir.join("lakefile.lean"), "version := v!\"2\"\n").unwrap();
    assert_eq!(version::lake(&dir), Some("1".into()));
    std::fs::remove_file(dir.join("lakefile.toml")).unwrap();
    assert_eq!(version::lake(&dir), Some("2".into()));
    std::fs::remove_file(dir.join("lakefile.lean")).unwrap();
    assert_eq!(version::lake(&dir), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hash_is_of_each_file_s_path_and_bytes_in_path_order() {
    let dir = scratch();
    std::fs::create_dir_all(dir.join("A")).unwrap();
    std::fs::write(dir.join("b.lean"), "b").unwrap();
    std::fs::write(dir.join("A/a.lean"), "a").unwrap();
    // SHA-256 of "A/a.leanab.leanb": each path from the project, with `/`, then its bytes.
    let files = [dir.join("b.lean"), dir.join("A/a.lean")];
    assert_eq!(version::hash(&dir, &files), "sha256:5e609dc4");
    let reversed = [dir.join("A/a.lean"), dir.join("b.lean")];
    assert_eq!(version::hash(&dir, &reversed), "sha256:5e609dc4");
    let _ = std::fs::remove_dir_all(&dir);
}
