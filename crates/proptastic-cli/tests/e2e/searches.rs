//! The fuzzing page's Rust figures, from real searches of its header reader: `docs/src/header.rs`
//! in a crate of its own, `tests/fixtures/codec`, so a search counts the reader's branches alone.
//! Ten searches of random tries, a million each, and ten guided searches, from the seeds 0x1 to
//! 0xa, each property writing what it was given to a trace (`tests/fixtures/codec-trace`, a crate
//! apart, so no search counts it), from which the figures are read: when each search first got
//! a byte further into the header, and which inputs the first guided search kept. Five guided
//! searches each, of 50,000 tries, of the reader comparing signed bytes and of the one comparing
//! one `u32`. And `proptastic fuzz` itself, once finding the bug and once finding nothing, each
//! from the seed 0x5eed, one worker and a count of tries, in a copy of its own.
//!
//! The figures are `docs/output/fuzzing-searches/`, which the docs crate exports with its other
//! captures. Ten million random tries take minutes, so this runs only when asked: `just
//! docs-searches` writes them again, and without `PROPTASTIC_DOCS_WRITE` it fails while the
//! searches from fixed seeds do other than the figures say. `fuzz`'s two captures are held to all
//! but how long they took, on the build they were taken from: a commit of the library moves the
//! branches a search reaches, and so its counts, and they're taken again.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// The bytes every file starts with, as the reader has them.
const MAGIC: [u8; 4] = [0xCA, 0xFE, 0xBA, 0xBE];

/// How far into the header an input can get, as the page's chart names the steps.
const STEPS: [&str; 6] = [
    "no magic byte",
    "CA",
    "CA FE",
    "CA FE BA",
    "CA FE BA BE",
    "0 blocks",
];

/// The property the page searches: the magic checked in a loop.
const PROPERTY: &str = "any_bytes_read_as_a_header_or_none";

/// The same reader with the magic compared as one `u32`, which no search finds.
const WHOLE: &str = "any_bytes_size_a_block_whole_or_none";

/// The reader with the magic compared as signed bytes, which a search climbs as it does the loop.
const SIGNED: &str = "any_bytes_size_a_block_signed_or_none";

/// Tries in each search of the signed and the whole reader, as the Java edition's page has.
const SHORTER: u64 = 50_000;

/// Random tries in each random search.
const RANDOM_TRIES: u64 = 1_000_000;

/// Where everything here is built and run, kept between runs, so the library builds once.
fn target() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("searches")
}

/// The docs crate's captures of these searches.
fn captures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/output/fuzzing-searches")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Whether a variable is the outer build's alone, as `tests/e2e/armed.rs` leaves them out.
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

fn clean(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars() {
        if outer_build_only(&name) {
            command.env_remove(name);
        }
    }
    command
}

/// The fixture copied afresh into `name`, with the page's reader as its library, and its tracer
/// beside it.
fn project(name: &str) -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let to = target().join(name);
    std::fs::remove_dir_all(&to).ok();
    for file in ["Cargo.lock", "tests/header.rs"] {
        std::fs::create_dir_all(to.join(file).parent().unwrap()).unwrap();
        std::fs::copy(fixtures.join("codec").join(file), to.join(file)).unwrap();
    }
    let reader = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/src/header.rs");
    std::fs::create_dir_all(to.join("src")).unwrap();
    std::fs::copy(reader, to.join("src/lib.rs")).unwrap();
    let tracer = target().join("codec-trace");
    std::fs::create_dir_all(tracer.join("src")).unwrap();
    for file in ["Cargo.toml", "src/lib.rs"] {
        std::fs::copy(fixtures.join("codec-trace").join(file), tracer.join(file)).unwrap();
    }
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../proptastic");
    let library = std::fs::canonicalize(library).unwrap();
    let manifest = std::fs::read_to_string(fixtures.join("codec/Cargo.toml")).unwrap();
    let manifest = manifest.replace("../../../../proptastic", &library.display().to_string());
    std::fs::write(to.join("Cargo.toml"), manifest).unwrap();
    to
}

