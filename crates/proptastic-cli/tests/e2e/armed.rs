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
    let before = proptastic(&project, &["fuzz", "--for=30s", only], &[]);
    answered(&before, 3);
    assert!(
        text(&before.stderr).contains(
            "proptastic: a_header_never_breaks_the_reader failed before its search began, on a \
             pinned example, its saved counterexample or an input in its corpus: "
        ),
        "{}",
        text(&before.stderr)
    );
    a_nightly_goes_on_past_a_known_failure_until_its_fixed(&project, &id);
    the_same_seed_searches_the_same_way(&project);
}

/// Everything proptastic saved in the build folder deleted, but the build itself: what a fresh
/// machine has is the corpus and `.proptastic/fuzz`, which CI restores.
fn on_a_fresh_machine() {
    for entry in std::fs::read_dir(files()).into_iter().flatten().flatten() {
        if entry.file_name() != "fuzz" {
            std::fs::remove_dir_all(entry.path())
                .or_else(|_| std::fs::remove_file(entry.path()))
                .ok();
        }
    }
}

/// The names of the corpus's entries, every property's.
fn corpus_entries() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(target().join("corpus"))
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|property| std::fs::read_dir(property.path()).into_iter().flatten())
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "property.txt")
        .collect();
    names.sort();
    names
}

/// A nightly search of 5,000 tries, too few to find the bug afresh: its answer.
fn nightly(project: &Path, env: &[(&str, &str)]) -> Output {
    let args = ["fuzz", "--seed=0x1", "--tries=5000", "--workers=1"];
    proptastic(project, &args, env)
}

/// The loop CI plays, each night on a fresh machine: the find `id` is in the corpus, so `run` fails
/// on it, in a test binary cargo runs before another, and still registers every property; the
/// search says it's known and searches the rest; and once the bug is fixed, the property is
/// searched again with nothing deleted, its entry still there and passing.
fn a_nightly_goes_on_past_a_known_failure_until_its_fixed(project: &Path, id: &str) {
    let recorded = corpus_entries();
    assert_eq!(recorded.len(), 1, "the find is in the corpus");
    let later = "use proptastic::{for_all, integers};\n\n#[test]\nfn a_byte_is_itself() {\n    \
                 for_all(integers::<u8>()).check(|byte| assert_eq!(byte, byte));\n}\n";
    std::fs::write(project.join("tests/later.rs"), later).unwrap();
    on_a_fresh_machine();
    let run = proptastic(project, &["run", "--format=concise"], &[]);
    let said = answered(&run, 1);
    assert!(said.contains(id), "{said}");
    let manifest = std::fs::read_to_string(files().join("properties.json")).unwrap();
    for property in ["breaks_the_reader", "read_the_same_twice", "a_byte_is"] {
        assert!(manifest.contains(property), "{property}: {manifest}");
    }
    std::fs::remove_dir_all(files().join("counterexamples")).unwrap();
    let known = nightly(project, &[]);
    let said = answered(&known, 3);
    assert!(
        said.contains(
            " ! a_header_never_breaks_the_reader already fails, so fuzz didn't search it: attempt \
             to divide by zero. To see it: proptastic run --only='magic::header \
             a_header_never_breaks_the_reader'\n"
        ),
        "{said}"
    );
    assert!(
        last_line(&said).ends_with(" · nothing new found · 1 property already failing"),
        "{said}"
    );
    let report = std::fs::read_to_string(files().join("report/report.json")).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let tries = report["fuzz"]["tries"].as_u64().unwrap();
    assert!(tries > 10_000, "the other two were searched: {tries}");
    assert_eq!(report["fuzz"]["found"], serde_json::json!([]));
    assert_eq!(
        report["fuzz"]["alreadyFailing"],
        serde_json::json!(["magic::header a_header_never_breaks_the_reader"])
    );

    let library = project.join("src/lib.rs");
    let broken = std::fs::read_to_string(&library).unwrap();
    let fixed = broken.replace(
        "Some(1_000 / std::hint::black_box(count))",
        "1_000_u32.checked_div(std::hint::black_box(count))",
    );
    assert_ne!(fixed, broken);
    std::fs::write(&library, fixed).unwrap();
    let searched = answered(&nightly(project, &[]), 0);
    assert!(
        last_line(&searched).ends_with(" · nothing found"),
        "{searched}"
    );
    assert_eq!(corpus_entries(), recorded, "kept, and passing");

    std::fs::write(&library, broken).unwrap();
    std::fs::remove_file(project.join("tests/later.rs")).unwrap();
}

