//! `proptastic run`, `explain`, `corpus` and `fuzz` on a Cargo workspace, end to end, with the real cargo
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
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("cargo-fixtures")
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

/// The events schema, as the files' crate keeps its copy at the pin's hash: its `host` takes
/// `cargo` and `nextest` from proptastic RC7 on.
fn events_schema() -> &'static jsonschema::Validator {
    static SCHEMA: std::sync::OnceLock<jsonschema::Validator> = std::sync::OnceLock::new();
    SCHEMA.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../proptastic-files/tests/schema/events-v1.json");
        let schema = std::fs::read_to_string(&path).unwrap();
        jsonschema::validator_for(&serde_json::from_str(&schema).unwrap()).unwrap()
    })
}

/// Each line of `stdout` as JSON.
fn json_lines(stdout: &[u8]) -> Vec<serde_json::Value> {
    text(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Each line of a run's `stdout` as JSON, each an event of the events schema.
fn run_events(stdout: &[u8]) -> Vec<serde_json::Value> {
    let events = json_lines(stdout);
    for event in &events {
        let wrong: Vec<String> = events_schema()
            .iter_errors(event)
            .map(|error| format!("{error} at {}", error.instance_path))
            .collect();
        assert!(wrong.is_empty(), "{event}: {wrong:#?}");
    }
    events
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
/// gone, and every copy a case before left, so the next run is its first. The cases share the
/// fixture's target directory, so they take turns under a lock on a file there, which holds across
/// processes too, as mutastic runs each test in a process of its own.
fn afresh() -> std::fs::File {
    std::fs::create_dir_all(target()).unwrap();
    let lock = std::fs::File::create(target().join("fixture.lock")).unwrap();
    lock.lock().unwrap();
    std::fs::remove_dir_all(target().join("proptastic")).ok();
    std::fs::remove_dir_all(coverage_target().join("proptastic")).ok();
    std::fs::remove_dir_all(target().join("corpus")).ok();
    std::fs::remove_dir_all(copies()).ok();
    lock
}

/// Where a case's copies of a fixture go. Cargo takes a copy's build for another copy of the same
/// package while the files it was built from are still there, as the copies share a target
/// directory. A case removes its own, but one that fails or is stopped can't, as a mutation run's
/// do, so [`afresh`] removes them all before the next.
fn copies() -> PathBuf {
    target().join("copies")
}

/// A target directory of its own inside the fixture's, as cargo-llvm-cov builds in
/// `target/llvm-cov-target`: marked as cargo marks one, with rustc's file at its root.
fn coverage_target() -> PathBuf {
    target().join("llvm-cov-target")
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
    let copy = Removed(copied("written-after"));
    let bank = &copy.0;
    answered(&proptastic(bank, &["run", "--format=concise"], &[]), 0);
    let source = bank.join("bank/tests/transfers.rs");
    written_after_the_manifest(TRANSFER, &source);
    let said = answered(&proptastic(bank, &["run", "--format=concise"], &[]), 0);
    holds(&said, " Properties  ✓ 3 passed (3)\n");
    holds(
        &said,
        "Ran  cargo test --no-fail-fast -p bank -p teller --lib --bin teller --test transfers\n",
    );
    holds(&said, &format!("registered 1 new property: {TRANSFER}"));

    let after = answered(&proptastic(bank, &["run", "--format=concise"], &[]), 0);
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
    let events = run_events(teller.as_bytes());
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
    let events = run_events(answered(&replay, 1).as_bytes());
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
    // Failing again on its saved counterexample, the property keeps its last line in the
    // manifest, so the line's settings differ from the run's; on Rust only a chain's own seed
    // beats an option, so none of them is said to have been overridden.
    let again = proptastic(
        &fixture(),
        &["run", "--only", FEE, "--tries=5", "--format=jsonl"],
        &broken,
    );
    let events = run_events(answered(&again, 1).as_bytes());
    let finished = events.last().unwrap();
    assert_eq!(finished["reason"], "run-finished");
    assert_eq!(finished["overridden"], serde_json::json!([]));

    let fixed = proptastic(&fixture(), &["run", "--replay", "--only", FEE], &[]);
    let said = answered(&fixed, 0);
    holds(&said, "✓ 1 passed (1)");
}

#[test]
fn a_replay_token_runs_its_one_input_and_nothing_else() {
    let _held = afresh();
    let broken = [("BANK_BROKEN", "1")];
    let registers = ["run", "--format=concise"];
    answered(&proptastic(&fixture(), &registers, &[]), 0);
    let first = proptastic(
        &fixture(),
        &["run", "--only", FEE, "--tokens", "--format=jsonl"],
        &broken,
    );
    let events = run_events(answered(&first, 1).as_bytes());
    let token = events[1]["token"].as_str().unwrap_or_default();
    let given = format!("--replay={token}");
    let line = format!("proptastic run --only='{FEE}' {given}");
    holds(events[1]["rendered"].as_str().unwrap_or_default(), &line);

    let one = ["run", "--only", FEE, &given, "--format=jsonl"];
    let again = proptastic(&fixture(), &one, &broken);
    let events = run_events(answered(&again, 1).as_bytes());
    assert_eq!(events[1]["token"], token);
    assert_eq!(events[1]["tries"], 0);
    let rendered = events[1]["rendered"].as_str().unwrap_or_default();
    holds(rendered, "failed on the replayed input");

    let fixed = proptastic(&fixture(), &one, &[]);
    let events = run_events(answered(&fixed, 0).as_bytes());
    assert_eq!(events[1]["reason"], "property-passed");
    assert_eq!(
        (&events[1]["token"], &events[1]["tries"]),
        (&token.into(), &1.into())
    );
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
    let events = run_events(answered(&at, 0).as_bytes());
    assert_eq!(events[0]["chosen"], serde_json::json!([TRANSFER]));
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
    // The build with coverage counters, in `target/proptastic/fuzz`, records its wrapper and fails
    // to link unless `FAKE_COVERED` says: `1` builds as the plain build does, `link` fails having
    // made the probes' rlib, `probes.json`, and builds once it's handed it, and `stop` sends
    // proptastic a Ctrl-C and fails.
    let cargo = format!(
        "#!/bin/sh\nhere={dir}\nprintf '%s\\n' \"$*\" >> \"$here/ran.txt\"\ncase \"$1\" in\n  \
         metadata) /bin/cat \"$here/metadata.json\"; [ -n \"$FAKE_GONE\" ] && /bin/rm \"$0\" ;;\n  \
         test)\n    case \"$*\" in\n      *proptastic/fuzz*) printf '%s|%s\\n' \
         \"$RUSTC_WORKSPACE_WRAPPER\" \"$PROPTASTIC_FUZZ_WRAPPING\" >> \"$here/wrapped.txt\"\n        \
         case \"$FAKE_COVERED:$PROPTASTIC_FUZZ_WRAPPING\" in\n          stop:) kill -INT $PPID; \
         exit 101 ;;\n          :*) echo '= note: \
         undefined reference to __sanitizer_cov_8bit_counters_init' >&2; exit 101 ;;\n          \
         link:) /bin/cat \"$here/probes.json\"; echo '= note: undefined reference to \
         __sanitizer_cov_trace_cmp8' >&2; exit 101 ;;\n        esac ;;\n    esac\n    \
         case \"$*\" in\n      *--no-run*) /bin/cat \"$here/built.json\"; \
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
    let events = run_events(answered(&failed, 3).as_bytes());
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
    let event = &run_events(answered(&unbuilt, 2).as_bytes())[0];
    assert_eq!(event["code"], "other");
    assert_eq!(
        text(&unbuilt.stderr),
        "proptastic: cargo test --no-run --message-format=json-render-diagnostics --workspace \
         passed, and no property ran. bank::transfers keeps didn't run: the manifest names its \
         test binary bank::transfers, and the build made no test binary.\n"
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("--exact"), "{ran}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_binary_id_that_names_no_binary_the_build_made_is_said_with_those_it_made() {
    let (dir, path) = transfers_built("unmade");
    // As an older library named `time`'s integration test after its directory.
    let manifest = dir.join("target/proptastic/properties.json");
    let text_before = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        text_before.replace("bank::transfers", "bank::integration"),
    )
    .unwrap();
    let unmade = proptastic(&dir, &["run", "--format=jsonl"], &[("PATH", &path)]);
    let events = run_events(answered(&unmade, 2).as_bytes());
    assert_eq!(events.last().unwrap()["code"], "other");
    assert_eq!(
        text(&unmade.stderr),
        "proptastic: cargo test --no-run --message-format=json-render-diagnostics --workspace \
         passed, and no property ran. bank::integration keeps didn't run: the manifest names its \
         test binary bank::integration, and the build made none by that name, only \
         bank::transfers.\n"
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("--exact"), "{ran}");
    std::fs::remove_dir_all(dir).ok();
}

/// `tests/fixtures/cargo-layouts`: a workspace of `dates`, whose integration test is at a path of
/// its own, and `hexdump`, a library and a binary of one name.
fn layouts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo-layouts")
}

const MONTH: &str = "dates::tests properties::a_month_has_from_28_to_31_days";
const FEBRUARY: &str = "dates::tests properties::february_has_a_day_more_in_a_leap_year";
const BYTE: &str = "hexdump tests::a_byte_is_two_hex_digits";
const LINE: &str = "hexdump::bin/hexdump tests::a_line_shows_each_byte";

/// Each property the manifest has, by its id, with its class and key.
fn registered() -> Vec<(String, String, String)> {
    let manifest = std::fs::read_to_string(target().join("proptastic/properties.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let mut properties: Vec<(String, String, String)> = manifest["properties"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let field = |name: &str| p[name].as_str().unwrap().to_string();
            (field("id"), field("class"), field("key"))
        })
        .collect();
    properties.sort();
    properties
}

/// The properties `cargo-layouts` registers, under cargo and nextest alike: each by its test
/// binary as nextest names it, and `.id(…)` keying the corpus alone.
fn layouts_registered() -> Vec<(String, String, String)> {
    let property =
        |id: &str, class: &str, key: &str| (id.to_string(), class.to_string(), key.to_string());
    vec![
        property(MONTH, "dates::tests properties", MONTH),
        property(FEBRUARY, "dates::tests properties", "id.leap-february"),
        property(BYTE, "hexdump tests", BYTE),
        property(LINE, "hexdump::bin/hexdump tests", LINE),
    ]
}

#[test]
fn a_property_is_named_by_its_test_binary_and_runs_again_by_that_name() {
    let _held = afresh();
    let copy = Removed(layouts_copied("named-by-binary"));
    let layouts = &copy.0;
    let first = answered(&proptastic(layouts, &["run", "--format=concise"], &[]), 0);
    holds(
        &first,
        "registered 4 properties; later runs run only those\n",
    );
    assert_eq!(registered(), layouts_registered());

    let again = answered(&proptastic(layouts, &["run", "--format=concise"], &[]), 0);
    holds(&again, " Properties  ✓ 4 passed (4)\n");
    for selected in ["--test tests", "--lib", "--bin hexdump"] {
        holds(&again, selected);
    }
    assert!(!again.contains("didn't run"), "{again}");

    let source = layouts.join("dates/tests/integration/properties.rs");
    written_after_the_manifest(MONTH, &source);
    let added = answered(&proptastic(layouts, &["run", "--format=concise"], &[]), 0);
    holds(&added, &format!("registered 1 new property: {MONTH}"));
    assert_eq!(registered(), layouts_registered());

    let Some(path) = nextest_path() else {
        return;
    };
    std::fs::remove_dir_all(target().join("proptastic")).unwrap();
    let nextest = [("PATH", path.as_str())];
    let first = answered(
        &proptastic(layouts, &["run", "--format=concise"], &nextest),
        0,
    );
    holds(&first, "Ran  cargo nextest run");
    assert_eq!(registered(), layouts_registered());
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
         property: no test called for_all, so there's nothing for proptastic to run.\n\
         To see why: proptastic doctor\n"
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
fn host_cargo_runs_on_cargo_where_nextest_is_installed() {
    let (dir, path) = transfers_built("host-cargo");
    let nextest = dir.join("bin").join(NEXTEST);
    std::fs::write(&nextest, "#!/bin/sh\nexit 0\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&nextest, std::fs::Permissions::from_mode(0o755)).unwrap();
    let on_cargo = proptastic(
        &dir,
        &["run", "--format=jsonl", "--host=cargo"],
        &[("PATH", &path)],
    );
    answered(&on_cargo, 2);
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    holds(
        &ran,
        "test --no-fail-fast -p bank --test transfers -- --exact keeps",
    );
    assert!(!ran.contains("nextest"), "{ran}");
    std::fs::remove_file(dir.join("ran.txt")).unwrap();
    let chosen = proptastic(&dir, &["run", "--format=jsonl"], &[("PATH", &path)]);
    answered(&chosen, 2);
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    holds(&ran, "nextest run --no-fail-fast --no-tests=warn");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn host_nextest_where_it_isnt_installed_is_said_with_the_line_on_cargo() {
    let (dir, path) = transfers_built("host-nextest");
    let missing = proptastic(
        &dir,
        &["run", "--format=agent", "--host=nextest"],
        &[("PATH", &path)],
    );
    let event = &run_events(answered(&missing, 2).as_bytes())[0];
    assert_eq!(event["code"], "option-value");
    assert_eq!(event["edition"], "rust");
    assert_eq!(
        text(&missing.stderr),
        "proptastic: --host=nextest chooses nextest, and it isn't installed here: there's no \
         cargo-nextest in cargo's home or on the PATH. Install it, or run on cargo:\n  \
         proptastic run --format=agent --host=cargo\n"
    );
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(!ran.contains("test"), "{ran}");
    for command in ["explain", "corpus", "example"] {
        let refused = proptastic(&dir, &[command, "--host=nextest"], &[("PATH", &path)]);
        let said = text(&refused.stderr);
        assert_eq!(refused.status.code(), Some(2), "{command}: {said}");
        holds(&said, &format!("\n  proptastic {command} --host=cargo\n"));
        let on_cargo = proptastic(&dir, &[command, "--host=cargo"], &[("PATH", &path)]);
        answered(&on_cargo, 0);
    }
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
    let events = run_events(answered(&teller, 0).as_bytes());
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
    let events = run_events(answered(&replay, 1).as_bytes());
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
    copied_from(&fixture(), &["bank", "teller"], name)
}

/// A copy of `cargo-layouts`, called `name`, as [`copied`] makes one of the bank.
fn layouts_copied(name: &str) -> PathBuf {
    copied_from(&layouts(), &["dates", "hexdump"], name)
}

/// A copy of the workspace at `from`, called `name`, in the fixtures' target directory, its
/// `packages` taking the library by its whole path. A case that edits a fixture's sources edits a
/// copy, so the tests never write in the directory they run in, where a mutation run's workers
/// side by side would see each other's writes.
fn copied_from(from: &Path, packages: &[&str], name: &str) -> PathBuf {
    let dir = copies().join(name);
    std::fs::remove_dir_all(&dir).ok();
    copy(from, &dir);
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../proptastic");
    let library = std::fs::canonicalize(library).unwrap();
    for package in packages {
        let manifest = dir.join(package).join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest)
            .unwrap()
            .replace("../../../../../proptastic", &library.display().to_string());
        std::fs::write(manifest, text).unwrap();
    }
    dir
}

/// A copy of a fixture, removed once dropped, however the case ends. The cases share one target
/// directory, and cargo takes a copy's build for the next copy of the same package unless the
/// files the build was made from are gone.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// `from`'s files copied into `to`, each modified now. macOS's copy keeps a file's time, and cargo
/// calls a source older than its last build unchanged: a copy made again in place of one a case
/// edited would run that edit's build, as the cases share a target directory.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            copy_file(&entry.path(), &target);
        }
    }
}

/// `from` copied to `to`, modified now, as [`copy`] says why.
fn copy_file(from: &Path, to: &Path) {
    std::fs::copy(from, to).unwrap();
    let copied = std::fs::File::options().write(true).open(to).unwrap();
    copied.set_modified(std::time::SystemTime::now()).unwrap();
}

/// A copy made again in place of one a case edited runs its own sources, not the edit's build.
#[test]
fn a_copy_made_again_runs_its_own_sources() {
    let _held = afresh();
    let dir = copied("made-again");
    answered(&proptastic(&dir, &["run", "--format=concise"], &[]), 0);
    let lib = dir.join("bank/src/lib.rs");
    let broken = std::fs::read_to_string(&lib)
        .unwrap()
        .replace("amount / 100", "amount + 1");
    std::fs::write(&lib, broken).unwrap();
    answered(&proptastic(&dir, &["run", "--format=concise"], &[]), 1);
    let dir = copied("made-again");
    answered(&proptastic(&dir, &["run", "--format=concise"], &[]), 0);
    std::fs::remove_dir_all(dir).ok();
}

/// A case that fails or is stopped leaves its copy behind, as a mutation run's do. The next case's
/// copy runs its own sources, not the build of the one left.
#[test]
fn a_copy_runs_its_own_sources_after_a_case_that_left_one() {
    {
        let _held = afresh();
        let left = copied("left-behind");
        answered(&proptastic(&left, &["run", "--format=concise"], &[]), 0);
    }
    let _held = afresh();
    let copy = Removed(copied("made-after"));
    let lib = copy.0.join("bank/src/lib.rs");
    let broken = std::fs::read_to_string(&lib)
        .unwrap()
        .replace("amount / 100", "amount + 1");
    std::fs::write(&lib, broken).unwrap();
    answered(&proptastic(&copy.0, &["run", "--format=concise"], &[]), 1);
}

/// The id of the counterexample the run saved, as `example` lists it.
fn saved_id(dir: &Path) -> String {
    let listed = answered(&proptastic(dir, &["example"], &[]), 0);
    holds(&listed, "tests::a_fee_is_never_more_than_the_amount  0\n");
    holds(&listed, "pin it: .example(0_i64)\n");
    let id = listed.split_whitespace().find(|word| word.starts_with('c'));
    id.unwrap().to_string()
}

/// The bank's fee property, its chain on two lines, as a person might break it.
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
fn example_breaks_a_one_line_chain_to_pin_a_counterexample_and_takes_it_out() {
    let _held = afresh();
    let dir = copied("example-pinned");
    let broken = [("BANK_BROKEN", "1")];
    answered(&proptastic(&dir, &["run", "--format=concise"], &broken), 1);
    let id = saved_id(&dir);
    let lib = dir.join("bank/src/lib.rs");
    let one_line = std::fs::read_to_string(&lib).unwrap();

    let pinned = answered(&proptastic(&dir, &["example", &id], &[]), 0);
    let chain = one_line.replace(
        "for_all(0..1_000_000_i64).check(",
        "for_all(0..1_000_000_i64)\n            .check(",
    );
    let pin = format!("            .example(0_i64)\n            .via(\"proptastic: {id}\")\n");
    assert_eq!(
        std::fs::read_to_string(&lib).unwrap(),
        chain.replace(
            "            .check(|amount|",
            &format!("{pin}            .check(|amount|")
        )
    );
    assert_eq!(
        pinned,
        format!(
            "pinned {id} in bank/src/lib.rs:19, tests::a_fee_is_never_more_than_the_amount:\n  \
             .example(0_i64)\n  .via(\"proptastic: {id}\")\nand cargo test --no-fail-fast -p \
             bank --lib -- --exact tests::a_fee_is_never_more_than_the_amount passes with it: the \
             fix is in, and it stays checked first every run.\n\nTo take it out again:\n  \
             proptastic example {id} --remove\n"
        )
    );
    let left = answered(&proptastic(&dir, &["example"], &[]), 0);
    holds(&left, "nothing is waiting");

    let removed = answered(&proptastic(&dir, &["example", &id, "--remove"], &[]), 0);
    assert_eq!(
        removed,
        format!(
            "took out the line pinning {id}, bank/src/lib.rs:19:\n  .example(0_i64)\n  \
             .via(\"proptastic: {id}\")\nTo put it back, paste it into the chain again.\n"
        )
    );
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), chain);
    std::fs::remove_dir_all(dir).ok();
}

