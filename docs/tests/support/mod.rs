//! What the docs' tests share. A page's property that fails on purpose is an ignored test, so
//! `cargo test` passes; the page's file runs each one alone in a child process, as cargo runs it,
//! and holds what it printed to `docs/output/<file>/<test>.txt`, so what a page shows is what the
//! property prints. It runs each again with `PROPTASTIC_COLOR=always`, as a terminal shows it, and
//! holds that to `<test>.ansi` beside it, which the site shows in colour: with its escape codes
//! taken out it must be the plain capture, so the colour never says anything else. Where a run
//! prints no colour there's no `.ansi`. `PROPTASTIC_DOCS_WRITE=1` writes them again (`just
//! docs-output`).
//!
//! `cfg(test)` marks the module as the tests', where clippy lets `unwrap` stand as an assertion.
#![cfg(test)]
#![allow(dead_code, reason = "each page's file uses what it needs of it")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The variables that would change what a property prints, beyond the seed: the settings, the
/// width, backtraces, colour, and nextest's, which change the rerun line's host.
const UNSET: [&str; 7] = [
    "COLUMNS",
    "RUST_BACKTRACE",
    "NO_COLOR",
    "FORCE_COLOR",
    "CLICOLOR_FORCE",
    "CARGO_TERM_COLOR",
    "TERM",
];

/// The workspace's root, which a failure's `saved:` path starts with on this machine.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .find(|dir| dir.join("Cargo.lock").is_file())
        .unwrap()
        .to_path_buf()
}

/// The docs' directory, `docs/` in the workspace.
pub fn docs() -> PathBuf {
    root().join("docs")
}

/// Whether this run writes what's kept, `PROPTASTIC_DOCS_WRITE=1`, rather than checks it.
pub fn writing() -> bool {
    std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some_and(|value| value == "1")
}

/// TLA+'s `tla2tools.jar`, as `PROPTASTIC_TEST_TLC` names it, which CI fetches pinned by its
/// checksum (`scripts/tlc.sh`): a page that follows a spec is checked only where it's given, as
/// what a failure says of the spec's invariants comes from TLC.
pub fn tlc() -> Option<std::ffi::OsString> {
    std::env::var_os("PROPTASTIC_TEST_TLC").filter(|jar| !jar.is_empty())
}

/// One property that fails on purpose, run for a page.
pub struct Failing<'a> {
    /// The capture's name: a page shows it as `<page>/<name>`.
    pub name: &'a str,
    /// The ignored test that fails, by its path in this test binary.
    pub test: &'a str,
    /// The seed it runs with.
    pub seed: &'a str,
    /// The variables a runner sets, beyond cargo's: nextest's `NEXTEST_BINARY_ID`, say.
    pub under: &'a [(&'a str, &'a str)],
}

/// Runs each of `failing` alone in a child process, and holds the message it panicked with to
/// `docs/output/<page>/<name>.txt`. A capture of the page's that no test here makes fails, so one
/// can't go stale.
pub fn failures(page: &str, failing: &[Failing]) {
    failures_and_on_nextest(page, failing, &[]);
}

/// One property that fails on purpose, run by cargo-nextest itself, for a page that shows what
/// `cargo nextest run` prints.
pub struct OnNextest<'a> {
    /// The capture's name: a page shows it as `<page>/<name>`.
    pub name: &'a str,
    /// The package whose test it is.
    pub package: &'a str,
    /// The ignored test that fails, by its name.
    pub test: &'a str,
    /// The seed it runs with.
    pub seed: &'a str,
}

