//! `proptastic run`, `explain` and `corpus` on a Cargo workspace, end to end, with the real cargo
//! and the library: `tests/fixtures/cargo-bank`, a workspace of `bank`, with a property in its
//! library's tests and one in `tests/transfers.rs`, and `teller`, with one in its binary's.
//! `BANK_BROKEN` breaks the bank's fees, so the library's property fails.
//!
//! The fixture builds in a target directory of its own, kept between runs, and takes none of the
//! flags a coverage or mutation run gives the outer build. A stand-in `cargo` answers the cases
//! the real one can't be made to: a build that fails, or that builds no binary chosen.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo-bank")
}

/// The fixture's target directory, kept between runs so the library builds once.
fn target() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("cargo-bank")
}

/// Whether a variable is the outer build's alone: its flags, from a coverage or a mutation run,
/// its target directory, and `CI`.
fn outer_build_only(name: &str) -> bool {
    [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTDOCFLAGS",
        "CARGO_ENCODED_RUSTDOCFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_RUSTFLAGS",
        "BANK_BROKEN",
        "NO_COLOR",
        "FORCE_COLOR",
        // CI sets it, and `example` pins nothing under it: a case that means CI sets it itself.
        "CI",
    ]
    .contains(&name)
        || name.starts_with("CARGO_LLVM_COV")
        || name.starts_with("PROPTASTIC_")
}

/// cargo's home, where cargo looks first for a subcommand such as `cargo nextest`.
fn cargo_home() -> PathBuf {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cargo"))
}

/// A cargo home without nextest: cargo's own, its registry and the rest, but for its programs.
/// Made once, in the fixture's target directory.
fn home_without_nextest() -> &'static Path {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let home = target().join("cargo-home");
        std::fs::create_dir_all(&home).unwrap();
        for entry in std::fs::read_dir(cargo_home()).unwrap() {
            let entry = entry.unwrap();
            let link = home.join(entry.file_name());
            if entry.file_name() != "bin" && !link.exists() {
                std::os::unix::fs::symlink(entry.path(), link).ok();
            }
        }
        home
    })
}

/// The PATH's value with no nextest on it: the cargo running these tests first, when cargo runs
/// them, as the directory nextest is in can be the only one with cargo.
fn path_without_nextest() -> String {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let running =
        std::env::var_os("CARGO").map(|cargo| Path::new(&cargo).parent().unwrap().to_path_buf());
    let dirs = running
        .into_iter()
        .chain(std::env::split_paths(&path))
        .filter(|dir| !dir.join(NEXTEST).exists());
    std::env::join_paths(dirs).unwrap().into_string().unwrap()
}

/// The program `cargo nextest` runs.
const NEXTEST: &str = "cargo-nextest";