/// The fixture's test binary, built plainly or, `guided`, as `fuzz` builds it.
fn binary(project: &Path, guided: bool) -> PathBuf {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo
        .args([
            "test",
            "--no-run",
            "--test",
            "header",
            "--message-format=json",
        ])
        .current_dir(project);
    clean(&mut cargo).env("CARGO_NET_OFFLINE", "true");
    if guided {
        cargo
            .env("CARGO_TARGET_DIR", target().join("target/proptastic/fuzz"))
            .env("RUSTC_WORKSPACE_WRAPPER", env!("CARGO_BIN_EXE_proptastic"))
            .env("PROPTASTIC_FUZZ_WRAPPING", "");
    } else {
        cargo.env("CARGO_TARGET_DIR", target().join("target/plain"));
    }
    let built = cargo.output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    text(&built.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|said| said["target"]["name"] == "header")
        .find_map(|said| said["executable"].as_str().map(PathBuf::from))
        .unwrap()
}

/// How far `input`, as hex, got into the header: the magic bytes it matched, and a fifth step
/// for a count of 0 after all four.
fn depth(input: &str) -> usize {
    let bytes: Vec<u8> = (0..input.len() / 2)
        .map(|at| u8::from_str_radix(&input[at * 2..at * 2 + 2], 16).unwrap())
        .collect();
    let matched = bytes
        .iter()
        .zip(MAGIC)
        .take_while(|(byte, magic)| **byte == *magic)
        .count();
    if matched == 4 && bytes.get(4) == Some(&0) {
        5
    } else {
        matched
    }
}

/// The try each step was first reached at, 0 for a step never reached, from a trace's first
/// `tries` lines.
fn firsts(trace: &[&str], tries: usize) -> Vec<usize> {
    let mut first = vec![0; 5];
    for (at, input) in trace.iter().take(tries).enumerate() {
        for step in 1..=depth(input) {
            if first[step - 1] == 0 {
                first[step - 1] = at + 1;
            }
        }
    }
    first
}