/// [`failures`], and each of `on_nextest` run by `cargo nextest run`, held as `failing` are.
/// Where nextest isn't installed its captures are kept as they are, unless
/// `PROPTASTIC_TEST_NEXTEST=required`, as CI's Linux job sets, where that fails.
pub fn failures_and_on_nextest(page: &str, failing: &[Failing], on_nextest: &[OnNextest]) {
    let dir = docs().join("output").join(page);
    let mut kept = BTreeSet::new();
    for OnNextest {
        name,
        package,
        test,
        seed,
    } in on_nextest
    {
        kept.insert(format!("{name}.txt"));
        let Some(printed) = run_on_nextest(package, test, seed) else {
            eprintln!("{page}/{name} isn't checked: cargo-nextest isn't installed");
            continue;
        };
        let message = message_of(&printed).unwrap_or_else(|| {
            panic!("{page}/{name} didn't fail on nextest, so a page can't show it:\n{printed}")
        });
        hold(
            &dir.join(format!("{name}.txt")),
            &message,
            &format!("{page}/{name}"),
        );
    }
    for Failing {
        name,
        test,
        seed,
        under,
    } in failing
    {
        let failed = |under: &[(&str, &str)]| {
            let printed = run_alone(test, seed, under);
            message_of(&printed).unwrap_or_else(|| {
                panic!("{page}/{name} didn't fail, so a page can't show it:\n{printed}")
            })
        };
        let message = failed(under);
        hold(
            &dir.join(format!("{name}.txt")),
            &message,
            &format!("{page}/{name}"),
        );
        kept.insert(format!("{name}.txt"));
        if let Some(under) = coloured(under) {
            kept.extend(hold_coloured(&dir, page, name, &message, &failed(&under)));
        }
    }
    stale(&dir, &kept, page);
}

/// One property that passes and prints what it found, run for a page.
pub struct Passing<'a> {
    /// The capture's name: a page shows it as `<page>/<name>`.
    pub name: &'a str,
    /// The ignored test, by its path in this test binary.
    pub test: &'a str,
    /// The seed it runs with.
    pub seed: &'a str,
    /// The variables it runs under, beyond cargo's: a number of tries, say.
    pub under: &'a [(&'a str, &'a str)],
}

/// Runs each of `passing` alone in a child process, its output not captured, and holds what it
/// printed of its own to `docs/output/<page>/<name>.txt`. A page's passes go in a directory of
/// their own, as each directory's captures are one test's.
pub fn passes(page: &str, passing: &[Passing]) {
    let dir = docs().join("output").join(page);
    let mut kept = BTreeSet::new();
    for Passing {
        name,
        test,
        seed,
        under,
    } in passing
    {
        let own = |under: &[(&str, &str)]| {
            let printed = run_alone_with(test, seed, under, &["--nocapture"]);
            // libtest says the test's name before its output, and `ok` after.
            printed
                .split_once(&format!("test {test} ... "))
                .and_then(|(_, after)| after.split_once("ok\n"))
                .map(|(own, _)| own.to_string())
                .unwrap_or_else(|| panic!("{page}/{name} didn't pass:\n{printed}"))
        };
        let plain = own(under);
        hold(
            &dir.join(format!("{name}.txt")),
            &plain,
            &format!("{page}/{name}"),
        );
        kept.insert(format!("{name}.txt"));
        if let Some(under) = coloured(under) {
            kept.extend(hold_coloured(&dir, page, name, &plain, &own(&under)));
        }
    }
    stale(&dir, &kept, page);
}

/// What each passing property in `passing` warned of on stderr, held to
/// `docs/output/<page>/<name>.txt`, as [`passes`] holds what one printed, but for how many seconds
/// a `slow` warning says drawing took, which no two runs agree on: where only that differs, the
/// capture keeps the figure of the run that wrote it.
pub fn warns(page: &str, passing: &[Passing]) {
    let dir = docs().join("output").join(page);
    let mut kept = BTreeSet::new();
    for Passing {
        name,
        test,
        seed,
        under,
    } in passing
    {
        let warned = |under: &[(&str, &str)]| {
            let (printed, warned) = run_alone_both(test, seed, under, &["--nocapture"]);
            assert!(
                printed.contains(&format!("test {test} ... ok\n")),
                "{page}/{name} didn't pass:\n{printed}"
            );
            warned
        };
        let file = dir.join(format!("{name}.txt"));
        let plain = as_kept(&file, &warned(under));
        assert!(
            !plain.is_empty(),
            "{page}/{name} passed, but warned of nothing"
        );
        hold(&file, &plain, &format!("{page}/{name}"));
        kept.insert(format!("{name}.txt"));
        if let Some(under) = coloured(under) {
            let now = with_seconds_of(&warned(&under), &plain);
            kept.extend(hold_coloured(&dir, page, name, &plain, &now));
        }
    }
    stale(&dir, &kept, page);
}

/// What comes before and after how long a `slow` warning says drawing took.
const SECONDS: (&str, &str) = (" values took ", " s, not counting the checks");