/// `proptastic` with `args`, run in `dir` with `env`, the fixture's target directory, its corpus
/// there too, not beside its sources, and no network: the fixture's lock names only what the
/// workspace already has. nextest isn't installed, as far as it can tell, unless `env` puts it on
/// the PATH.
fn proptastic(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    command
        .env("CARGO_HOME", home_without_nextest())
        .env("PATH", path_without_nextest())
        .env("CARGO_TARGET_DIR", target())
        .env("PROPTASTIC_CORPUS", target().join("corpus"))
        .env("CARGO_NET_OFFLINE", "true")
        .envs(env.iter().copied());
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Each line of `stdout` as JSON.
fn json_lines(stdout: &[u8]) -> Vec<serde_json::Value> {
    text(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Asserts that `said` holds `part`, saying all of it when it doesn't.
fn holds(said: &str, part: &str) {
    assert!(said.contains(part), "{said}");
}

/// `output`'s stdout, once its exit is `exit`; both streams said when it isn't.
fn answered(output: &Output, exit: i32) -> String {
    assert_eq!(
        output.status.code(),
        Some(exit),
        "stdout:\n{}\nstderr:\n{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    text(&output.stdout)
}

const FEE: &str = "bank tests::a_fee_is_never_more_than_the_amount";
const TRANSFER: &str = "bank::transfers a_transfer_keeps_the_total";
const RECEIPT: &str = "teller::bin/teller tests::a_receipt_shows_the_amount";

/// The fixture, held for one case until it's dropped, its files and corpus from a run before
/// gone, so the next run is its first. The cases share the fixture's target directory, so they
/// take turns under a lock on a file there, which holds across processes too, as mutastic runs
/// each test in a process of its own.
fn afresh() -> std::fs::File {
    std::fs::create_dir_all(target()).unwrap();
    let lock = std::fs::File::create(target().join("fixture.lock")).unwrap();
    lock.lock().unwrap();
    std::fs::remove_dir_all(target().join("proptastic")).ok();
    std::fs::remove_dir_all(target().join("corpus")).ok();
    lock
}

#[test]
fn a_first_run_registers_the_properties_and_later_runs_choose_them() {
    let _held = afresh();
    let first = proptastic(&fixture(), &["run", "--format=concise"], &[]);
    let said = answered(&first, 0);
    holds(&said, " Properties  ✓ 3 passed (3)\n");
    holds(
        &said,
        "        Ran  cargo test --no-fail-fast --workspace\n",
    );
    assert!(
        said.ends_with("registered 3 properties; later runs run only those\n"),
        "{said}"
    );
    let stderr = text(&first.stderr);
    assert!(
        stderr.starts_with("proptastic: running cargo test --no-fail-fast --workspace\n"),
        "{stderr}"
    );
    holds(&stderr, "a_plain_test_is_no_property ... ok");

    let every = answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    holds(
        &every,
        "Ran  cargo test --no-fail-fast -p bank -p teller --lib --test transfers --bin \
             teller -- --exact tests::a_fee_is_never_more_than_the_amount \
             a_transfer_keeps_the_total tests::a_receipt_shows_the_amount\n",
    );
    assert!(!every.contains("registered"), "{every}");

    let one = proptastic(
        &fixture(),
        &[
            "run",
            "--only=a_transfer_keeps_the_total",
            "--format=concise",
        ],
        &[],
    );
    let said = answered(&one, 0);
    holds(&said, " Properties  ✓ 1 passed (1)\n");
    holds(
        &said,
        "Ran  cargo test --no-fail-fast -p bank --test transfers -- --exact \
             a_transfer_keeps_the_total\n",
    );
    let stderr = text(&one.stderr);
    assert!(
        stderr.starts_with(
            "proptastic: building cargo test --no-run --message-format=json-render-diagnostics \
             --workspace\n"
        ),
        "{stderr}"
    );
    assert!(!stderr.contains("a_plain_test_is_no_property"), "{stderr}");
}

/// The manifest without `id`'s line, as though its property were written after the manifest, and
/// `source` changed since, as one is when a property is added to it.
fn written_after_the_manifest(id: &str, source: &Path) {
    let manifest = target().join("proptastic/properties.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| !line.contains(&format!("\"id\":\"{id}\"")))
        .collect();
    let mut kept = kept.join("\n").replace(",\n]", "\n]");
    kept.push('\n');
    std::fs::write(&manifest, kept).unwrap();
    let file = std::fs::File::options().append(true).open(source).unwrap();
    file.set_modified(std::time::SystemTime::now()).unwrap();
}

#[test]
fn a_property_written_after_the_manifest_runs_with_its_binary_and_is_registered() {
    let _held = afresh();
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    let source = fixture().join("bank/tests/transfers.rs");
    written_after_the_manifest(TRANSFER, &source);
    let said = answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    holds(&said, " Properties  ✓ 3 passed (3)\n");
    holds(
        &said,
        "Ran  cargo test --no-fail-fast -p bank -p teller --lib --bin teller --test transfers\n",
    );
    holds(&said, &format!("registered 1 new property: {TRANSFER}"));

    let after = answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    holds(
        &after,
        "-- --exact tests::a_fee_is_never_more_than_the_amount",
    );
    assert!(!after.contains("registered"), "{after}");
}

#[test]
fn a_members_directory_runs_its_own_properties() {
    let _held = afresh();
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    let teller = answered(
        &proptastic(&fixture().join("teller"), &["run", "--format=jsonl"], &[]),
        0,
    );
    let events = json_lines(teller.as_bytes());
    assert_eq!(events[0]["reason"], "run-started");
    assert_eq!(events[0]["edition"], "rust");
    assert_eq!(events[0]["host"], "cargo");
    assert_eq!(events[0]["chosen"], serde_json::json!([RECEIPT]));
    assert_eq!(
        events[0]["command"],
        "cargo test --no-fail-fast -p teller --bin teller -- --exact \
         tests::a_receipt_shows_the_amount"
    );
    assert_eq!(events[1]["reason"], "property-passed");
    assert_eq!(events[2]["reason"], "run-finished");
    assert_eq!(events[2]["passed"], 1);
}

#[test]
fn a_failure_exits_1_with_its_card_and_replays_from_its_counterexample() {
    let _held = afresh();
    let broken = [("BANK_BROKEN", "1")];
    let first = proptastic(&fixture(), &["run", "--format=full"], &broken);
    let said = answered(&first, 1);
    holds(
        &said,
        "  ✗ tests::a_fee_is_never_more_than_the_amount  counterexample c",
    );
    holds(
        &said,
        "    assertion failed: super::fee(amount) <= amount\n",
    );
    holds(
        &said,
        &format!(" Next: proptastic run --only='{FEE}' --seed=0x"),
    );
    holds(&said, " Properties  ✓ 2 passed · ✗ 1 failed (3)\n");
    holds(&said, "registered 3 properties");

    let replay = proptastic(
        &fixture(),
        &[
            "run",
            "--replay",
            "--only=tests::a_fee_is_never_more_than_the_amount",
            "--format=jsonl",
            "--seed=0x1",
        ],
        &broken,
    );
    let events = json_lines(answered(&replay, 1).as_bytes());
    assert_eq!(events[0]["chosen"], serde_json::json!([FEE]));
    assert_eq!(events[1]["reason"], "property-failed");
    assert_eq!(events[1]["tries"], 0);
    let rendered = events[1]["rendered"].as_str().unwrap_or_default();
    holds(rendered, "failed on its saved counterexample");
    let finished = &events[2];
    assert_eq!(finished["reason"], "run-finished");
    assert_eq!(finished["failed"], 1);
    assert_eq!(finished["exitCode"], 1);
    assert_eq!(finished["overridden"], serde_json::json!([]));

    let fixed = proptastic(&fixture(), &["run", "--replay", "--only", FEE], &[]);
    let said = answered(&fixed, 0);
    holds(&said, "✓ 1 passed (1)");
}

#[test]
fn a_property_is_chosen_by_its_line_and_a_name_none_has_is_said() {
    let _held = afresh();
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    let typo = proptastic(
        &fixture(),
        &["run", "--only=a_transfer_keeps_the_totl"],
        &[],
    );
    answered(&typo, 2);
    assert_eq!(
        text(&typo.stderr),
        "proptastic: there's no property a_transfer_keeps_the_totl. There's one called \
         a_transfer_keeps_the_total.\n  proptastic run --only=a_transfer_keeps_the_total\n"
    );
    let at = proptastic(
        &fixture().join("bank"),
        &["run", "--at=tests/transfers.rs:5", "--format=jsonl"],
        &[],
    );
    let events = json_lines(answered(&at, 0).as_bytes());
    assert_eq!(events[0]["chosen"], serde_json::json!([TRANSFER]));
    let other = proptastic(&fixture(), &["fuzz", "--only", TRANSFER], &[]);
    answered(&other, 2);
    assert!(
        text(&other.stderr).contains("proptastic fuzz doesn't run on cargo yet"),
        "{}",
        text(&other.stderr)
    );
}

/// A workspace at a directory of its own, `bank` depending on the library, with a stand-in
/// `cargo` on the PATH that reads it as cargo metadata would, builds as `BUILT` says, and records
/// the words it ran with; its manifest holds one property, `bank::transfers keeps`.
fn stand_in(name: &str, built: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("proptastic-cargo-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("bank")).unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let metadata = serde_json::json!({
        "workspace_root": dir,
        "target_directory": dir.join("target"),
        "packages": [{
            "name": "bank",
            "manifest_path": dir.join("bank/Cargo.toml"),
            "dependencies": [{ "name": "proptastic" }],
        }],
    });
    std::fs::write(dir.join("metadata.json"), metadata.to_string()).unwrap();
    std::fs::write(dir.join("built.json"), built).unwrap();
    std::fs::write(dir.join("Cargo.toml"), "[workspace]\n").unwrap();
    let manifest = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"bank::transfers keeps","class":"bank::transfers","method":"keeps","signature":"keeps","key":"bank::transfers keeps","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":{"path":"bank/tests/transfers.rs","line":5}}
]}
"#;
    std::fs::create_dir_all(dir.join("target/proptastic")).unwrap();
    std::fs::write(dir.join("target/proptastic/properties.json"), manifest).unwrap();
    // `FAKE_GONE` takes the stand-in away once it's read the workspace, and `FAKE_INTERRUPT`
    // has it send proptastic a Ctrl-C as it builds; it runs on a PATH of its own directory alone.
    let cargo = format!(
        "#!/bin/sh\nhere={dir}\nprintf '%s\\n' \"$*\" >> \"$here/ran.txt\"\ncase \"$1\" in\n  \
         metadata) /bin/cat \"$here/metadata.json\"; [ -n \"$FAKE_GONE\" ] && /bin/rm \"$0\" ;;\n  \
         test)\n    case \"$*\" in\n      *--no-run*) /bin/cat \"$here/built.json\"; \
         [ -n \"$FAKE_INTERRUPT\" ] && kill -INT $PPID; \
         echo 'error[E0425]: cannot find value' >&2; exit \"${{FAKE_BUILD_EXIT:-0}}\" ;;\n    \
         esac ;;\nesac\nexit 0\n",
        dir = dir.display()
    );
    let program = dir.join("bin/cargo");
    std::fs::write(&program, cargo).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    (dir.clone(), dir.join("bin").display().to_string())
}