/// What a search from `seed`, of 200,000 tries or 30 seconds at most, one worker, says on stdout,
/// the time it took left out, on the build the test before it made, from nothing kept or saved
/// before it and the manifest as `manifest` has it. The search never reads the manifest, but the library parses
/// it before the search, and an allocation more or less moves where the search's memory falls:
/// code compiled into the test crate branches on an address's alignment, so the edges an input
/// reaches can move with it.
fn seeded_search(project: &Path, seed: &str, manifest: &str) -> String {
    let kept = ["fuzz", "properties.json", "properties.lock"];
    for entry in std::fs::read_dir(files()).into_iter().flatten().flatten() {
        if !kept.iter().any(|name| entry.file_name() == *name) {
            std::fs::remove_dir_all(entry.path())
                .or_else(|_| std::fs::remove_file(entry.path()))
                .ok();
        }
    }
    std::fs::remove_dir_all(target().join("corpus")).ok();
    std::fs::remove_dir_all(project.join(".proptastic")).ok();
    std::fs::write(files().join("properties.json"), manifest).unwrap();
    // A search finds the bug in about 2 seconds and 15,000 tries. The time bounds one that a change
    // to proptastic keeps from ever ending, so it fails here in half a minute, not at a mutation
    // run's limit for this test; it ends no search that finds it.
    let args = [
        "fuzz",
        seed,
        "--tries=200000",
        "--for=30s",
        "--workers=1",
        "--only=a_header_never_breaks_the_reader",
        "--report=none",
    ];
    let said = answered(&proptastic(project, &args, &[]), 1);
    regex::Regex::new(r"searched [0-9.]+[smh][0-9ms]*")
        .unwrap()
        .replace_all(&said, "searched _")
        .into_owned()
}

/// Searched twice from one seed, on one build, from the same files, it's the same search: the same
/// tries, the same counterexample, the same branches; another seed's is another.
fn the_same_seed_searches_the_same_way(project: &Path) {
    let manifest = std::fs::read_to_string(files().join("properties.json")).unwrap();
    let first = seeded_search(project, "--seed=0x5eed", &manifest);
    // Worker 0's first search's seed, as Java's SplittableRandom splits it.
    assert!(
        first.contains(" tries of a search (seed 0x1282c5cd2debcee8)"),
        "{first}"
    );
    assert!(
        first.contains(" · search again: proptastic fuzz --seed=0x5eed --tries=200000"),
        "{first}"
    );
    assert_eq!(seeded_search(project, "--seed=0x5eed", &manifest), first);
    let other = seeded_search(project, "--seed=0x5eee", &manifest);
    let searched = |said: &str| {
        let line = last_line(said).to_string();
        line.split(" · seed ")
            .next()
            .unwrap_or_default()
            .to_string()
    };
    assert_ne!(searched(&other), searched(&first), "{other}");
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
        regex::Regex::new(r" tries · seed 0x[0-9a-f]+ · nothing found$")
            .unwrap()
            .is_match(last_line(&said)),
        "{said}"
    );
    assert!(
        text(&rounds.stderr).starts_with(&format!(
            "fuzz: rounds of the test binaries, not coverage-guided: RUSTC_WORKSPACE_WRAPPER is \
             set, to {wrapper}, and the coverage counters need proptastic's own · seed 0x"
        )),
        "{}",
        text(&rounds.stderr)
    );
}

