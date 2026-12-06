//! `proptastic fuzz` on a Cargo project, coverage-guided, end to end with the real cargo and the
//! library: `tests/fixtures/cargo-magic`, a header reader with a bug behind four magic bytes, which
//! random tries miss and a search guided by its branches and comparisons finds. Its binary doesn't
//! depend on the library, so built with coverage counters beside the tests it links only once
//! it's handed the probes.
//!
//! The fixture is copied to a directory of its own each time, as a search keeps what it reached
//! in `.proptastic/fuzz` beside the sources, and builds in a target directory kept between runs.
//! It takes none of the flags a coverage or mutation run gives the outer build.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The fixture's build, kept between runs, so the library builds once.
fn target() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("cargo-magic")
}

/// proptastic's directory, in the fixture's target directory.
fn files() -> PathBuf {
    target().join("target/proptastic")
}

/// The fixture, copied afresh, its dependency on the library by its whole path.
fn project() -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo-magic");
    let to = target().join("project");
    std::fs::remove_dir_all(&to).ok();
    for file in ["Cargo.lock", "src/lib.rs", "src/main.rs", "tests/header.rs"] {
        std::fs::create_dir_all(to.join(file).parent().unwrap()).unwrap();
        std::fs::copy(from.join(file), to.join(file)).unwrap();
    }
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../proptastic");
    let library = std::fs::canonicalize(library).unwrap();
    let manifest = std::fs::read_to_string(from.join("Cargo.toml")).unwrap();
    let manifest = manifest.replace("../../../../proptastic", &library.display().to_string());
    std::fs::write(to.join("Cargo.toml"), manifest).unwrap();
    to
}

/// Whether a variable is the outer build's alone: its flags, from a coverage or a mutation run,
/// and its target directory.
fn outer_build_only(name: &str) -> bool {
    [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTDOCFLAGS",
        "CARGO_ENCODED_RUSTDOCFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_RUSTFLAGS",
        "RUSTC_WORKSPACE_WRAPPER",
        "NO_COLOR",
        "FORCE_COLOR",
        "CI",
    ]
    .contains(&name)
        || name.starts_with("CARGO_LLVM_COV")
        || name.starts_with("PROPTASTIC_")
}