/// `text` with each figure of seconds a `slow` warning gives replaced by what `with` makes of it.
fn seconds_replaced(text: &str, mut with: impl FnMut(&str) -> String) -> String {
    let (before, after) = SECONDS;
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(before) {
        let start = at + before.len();
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let figure = rest.find(after).map(|end| &rest[..end]);
        if let Some(figure) = figure.filter(|figure| {
            !figure.is_empty()
                && figure
                    .chars()
                    .all(|c| c.is_ascii_digit() || ",.".contains(c))
        }) {
            out.push_str(&with(figure));
            rest = &rest[figure.len()..];
        }
    }
    out.push_str(rest);
    out
}

/// `text` with how long a `slow` warning says drawing took masked, as no two runs agree on it.
fn seconds_masked(text: &str) -> String {
    seconds_replaced(text, |_| "…".to_string())
}

/// `text` with the seconds `from` gives in place of its own.
fn with_seconds_of(text: &str, from: &str) -> String {
    let mut figures = Vec::new();
    seconds_replaced(from, |figure| {
        figures.push(figure.to_string());
        String::new()
    });
    let mut figures = figures.into_iter();
    seconds_replaced(text, |figure| {
        figures.next().unwrap_or_else(|| figure.to_string())
    })
}

/// What `file` keeps, when `now` differs from it only in the seconds a `slow` warning took, so a
/// page keeps the figure of the run that wrote it; else `now`.
fn as_kept(file: &Path, now: &str) -> String {
    match std::fs::read_to_string(file) {
        Ok(kept) if seconds_masked(&kept) == seconds_masked(now) => kept,
        _ => now.to_string(),
    }
}

/// Which file a failure leaves that a page shows.
pub enum Left {
    /// The counterexample saved under `counterexamples/`, to replay first.
    Counterexample,
    /// The failing input added to the corpus, as a nightly run adds it.
    CorpusEntry,
    /// The manifest, `properties.json`, laid out over lines.
    Manifest,
    /// The failure's event under `events/`, laid out over lines.
    Event,
}

/// One property that fails on purpose, run so that it keeps what it finds, for a page that
/// shows a file it left.
pub struct Leaving<'a> {
    /// The capture's name: a page shows it as `<page>/<name>`.
    pub name: &'a str,
    /// The ignored test that fails, by its path in this test binary.
    pub test: &'a str,
    /// The seed it runs with.
    pub seed: &'a str,
    /// Which file it shows.
    pub file: Left,
    /// The file's name, or its folder's for a corpus entry, as the page titles it.
    pub named: &'a str,
}

/// Runs each of `leaving` alone in a child process that keeps what it finds, the corpus recorded,
/// in a directory of its own, and holds the file it left to `docs/output/<page>/<name>.txt`.
pub fn files(page: &str, leaving: &[Leaving]) {
    let dir = docs().join("output").join(page);
    let mut kept = BTreeSet::new();
    for Leaving {
        name,
        test,
        seed,
        file,
        named,
    } in leaving
    {
        let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("left")
            .join(page)
            .join(name);
        let _ = std::fs::remove_dir_all(&scratch);
        let (build, corpus) = (scratch.join("build"), scratch.join("corpus"));
        let (build_text, corpus_text) = (build.display().to_string(), corpus.display().to_string());
        let under = [
            ("PROPTASTIC_DIR", build_text.as_str()),
            ("PROPTASTIC_CORPUS", corpus_text.as_str()),
            ("PROPTASTIC_CORPUS_RECORD", "true"),
            // A run saves its counterexample only where it replays them.
            ("PROPTASTIC_REPLAY", "true"),
        ];
        let printed = run_alone(test, seed, &under);
        assert!(
            message_of(&printed).is_some(),
            "{page}/{name} didn't fail, so it left nothing:\n{printed}"
        );
        let (found, shown) = left(file, &build, &corpus);
        let shown = shown.trim_end_matches(".txt");
        assert_eq!(
            shown, *named,
            "{page}/{name}: the name its page titles it with"
        );
        let held = dir.join(format!("{name}.txt"));
        let mut text = std::fs::read_to_string(&found).unwrap();
        if matches!(file, Left::Manifest | Left::Event) {
            text = laid_out(
                &text,
                &build,
                &std::fs::read_to_string(&held).unwrap_or_default(),
            );
        }
        hold(
            &dir.join(format!("{name}.txt")),
            &text,
            &format!("{page}/{name}"),
        );
        kept.insert(format!("{name}.txt"));
    }
    stale(&dir, &kept, page);
}