/// The search guided by the counters finds the bug, shrinks it and says so: the counterexample's
/// id.
fn the_search_finds_it(project: &Path) -> String {
    // It finds the bug in about 2 seconds and 15,000 tries: 30 seconds is a bound, not a budget the
    // search needs, and the tries end the other property's search, which goes on past the find.
    let args = [
        "fuzz",
        "--for=30s",
        "--tries=100000",
        "--workers=2",
        "--seed=0x5eed",
    ];
    let guided = proptastic(project, &args, &[]);
    let said = answered(&guided, 1);
    let found = regex::Regex::new(
        r"^searched [0-9.]+s · [0-9.,]+K? tries · [0-9,]+ of [0-9,]+ branches in magic · seed 0x[0-9a-f]+ · found (?<id>c[0-9a-f]{8})$",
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
             built with coverage counters · seed 0x"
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

/// What one search from a fixed seed did: whether it found the bug, in how many tries, and the
/// branches loaded it said it started with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Search {
    found: bool,
    tries: u64,
    loaded: u64,
}

/// The fuzzing page's reader, `tests/fixtures/cargo-reader`, built as fuzz builds it, with
/// proptastic as cargo's wrapper, in the same target directory as `cargo-magic`, so the library is
/// built once for both: its test binary. Each test copies it to a directory `of` its own, as they
/// run at once.
fn reader_binary(of: &str) -> (PathBuf, PathBuf) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo-reader");
    let to = target().join(format!("reader-{of}"));
    std::fs::remove_dir_all(&to).ok();
    for file in ["Cargo.lock", "src/lib.rs", "tests/header.rs"] {
        std::fs::create_dir_all(to.join(file).parent().unwrap()).unwrap();
        std::fs::copy(from.join(file), to.join(file)).unwrap();
    }
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../proptastic");
    let library = std::fs::canonicalize(library).unwrap();
    let manifest = std::fs::read_to_string(from.join("Cargo.toml")).unwrap();
    let manifest = manifest.replace("../../../../proptastic", &library.display().to_string());
    std::fs::write(to.join("Cargo.toml"), manifest).unwrap();
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo
        .args([
            "test",
            "--no-run",
            "--test",
            "header",
            "--message-format=json",
        ])
        .current_dir(&to);
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            cargo.env_remove(name);
        }
    }
    let built = cargo
        .env("CARGO_TARGET_DIR", target().join("target/proptastic/fuzz"))
        .env("RUSTC_WORKSPACE_WRAPPER", env!("CARGO_BIN_EXE_proptastic"))
        .env("PROPTASTIC_FUZZ_WRAPPING", "")
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let executable = text(&built.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|said| said["target"]["name"] == "header")
        .find_map(|said| said["executable"].as_str().map(PathBuf::from))
        .unwrap();
    (to, executable)
}

/// The search of `property` in `binary` from `seed`, at most `most` tries, armed as fuzz arms it,
/// in a directory of its own, so nothing a search before it kept or saved is where it starts.
fn searched(project: &Path, binary: &Path, property: &str, seed: u64, most: u64) -> Search {
    let dir = target().join(format!("searches/{property}-{seed:x}"));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    searched_in(
        project,
        binary,
        (property, seed, most),
        &dir,
        &dir.join("files"),
    )
}

/// The search of `property` in `binary` from `seed`, at most `most` tries, run in `dir`, with
/// `files` as proptastic's directory, however it's spelled.
fn searched_in(
    project: &Path,
    binary: &Path,
    (property, seed, most): (&str, u64, u64),
    dir: &Path,
    files: &Path,
) -> Search {
    let mut command = Command::new(binary);
    command.args([property, "--exact", "--nocapture"]);
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    let output = command
        .current_dir(dir)
        .env("PROPTASTIC_FUZZ", format!("reader::header {property}"))
        .env("PROPTASTIC_FUZZ_SEED", format!("{seed:#x}"))
        .env("PROPTASTIC_TRIES", most.to_string())
        .env("PROPTASTIC_BUDGET", "5m")
        .env("PROPTASTIC_DIR", files)
        .env("PROPTASTIC_CORPUS", "off")
        .env("CARGO_MANIFEST_DIR", project)
        .env("CARGO_PKG_NAME", "reader")
        .env("NEXTEST_BINARY_ID", "reader::header")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let said = text(&output.stdout);
    let ended = said
        .lines()
        .find(|line| line.starts_with("FOUND\t") || line.starts_with("SEARCHED\t"))
        .unwrap_or_else(|| panic!("{said}\n{}", text(&output.stderr)));
    let fields: Vec<&str> = ended.split('\t').collect();
    let found = fields[0] == "FOUND";
    let tries = fields[if found { 2 } else { 1 }].parse().unwrap();
    let started = said
        .lines()
        .find_map(|line| line.strip_prefix("STARTED\t"))
        .unwrap_or_else(|| panic!("{said}"));
    let loaded = started.rsplit('\t').next().unwrap().parse().unwrap();
    Search {
        found,
        tries,
        loaded,
    }
}

/// The searches of `property` from the seeds 0x1 on, `seeds` of them, each at once.
fn searches(project: &Path, binary: &Path, property: &str, seeds: u64, most: u64) -> Vec<Search> {
    std::thread::scope(|scope| {
        let running: Vec<_> = (1..=seeds)
            .map(|seed| scope.spawn(move || searched(project, binary, property, seed, most)))
            .collect();
        running
            .into_iter()
            .map(|each| each.join().unwrap())
            .collect()
    })
}