#[test]
fn a_build_that_fails_is_the_hosts_failure_with_its_last_lines() {
    let (dir, path) = stand_in("failing", "");
    let failed = proptastic(
        &dir,
        &["run", "--format=jsonl"],
        &[("PATH", &path), ("FAKE_BUILD_EXIT", "101")],
    );
    let events = json_lines(answered(&failed, 3).as_bytes());
    let last = events.last().unwrap();
    assert_eq!(last["reason"], "run-failed");
    assert_eq!(last["code"], "host-failed");
    assert_eq!(last["edition"], "rust");
    let stderr = text(&failed.stderr);
    assert!(
        stderr.starts_with(
            "proptastic: the build failed before any property ran.\nIt exited with 101. Its last \
             lines:\n  error[E0425]: cannot find value\nTo see why, run it as proptastic did:\n  \
             cargo test --no-run --message-format=json-render-diagnostics --workspace\n"
        ),
        "{stderr}"
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("--exact"), "{ran}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_property_whose_binary_wasnt_built_doesnt_run() {
    let (dir, path) = stand_in(
        "unbuilt",
        "{\"reason\":\"build-finished\",\"success\":true}\n",
    );
    let unbuilt = proptastic(&dir, &["run", "--format=agent"], &[("PATH", &path)]);
    let event = &json_lines(answered(&unbuilt, 2).as_bytes())[0];
    assert_eq!(event["code"], "other");
    assert_eq!(
        text(&unbuilt.stderr),
        "proptastic: cargo test --no-run --message-format=json-render-diagnostics --workspace \
         passed, and none of the properties chosen ran: bank::transfers keeps. If they're gone or \
         renamed, delete the manifest, properties.json, and run again to register the properties \
         afresh.\n"
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("--exact"), "{ran}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_first_run_with_no_property_says_none_called_for_all() {
    let (dir, path) = stand_in("none", "");
    std::fs::remove_dir_all(dir.join("target/proptastic")).unwrap();
    let none = proptastic(&dir, &["run", "--format=agent"], &[("PATH", &path)]);
    answered(&none, 2);
    assert_eq!(
        text(&none.stderr),
        "proptastic: cargo test --no-fail-fast --workspace ran every test, and none was a \
         property: no test called for_all, so there's nothing for proptastic to run.\n"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// cargo's message that it built `bank::transfers`.
const TRANSFERS_BUILT: &str = r#"{"reason":"compiler-artifact","manifest_path":"MANIFEST","target":{"kind":["test"],"name":"transfers"},"profile":{"test":true},"executable":"/x/transfers-0123"}"#;

/// A stand-in whose build says it built `bank::transfers`.
fn transfers_built(name: &str) -> (PathBuf, String) {
    let (dir, path) = stand_in(name, "");
    let manifest = dir.join("bank/Cargo.toml").display().to_string();
    let built = TRANSFERS_BUILT.replace("MANIFEST", &manifest);
    std::fs::write(dir.join("built.json"), format!("{built}\n")).unwrap();
    (dir, path)
}

#[test]
fn a_build_that_fails_runs_nothing_though_it_built_the_binary() {
    let (dir, path) = transfers_built("built-failing");
    let failed = proptastic(
        &dir,
        &["run", "--format=jsonl"],
        &[("PATH", &path), ("FAKE_BUILD_EXIT", "101")],
    );
    answered(&failed, 3);
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("--exact"), "{ran}");
    std::fs::remove_dir_all(dir).ok();
    let (dir, path) = transfers_built("built-passing");
    let passed = proptastic(&dir, &["run", "--format=jsonl"], &[("PATH", &path)]);
    answered(&passed, 2);
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    holds(
        &ran,
        "test --no-fail-fast -p bank --test transfers -- --exact keeps",
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ctrl_c_while_cargo_builds_stops_the_run() {
    let (dir, path) = transfers_built("interrupted");
    let stopped = proptastic(
        &dir,
        &["run", "--format=concise"],
        &[("PATH", &path), ("FAKE_INTERRUPT", "1")],
    );
    answered(&stopped, 130);
    holds(&text(&stopped.stderr), "proptastic: stopped with Ctrl-C");
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("--exact"), "{ran}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_cargo_that_cant_start_for_the_build_is_said() {
    let (dir, path) = stand_in("gone", "");
    let gone = proptastic(&dir, &["run"], &[("PATH", &path), ("FAKE_GONE", "1")]);
    answered(&gone, 2);
    holds(
        &text(&gone.stderr),
        "proptastic: couldn't run cargo test --no-run --message-format=json-render-diagnostics \
         --workspace: ",
    );
    std::fs::remove_dir_all(dir).ok();
}

/// Each package and its version in the lock file `text`.
fn locked(text: &str) -> Vec<(String, String)> {
    let mut packages = Vec::new();
    let mut name = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("name = ") {
            name = Some(value.trim_matches('"').to_string());
        } else if let (Some(value), Some(name)) = (line.strip_prefix("version = "), name.take()) {
            packages.push((name, value.trim_matches('"').to_string()));
        }
    }
    packages
}

#[test]
fn the_fixtures_lock_has_the_workspaces_versions() {
    // The fixture builds offline, from what the workspace's own build fetched: a version the
    // workspace doesn't lock isn't there to build. After moving a version, copy the workspace's
    // Cargo.lock over the fixture's and run `cargo metadata --offline` in it.
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    let ours = locked(&read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"),
    ));
    let theirs = locked(&read(&fixture().join("Cargo.lock")));
    let strays: Vec<&(String, String)> = theirs
        .iter()
        .filter(|(name, _)| !["bank", "teller"].contains(&name.as_str()))
        .filter(|package| !ours.contains(package))
        .collect();
    assert!(theirs.len() > 2, "{theirs:?}");
    assert_eq!(strays, Vec::<&(String, String)>::new());
}

#[test]
fn nextest_runs_the_properties_where_cargo_nextest_runs() {
    let (dir, path) = transfers_built("nextest");
    let nextest = Path::new(&path).join(NEXTEST);
    std::fs::copy(dir.join("bin/cargo"), &nextest).unwrap();
    let ran = proptastic(&dir, &["run", "--format=jsonl"], &[("PATH", &path)]);
    answered(&ran, 2);
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    holds(
        &ran,
        "test --no-run --message-format=json-render-diagnostics --workspace\nnextest run \
         --no-fail-fast --no-tests=warn -p bank --test transfers -E binary_id(bank::transfers) & \
         test(=keeps)\n",
    );
    std::fs::remove_dir_all(dir).ok();
}

/// The PATH without nextest but for a directory of its own put first, when it's installed. CI
/// installs it and sets `PROPTASTIC_TEST_NEXTEST=required`, so there its tests never skip.
fn nextest_path() -> Option<String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let installed = std::iter::once(cargo_home().join("bin"))
        .chain(std::env::split_paths(&path))
        .map(|dir| dir.join(NEXTEST))
        .find(|program| program.is_file());
    let Some(installed) = installed else {
        let required = std::env::var_os("PROPTASTIC_TEST_NEXTEST");
        assert!(
            required.is_none_or(|value| value != "required"),
            "PROPTASTIC_TEST_NEXTEST=required, and there's no {NEXTEST} in cargo's home or on \
             the PATH"
        );
        return None;
    };
    let dir = target().join("nextest");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(installed, dir.join(NEXTEST)).ok();
    Some(format!("{}:{}", dir.display(), path_without_nextest()))
}

#[test]
fn nextest_registers_the_properties_and_runs_those_chosen_by_its_filterset() {
    let Some(path) = nextest_path() else {
        return;
    };
    let _held = afresh();
    let nextest = [("PATH", path.as_str())];
    let first = proptastic(&fixture(), &["run", "--format=concise"], &nextest);
    let said = answered(&first, 0);
    holds(&said, " Properties  ✓ 3 passed (3)\n");
    holds(
        &said,
        "Ran  cargo nextest run --no-fail-fast --no-tests=warn --workspace\n",
    );
    holds(
        &said,
        "registered 3 properties; later runs run only those\n",
    );

    let every = answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &nextest),
        0,
    );
    holds(&every, " Properties  ✓ 3 passed (3)\n");
    holds(
        &every,
        "Ran  cargo nextest run --no-fail-fast --no-tests=warn -p bank -p teller --lib --test \
         transfers --bin teller -E 'binary_id(bank) & \
         test(=tests::a_fee_is_never_more_than_the_amount) | binary_id(bank::transfers) & \
         test(=a_transfer_keeps_the_total) | binary_id(teller::bin/teller) & \
         test(=tests::a_receipt_shows_the_amount)'\n",
    );

    let teller = proptastic(
        &fixture().join("teller"),
        &["run", "--format=jsonl"],
        &nextest,
    );
    let events = json_lines(answered(&teller, 0).as_bytes());
    assert_eq!(events[0]["host"], "nextest");
    assert_eq!(events[0]["chosen"], serde_json::json!([RECEIPT]));
    assert_eq!(
        events[0]["command"],
        "cargo nextest run --no-fail-fast --no-tests=warn -p teller --bin teller -E \
         'binary_id(teller::bin/teller) & test(=tests::a_receipt_shows_the_amount)'"
    );
    assert_eq!(events[1]["reason"], "property-passed");
}