/// A copy of the fixture with a file of `pins/`, `test`, among the bank's tests, run once so its
/// property fails and has a counterexample saved: the counterexample's id, as `example` lists it
/// by `property`'s name.
fn pin_saved(name: &str, test: &str, property: &str) -> (PathBuf, String) {
    let dir = copied(name);
    let pins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pins");
    let file = format!("{test}.rs");
    copy_file(&pins.join(&file), &dir.join("bank/tests").join(&file));
    answered(&proptastic(&dir, &["run", "--format=concise"], &[]), 1);
    let listed = answered(&proptastic(&dir, &["example"], &[]), 0);
    let line = listed
        .lines()
        .find(|line| line.contains(&format!("  {property}")));
    let line = line.unwrap_or_else(|| panic!("{property} in {listed}"));
    let id = line.split_whitespace().next().unwrap().to_string();
    (dir, id)
}

/// `cargo fmt` on the workspace at `dir`, by the cargo that built these tests, as a test may be
/// run by something other than cargo.
fn cargo_fmt(dir: &Path) {
    let formatted = Command::new(env!("CARGO"))
        .arg("fmt")
        .current_dir(dir)
        .output()
        .unwrap();
    answered(&formatted, 0);
}

#[test]
fn example_lays_a_wide_pin_out_as_rustfmt_and_finds_it_after_cargo_fmt() {
    let _held = afresh();
    let (dir, id) = pin_saved("example-wide", "wide", "a_dozen_amounts_are_never_all_paid");
    let id = id.as_str();
    let wide = dir.join("bank/tests/wide.rs");
    let pinned = answered(&proptastic(&dir, &["example", id], &[]), 0);
    let zeros = ["0_i64,"; 12].join(" ");
    let pin = format!(
        "        .example(vec![\n            {zeros}\n        ])\n        .via(\"proptastic: {id}\")\n"
    );
    let laid_out = std::fs::read_to_string(&wide).unwrap();
    let chain = "    for_all(lists(0..1_000_000_i64).of_size(at_least(12)))\n";
    let check = "        .check(|amounts| {\n            assert!(";
    holds(&laid_out, &format!("{chain}{pin}{check}"));
    holds(
        &pinned,
        &format!("  .example(vec![\n      {zeros}\n  ])\n  .via("),
    );

    cargo_fmt(&dir);
    assert_eq!(std::fs::read_to_string(&wide).unwrap(), laid_out);
    std::fs::write(dir.join("rustfmt.toml"), "max_width = 80\n").unwrap();
    cargo_fmt(&dir);
    let reflowed = std::fs::read_to_string(&wide).unwrap();
    assert_ne!(reflowed, laid_out);
    answered(&proptastic(&dir, &["example", id, "--remove"], &[]), 0);
    let removed = std::fs::read_to_string(&wide).unwrap();
    assert!(!removed.contains(".example("), "{removed}");
    assert!(!removed.contains(id), "{removed}");
    holds(&removed, ".check(|amounts| {");
    std::fs::remove_dir_all(dir).ok();
}