#[test]
fn a_search_climbs_the_readers_magic_bytes_in_as_few_tries_as_the_java_editions() {
    let (project, binary) = reader_binary("climbs");
    // The Java edition's searches of the same reader, on the fuzzing page: from the seeds 0x1 to
    // 0xa, 1,167 to 7,166 tries a loop over the magic bytes, and from 0x1 to 0x5, 2,346 to 8,080
    // signed. Each here is held to twice the most Java took: a search that stops seeing the
    // values the magic bytes are compared with takes tens or hundreds of thousands.
    let a_loop = searches(&project, &binary, "a_loop", 5, 1_000_000);
    eprintln!("a loop: {a_loop:?}");
    // The branches loaded are the reader's, with std's code compiled for its types: 689 on
    // Linux. proptastic's engine, compiled into the test crate for each property, and std's code
    // compiled for its types, which made 20,454, are left out (decision 165).
    assert!(
        a_loop.iter().all(|search| search.loaded < 1_000),
        "{a_loop:?}"
    );
    assert!(
        a_loop
            .iter()
            .all(|search| search.found && search.tries <= 14_332),
        "{a_loop:?}"
    );
    let signed = searches(&project, &binary, "signed", 5, 1_000_000);
    eprintln!("signed: {signed:?}");
    assert!(
        signed
            .iter()
            .all(|search| search.found && search.tries <= 16_160),
        "{signed:?}"
    );
}

/// Read as one u32, the magic is one comparison over four choices, which no one choice holds:
/// Java's five searches of 50,000 tries found it in none, and the page says so.
#[test]
fn a_search_never_finds_the_magic_read_as_one_number() {
    let (project, binary) = reader_binary("whole");
    let whole = searches(&project, &binary, "whole", 3, 50_000);
    assert!(whole.iter().all(|search| !search.found), "{whole:?}");
}

/// A seeded search of the reader from its seed alone, in a directory of its own, proptastic's
/// directory spelled `files` with `dots` more `/.` after it, and its manifest `manifest`, if any.
fn searched_where(binary: &Path, project: &Path, dots: usize, manifest: Option<&str>) -> Search {
    let dir = target().join(format!("where/{dots}-{}", manifest.map_or(0, str::len)));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("files")).unwrap();
    if let Some(manifest) = manifest {
        std::fs::write(dir.join("files/properties.json"), manifest).unwrap();
    }
    let files = format!("{}{}", dir.join("files").display(), "/.".repeat(dots));
    // From 0x5, which took 7,312 tries, 7,328 or 7,053 as memory fell, while every branch guided it.
    searched_in(
        project,
        binary,
        ("a_loop", 0x5, 1_000_000),
        &dir,
        Path::new(&files),
    )
}

/// Where the search's memory falls moves with the length of a path it was given, and with what
/// the library parses before the search: only the person's code guides it, so none of that moves
/// a search from a seed.
#[test]
fn a_search_is_the_same_wherever_its_memory_falls() {
    let (project, binary) = reader_binary("memory");
    let (project, binary) = (project.as_path(), binary.as_path());
    let first = searched_where(binary, project, 0, None);
    assert!(first.found, "{first:?}");
    for dots in 1..=15 {
        assert_eq!(searched_where(binary, project, dots, None), first, "{dots}");
    }
    let written = target().join("where/15-0/files/properties.json");
    let manifest = std::fs::read_to_string(written).unwrap();
    let budget = regex::Regex::new(r#""budget":(null|"[^"]*")"#).unwrap();
    assert!(budget.is_match(&manifest), "{manifest}");
    for said in ["null", r#""10s""#, r#""20s""#] {
        let edited = budget.replace_all(&manifest, format!(r#""budget":{said}"#));
        let again = searched_where(binary, project, 0, Some(&edited));
        assert_eq!(again, first, "{said}");
    }
    // A manifest of more properties, which moved this search when every branch guided it.
    for more in (2..24).step_by(2) {
        let again = searched_where(binary, project, 0, Some(&manifest_of(more)));
        assert_eq!(again, first, "{more} more properties");
    }
}

/// A manifest of `count` properties the reader doesn't have.
fn manifest_of(count: usize) -> String {
    let each: Vec<String> = (0..count)
        .map(|at| {
            format!(
                r#"{{"id":"reader::header p{at}","class":"reader::header","method":"p{at}","signature":"p{at}","key":"reader::header p{at}","domains":"x","seed":"0x1","seeded":"random","tries":100,"budget":null,"profile":"local","at":null}}"#
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"proptastic.manifest/v1\",\"edition\":\"rust\",\"properties\":[\n{}\n]}}\n",
        each.join(",\n")
    )
}