#[test]
fn nextest_exits_1_on_a_failure_and_replays_it() {
    let Some(path) = nextest_path() else {
        return;
    };
    let _held = afresh();
    let broken = [("PATH", path.as_str()), ("BANK_BROKEN", "1")];
    let first = proptastic(&fixture(), &["run", "--format=full"], &broken);
    let said = answered(&first, 1);
    holds(&said, " Properties  ✓ 2 passed · ✗ 1 failed (3)\n");
    holds(
        &said,
        &format!(" Next: proptastic run --only='{FEE}' --seed=0x"),
    );

    let replay = proptastic(
        &fixture(),
        &["run", "--replay", "--only", FEE, "--format=jsonl"],
        &broken,
    );
    let events = json_lines(answered(&replay, 1).as_bytes());
    assert_eq!(events[1]["reason"], "property-failed");
    assert_eq!(events[1]["tries"], 0);
    let fixed = proptastic(
        &fixture(),
        &["run", "--replay", "--only", FEE],
        &broken[..1],
    );
    holds(&answered(&fixed, 0), "✓ 1 passed (1)");
}

/// A copy of the fixture, called `name`, in the fixture's target directory, for a case that edits
/// its sources: its packages take the library by its whole path, as the copy is elsewhere.
fn copied(name: &str) -> PathBuf {
    let dir = target().join(name);
    std::fs::remove_dir_all(&dir).ok();
    copy(&fixture(), &dir);
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../proptastic");
    let library = std::fs::canonicalize(library).unwrap();
    for package in ["bank", "teller"] {
        let manifest = dir.join(package).join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest)
            .unwrap()
            .replace("../../../../../proptastic", &library.display().to_string());
        std::fs::write(manifest, text).unwrap();
    }
    dir
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The id of the counterexample the run saved, as `example` lists it.
fn saved_id(dir: &Path) -> String {
    let listed = answered(&proptastic(dir, &["example"], &[]), 0);
    holds(&listed, "tests::a_fee_is_never_more_than_the_amount  0\n");
    holds(&listed, "pin it: .example(0_i64)\n");
    let id = listed.split_whitespace().find(|word| word.starts_with('c'));
    id.unwrap().to_string()
}