/// The bytes the choices of `bytes().of_size(6..=12)` draw, as hex: six bytes, then a byte for
/// each `1` before it, until a `0` or twelve; choices that run out are read as 0.
fn drawn(choices: &str) -> String {
    let values: Vec<u64> = choices
        .split_whitespace()
        .map(|choice| choice.split('/').next().unwrap().parse().unwrap())
        .collect();
    let at = |index: usize| values.get(index + 1).copied().unwrap_or(0);
    let mut bytes: Vec<u64> = (0..6).map(at).collect();
    let mut next = 6;
    while bytes.len() < 12 && at(next) == 1 {
        bytes.push(at(next + 1));
        next += 2;
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes a shrunk counterexample such as `b"\\xca\\xfe".to_vec()` spells, as hex.
fn escaped(counterexample: &str) -> String {
    counterexample
        .split("\\x")
        .skip(1)
        .map(|part| part[..2].to_string())
        .collect()
}

/// `hex` as the page shows bytes: `CA FE BA BE 00 00`.
fn spaced(hex: &str) -> String {
    (0..hex.len() / 2)
        .map(|at| hex[at * 2..at * 2 + 2].to_uppercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Searches of one property in one binary: random tries, or `guided`, at most `most` tries each.
#[derive(Clone, Copy)]
struct Searching<'a> {
    binary: &'a Path,
    project: &'a Path,
    guided: bool,
    property: &'a str,
    most: u64,
}

/// The inputs a guided search kept under `dir`, as hex, in the order it kept them: the try each
/// was first tried at, in `trace`.
fn kept(dir: &Path, trace: &[&str]) -> Vec<String> {
    let mut kept: Vec<(usize, String)> = Vec::new();
    let root = dir.join(".proptastic/fuzz");
    for property in std::fs::read_dir(&root).into_iter().flatten() {
        for file in std::fs::read_dir(property.unwrap().path()).unwrap() {
            let file = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let choices = file.lines().find_map(|line| line.strip_prefix("choices="));
            let hex = drawn(choices.unwrap());
            let at = trace.iter().position(|input| *input == hex).unwrap() + 1;
            kept.push((at, hex));
        }
    }
    kept.sort();
    kept.into_iter().map(|(_, hex)| hex).collect()
}

/// What a guided search said it did: whether it found the bug, and in how many tries.
fn ended(said: &str, stderr: &str) -> (bool, usize) {
    let ended = said
        .lines()
        .find(|line| line.starts_with("FOUND\t") || line.starts_with("SEARCHED\t"))
        .unwrap_or_else(|| panic!("{said}\n{stderr}"));
    let fields: Vec<&str> = ended.split('\t').collect();
    let found = fields[0] == "FOUND";
    (found, fields[if found { 2 } else { 1 }].parse().unwrap())
}

impl Searching<'_> {
    /// The search from `seed`, run in `dir`, its trace there too.
    fn command(self, seed: u64, dir: &Path) -> Command {
        let Self {
            binary,
            project,
            guided,
            property,
            most,
        } = self;
        let mut command = Command::new(binary);
        command.args([property, "--exact", "--nocapture"]);
        clean(&mut command)
            .current_dir(dir)
            .env("PROPTASTIC_TRIES", most.to_string())
            .env("PROPTASTIC_BUDGET", "1h")
            .env("PROPTASTIC_DIR", dir.join("files"))
            .env("PROPTASTIC_CORPUS", "off")
            .env("PROPTASTIC_REPLAY", "false")
            .env("CODEC_TRACE", dir.join("trace.txt"))
            .stdin(std::process::Stdio::null());
        if guided {
            command
                .env("PROPTASTIC_FUZZ", format!("codec::header {property}"))
                .env("PROPTASTIC_FUZZ_SEED", format!("{seed:#x}"))
                .env("CARGO_MANIFEST_DIR", project)
                .env("CARGO_PKG_NAME", "codec")
                .env("NEXTEST_BINARY_ID", "codec::header");
        } else {
            command.env("PROPTASTIC_SEED", format!("{seed:#x}"));
        }
        command
    }

    /// One search from `seed`, in a directory of its own.
    fn search(self, seed: u64) -> Value {
        let Self {
            guided,
            property,
            most,
            ..
        } = self;
        let kind = if guided { "guided" } else { "random" };
        let dir = target().join(format!("runs/{kind}-{property}-{seed:x}"));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let output = self.command(seed, &dir).output().unwrap();
        let said = text(&output.stdout);
        let (found, tries) = if guided {
            ended(&said, &text(&output.stderr))
        } else {
            assert!(output.status.success(), "{said}");
            (false, usize::try_from(most).unwrap())
        };
        let trace = std::fs::read_to_string(dir.join("trace.txt")).unwrap();
        let trace: Vec<&str> = trace.lines().collect();
        assert!(
            trace.len() >= tries,
            "{} lines for {tries} tries",
            trace.len()
        );
        let kept = if guided {
            kept(&dir, &trace)
        } else {
            Vec::new()
        };
        let failure = text(&output.stderr);
        let counterexample = said
            .lines()
            .chain(failure.lines())
            .find_map(|line| line.trim().strip_prefix("shrunk counterexample: "))
            .unwrap_or_default();
        json!({
            "seed": seed,
            "found": found,
            "tries": tries,
            "first": firsts(&trace, tries),
            "kept": kept.iter().map(|hex| json!({ "hex": spaced(hex), "step": depth(hex) })).collect::<Vec<_>>(),
            "counterexample": counterexample,
            "hex": spaced(&escaped(counterexample)),
        })
    }

    /// The searches from the seeds 0x1 to `seeds`, two at a time, as the Mac is shared.
    fn searches(self, seeds: u64) -> Vec<Value> {
        let mut each = Vec::new();
        for pair in (1..=seeds).collect::<Vec<_>>().chunks(2) {
            std::thread::scope(|scope| {
                let running: Vec<_> = pair
                    .iter()
                    .map(|seed| scope.spawn(move || self.search(*seed)))
                    .collect();
                each.extend(running.into_iter().map(|one| one.join().unwrap()));
            });
        }
        each
    }
}

/// What `proptastic fuzz` says on stdout in the project, built in the project's own target
/// directory, with the project's path left out, as a reader's would be theirs.
fn fuzz(project: &Path, args: &[&str]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.arg("fuzz").args(args).current_dir(project);
    let output: Output = clean(&mut command)
        .env("PROPTASTIC_PROGRESS", "none")
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    let said = text(&output.stdout);
    let here = format!("{}/", project.display());
    (output.status.code(), said.replace(&here, ""))
}

/// `said` with how long it searched left out, which no search holds still.
fn untimed(said: &str) -> String {
    regex::Regex::new(r"searched [0-9.]+[smh][0-9ms]*")
        .unwrap()
        .replace_all(said, "searched _")
        .into_owned()
}

/// The capture `name` is `now`, but for how long it searched; with `PROPTASTIC_DOCS_WRITE=1`,
/// written so.
fn holds_untimed(name: &str, now: &str) {
    let path = captures().join(format!("{name}.txt"));
    if std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some() {
        holds(name, now);
        return;
    }
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        untimed(&was),
        untimed(now),
        "{name} isn't what fuzz does now: just docs-searches"
    );
}

/// The capture `name` is `now`; with `PROPTASTIC_DOCS_WRITE=1`, written so.
fn holds(name: &str, now: &str) {
    let path = captures().join(format!("{name}.txt"));
    if std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some() {
        std::fs::create_dir_all(captures()).unwrap();
        std::fs::write(&path, now).unwrap();
        return;
    }
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        was, now,
        "{name} isn't what the searches do now: just docs-searches"
    );
}