/// The file `file` names that a run left in `build` or `corpus`, and the name a page titles it
/// with: a counterexample's file, or a corpus entry's folder.
fn left(file: &Left, build: &Path, corpus: &Path) -> (PathBuf, String) {
    fn any(_: &Path) -> bool {
        true
    }
    fn an_entry(path: &Path) -> bool {
        path.file_name().is_some_and(|name| name != "property.txt")
    }
    let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
    match file {
        Left::Counterexample => {
            let found = only_file(&build.join("counterexamples"), any);
            let shown = name(&found);
            (found, shown)
        }
        Left::CorpusEntry => {
            let found = only_file(corpus, an_entry);
            let shown = name(found.parent().unwrap());
            (found, shown)
        }
        Left::Manifest => (build.join("properties.json"), "properties.json".to_string()),
        Left::Event => {
            let found = only_file(&build.join("events"), any);
            let shown = name(&found);
            (found, shown)
        }
    }
}

/// What differs from run to run in an event, so is kept as the shown file has it.
const EACH_RUN: [&str; 3] = ["run", "started", "durationMs"];

/// `text`, a JSON file the run left in `build`, laid out over lines as a page shows it, its
/// fields in the order written: the scratch directory it was written to named as a reader's run
/// names it, `target/proptastic`, and an event's fields that differ each run kept as `kept` has
/// them.
fn laid_out(text: &str, build: &Path, kept: &str) -> String {
    let mut value: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    let before: serde_json::Value = serde_json::from_str(kept).unwrap_or_default();
    let mut text = text
        .trim()
        .replace(&build.display().to_string(), "target/proptastic");
    for field in EACH_RUN {
        if let (Some(shown), Some(now)) = (before.get(field), value.get_mut(field)) {
            let (shown, now) = (shown.to_string(), now.to_string());
            text = text.replace(
                &format!("\"{field}\":{now}"),
                &format!("\"{field}\":{shown}"),
            );
        }
    }
    value = serde_json::from_str(&text).unwrap();
    assert!(value.is_object(), "a file of one JSON object");
    format!("{}\n", indented(&text))
}

/// Compact JSON `text` over lines, two spaces a level, as written: an object's fields stay in
/// their order.
fn indented(text: &str) -> String {
    let mut out = String::new();
    let (mut depth, mut in_string, mut escaped) = (0_usize, false, false);
    let mut chars = text.chars().peekable();
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '{' | '[' => {
                out.push(c);
                if matches!(chars.peek(), Some('}' | ']')) {
                    out.push(chars.next().unwrap());
                } else {
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    out
}

/// The one file under `folder`, at any depth, that `wanted` takes.
fn only_file(folder: &Path, wanted: fn(&Path) -> bool) -> PathBuf {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if wanted(&path) {
                found.push(path);
            }
        }
    }
    assert_eq!(
        found.len(),
        1,
        "one file under {}: {found:?}",
        folder.display()
    );
    found.remove(0)
}

/// The test binary itself, running the ignored test `test` alone with the seed `seed`, as cargo
/// runs it: what it printed. Its files go to `target/proptastic`, where a reader's go, wherever
/// this run's binaries were built (`cargo llvm-cov` builds them elsewhere).
fn run_alone(test: &str, seed: &str, under: &[(&str, &str)]) -> String {
    run_alone_with(test, seed, under, &[])
}

/// [`run_alone`], with more of libtest's arguments.
pub fn run_alone_with(test: &str, seed: &str, under: &[(&str, &str)], more: &[&str]) -> String {
    run_alone_both(test, seed, under, more).0
}