/// The bank's fee property, its chain on two lines, so a pin has a line to go before.
fn chain_on_two_lines(dir: &Path) -> PathBuf {
    let lib = dir.join("bank/src/lib.rs");
    let text = std::fs::read_to_string(&lib).unwrap().replace(
        "for_all(0..1_000_000_i64).check(",
        "for_all(0..1_000_000_i64)\n            .check(",
    );
    std::fs::write(&lib, text).unwrap();
    lib
}

#[test]
fn example_pins_a_counterexample_in_rust_source_and_takes_it_out() {
    let _held = afresh();
    let dir = copied("example-pinned");
    let broken = [("BANK_BROKEN", "1")];
    answered(&proptastic(&dir, &["run", "--format=concise"], &broken), 1);
    let id = saved_id(&dir);

    let one_line = proptastic(&dir, &["example", &id], &[]);
    answered(&one_line, 1);
    assert_eq!(
        text(&one_line.stderr),
        format!(
            "proptastic: {id} wasn't pinned, as in bank/src/lib.rs:18, its chain doesn't go on to \
             a line of its own after for_all(…): proptastic changed nothing. Paste this line into \
             the chain of tests::a_fee_is_never_more_than_the_amount yourself:\n  \
             .example(0_i64).via(\"proptastic: {id}\")\n"
        )
    );

    let lib = chain_on_two_lines(&dir);
    let before = std::fs::read_to_string(&lib).unwrap();
    let pinned = answered(&proptastic(&dir, &["example", &id], &[]), 0);
    let line = format!("            .example(0_i64).via(\"proptastic: {id}\")\n");
    let after = std::fs::read_to_string(&lib).unwrap();
    assert_eq!(
        after,
        before.replace(
            "            .check(|amount|",
            &format!("{line}            .check(|amount|")
        )
    );
    assert_eq!(
        pinned,
        format!(
            "pinned {id} in bank/src/lib.rs:19, tests::a_fee_is_never_more_than_the_amount:\n  \
             .example(0_i64).via(\"proptastic: {id}\")\nand cargo test --no-fail-fast -p bank \
             --lib -- --exact tests::a_fee_is_never_more_than_the_amount passes with it: the fix \
             is in, and it stays checked first every run.\n\nTo take it out again:\n  proptastic \
             example {id} --remove\n"
        )
    );
    let left = answered(&proptastic(&dir, &["example"], &[]), 0);
    holds(&left, "nothing is waiting");

    answered(&proptastic(&dir, &["example", &id, "--remove"], &[]), 0);
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), before);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn example_takes_out_a_pin_that_doesnt_compile_and_ci_pins_nothing() {
    let _held = afresh();
    let dir = copied("example-uncompiled");
    answered(
        &proptastic(&dir, &["run", "--format=concise"], &[("BANK_BROKEN", "1")]),
        1,
    );
    let id = saved_id(&dir);
    let lib = chain_on_two_lines(&dir);
    let before = std::fs::read_to_string(&lib).unwrap();

    let in_ci = proptastic(&dir, &["example", &id], &[("CI", "true")]);
    answered(&in_ci, 1);
    holds(
        &text(&in_ci.stderr),
        "CI is set, and CI doesn't edit source",
    );
    let proposing = ["example", &id, "--propose", "--reason=a fee of zero"];
    answered(&proptastic(&dir, &proposing, &[("CI", "true")]), 0);
    let proposals = dir.join(".proptastic/proposals.yaml");
    let proposed = std::fs::read_to_string(&proposals).unwrap();
    holds(
        &proposed,
        "  property: 'bank tests::a_fee_is_never_more_than_the_amount'\n",
    );
    holds(&proposed, "  at: 'bank/src/lib.rs:18'\n");
    holds(&proposed, "  code: 'for_all(0..1_000_000_i64)'\n");
    std::fs::write(
        &proposals,
        proposed.replace(".example(0_i64)", ".example(\"no fee\")"),
    )
    .unwrap();

    let accepted = proptastic(&dir, &["example", &id, "--accept"], &[]);
    answered(&accepted, 1);
    let said = text(&accepted.stderr);
    assert!(
        said.starts_with(&format!(
            "proptastic: the line pinning {id} in bank/src/lib.rs didn't compile, or the build \
             failed before the property ran, so it was taken out again. Its last lines:\n"
        )),
        "{said}"
    );
    holds(
        &said,
        "\n  error: could not compile `bank` (lib test) due to 1 previous error\n",
    );
    assert!(
        said.ends_with(&format!(
            "To see why, pin it yourself and run:\n  .example(\"no fee\").via(\"proptastic: \
             {id}\")\n  cargo test --no-run -p bank --lib\n"
        )),
        "{said}"
    );
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// The one directory in the corpus `root` whose name starts with `start`.
fn corpus_dir(root: &Path, start: &str) -> PathBuf {
    let found: Vec<PathBuf> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|dir| {
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            name.starts_with(start)
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}

/// The entries in the corpus directory `dir`, but its description.
fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|file| !file.ends_with(proptastic_files::corpus::DESCRIPTION))
        .collect()
}