/// Five guided searches of `property`, of 50,000 tries each, from the seeds 0x1 to 0x5.
fn briefly(project: &Path, binary: &Path, property: &str) -> Vec<Value> {
    Searching {
        binary,
        project,
        guided: true,
        property,
        most: SHORTER,
    }
    .searches(5)
    .iter()
    .map(|search| json!({ "seed": search["seed"], "found": search["found"], "tries": search["tries"] }))
    .collect()
}

#[test]
#[ignore = "ten million random tries take minutes: just docs-searches"]
fn the_fuzzing_pages_searches() {
    let project = project("codec");
    let plain = binary(&project, false);
    let guided = binary(&project, true);
    let searching = |binary, guided| Searching {
        binary,
        project: &project,
        guided,
        property: PROPERTY,
        most: RANDOM_TRIES,
    };
    let random = searching(&plain, false).searches(10);
    let found = searching(&guided, true).searches(10);
    assert!(random.iter().all(|search| search["found"] == false));
    assert!(
        found.iter().all(|search| search["found"] == true),
        "{found:?}"
    );
    let signed = briefly(&project, &guided, SIGNED);
    let whole = briefly(&project, &guided, WHOLE);
    assert!(
        signed.iter().all(|search| search["found"] == true),
        "{signed:?}"
    );
    assert!(
        whole.iter().all(|search| search["found"] == false),
        "{whole:?}"
    );
    let figures = json!({
        "steps": STEPS,
        "random": { "tries": RANDOM_TRIES, "searches": random.len(), "each": random },
        "guided": { "searches": found.len(), "each": found },
        "signed": { "tries": SHORTER, "searches": signed.len(), "each": signed },
        "whole": { "tries": SHORTER, "searches": whole.len(), "each": whole },
    });
    holds(
        "searches",
        &format!("{}\n", serde_json::to_string_pretty(&figures).unwrap()),
    );
}

/// `proptastic fuzz` on the project: finding the bug, and finding nothing in the whole reader,
/// each from the seed 0x5eed, with one worker and a count of tries, so it searches the same way
/// each time on one build.
#[test]
#[ignore = "builds the page's reader twice, with counters and without: just docs-searches"]
fn the_command_line() {
    let project = project("codec-fuzz");
    let project = project.as_path();
    // `fuzz` registers what a run has, then searches.
    let mut run = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    run.arg("run").current_dir(project);
    let ran = clean(&mut run)
        .env("PROPTASTIC_PROGRESS", "none")
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert!(ran.status.success(), "{}", text(&ran.stdout));
    let seeded = ["--seed=0x5eed", "--workers=1"];
    let only = format!("--only={PROPERTY}");
    let (exit, said) = fuzz(project, &[&seeded[..], &["--tries=100000", &only]].concat());
    assert_eq!(exit, Some(1), "{said}");
    // A search that finds its counterexample says how many branches it reached, however soon.
    let shape =
        regex::Regex::new(r"(?m)^searched [0-9.]+s · [0-9,]+ tries · [0-9,]+ of [0-9,]+ branches in codec · seed 0x5eed · found c[0-9a-f]{8}$").unwrap();
    assert!(shape.is_match(&said), "{said}");
    holds_untimed("found", &said);
    let only = format!("--only={WHOLE}");
    let (exit, said) = fuzz(project, &[&seeded[..], &["--tries=20000", &only]].concat());
    assert_eq!(exit, Some(0), "{said}");
    let shape = regex::Regex::new(r"(?m)^searched [0-9.]+s · [0-9.,]+K? tries · [0-9,]+ of [0-9,]+ branches in codec · seed 0x5eed · nothing found$").unwrap();
    assert!(shape.is_match(&said), "{said}");
    holds_untimed("nothing", &said);
}
