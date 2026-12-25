//! End to end: builds `tests/fixture`, a crate under test, with sanitizer coverage on stable, as
//! `fuzz` builds a property's test target, and runs its test binary with a search armed through
//! the environment (R15), one property in a process (E21). The search finds a bug behind four
//! compared bytes that as many random tries miss, saves it through the counterexample store and
//! keeps what it reached for the next search; one with nothing to find runs until a `STOP` on its
//! stdin.
//!
//! This test binary is that build's `RUSTC_WORKSPACE_WRAPPER` too, as the probes' own end-to-end
//! test is, so it has its own `main` (`harness = false`). The build has a target directory of its
//! own, as Cargo fingerprints a wrapper's path but not what it adds, and takes none of the flags a
//! coverage or mutation run gives the outer build.

use std::env;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output, Stdio};
use std::time::Duration;

use proptastic_files::{counterexamples, fuzz};
use proptastic_probes::wrapper;

/// Set when this binary runs as the fixture's wrapper.
const WRAPPING: &str = "PROPTASTIC_SEARCHED_TEST_WRAPPING";

/// A check of the built test binary: what didn't hold, if anything.
type Check = fn(&Path) -> Result<(), String>;

/// The checks, each run on the one build. Each name starts `e2e::`, as the end-to-end tier's do.
const CHECKS: [(&str, Check); 5] = [
    (
        "e2e::an_armed_search_finds_what_random_tries_miss_and_saves_it",
        found,
    ),
    ("e2e::an_armed_search_runs_until_it_is_stopped", stopped),
    (
        "e2e::an_input_that_hangs_is_written_and_ends_it_with_3",
        hung,
    ),
    (
        "e2e::steps_on_threads_longer_than_the_limit_dont_hang",
        own_deadline,
    ),
    ("e2e::an_unarmed_property_runs_its_random_tries", unarmed),
];

/// The properties' ids, as the manifest has them: the fixture's test binary, and the test.
const HEADER_READER: &str = "search-fixture::header a_header_never_breaks_the_reader";
const UNTIL_STOPPED: &str =
    "search-fixture::header a_reader_with_no_bug_is_searched_until_it_is_stopped";

const HANGS: &str = "search-fixture::header a_reader_that_never_returns_hangs";
const THREADED: &str = "search-fixture::header steps_that_take_a_while_are_no_hang";

/// The most a search here may take; one that takes it has failed.
const BUDGET: &str = "120s";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if env::var_os(WRAPPING).is_some() {
        return wrap(args);
    }
    let checks: Vec<(&str, Check)> = CHECKS
        .into_iter()
        .filter(|(name, _)| chosen(name, &args))
        .collect();
    if args.iter().any(|arg| arg == "--list") {
        checks.iter().for_each(|(name, _)| println!("{name}: test"));
        return ExitCode::SUCCESS;
    }
    println!("\nrunning {} tests", checks.len());
    if checks.is_empty() {
        return ExitCode::SUCCESS;
    }
    let built = env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|this| build(&this));
    let mut passed = true;
    for (name, check) in checks {
        let checked = built.as_deref().map_err(Clone::clone).and_then(check);
        if let Err(why) = &checked {
            eprintln!("{name}: {why}");
        }
        passed &= checked.is_ok();
        let said = if checked.is_ok() { "ok" } else { "FAILED" };
        println!("test {name} ... {said}");
    }
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// libtest's options whose value is the next argument, `--format terse`, which isn't a filter.
const TAKE_A_VALUE: [&str; 6] = [
    "--format",
    "--color",
    "--test-threads",
    "--logfile",
    "--shuffle-seed",
    "-Z",
];

/// Whether libtest's arguments choose the test `name`: any filter in its name, or none given, and
/// no `--skip` in it, so `--skip e2e::` leaves it out of the unit tier as it does libtest's.
fn chosen(name: &str, args: &[OsString]) -> bool {
    let mut filters = Vec::new();
    let mut skips = Vec::new();
    let mut words = args.iter().map(|arg| arg.to_string_lossy());
    while let Some(word) = words.next() {
        if word == "--skip" {
            skips.extend(words.next());
        } else if TAKE_A_VALUE.contains(&&*word) {
            words.next();
        } else if !word.starts_with('-') {
            filters.push(word);
        }
    }
    let filtered = filters.is_empty() || filters.iter().any(|filter| name.contains(&**filter));
    filtered && !skips.iter().any(|skip| name.contains(&**skip))
}

/// Runs rustc as Cargo asked, with coverage where the wrapper's rules add it.
fn wrap(args: Vec<OsString>) -> ExitCode {
    let Some(mut rustc) = wrapper::rustc(args) else {
        eprintln!("searched: run as RUSTC_WORKSPACE_WRAPPER, rustc's path first");
        return ExitCode::from(2);
    };
    match rustc.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("searched: couldn't run rustc: {error}");
            ExitCode::from(2)
        }
    }
}