#[test]
fn explain_says_what_a_rust_run_left_and_finds_its_for_all() {
    let _held = afresh();
    let broken = [("BANK_BROKEN", "1")];
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &broken),
        1,
    );
    let listed = answered(&proptastic(&fixture(), &["explain"], &[]), 0);
    holds(
        &listed,
        " ✗ tests::a_fee_is_never_more_than_the_amount  failed · counterexample c",
    );
    holds(
        &listed,
        " ✓ a_transfer_keeps_the_total                  passed 100 tries · \
         bank/tests/transfers.rs:5\n",
    );
    holds(
        &listed,
        "\n Next: proptastic explain tests::a_fee_is_never_more_than_the_amount\n",
    );
    let card = answered(&proptastic(&fixture(), &["explain", FEE], &[]), 0);
    for part in [
        "  ✗ FAILED  tests::a_fee_is_never_more_than_the_amount\n    ┌─ bank/src/lib.rs:18\n",
        "\n 18 │         for_all(0..1_000_000_i64).check(|amount| assert!(super::fee(amount) <= \
         amount));\n",
        "           input: 0\n",
        "      check said: assertion failed: super::fee(amount) <= amount\n",
        "  runs under: the test binary bank, of package bank\n",
        &format!("          id: {FEE}, as the manifest names it\n"),
    ] {
        holds(&card, part);
    }
    let bank = fixture().join("bank");
    let at = proptastic(
        &bank,
        &["explain", "--at=src/lib.rs:18", "--format=jsonl"],
        &[],
    );
    let lines = json_lines(answered(&at, 0).as_bytes());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["id"], FEE);
    assert_eq!(lines[0]["source"], "src/lib.rs");
    assert_eq!(lines[0]["event"]["reason"], "property-failed");
    let off = proptastic(&bank, &["explain", "--at=src/lib.rs:17"], &[]);
    answered(&off, 2);
    assert_eq!(
        text(&off.stderr),
        "proptastic: no property's for_all is on line 17 of src/lib.rs. There's one on line 18:\n  \
         proptastic explain --at=src/lib.rs:18\n"
    );
    let teller = answered(&proptastic(&fixture().join("teller"), &["explain"], &[]), 0);
    assert!(!teller.contains("a_fee"), "{teller}");
    holds(&teller, "tests::a_receipt_shows_the_amount");
}