/// [`run_alone_with`]: what the test binary printed, and what it wrote to stderr.
fn run_alone_both(
    test: &str,
    seed: &str,
    under: &[(&str, &str)],
    more: &[&str],
) -> (String, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    for (key, _) in std::env::vars_os() {
        let key = key.to_string_lossy().into_owned();
        if key.starts_with("PROPTASTIC_") || key.starts_with("NEXTEST") || UNSET.contains(&&*key) {
            command.env_remove(key);
        }
    }
    // TLC, where the run has it, for a spec's invariants on a failure that doesn't follow it.
    if let Some(jar) = tlc() {
        command.env("PROPTASTIC_TLC", jar);
    }
    let output = command
        .env("PROPTASTIC_DIR", root().join("target").join("proptastic"))
        .env("PROPTASTIC_SEED", seed)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .envs(under.iter().copied())
        .args([test, "--exact", "--ignored", "--test-threads=1"])
        .args(more)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `cargo nextest run` running the ignored test `test` of `package` alone with the seed `seed`,
/// its output not captured: what it and the test printed, or none where nextest isn't installed.
/// It builds in a target directory of its own, as this run's holds cargo's lock, and with none
/// of the flags a coverage run adds; its files go to `target/proptastic`, as [`run_alone`]'s do.
fn run_on_nextest(package: &str, test: &str, seed: &str) -> Option<String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let installed = Command::new(&cargo)
        .args(["nextest", "--version"])
        .output()
        .is_ok_and(|output| output.status.success());
    if !installed {
        let required = std::env::var_os("PROPTASTIC_TEST_NEXTEST").is_some_and(|v| v == "required");
        assert!(
            !required,
            "PROPTASTIC_TEST_NEXTEST=required, and cargo-nextest isn't installed"
        );
        return None;
    }
    let mut command = Command::new(&cargo);
    for (key, _) in std::env::vars_os() {
        let key = key.to_string_lossy().into_owned();
        let coverage = key.starts_with("CARGO_LLVM_COV")
            || key.starts_with("LLVM_PROFILE")
            || ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTDOCFLAGS"].contains(&&*key);
        let jobs = ["CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"].contains(&&*key);
        if key.starts_with("PROPTASTIC_")
            || key.starts_with("NEXTEST")
            || UNSET.contains(&&*key)
            || coverage
            || jobs
        {
            command.env_remove(key);
        }
    }
    let output = command
        .current_dir(root())
        .env(
            "CARGO_TARGET_DIR",
            root().join("target").join("docs-nextest"),
        )
        .env("PROPTASTIC_DIR", root().join("target").join("proptastic"))
        .env("PROPTASTIC_SEED", seed)
        .env("PROPTASTIC_CORPUS", "off")
        .env("PROPTASTIC_REPLAY", "false")
        .args(["nextest", "run", "--locked", "-p", package])
        .args(["--run-ignored", "only", "--no-capture", "--no-fail-fast"])
        .args(["-E", &format!("test(={test})")])
        .output()
        .unwrap();
    Some(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// The panic's message in what a test binary printed, the workspace's root taken off its paths
/// so it reads as it does on any machine: `saved: target/proptastic/events/…`.
fn message_of(printed: &str) -> Option<String> {
    let after = printed.split_once("panicked at ")?.1;
    let message = after.split_once(":\n")?.1;
    let message = message.split_once("\nnote: run with `RUST_BACKTRACE=1`")?.0;
    let root = format!("{}{}", root().display(), std::path::MAIN_SEPARATOR);
    Some(format!("{}\n", fenced(&message.replace(&root, ""))))
}

/// `message` with the agent format's fence token, random each run, shown as `0badc0de`, as the
/// Java edition's docs show it.
fn fenced(message: &str) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(at) = rest.find("proptastic-data ") {
        let (before, after) = rest.split_at(at + "proptastic-data ".len());
        out.push_str(before);
        match after.split_once(">>") {
            Some((token, _))
                if token.len() == 8 && token.chars().all(|c| c.is_ascii_hexdigit()) =>
            {
                out.push_str("0badc0de");
                rest = &after[8..];
            }
            _ => rest = after,
        }
    }
    out.push_str(rest);
    out
}

/// `under` with `PROPTASTIC_COLOR=always`, for a capture's run in colour: none where `under`
/// already chooses the colour, as that capture is already as it asks.
fn coloured<'a>(under: &[(&'a str, &'a str)]) -> Option<Vec<(&'a str, &'a str)>> {
    if under.iter().any(|(key, _)| *key == "PROPTASTIC_COLOR") {
        return None;
    }
    let mut coloured = under.to_vec();
    coloured.push(("PROPTASTIC_COLOR", "always"));
    Some(coloured)
}