/// `proptastic` with `args`, run in `dir` with `env`, the fixture's target directory and
/// proptastic's directory in it, its corpus there too, and no network: the fixture's lock names
/// only what the workspace already has.
fn proptastic(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    command
        .env("CARGO_TARGET_DIR", target().join("target"))
        .env("PROPTASTIC_DIR", files())
        .env("PROPTASTIC_CORPUS", target().join("corpus"))
        .env("PROPTASTIC_PROGRESS", "none")
        .env("CARGO_NET_OFFLINE", "true")
        .envs(env.iter().copied());
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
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

/// The last line of `said`.
fn last_line(said: &str) -> &str {
    said.trim_end().lines().last().unwrap_or_default()
}

/// A `RUSTC_WORKSPACE_WRAPPER` of the person's own, that runs rustc as it's given.
fn their_wrapper() -> PathBuf {
    let wrapper = target().join("their-wrapper");
    if !wrapper.exists() {
        std::fs::create_dir_all(target()).unwrap();
        let script = target().join("their-wrapper.tmp");
        std::fs::write(&script, "#!/bin/sh\nexec \"$@\"\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::rename(script, &wrapper).unwrap();
    }
    wrapper
}

#[test]
fn as_cargos_wrapper_proptastic_runs_rustc_as_its_given() {
    let wrapping = Command::new(env!("CARGO_BIN_EXE_proptastic"))
        .args([
            "sh",
            "-c",
            "exit 7",
            "--crate-name",
            "magic",
            "--crate-type",
            "lib",
        ])
        .env("PROPTASTIC_FUZZ_WRAPPING", "")
        .output()
        .unwrap();
    assert_eq!(wrapping.status.code(), Some(7), "{wrapping:?}");
}

#[test]
fn a_bug_rounds_miss_is_found_by_the_search_the_counters_guide() {
    let project = project();
    // The builds are kept, the plain one and the one with coverage counters, so a run builds
    // only what changed.
    for entry in std::fs::read_dir(files()).into_iter().flatten().flatten() {
        if entry.file_name() != "fuzz" {
            std::fs::remove_dir_all(entry.path())
                .or_else(|_| std::fs::remove_file(entry.path()))
                .ok();
        }
    }
    std::fs::remove_dir_all(target().join("corpus")).ok();
    let first = proptastic(&project, &["run", "--format=concise"], &[]);
    assert!(
        answered(&first, 0).contains("registered 2 properties"),
        "{}",
        text(&first.stdout)
    );
    rounds_miss_it(&project);
    let id = the_search_finds_it(&project);
    let saved = saved_id(&files(), "magic::header a_header_never_breaks_the_reader");
    assert_eq!(saved.as_deref(), Some(id.as_str()));
    let kept = std::fs::read_dir(project.join(".proptastic/fuzz")).unwrap();
    assert_eq!(kept.count(), 2, "each search keeps what it reached");
    // The binary beside the tests linked once it was handed the probes.
    let binary = target().join("target/proptastic/fuzz/debug/magic");
    assert!(binary.is_file(), "{binary:?}");

    let only = "--only=a_header_never_breaks_the_reader";
    let before = proptastic(&project, &["fuzz", "--for=2m", only], &[]);
    answered(&before, 3);
    assert!(
        text(&before.stderr).contains(
            "proptastic: a_header_never_breaks_the_reader failed before its search began, on a \
             pinned example or its saved counterexample: "
        ),
        "{}",
        text(&before.stderr)
    );
}

/// With a wrapper of the person's own, fuzz runs rounds of the plain binaries, and they miss.
fn rounds_miss_it(project: &Path) {
    let wrapper = their_wrapper().display().to_string();
    // A target directory of their own, as cargo builds everything again for another wrapper.
    let built = target().join("theirs").display().to_string();
    let theirs = [
        ("RUSTC_WORKSPACE_WRAPPER", wrapper.as_str()),
        ("CARGO_TARGET_DIR", built.as_str()),
    ];
    let rounds = proptastic(project, &["fuzz", "--for=6s", "--tries=50000"], &theirs);
    let said = answered(&rounds, 0);
    assert!(
        last_line(&said).ends_with(" tries · nothing found"),
        "{said}"
    );
    assert!(
        text(&rounds.stderr).starts_with(&format!(
            "fuzz: rounds of the test binaries, not coverage-guided: RUSTC_WORKSPACE_WRAPPER is \
             set, to {wrapper}, and the coverage counters need proptastic's own\n"
        )),
        "{}",
        text(&rounds.stderr)
    );
}

/// The search guided by the counters finds the bug, shrinks it and says so: the counterexample's
/// id.
fn the_search_finds_it(project: &Path) -> String {
    let guided = proptastic(project, &["fuzz", "--for=2m", "--workers=2"], &[]);
    let said = answered(&guided, 1);
    let found = regex::Regex::new(
        r"^searched [0-9.]+s · [0-9.,]+K? tries · [0-9,]+ of [0-9,]+ branches in magic · found (?<id>c[0-9a-f]{8})$",
    )
    .unwrap();
    let caught = found
        .captures(last_line(&said))
        .unwrap_or_else(|| panic!("{said}"));
    // A `Vec<u8>` shows as a byte string in hex (decision 93).
    assert!(
        said.contains(r#"shrunk counterexample: b"\xca\xfe\xba\xbe\x00".to_vec()"#),
        "{said}"
    );
    assert!(said.contains(" tries of a search (seed 0x"), "{said}");
    let stderr = text(&guided.stderr);
    assert!(
        stderr.contains(
            "\nfuzz: coverage-guided, counting branches in magic: 2 workers, each a test binary \
             built with coverage counters\n"
        ),
        "{stderr}"
    );
    caught["id"].to_string()
}

/// The id of the counterexample saved for `property` in proptastic's directory `files`.
fn saved_id(files: &Path, property: &str) -> Option<String> {
    let event = proptastic_files::events::read(files, property).ok()??;
    match event {
        proptastic_files::events::Event::Failed(failed) => failed.id,
        _ => None,
    }
}