/// Builds the fixture's test target with `this` binary as its wrapper, in a target directory of
/// its own: the test binary's path.
fn build(this: &Path) -> Result<PathBuf, String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/Cargo.toml");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("search-fixture");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args([
            "test",
            "--locked",
            "--offline",
            "--no-run",
            "--test",
            "header",
        ])
        .args([
            "--message-format=json-render-diagnostics",
            "--manifest-path",
        ])
        .arg(manifest)
        .arg("--target-dir")
        .arg(target)
        .env("RUSTC_WORKSPACE_WRAPPER", this)
        .env(WRAPPING, "1")
        .stderr(Stdio::inherit());
    for (name, _) in env::vars_os() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("the fixture didn't build: {}", output.status));
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["target"]["name"] == "header")
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
        .ok_or_else(|| "the build named no test binary".to_string())
}

/// Whether a variable is the outer build's alone: its flags, from a coverage or a mutation run,
/// and its target directory.
fn outer_build_only(name: &OsString) -> bool {
    let name = name.to_string_lossy();
    [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTDOCFLAGS",
        "CARGO_ENCODED_RUSTDOCFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_RUSTFLAGS",
    ]
    .contains(&name.as_ref())
        || name.starts_with("CARGO_LLVM_COV")
        || name.starts_with("PROPTASTIC_")
}

/// A fresh directory for one check, the project the test binary runs in.
fn project(name: &str) -> Result<PathBuf, String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("searched-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

/// The test binary running the one test `test` in `project`, its files there, with `variables`.
fn property(binary: &Path, test: &str, project: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(binary);
    command
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .current_dir(project)
        .env("PROPTASTIC_DIR", project.join("out"))
        .env("PROPTASTIC_CORPUS", "off")
        // As Cargo sets them when it runs a test binary, and as `fuzz` will.
        .env("CARGO_PKG_NAME", "search-fixture")
        .env(
            "CARGO_MANIFEST_DIR",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture"),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("PROPTASTIC_") {
            command.env_remove(name);
        }
    }
    // Plain, as the checks read the failure's text, whatever colour the outer run forces.
    for forced in ["CARGO_TERM_COLOR", "CLICOLOR_FORCE", "FORCE_COLOR"] {
        command.env_remove(forced);
    }
    command.env("PROPTASTIC_COLOR", "never");
    command.envs(variables.iter().copied());
    command
}

/// The answers among a run's output, each split at its tabs.
fn answers(output: &Output) -> Vec<Vec<String>> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.contains('\t'))
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect()
}

/// The answer that starts with `word`.
fn answer(answers: &[Vec<String>], word: &str) -> Result<Vec<String>, String> {
    answers
        .iter()
        .find(|answer| answer[0] == word)
        .cloned()
        .ok_or_else(|| format!("no {word} in {answers:?}"))
}