/// The pin `example` made for `property` in `file`: the chain from its `for_all(…)` line, one
/// line broken there, through the check that ends it.
fn pinned_after_for_all(file: &str, call: &str, id: &str, check: &str) {
    let start = file
        .find(call)
        .unwrap_or_else(|| panic!("{call} in {file}"));
    let chain = &file[start..];
    let chain = &chain[..chain
        .find(check)
        .unwrap_or_else(|| panic!("{check} in {file}"))];
    assert!(
        chain.starts_with(&format!("{call}\n        .example_abc(")),
        "{chain}"
    );
    assert!(
        chain.contains("/* a */") && chain.contains("/* b */") && chain.contains("/* c */"),
        "{chain}"
    );
    assert!(
        chain.ends_with(&format!(".via(\"proptastic: {id}\")\n        ")),
        "{chain}"
    );
}

#[test]
fn example_pins_the_laws_three_values_after_for_all() {
    let _held = afresh();
    let (dir, eq) = pin_saved("example-laws", "laws", "emails_are_equal_as_they_hash");
    let listed = answered(&proptastic(&dir, &["example"], &[]), 0);
    holds(&listed, "pin it: .example_abc(/* a */ ");
    let ord = listed
        .lines()
        .find(|line| line.contains("  priorities_are_ordered"));
    let ord = ord.unwrap().split_whitespace().next().unwrap().to_string();
    let laws = dir.join("bank/tests/laws.rs");
    // The lower first, as a pin moves the lines below it from where the manifest says they are.
    for (id, call, check) in [
        (
            ord.as_str(),
            "for_all(integers::<i32>().map(Priority))",
            ".check_ord();",
        ),
        (
            eq.as_str(),
            "for_all(strings().from(\"aA@.\").map(Email))",
            ".check_eq();",
        ),
    ] {
        let pinned = answered(&proptastic(&dir, &["example", id], &[]), 0);
        holds(&pinned, &format!("pinned {id} in bank/tests/laws.rs:"));
        holds(&pinned, "still fails on it, as saved");
        let file = std::fs::read_to_string(&laws).unwrap();
        pinned_after_for_all(&file, call, id, check);
    }
    cargo_fmt(&dir);
    for id in [&eq, &ord] {
        answered(&proptastic(&dir, &["example", id, "--remove"], &[]), 0);
    }
    let removed = std::fs::read_to_string(&laws).unwrap();
    assert!(!removed.contains(".example_abc("), "{removed}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn example_pins_steps_on_threads_by_proptastics_paths_with_no_use() {
    let _held = afresh();
    let (dir, id) = pin_saved("example-threads", "threads", "withdrawals_never_overdraw");
    let threads = dir.join("bank/tests/threads.rs");
    let before = std::fs::read_to_string(&threads).unwrap();
    assert!(!before.contains("use proptastic::{first"), "{before}");
    let pinned = answered(&proptastic(&dir, &["example", &id], &[]), 0);
    let after = std::fs::read_to_string(&threads).unwrap();
    for function in [
        "first([",
        "thread([",
        "step(\"open\"",
        "handle(\"account\", 1)",
    ] {
        holds(&after, &format!("proptastic::{function}"));
    }
    holds(
        &after,
        "    for_all(steps)\n        .threads(2)\n        .example([\n            \
         proptastic::first([",
    );
    holds(&pinned, &format!("pinned {id}"));
    cargo_fmt(&dir);
    assert_eq!(std::fs::read_to_string(&threads).unwrap(), after);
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

/// The bank library's test binary, as cargo built it for the fixture's runs.
fn bank_tests() -> PathBuf {
    let mut command = Command::new("cargo");
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    let built = command
        .args([
            "test",
            "--no-run",
            "-p",
            "bank",
            "--lib",
            "--message-format=json",
        ])
        .current_dir(fixture())
        .env("CARGO_HOME", home_without_nextest())
        .env("PATH", path_without_nextest())
        .env("CARGO_TARGET_DIR", target())
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    let executable = json_lines(&built.stdout)
        .into_iter()
        .find_map(|line| Some(line["executable"].as_str()?.to_string()));
    PathBuf::from(executable.unwrap())
}

/// proptastic-rs#152: `cargo llvm-cov` builds and runs the tests in a target directory of its own,
/// `target/llvm-cov-target`, so a failure it finds is saved there. `example` and `explain` read
/// it where the tests ran, as the later of the two runs. The bank's tests run here as
/// cargo-llvm-cov runs them, their binary in its directory, with no `CARGO_TARGET_DIR`.
#[test]
fn example_and_explain_read_a_coverage_run_where_its_tests_ran() {
    let _held = afresh();
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    let deps = coverage_target().join("debug").join("deps");
    std::fs::create_dir_all(&deps).unwrap();
    std::fs::write(coverage_target().join("CACHEDIR.TAG"), "").unwrap();
    std::fs::write(coverage_target().join(".rustc_info.json"), "{}").unwrap();
    let tests = bank_tests();
    let covered = deps.join(tests.file_name().unwrap());
    std::fs::copy(&tests, &covered).unwrap();
    let mut command = Command::new(&covered);
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    let bank = fixture().join("bank");
    let failed = command
        .args(["--exact", "tests::a_fee_is_never_more_than_the_amount"])
        .current_dir(&bank)
        .env("CARGO_PKG_NAME", "bank")
        .env("CARGO_MANIFEST_DIR", &bank)
        .env("BANK_BROKEN", "1")
        .output()
        .unwrap();
    holds(&text(&failed.stdout), "llvm-cov-target/proptastic/events/");
    let listed = answered(&proptastic(&fixture(), &["example"], &[]), 0);
    holds(&listed, "tests::a_fee_is_never_more_than_the_amount  0\n");
    holds(&listed, "pin it: .example(0_i64)\n");
    let card = answered(&proptastic(&fixture(), &["explain", FEE], &[]), 0);
    holds(
        &card,
        "  ✗ FAILED  tests::a_fee_is_never_more_than_the_amount\n",
    );
    // A run since is where the tests last ran: it passed, and nothing is waiting.
    answered(
        &proptastic(&fixture(), &["run", "--format=concise"], &[]),
        0,
    );
    holds(
        &answered(&proptastic(&fixture(), &["example"], &[]), 0),
        "nothing is waiting",
    );
    std::fs::remove_dir_all(coverage_target().join("proptastic")).ok();
}

/// A manifest that can't be read is said, whichever command reads what the tests left.
#[test]
fn a_manifest_that_cant_be_read_is_said_by_what_reads_a_run() {
    let _held = afresh();
    let files = target().join("proptastic");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("properties.json"), "{").unwrap();
    for command in ["example", "explain", "corpus"] {
        let unread = proptastic(&fixture(), &[command], &[]);
        answered(&unread, 2);
        holds(
            &text(&unread.stderr),
            "proptastic: couldn't read the manifest: ",
        );
    }
    std::fs::remove_dir_all(files).ok();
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

/// `said` from the first `start` in it on.
fn from(said: &str, start: &str) -> String {
    let at = said.find(start).unwrap_or_else(|| panic!("{said}"));
    said[at..].to_string()
}

/// The last line of `said`, fuzz's summary, with the seed it says before its outcome left out, as
/// these searches draw theirs at random: `searched 1.0s · 7 tries · nothing found`.
fn last_line(said: &str) -> String {
    let last = said.trim_end().lines().last().unwrap_or_default();
    unseeded(last)
}

/// `line` with the ` · seed 0x…` fuzz says in it left out, once it's checked to be there.
fn unseeded(line: &str) -> String {
    let seed = regex::Regex::new(r" · seed 0x[0-9a-f]{1,16}").unwrap();
    assert_eq!(seed.find_iter(line).count(), 1, "one seed said: {line}");
    seed.replace(line, "").into_owned()
}

/// Writes `text` to `file` as an executable script, by way of `sh`, so this process never holds
/// the file open for writing: a thread forking meanwhile would take the open file with it, and
/// running the script would fail with "Text file busy".
fn executable(file: &Path, text: &str) {
    use std::io::Write as _;
    let mut writer = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(file)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    writer
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    assert!(writer.wait().unwrap().success(), "couldn't write {file:?}");
}

/// cargo's message that it built `bank::transfers`, the stand-in test binary `binary`.
fn built_at(dir: &Path, binary: &Path) -> String {
    let manifest = dir.join("bank/Cargo.toml").display().to_string();
    let built = TRANSFERS_BUILT
        .replace("MANIFEST", &manifest)
        .replace("/x/transfers-0123", &binary.display().to_string());
    format!("{built}\n")
}

/// The stand-in's manifest for fuzz: `keeps` and `adds` in `bank::transfers`; `balances` in
/// `bank::ledger`, a binary its build doesn't build; and `vault`, named by its `.id(…)` alone, so
/// with no test's path to run it by.
const FUZZED: &str = r#"{"schema":"proptastic.manifest/v1","edition":"rust","properties":[
{"id":"bank::transfers keeps","class":"bank::transfers","method":"keeps","signature":"keeps","key":"bank::transfers keeps","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null},
{"id":"bank::transfers adds","class":"bank::transfers","method":"adds","signature":"adds","key":"bank::transfers adds","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null},
{"id":"bank::ledger balances","class":"bank::ledger","method":"balances","signature":"balances","key":"bank::ledger balances","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null},
{"id":"vault","class":"bank","method":"vault","signature":"vault","key":"vault","domains":"i64","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null}
]}
"#;

/// A stand-in workspace, called `name`, whose build builds a stand-in test binary for
/// `bank::transfers` that records how it was run, and does as `FAKE_TEST` says for `keeps`: `pass`
/// writes the event of a pass with 250 tries, for `adds` too, `fail` fails with no event, `hang`
/// sleeps, `interrupt` sends proptastic a Ctrl-C, `passed-interrupt` passes, writing its event,
/// and sends one as it ends, and `failed` fails, writing the event of a counterexample, `adds`
/// passing. Otherwise it passes, with no event.
///
/// Armed, with `PROPTASTIC_FUZZ` set, it answers as `FAKE_ARMED` says instead: `searched` searches
/// each property it's armed for, 250 tries, 9 of 40 branches; for `keeps`, `not-ready` says it has
/// no counters and runs on, `stopped` starts, sends proptastic a Ctrl-C and waits for `STOP`,
/// `found` finds a counterexample, `before` fails before its search, `fail` fails with no
/// answer, and `die` sends proptastic a Ctrl-C and fails. Otherwise it says nothing. A script has
/// no symbol table to tell proptastic's branches apart by, so its branches are said to be the test
/// binary's (decision 165).
fn fuzzed(name: &str) -> (PathBuf, String) {
    let (dir, path) = stand_in(name, "");
    let binary = dir.join("bin/transfers-0123");
    std::fs::write(dir.join("built.json"), built_at(&dir, &binary)).unwrap();
    let files = dir.join("target/proptastic");
    std::fs::write(files.join("properties.json"), FUZZED).unwrap();
    let event = |id: &str| proptastic_files::events::file(&files, id);
    std::fs::create_dir_all(event("x").parent().unwrap()).unwrap();
    std::fs::write(
        dir.join("passed.json"),
        r#"{"schema":"proptastic.events/v1","edition":"rust","reason":"property-passed","property":"keeps","run":"0123456789abcdef","started":"2999-01-01T00:00:00.000Z","tries":250,"discarded":0,"seed":"0x1","corpus":0,"profile":"local","statistics":{},"durationMs":5}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("failed.json"),
        r#"{"schema":"proptastic.events/v1","edition":"rust","reason":"property-failed","property":"keeps","run":"0123456789abcdef","started":"2999-01-01T00:00:00.000Z","tries":40,"shrunk":true,"flaky":false,"counterexample":{"text":"amount = 1","values":[]},"assertion":"kept","rendered":"keeps failed"}"#,
    )
    .unwrap();
    let test = format!(
        "#!/bin/sh\nhere={dir}\nprintf '%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s\\n' \"$PWD\" \"$*\" \
         \"$CARGO_PKG_NAME\" \"$CARGO_MANIFEST_DIR\" \"$NEXTEST_BINARY_ID\" \
         \"$PROPTASTIC_CORPUS_RECORD\" \"$PROPTASTIC_TRIES\" \"${{PROPTASTIC_BUDGET%ms}}\" \
         \"$PROPTASTIC_FUZZ\" \"$PROPTASTIC_FUZZ_SEED\" \"$PROPTASTIC_DIR\" \"$PROPTASTIC_SEED\" \
         >> \"$here/tested.txt\"\n\
         [ -n \"$PROPTASTIC_FUZZ\" ] && case \"$1:$FAKE_ARMED\" in\n  \
         *:searched) printf 'running 1 test\\nSTARTED\\t%s\\t40\\nPROGRESS\\t100\\t90\\t3\\t12\\t7\\t40\\n\
         SEARCHED\\t250\\t200\\t4\\t9\\t40\\n' \"$PROPTASTIC_FUZZ\"; exit 0 ;;\n  \
         keeps:not-ready) printf 'NOT-READY\\tthe test binary has no coverage counters\\n'; \
         exec /bin/sleep 30 ;;\n  \
         keeps:stopped) printf 'STARTED\\t%s\\t40\\n' \"$PROPTASTIC_FUZZ\"; kill -INT $PPID; \
         read stop; printf 'SEARCHED\\t30\\t30\\t1\\t5\\t40\\n'; exit 0 ;;\n  \
         keeps:found) printf 'STARTED\\t%s\\t40\\nPROGRESS\\t60\\t60\\t2\\t8\\t6\\t40\\n\
         FOUND\\tc0123abcd\\t70\\n' \"$PROPTASTIC_FUZZ\"; exit 101 ;;\n  \
         keeps:before) printf 'ERROR\\tkeeps failed before its search: no\\n'; exit 101 ;;\n  \
         keeps:fail) echo 'thread main panicked' >&2; exit 101 ;;\n  \
         keeps:die) kill -INT $PPID; exit 101 ;;\n  \
         *) exit 0 ;;\nesac\ncase \"$1:$FAKE_TEST\" in\n  \
         keeps:pass) /bin/cp \"$here/passed.json\" '{keeps}' ;;\n  \
         adds:pass) /bin/cp \"$here/passed.json\" '{adds}' ;;\n  \
         keeps:fail) echo 'thread main panicked' >&2; exit 101 ;;\n  \
         keeps:hang) exec /bin/sleep 60 ;;\n  \
         keeps:interrupt) kill -INT $PPID; exec /bin/sleep 30 ;;\n  \
         keeps:failed) /bin/cp \"$here/failed.json\" '{keeps}'; exit 101 ;;\n  \
         adds:failed) /bin/cp \"$here/passed.json\" '{adds}' ;;\n  \
         keeps:passed-interrupt) /bin/cp \"$here/passed.json\" '{keeps}'; kill -INT $PPID ;;\n\
         esac\nexit 0\n",
        dir = dir.display(),
        keeps = event("bank::transfers keeps").display(),
        adds = event("bank::transfers adds").display(),
    );
    executable(&binary, &test);
    (dir, path)
}

/// The lines the stand-in test binary recorded, each its fields.
fn tested(dir: &Path) -> Vec<Vec<String>> {
    let tested = std::fs::read_to_string(dir.join("tested.txt")).unwrap_or_default();
    tested
        .lines()
        .map(|line| line.split('|').map(str::to_string).collect())
        .collect()
}

/// The report a run in the stand-in `dir` wrote.
fn report_in(dir: &Path) -> serde_json::Value {
    let report = std::fs::read_to_string(dir.join("target/proptastic/report/report.json")).unwrap();
    serde_json::from_str(&report).unwrap()
}

#[test]
fn each_round_runs_each_test_binary_alone_as_cargo_would_and_counts_its_tries() {
    let (dir, path) = fuzzed("fuzz-pass");
    // nextest installed runs no test binary of fuzz's: fuzz runs them itself.
    let cargo = std::fs::read_to_string(dir.join("bin/cargo")).unwrap();
    executable(&Path::new(&path).join(NEXTEST), &cargo);
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "pass")];
    let passed = proptastic(
        &dir,
        &["fuzz", "--for=1s", "--tries=7", "--format=concise"],
        &env,
    );
    let said = answered(&passed, 0);
    assert!(
        last_line(&said).ends_with(" tries · nothing found"),
        "{said}"
    );
    holds(
        &said,
        "! cargo built no test binary that runs bank::ledger balances and vault, so fuzz didn't \
         search them.\n",
    );
    let tested = tested(&dir);
    let bank = dir.join("bank").display().to_string();
    for (line, path) in tested.iter().zip(["keeps", "adds", "keeps", "adds"]) {
        let budget: u64 = line[7].parse().unwrap();
        let expected = [
            bank.as_str(),
            &format!("{path} --exact"),
            "bank",
            &bank,
            "bank::transfers",
            "true",
            "7",
        ];
        assert_eq!(line[..7], expected, "{tested:?}");
        // Each of the two has half the round, a second at most.
        assert!((100..=500).contains(&budget), "{tested:?}");
    }
    let report = report_in(&dir);
    assert_eq!(report["host"], "cargo");
    let tries = report["fuzz"]["tries"].as_u64().unwrap();
    assert_eq!(tries % 250, 0, "{report}");
    assert!(tries > 500, "more than one round: {report}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn under_tries_alone_rounds_of_the_test_binaries_are_one_round_untimed_from_the_seed() {
    let (dir, path) = fuzzed("fuzz-counted");
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "pass")];
    let counted = proptastic(
        &dir,
        &["fuzz", "--seed=0x5eed", "--tries=7", "--format=concise"],
        &env,
    );
    let said = answered(&counted, 0);
    assert!(
        said.trim_end().ends_with(" · seed 0x5eed · nothing found"),
        "{said}"
    );
    let tested = tested(&dir);
    // One round: each property once, with the tries, no budget, and worker 0's first seed.
    let paths: Vec<&str> = tested.iter().map(|line| line[1].as_str()).collect();
    assert_eq!(paths, ["keeps --exact", "adds --exact"], "{tested:?}");
    for line in &tested {
        assert_eq!(
            (line[6].as_str(), line[7].as_str()),
            ("7", ""),
            "{tested:?}"
        );
        assert_eq!(line[11], "0x1282c5cd2debcee8", "{tested:?}");
    }
    // Every property chosen has its test binary, so nothing is said of one cargo didn't build.
    let built = proptastic(
        &dir,
        &["fuzz", "--seed=0x5eed", "--tries=7", "--only=keeps"],
        &env,
    );
    let said = answered(&built, 0);
    assert!(!said.contains("cargo built no test binary"), "{said}");
    std::fs::remove_dir_all(dir).ok();
}

/// A pattern chooses each property it matches, by an id with a space in it, `--skip` takes some
/// away, and what's searched is said; a choice of nothing searches nothing.
#[test]
fn fuzz_searches_what_a_pattern_matches_but_what_skip_does() {
    let (dir, path) = fuzzed("fuzz-patterns");
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "pass")];
    let fuzz = |choice: &[&str], exit: i32| {
        let args = [&["fuzz", "--seed=0x5eed", "--tries=7"], choice].concat();
        let fuzz = proptastic(&dir, &args, &env);
        answered(&fuzz, exit);
        let searched: Vec<String> = tested(&dir).iter().map(|line| line[1].clone()).collect();
        std::fs::remove_file(dir.join("tested.txt")).ok();
        (searched, text(&fuzz.stderr))
    };
    let (both, said) = fuzz(&["--only=bank::transfers *"], 0);
    assert_eq!(both, ["keeps --exact", "adds --exact"]);
    holds(&said, "\nfuzz: searching 2 of 4 properties, 7 tries each\n");
    let (one, said) = fuzz(&["--only=bank::transfers *", "--skip=*keep*"], 0);
    assert_eq!(one, ["adds --exact"]);
    holds(&said, "\nfuzz: searching 1 of 4 properties, 7 tries\n");
    let asked = &report_in(&dir)["asked"];
    assert_eq!(asked["only"], serde_json::json!(["bank::transfers *"]));
    assert_eq!(asked["skip"], serde_json::json!(["*keep*"]));

    let (none, said) = fuzz(&["--only=*Parser*"], 2);
    assert!(none.is_empty(), "{none:?}");
    assert_eq!(
        said,
        "proptastic: no property matches *Parser*. The properties proptastic knows here: \
         bank::transfers keeps, bank::transfers adds, bank::ledger balances and vault.\n"
    );
    let (none, said) = fuzz(&["--only=bank::transfers *", "--skip=bank::*"], 2);
    assert!(none.is_empty(), "{none:?}");
    assert_eq!(
        said,
        "proptastic: --skip leaves out every property --only chose, so there's none left: \
         bank::transfers keeps and bank::transfers adds. Without it:\n  proptastic fuzz \
         --seed=0x5eed --tries=7 --only='bank::transfers *'\n"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_test_binary_that_fails_with_no_property_failing_is_the_hosts_failure() {
    let (dir, path) = fuzzed("fuzz-fail");
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "fail")];
    let failed = proptastic(&dir, &["fuzz", "--for=1s"], &env);
    answered(&failed, 3);
    let binary = dir.join("bin/transfers-0123").display().to_string();
    assert_eq!(
        from(&text(&failed.stderr), "proptastic: the test binary"),
        format!(
            "proptastic: the test binary of keeps failed, and no property did. Its last lines:\n  \
             thread main panicked\nTo see why, run it as proptastic did:\n  cd bank && {binary} \
             keeps --exact\n"
        )
    );
    assert_eq!(tested(&dir).len(), 1);
    let inside = proptastic(&dir.join("bank"), &["fuzz", "--for=1s"], &env);
    answered(&inside, 3);
    holds(
        &text(&inside.stderr),
        &format!("run it as proptastic did:\n  {binary} keeps --exact\n"),
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_property_its_test_binary_doesnt_run_is_said_and_searched_no_more() {
    let (dir, path) = fuzzed("fuzz-silent");
    let manifest = dir.join("target/proptastic/properties.json");
    let vault = FUZZED.find(",\n{\"id\":\"vault\"").unwrap();
    std::fs::write(&manifest, format!("{}\n]}}\n", &FUZZED[..vault])).unwrap();
    let silent = proptastic(
        &dir,
        &["fuzz", "--for=5s", "--format=concise"],
        &[("PATH", &path)],
    );
    let said = answered(&silent, 0);
    holds(
        &said,
        "! keeps didn't run when its test binary ran its test, so fuzz searched it no more: if \
         it's gone or renamed, run every test once to register the properties afresh.\n",
    );
    holds(&said, "! adds didn't run when its test binary ran its test");
    holds(
        &said,
        "! cargo built no test binary that runs bank::ledger balances, so fuzz didn't search it.\n",
    );
    assert!(
        last_line(&said).ends_with(" 0 tries · nothing found"),
        "{said}"
    );
    assert_eq!(tested(&dir).len(), 2);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_test_binary_running_past_its_share_is_stopped_and_said() {
    let (dir, path) = fuzzed("fuzz-hang");
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_TEST", "hang"),
        ("PROPTASTIC_HEARTBEAT", "1s"),
    ];
    let began = std::time::Instant::now();
    let hung = proptastic(&dir, &["fuzz", "--for=1s", "--format=concise"], &env);
    let said = answered(&hung, 0);
    let took = began.elapsed().as_secs();
    assert!((10..40).contains(&took), "{took}s");
    holds(&text(&hung.stderr), " · 0 tries · keeps\n");
    holds(&said, "! keeps ran 10s past its share of a round, ");
    holds(
        &said,
        "s, so fuzz stopped it and searched it no more: a try may hang, or its shrinking run \
         long. To run it alone: proptastic run --only='bank::transfers keeps'\n",
    );
    std::fs::remove_dir_all(dir).ok();
}

/// What the stand-in's build with coverage counters ran with, a line each: its wrapper, and the
/// probes' rlib it was handed.
fn wrapped(dir: &Path) -> Vec<String> {
    let wrapped = std::fs::read_to_string(dir.join("wrapped.txt")).unwrap_or_default();
    wrapped.lines().map(str::to_string).collect()
}

/// cargo's message that it made the probes' rlib, `/p/libproptastic_probes-2.rlib`.
const PROBES_MADE: &str = r#"{"reason":"compiler-artifact","target":{"kind":["lib"],"name":"proptastic_probes"},"filenames":["/p/libproptastic_probes-2.rlib"]}"#;

/// Each of the stand-in's properties ran armed alone in its package's directory, as cargo runs a
/// test, with a share of a second, a seed and proptastic's directory, its find to be recorded.
fn each_armed_as_cargo_runs_a_test(dir: &Path) {
    let mut tested = tested(dir);
    tested.sort();
    let bank = dir.join("bank").display().to_string();
    let files = dir.join("target/proptastic").display().to_string();
    for (line, path) in tested.iter().zip(["adds", "keeps"]) {
        let armed = format!("bank::transfers {path}");
        let expected = [
            bank.as_str(),
            &format!("{path} --exact --nocapture"),
            "bank",
            &bank,
            "bank::transfers",
            "true",
            "",
            "1000",
            &armed,
        ];
        assert_eq!(line[..9], expected, "{tested:?}");
        assert!(line[9].starts_with("0x"), "{tested:?}");
        assert_eq!(line[10], files, "{tested:?}");
    }
    assert_eq!(tested.len(), 2, "{tested:?}");
}

#[test]
fn fuzz_arms_each_property_in_a_test_binary_built_with_coverage_counters() {
    let (dir, path) = fuzzed("fuzz-armed");
    std::fs::write(dir.join("probes.json"), format!("{PROBES_MADE}\n")).unwrap();
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_COVERED", "link"),
        ("FAKE_ARMED", "searched"),
    ];
    let armed = proptastic(
        &dir,
        &["fuzz", "--for=1s", "--workers=2", "--format=concise"],
        &env,
    );
    let said = answered(&armed, 0);
    let searched = regex::Regex::new(
        r"^searched [0-9.]+s · 500 tries · 9 of 40 branches in bank's test binary · nothing found$",
    )
    .unwrap();
    assert!(searched.is_match(&last_line(&said)), "{said}");
    holds(
        &said,
        "! cargo built no test binary that runs bank::ledger balances and vault, so fuzz didn't \
         search them.\n",
    );
    assert!(!said.contains("not coverage-guided"), "{said}");
    let target = dir.join("target/proptastic/fuzz").display().to_string();
    assert_eq!(
        unseeded(&text(&armed.stderr)),
        format!(
            "proptastic: building cargo test --no-run --no-fail-fast \
             --message-format=json-render-diagnostics -p bank --test transfers --test ledger \
             --target-dir {target}\nfuzz: coverage-guided, counting branches in bank's test binary: 2 workers, each a test \
             binary built with coverage counters\nfuzz: searching 2 of 4 properties, 1s each\n"
        )
    );
    // The build that failed to link is built again with the probes' rlib handed to the linker.
    let ours = env!("CARGO_BIN_EXE_proptastic");
    assert_eq!(
        wrapped(&dir),
        [
            format!("{ours}|"),
            format!("{ours}|/p/libproptastic_probes-2.rlib")
        ]
    );
    each_armed_as_cargo_runs_a_test(&dir);
    let fuzzed = &report_in(&dir)["fuzz"];
    assert_eq!(fuzzed["guided"], true, "{fuzzed}");
    assert_eq!(fuzzed["why"], serde_json::Value::Null, "{fuzzed}");
    assert_eq!(fuzzed["cover"], "bank", "{fuzzed}");
    assert_eq!(
        (&fuzzed["tries"], &fuzzed["valid"], &fuzzed["kept"]),
        (&500.into(), &400.into(), &8.into()),
        "{fuzzed}"
    );
    assert_eq!(
        (&fuzzed["branchesReached"], &fuzzed["branchesLoaded"]),
        (&9.into(), &40.into()),
        "{fuzzed}"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// fuzz's first line of its own on `stderr`, after what the builds said.
fn first_fuzz_line(stderr: &[u8]) -> Option<String> {
    let stderr = text(stderr);
    let first = stderr.lines().find(|line| line.starts_with("fuzz: "));
    first.map(unseeded)
}

#[test]
fn where_the_counters_cant_be_had_fuzz_runs_rounds_and_says_why() {
    let (dir, path) = fuzzed("fuzz-unarmed");
    let rounds = |env: &[(&str, &str)]| {
        let env: Vec<(&str, &str)> = [("PATH", path.as_str()), ("FAKE_TEST", "pass")]
            .into_iter()
            .chain(env.iter().copied())
            .collect();
        let began = std::time::Instant::now();
        let fuzz = proptastic(&dir, &["fuzz", "--for=1s", "--tries=7"], &env);
        let said = answered(&fuzz, 0);
        // A binary that can't search is stopped at once, not left to run its tries out, which
        // would take the 10s a binary has to end.
        assert!(began.elapsed().as_secs() < 9, "{:?}", began.elapsed());
        assert!(
            last_line(&said).ends_with(" tries · nothing found"),
            "{said}"
        );
        let fuzzed = &report_in(&dir)["fuzz"];
        assert_eq!(fuzzed["guided"], false, "{fuzzed}");
        assert!(fuzzed["tries"].as_u64().unwrap() >= 250, "{fuzzed}");
        let why = fuzzed["why"].as_str().unwrap().to_string();
        let first = format!("fuzz: rounds of the test binaries, not coverage-guided: {why}");
        assert_eq!(
            first_fuzz_line(&fuzz.stderr),
            Some(first),
            "{}",
            text(&fuzz.stderr)
        );
        why
    };
    let not_ready = [("FAKE_COVERED", "1"), ("FAKE_ARMED", "not-ready")];
    assert_eq!(
        rounds(&not_ready),
        "the test binary has no coverage counters"
    );
    assert_eq!(
        rounds(&[]),
        "the build with coverage counters failed: = note: undefined reference to \
         __sanitizer_cov_8bit_counters_init"
    );
    assert_eq!(
        rounds(&[("FAKE_COVERED", "link")]),
        "the build with coverage counters failed: = note: undefined reference to \
         __sanitizer_cov_trace_cmp8"
    );
    assert_eq!(wrapped(&dir).len(), 3);
    let theirs = [
        ("FAKE_COVERED", "1"),
        ("RUSTC_WORKSPACE_WRAPPER", "/bin/clippy"),
    ];
    assert_eq!(
        rounds(&theirs),
        "RUSTC_WORKSPACE_WRAPPER is set, to /bin/clippy, and the coverage counters need \
         proptastic's own"
    );
    assert_eq!(wrapped(&dir).len(), 3, "the build with counters never ran");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn what_an_armed_test_binary_finds_fails_on_or_never_says_is_said() {
    let (dir, path) = fuzzed("fuzz-armed-ends");
    let armed = |answers: &str, exit: i32| {
        let env = [
            ("PATH", path.as_str()),
            ("FAKE_COVERED", "1"),
            ("FAKE_ARMED", answers),
        ];
        let fuzz = proptastic(&dir, &["fuzz", "--for=2s", "--format=concise"], &env);
        answered(&fuzz, exit);
        fuzz
    };
    let found = armed("found", 1);
    let said = text(&found.stdout);
    assert!(
        last_line(&said)
            .ends_with(" · 70 tries · 6 of 40 branches in bank's test binary · found c0123abcd"),
        "{said}"
    );
    let before = armed("before", 3);
    holds(
        &text(&before.stdout),
        "! keeps already fails, so fuzz didn't search it: no. To see it: proptastic run \
         --only='bank::transfers keeps'\n",
    );
    assert!(
        last_line(&text(&before.stdout))
            .ends_with(" · nothing new found · 1 property already failing"),
        "{}",
        text(&before.stdout)
    );
    let failed = armed("fail", 3);
    let binary = dir.join("bin/transfers-0123").display().to_string();
    assert_eq!(
        from(&text(&failed.stderr), "proptastic: the test binary"),
        format!(
            "proptastic: the test binary of keeps failed, and no property did. Its last lines:\n  \
             thread main panicked\nTo see why, run it as proptastic did:\n  cd bank && {binary} \
             keeps --exact --nocapture\n"
        )
    );
    let silent = armed("", 0);
    let said = text(&silent.stdout);
    holds(
        &said,
        "! keeps didn't run when its test binary ran its test, so fuzz searched it no more: if \
         it's gone or renamed, run every test once to register the properties afresh.\n",
    );
    holds(&said, "! adds didn't run when its test binary ran its test");
    assert!(
        last_line(&said).ends_with(" · 0 tries · nothing found"),
        "{said}"
    );
    assert!(
        !text(&silent.stderr).contains("fuzz: "),
        "{}",
        text(&silent.stderr)
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ctrl_c_sends_the_armed_test_binary_stop_and_says_what_it_searched() {
    let (dir, path) = fuzzed("fuzz-armed-interrupt");
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_COVERED", "1"),
        ("FAKE_ARMED", "stopped"),
    ];
    let began = std::time::Instant::now();
    let stopped = proptastic(&dir, &["fuzz", "--format=concise"], &env);
    let said = answered(&stopped, 130);
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    assert!(
        last_line(&said).ends_with(
            " · 30 tries · 5 of 40 branches in bank's test binary · stopped with Ctrl-C, nothing found"
        ),
        "{said}"
    );
    assert_eq!(tested(&dir).len(), 1);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ctrl_c_as_the_counters_are_built_stops_the_search() {
    let (dir, path) = fuzzed("fuzz-armed-building");
    std::fs::write(dir.join("probes.json"), format!("{PROBES_MADE}\n")).unwrap();
    for (covered, builds) in [("1", 1), ("link", 2), ("stop", 1)] {
        std::fs::remove_file(dir.join("wrapped.txt")).ok();
        std::fs::remove_file(dir.join("ran.txt")).ok();
        let env = [
            ("PATH", path.as_str()),
            ("FAKE_COVERED", covered),
            ("FAKE_INTERRUPT", "1"),
        ];
        let stopped = proptastic(&dir, &["fuzz", "--format=concise"], &env);
        let said = answered(&stopped, 130);
        assert!(
            last_line(&said).ends_with(" 0 tries · stopped with Ctrl-C, nothing found"),
            "{said}"
        );
        assert_eq!(wrapped(&dir).len(), builds, "{covered}");
        // No plain build after it, for rounds.
        let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
        assert_eq!(ran.matches("--no-run").count(), builds, "{covered}: {ran}");
        assert!(tested(&dir).is_empty());
        assert!(!text(&stopped.stderr).contains("not coverage-guided"));
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_with_the_rlib_that_fails_or_builds_none_chosen_is_said() {
    let (dir, path) = fuzzed("fuzz-armed-unbuilt");
    std::fs::write(dir.join("probes.json"), format!("{PROBES_MADE}\n")).unwrap();
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_COVERED", "link"),
        ("FAKE_BUILD_EXIT", "101"),
    ];
    let failed = proptastic(&dir, &["fuzz", "--format=concise"], &env);
    answered(&failed, 3);
    assert_eq!(
        first_fuzz_line(&failed.stderr).as_deref(),
        Some(
            "fuzz: rounds of the test binaries, not coverage-guided: the build with coverage \
             counters failed: error[E0425]: cannot find value"
        ),
        "{}",
        text(&failed.stderr)
    );
    assert_eq!(wrapped(&dir).len(), 2);
    std::fs::write(dir.join("built.json"), "").unwrap();
    let env = [("PATH", path.as_str()), ("FAKE_COVERED", "1")];
    let unbuilt = proptastic(&dir, &["fuzz"], &env);
    answered(&unbuilt, 2);
    holds(
        &text(&unbuilt.stderr),
        "proptastic: cargo built no test binary for any of the properties chosen: ",
    );
    assert!(tested(&dir).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ctrl_c_as_an_armed_binary_fails_is_a_stop_not_its_failure() {
    let (dir, path) = fuzzed("fuzz-armed-die");
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_COVERED", "1"),
        ("FAKE_ARMED", "die"),
    ];
    let stopped = proptastic(&dir, &["fuzz", "--format=concise"], &env);
    let said = answered(&stopped, 130);
    assert!(
        last_line(&said).ends_with(" 0 tries · stopped with Ctrl-C, nothing found"),
        "{said}"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_streamed_armed_search_says_nothing_else_and_searches_the_one_chosen() {
    let (dir, path) = fuzzed("fuzz-armed-jsonl");
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_COVERED", "1"),
        ("FAKE_ARMED", "searched"),
    ];
    let args = ["fuzz", "--only=keeps", "--for=1s", "--format=jsonl"];
    let streamed = proptastic(&dir, &args, &env);
    let lines = json_lines(answered(&streamed, 0).as_bytes());
    assert_eq!(
        lines[0]["chosen"],
        serde_json::json!(["bank::transfers keeps"])
    );
    assert_eq!(lines.last().unwrap()["reason"], "run-finished", "{lines:?}");
    assert_eq!(text(&streamed.stderr), "");
    assert_eq!(tested(&dir).len(), 1);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_counterexample_a_round_finds_ends_the_search_there_unless_it_has_an_end_of_its_own() {
    let (dir, path) = fuzzed("fuzz-found");
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "failed")];
    let ran = |args: &[&str]| -> Vec<String> {
        std::fs::remove_file(dir.join("tested.txt")).ok();
        let found = proptastic(&dir, args, &env);
        let said = answered(&found, 1);
        assert!(last_line(&said).contains(" · found "), "{said}");
        tested(&dir).iter().map(|line| line[1].clone()).collect()
    };
    // `keeps` failed first, so no other test binary ran, nor another round.
    assert_eq!(ran(&["fuzz", "--format=concise"]), ["keeps --exact"]);
    // With --for, `adds` goes on alone, round after round.
    let paths = ran(&["fuzz", "--for=1s", "--format=concise"]);
    assert_eq!(
        paths[..3],
        ["keeps --exact", "adds --exact", "adds --exact"]
    );
    assert!(
        paths[1..].iter().all(|path| path == "adds --exact"),
        "{paths:?}"
    );
    let counted = ran(&["fuzz", "--tries=7", "--format=concise"]);
    assert_eq!(counted, ["keeps --exact", "adds --exact"]);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ctrl_c_stops_the_test_binary_running_or_the_build_and_the_search() {
    let (dir, path) = fuzzed("fuzz-interrupt");
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "interrupt")];
    let began = std::time::Instant::now();
    let stopped = proptastic(&dir, &["fuzz", "--format=concise"], &env);
    let said = answered(&stopped, 130);
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    assert!(
        last_line(&said).ends_with(" 0 tries · stopped with Ctrl-C, nothing found"),
        "{said}"
    );
    assert_eq!(tested(&dir).len(), 1);
    std::fs::remove_file(dir.join("tested.txt")).unwrap();
    // A Ctrl-C as a test binary passes ends the search there too, the round not gone on with.
    let env = [("PATH", path.as_str()), ("FAKE_TEST", "passed-interrupt")];
    let stopped = proptastic(&dir, &["fuzz", "--format=concise"], &env);
    let said = answered(&stopped, 130);
    assert!(
        last_line(&said).ends_with(" · stopped with Ctrl-C, nothing found"),
        "{said}"
    );
    assert_eq!(tested(&dir).len(), 1);
    std::fs::remove_file(dir.join("tested.txt")).unwrap();
    let env = [("PATH", path.as_str()), ("FAKE_INTERRUPT", "1")];
    let building = proptastic(&dir, &["fuzz", "--format=concise"], &env);
    answered(&building, 130);
    assert!(
        report_in(&dir)["ran"]
            .as_str()
            .unwrap()
            .starts_with("cargo test --no-run"),
        "{}",
        report_in(&dir)
    );
    assert!(tested(&dir).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_build_that_fails_or_builds_no_binary_chosen_searches_nothing() {
    let (dir, path) = fuzzed("fuzz-unbuilt");
    let failed = proptastic(
        &dir,
        &["fuzz", "--format=agent"],
        &[("PATH", &path), ("FAKE_BUILD_EXIT", "101")],
    );
    answered(&failed, 3);
    assert_eq!(
        text(&failed.stderr),
        "proptastic: the build failed, and no property did. Its last lines:\n  error[E0425]: \
         cannot find value\nTo see why, run it as proptastic did:\n  cargo test --no-run \
         --message-format=json-render-diagnostics --workspace\n"
    );
    let shown = proptastic(
        &dir,
        &["fuzz"],
        &[("PATH", &path), ("FAKE_BUILD_EXIT", "101")],
    );
    answered(&shown, 3);
    assert_eq!(
        from(&text(&shown.stderr), "error"),
        "error[E0425]: cannot find value\nproptastic: the build failed, and no property did.\nTo \
         see why, run it as proptastic did:\n  cargo test --no-run \
         --message-format=json-render-diagnostics --workspace\n"
    );
    std::fs::write(dir.join("built.json"), "").unwrap();
    let unbuilt = proptastic(&dir, &["fuzz"], &[("PATH", &path)]);
    answered(&unbuilt, 2);
    assert_eq!(
        from(&text(&unbuilt.stderr), "proptastic: cargo built"),
        "proptastic: cargo built no test binary for any of the properties chosen: bank::transfers \
         keeps, bank::transfers adds, bank::ledger balances and vault. If they're gone or renamed, \
         run every test once, and register the properties afresh:\n  proptastic run\n"
    );
    assert!(!dir.join("tested.txt").exists());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn what_keeps_fuzz_from_building_or_running_a_test_binary_is_said() {
    let (dir, path) = fuzzed("fuzz-unrun");
    let gone = proptastic(&dir, &["fuzz"], &[("PATH", &path), ("FAKE_GONE", "1")]);
    answered(&gone, 2);
    holds(
        &text(&gone.stderr),
        "proptastic: couldn't run cargo test --no-run --message-format=json-render-diagnostics \
         --workspace: ",
    );
    std::fs::remove_dir_all(dir).ok();
    let (dir, path) = fuzzed("fuzz-missing");
    let missing = dir.join("bin/missing-0123");
    std::fs::write(dir.join("built.json"), built_at(&dir, &missing)).unwrap();
    let unstarted = proptastic(&dir, &["fuzz", "--for=1s"], &[("PATH", &path)]);
    answered(&unstarted, 2);
    holds(
        &text(&unstarted.stderr),
        &format!(
            "proptastic: couldn't run cd bank && {} keeps --exact: ",
            missing.display()
        ),
    );
    std::fs::write(dir.join("target/proptastic/properties.json"), "{").unwrap();
    let unread = proptastic(&dir, &["fuzz"], &[("PATH", &path)]);
    answered(&unread, 2);
    holds(
        &text(&unread.stderr),
        "proptastic: couldn't read the manifest: ",
    );
    std::fs::remove_dir_all(dir).ok();
}