/// `text` with its colour taken out, every SGR escape (`ESC [ … m`), as a reader without colour
/// sees it.
pub fn stripped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("\u{1b}[") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let codes = after
            .find(|c: char| !(c.is_ascii_digit() || c == ';'))
            .unwrap_or(after.len());
        if after[codes..].starts_with('m') {
            rest = &after[codes + 1..];
        } else {
            out.push_str(&rest[at..at + 2]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Holds `<name>.ansi` in `dir` to `now`, the run in colour, where it has any, once it's
/// `plain` with its colour taken out: the file's name, which the page's captures keep, or none
/// where the run printed no colour.
fn hold_coloured(dir: &Path, page: &str, name: &str, plain: &str, now: &str) -> Option<String> {
    assert_eq!(
        stripped(now),
        plain,
        "{page}/{name} in colour, its colour taken out, isn't what it prints plain"
    );
    if now == plain {
        return None;
    }
    hold(
        &dir.join(format!("{name}.ansi")),
        now,
        &format!("{page}/{name}"),
    );
    Some(format!("{name}.ansi"))
}

/// Holds `file` to `now`, or writes it when the docs are being written.
fn hold(file: &Path, now: &str, name: &str) {
    let kept = std::fs::read_to_string(file).unwrap_or_default();
    if kept != now {
        assert!(
            writing(),
            "docs/output/{name}.{} isn't what the property prints now (just docs-output):\n{now}",
            file.extension().unwrap().to_string_lossy()
        );
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, now).unwrap();
    }
}

/// Fails on a capture in `dir` that none of `kept` makes, or takes it out when writing.
fn stale(dir: &Path, kept: &BTreeSet<String>, page: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if !kept.contains(&name) {
            assert!(
                writing(),
                "docs/output/{page}/{name} is no test's capture: take it off its page (just docs-output)"
            );
            std::fs::remove_file(dir.join(&name)).unwrap();
        }
    }
}

/// Whether `lake` is on the PATH; when it isn't, that `PROPTASTIC_TEST_LEAN=required` doesn't ask
/// for it.
fn lake_installed() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installed = std::env::split_paths(&path).any(|dir| dir.join("lake").is_file());
    let required =
        std::env::var_os("PROPTASTIC_TEST_LEAN").is_some_and(|value| value == "required");
    assert!(
        installed || !required,
        "PROPTASTIC_TEST_LEAN=required, and there's no lake on the PATH"
    );
    installed
}

/// `models/lean`, copied where Lake may write, under `name`, and built there: the models'
/// directory a page's runs are given, as `PROPTASTIC_MODELS`; none where `lake` isn't installed.
pub fn lean_models(name: &str) -> Option<&'static str> {
    if !lake_installed() {
        return None;
    }
    let models = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-models"));
    let project = models.join("lean");
    let _ = std::fs::remove_dir_all(&models);
    std::fs::create_dir_all(&project).unwrap();
    for entry in std::fs::read_dir(docs().join("models/lean")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, project.join(path.file_name().unwrap())).unwrap();
        }
    }
    let output = Command::new("lake")
        .arg("build")
        .current_dir(&project)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "lake build failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Some(Box::leak(
        models.to_string_lossy().into_owned().into_boxed_str(),
    ))
}

/// The files snippets may be in: this crate's, and each sample project's beside it.
pub fn sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(&docs(), &mut found);
    found.retain(|file| {
        let name = file.to_string_lossy();
        (name.ends_with(".rs") || name.ends_with(".toml")) && !name.contains("/support/")
    });
    found.sort();
    found
}

pub fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                walk(&path, found);
            }
        } else {
            found.push(path);
        }
    }
}

/// Each snippet in `text` by name, its lines moved left as far as they all go.
pub fn regions(text: &str, file: &Path, snippets: &mut BTreeMap<String, String>) {
    let mut open: Option<(String, String, Vec<&str>)> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some((marker, name, lines)) = &mut open {
            if trimmed == format!("{marker} end snippet") {
                let body = dedent(lines);
                let previous = snippets.insert(name.clone(), body);
                assert!(previous.is_none(), "two snippets named {name}");
                open = None;
            } else {
                lines.push(line);
            }
            continue;
        }
        for marker in ["//", "#"] {
            if let Some(name) = trimmed.strip_prefix(&format!("{marker} snippet: ")) {
                open = Some((marker.to_string(), name.trim().to_string(), Vec::new()));
            }
        }
    }
    assert!(
        open.is_none(),
        "{} has a snippet with no end",
        file.display()
    );
}

fn dedent(lines: &[&str]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let body: Vec<&str> = lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or("").trim_end())
        .collect();
    format!("{}\n", body.join("\n").trim_end())
}

/// Each snippet in `files` by name: the regions of [`regions`], none named twice.
pub fn snippets(files: &[PathBuf]) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for file in files {
        regions(&std::fs::read_to_string(file).unwrap(), file, &mut found);
    }
    found
}