fn said(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn found(binary: &Path) -> Result<(), String> {
    let project = project("found")?;
    let armed = [
        ("PROPTASTIC_FUZZ", HEADER_READER),
        ("PROPTASTIC_FUZZ_SEED", "0x5eed"),
        ("PROPTASTIC_BUDGET", BUDGET),
    ];
    let test = "a_header_never_breaks_the_reader";
    let output = property(binary, test, &project, &armed)
        .output()
        .map_err(|error| error.to_string())?;
    let answers = answers(&output);
    let started = answer(&answers, "STARTED")?;
    let loaded: u64 = started[2].parse().map_err(|_| said(&output))?;
    let found = answer(&answers, "FOUND")?;
    let tries: u64 = found[2].parse().map_err(|_| said(&output))?;
    let header = "tries of a search (seed 0x5eed)";
    let checks = [
        (started[1] == HEADER_READER, "STARTED names the property"),
        (loaded > 0, "the binary has its edges loaded"),
        (!output.status.success(), "the test failed"),
        (said(&output).contains(header), "the header counts a search"),
        // A `Vec<u8>` shows as a byte string in hex (decision 93).
        (
            said(&output).contains(r#"b"\xca\xfe\xba\xbe\x00".to_vec()"#),
            "shrunk",
        ),
        // Without the counters reset or the comparisons read, it takes a million and more.
        (tries < 50_000, "found in fewer than 50,000 tries"),
    ];
    held(&checks, &output)?;
    let saved = counterexamples::read(&project.join("out"), HEADER_READER)
        .map_err(|error| error.to_string())?
        .ok_or("no counterexample saved")?;
    if saved.id.as_deref() != Some(found[1].as_str()) {
        return Err(format!("saved {:?}, found {found:?}", saved.id));
    }
    let kept = fuzz::read(&fuzz::dir(&project.join(fuzz::DIR), HEADER_READER))
        .map_err(|error| error.to_string())?;
    // Each input's counts its own, after a reset: carried from one to the next, every input
    // looks new, and a search keeps five times as many.
    if kept.is_empty() || kept.len() > 30 {
        return Err(format!("{} kept for the next search", kept.len()));
    }
    eprintln!(
        "searched: found in {tries} tries, {} inputs kept",
        kept.len()
    );
    Ok(())
}

/// Fails with the first check that didn't hold, and what the run said.
fn held(checks: &[(bool, &str)], output: &Output) -> Result<(), String> {
    match checks.iter().find(|(held, _)| !held) {
        Some((_, what)) => Err(format!("not so: {what}\n{}", said(output))),
        None => Ok(()),
    }
}

fn hung(binary: &Path) -> Result<(), String> {
    let project = project("hung")?;
    let armed = [
        ("PROPTASTIC_FUZZ", HANGS),
        ("PROPTASTIC_FUZZ_SEED", "0x5eed"),
        ("PROPTASTIC_FUZZ_INPUT_LIMIT", "300"),
        ("PROPTASTIC_BUDGET", BUDGET),
    ];
    let test = "a_reader_that_never_returns_hangs";
    let output = property(binary, test, &project, &armed)
        .output()
        .map_err(|error| error.to_string())?;
    let written: Vec<PathBuf> = std::fs::read_dir(project.join("out/fuzz"))
        .map_err(|error| format!("{error}\n{}", said(&output)))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    let [file] = &written[..] else {
        return Err(format!("not one hang: {written:?}"));
    };
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let choices = proptastic_files::choices::Choices::parse(text.trim_end())?;
    let bytes =
        proptastic::Source::replay(&choices).draw(proptastic::lists(proptastic::integers::<u8>()));
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let checks = [
        (output.status.code() == Some(3), "it ends with 3"),
        (name.starts_with("hang-") && name.len() == 13, "its name"),
        (text.ends_with('\n'), "a line"),
        (bytes.len() >= 3, "the input written is the one that hangs"),
    ];
    held(&checks, &output)
}

fn own_deadline(binary: &Path) -> Result<(), String> {
    let project = project("threaded")?;
    let armed = [
        ("PROPTASTIC_FUZZ", THREADED),
        ("PROPTASTIC_FUZZ_SEED", "0x5eed"),
        ("PROPTASTIC_FUZZ_INPUT_LIMIT", "200"),
        ("PROPTASTIC_TRIES", "2"),
    ];
    let test = "steps_that_take_a_while_are_no_hang";
    let output = property(binary, test, &project, &armed)
        .output()
        .map_err(|error| error.to_string())?;
    answer(&answers(&output), "SEARCHED").map_err(|why| format!("{why}\n{}", said(&output)))?;
    held(&[(output.status.success(), "it passes")], &output)
}

fn unarmed(binary: &Path) -> Result<(), String> {
    let project = project("unarmed")?;
    let random = [("PROPTASTIC_TRIES", "20000"), ("PROPTASTIC_SEED", "0x5eed")];
    let test = "a_header_never_breaks_the_reader";
    let output = property(binary, test, &project, &random)
        .output()
        .map_err(|error| error.to_string())?;
    let checks = [
        (output.status.success(), "20,000 random tries miss the bug"),
        (answers(&output).is_empty(), "nothing armed, nothing said"),
    ];
    held(&checks, &output)
}

fn stopped(binary: &Path) -> Result<(), String> {
    let project = project("stopped")?;
    // The budget only stops a search that a STOP didn't.
    let armed = [
        ("PROPTASTIC_FUZZ", UNTIL_STOPPED),
        ("PROPTASTIC_BUDGET", BUDGET),
    ];
    let test = "a_reader_with_no_bug_is_searched_until_it_is_stopped";
    let clock = std::time::Instant::now();
    let mut child = property(binary, test, &project, &armed)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let mut lines = BufReader::new(stdout).lines();
    let started = lines
        .by_ref()
        .map_while(Result::ok)
        .find(|line| line.starts_with("STARTED"));
    if started.is_none() {
        let _ = child.kill();
        return Err("the search never started".into());
    }
    std::thread::sleep(Duration::from_millis(300));
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    writeln!(stdin, "STOP").map_err(|error| error.to_string())?;
    let rest: Vec<String> = lines.map_while(Result::ok).collect();
    let status = child.wait().map_err(|error| error.to_string())?;
    let searched = rest.iter().find(|line| line.starts_with("SEARCHED\t"));
    let tries = searched.and_then(|line| line.split('\t').nth(1)?.parse::<u64>().ok());
    let stopped = clock.elapsed() < Duration::from_secs(60);
    match (status.success(), tries) {
        (true, Some(tries)) if tries > 0 && stopped => Ok(()),
        _ => Err(format!("{status} after {:?}: {rest:?}", clock.elapsed())),
    }
}