#[test]
fn explain_runs_a_rust_property_once_when_it_has_no_last_run() {
    let _held = afresh();
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    std::fs::remove_dir_all(target().join("proptastic/events")).unwrap();
    let once = proptastic(&fixture(), &["explain", "a_transfer_keeps_the_total"], &[]);
    let card = answered(&once, 0);
    holds(&card, "  ✓ PASSED  a_transfer_keeps_the_total\n");
    holds(&card, "        last run: passed 100 tries · seed 0x");
    assert_eq!(
        text(&once.stderr),
        "proptastic: there's no last run of a_transfer_keeps_the_total, so it runs once: cargo \
         test --no-fail-fast -p bank --test transfers -- --exact a_transfer_keeps_the_total\n"
    );
}

#[test]
fn corpus_keeps_a_rust_propertys_inputs_and_prunes_them_through_cargo() {
    let _held = afresh();
    let recorded = [("BANK_BROKEN", "1"), ("PROPTASTIC_CORPUS_RECORD", "true")];
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &recorded),
        1,
    );
    let shown = answered(&proptastic(&fixture(), &["corpus"], &[]), 0);
    holds(
        &shown,
        "  a_transfer_keeps_the_total                  none\n  \
         tests::a_fee_is_never_more_than_the_amount  1 input\n",
    );
    let root = target().join("corpus");
    let fee = corpus_dir(&root, "bank_tests__a_fee_is_never_more_than_the_amount");
    let entry = entries(&fee).pop().unwrap();
    let text_of = |file: &Path| std::fs::read_to_string(file).unwrap();
    let fresh = text_of(&entry);
    let stale: String = fresh
        .lines()
        .map(|line| {
            if line.starts_with("domain=") {
                "domain=0123456789abcdef\n".to_string()
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    std::fs::write(&entry, stale).unwrap();
    let gone = root.join("gone");
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::write(gone.join("property.txt"), "key=bank tests::gone\n").unwrap();
    let marked = answered(&proptastic(&fixture(), &["corpus"], &[]), 0);
    holds(
        &marked,
        "tests::a_fee_is_never_more_than_the_amount  1 input · 1 stale\n",
    );
    holds(&marked, " ! 1 orphan: renamed tests? give them .id(…)\n");
    let pruned = proptastic(&fixture(), &["corpus", "--prune"], &[]);
    let said = answered(&pruned, 0);
    holds(&said, "dropped 1 orphan: bank tests::gone.\n");
    holds(
        &said,
        "of the stale entries, 1 still decodes and was re-keyed; 0 didn't, and were dropped.\n",
    );
    holds(
        &text(&pruned.stderr),
        "proptastic: running the properties with stale inputs, to keep those that still \
         decode: cargo test --no-fail-fast -p bank --lib -- --exact \
         tests::a_fee_is_never_more_than_the_amount\n",
    );
    assert_eq!(text_of(&entry), fresh);
    assert!(!gone.exists());
}

/// The stand-in's workspace made of `bank` and `teller`, its manifest holding `vault`, a property
/// of `bank::transfers` named by its `.id(…)` alone, which no test's path names, and `bank::transfers
/// keeps`, whose function has the same name.
fn named_by_id(name: &str) -> (PathBuf, String) {
    let (dir, path) = stand_in(name, "");
    let packages = ["bank", "teller"].map(|package| {
        serde_json::json!({
            "name": package,
            "manifest_path": dir.join(package).join("Cargo.toml"),
            "dependencies": [{ "name": "proptastic" }],
        })
    });
    let metadata = serde_json::json!({
        "workspace_root": dir,
        "target_directory": dir.join("target"),
        "packages": packages,
    });
    std::fs::write(dir.join("metadata.json"), metadata.to_string()).unwrap();
    let manifest = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"bank::transfers keeps","class":"bank::transfers","method":"keeps","signature":"keeps","key":"bank::transfers keeps","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null},
{"id":"vault","class":"bank::transfers","method":"keeps","signature":"keeps","key":"id.vault","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null}
]}
"#;
    std::fs::write(dir.join("target/proptastic/properties.json"), manifest).unwrap();
    (dir, path)
}

#[test]
fn a_rust_property_named_by_its_id_alone_is_explained_unrun_and_pruned_among_every_test() {
    let (dir, path) = named_by_id("by-id");
    let unrun = proptastic(&dir, &["explain", "vault"], &[("PATH", &path)]);
    let card = answered(&unrun, 0);
    holds(&card, "  ○ NOT RUN  keeps\n");
    holds(
        &card,
        "    ┌─ where its for_all is isn't known: the manifest has no at\n",
    );
    assert_eq!(
        text(&unrun.stderr),
        "proptastic: there's no last run of vault, and cargo can't run it alone: it's named by \
         its .id(…), not by its test's path. A run of every property runs it:\n  proptastic run\n"
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("test"), "{ran}");

    let stale = |root: &str, key: &str| {
        let corpus = proptastic_files::corpus::dir(&dir.join(root), key);
        std::fs::create_dir_all(&corpus).unwrap();
        let choices = proptastic_files::choices::Choices::parse("1/9").unwrap();
        proptastic_files::corpus::add(&corpus, &choices, "1", "0123456789abcdef").unwrap();
        corpus
    };
    let vault = stale("bank/.proptastic/corpus", "id.vault");
    let keeps = stale("bank/.proptastic/corpus", "bank::transfers keeps");
    let elsewhere = stale("teller/.proptastic/corpus", "id.vault");
    std::fs::create_dir_all(dir.join("teller/.proptastic/corpus/old")).unwrap();
    let default = [("PATH", path.as_str()), ("PROPTASTIC_CORPUS", "")];
    let shown = answered(&proptastic(&dir, &["corpus"], &default), 0);
    holds(&shown, "  bank::transfers keeps  1 input · 1 stale\n");
    holds(&shown, "  vault                  1 input · 1 stale\n");
    holds(
        &shown,
        "    old                0 inputs: renamed tests? give them .id(…)\n",
    );
    holds(
        &shown,
        "  Corpus  bank/.proptastic/corpus · teller/.proptastic/corpus\n    Kept  2 inputs kept \
         for 2 properties · 2 stale · 2 orphans\n",
    );
    let pruned = answered(&proptastic(&dir, &["corpus", "--prune"], &default), 0);
    holds(
        &pruned,
        "of the stale entries, 0 still decode and were re-keyed; 2 didn't, and were dropped.\n",
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    holds(&ran, "test --no-fail-fast --workspace\n");
    for gone in [&vault, &keeps] {
        assert_eq!(entries(gone), Vec::<PathBuf>::new());
    }
    assert!(!elsewhere.exists());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn what_a_rust_projects_files_cant_tell_is_said() {
    let (dir, path) = named_by_id("unreadable");
    let on = [("PATH", path.as_str())];
    let unknown = proptastic(&dir, &["explain", "vaults"], &on);
    answered(&unknown, 2);
    holds(
        &text(&unknown.stderr),
        "proptastic: there's no property vaults. There's one called vault.\n",
    );
    std::fs::write(dir.join("target/proptastic/events"), "").unwrap();
    let unread = proptastic(&dir, &["explain", "vault"], &on);
    answered(&unread, 2);
    holds(&text(&unread.stderr), "proptastic: couldn't read ");
    let file = dir.join("Cargo.toml").display().to_string();
    let corpus = proptastic(
        &dir,
        &["corpus"],
        &[("PATH", path.as_str()), ("PROPTASTIC_CORPUS", &file)],
    );
    answered(&corpus, 2);
    holds(&text(&corpus.stderr), "proptastic: couldn't read ");
    std::fs::remove_file(dir.join("target/proptastic/events")).unwrap();
    let gone = [("PATH", path.as_str()), ("FAKE_GONE", "1")];
    let unrun = proptastic(&dir, &["explain", "bank::transfers keeps"], &gone);
    answered(&unrun, 2);
    holds(
        &text(&unrun.stderr),
        "proptastic: couldn't run cargo test --no-fail-fast -p bank --test transfers -- --exact \
         keeps: ",
    );
    std::fs::remove_dir_all(dir).ok();
}
