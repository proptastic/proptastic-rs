//! The fuzzing page's Swift figures, from real searches of its header reader in Swift:
//! `tests/fixtures/swift-codec`, a package whose `Codec` module is the reader, a copy of
//! proptastic-swift's `docs/Sources/Header/Header.swift`, which the page shows, and whose
//! properties write what they were given to a trace through `CodecTrace`, a module apart, so no
//! search counts it. As `searches.rs` does for Rust: ten searches of random tries, a million each,
//! and ten guided searches, from the seeds 0x1 to 0xa, of the reader that checks the magic in a
//! loop, read from the traces: when each search first got a byte further into the header, and
//! which inputs the first guided search kept. Five guided searches each, of 50,000 tries, of the
//! reader comparing signed bytes and of the one comparing one `UInt32`. And `proptastic fuzz`
//! itself, finding the bug, and finding nothing in the whole reader, each from the seed 0x5eed,
//! one worker and a count of tries.
//!
//! A guided search runs as `fuzz` runs it: the package's test binary built with coverage counters
//! as `fuzz` builds it ([`swiftpm::COVERAGE_FLAGS`]), started for one test, with the property's
//! id in `PROPTASTIC_FUZZ` and the modules `fuzz` covers by default, `CodecTests,Codec`.
//!
//! Swift traps on a division by zero, which ends the test process: so a guided search of a reader
//! that divides ends with the process trapped on the input that reached the bug, and says no
//! `FOUND`. Each such search is held to the try it trapped at, the last its trace has, and to that
//! input being the bug's. A trapped search writes nothing to the fuzz-only area, so what the first
//! one kept is read from the same search run again, from the same seed, one try short of the trap,
//! where it ends as a search does and writes what it kept. `proptastic fuzz` reports such a crash
//! as its find (S18), replaying the try in child processes, and that find is a capture too.
//!
//! The figures are `docs/output/fuzzing-searches-swift/`, which the docs crate exports with its
//! other captures. They need Linux, where a Swift package's test target builds to a program fuzz
//! starts (on macOS fuzz runs rounds of `swift test`), and a `swift` of 6.2 or later, and take
//! minutes, so this runs only when asked: `just docs-searches-swift` writes them again, and
//! without `PROPTASTIC_DOCS_WRITE` it fails while the searches from fixed seeds do other than the
//! figures say. They're held on the toolchain they were taken with, as its compiler places the
//! branches a search counts.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use proptastic_hosts::swiftpm;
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

/// The suite the properties are in, as an id begins.
const SUITE: &str = "CodecTests.HeaderTests";

/// The property the page searches: the magic checked in a loop.
const PROPERTY: &str = "anyBytesReadAsAHeaderOrNone()";

/// The same reader with the magic compared as one `UInt32`, which no search finds.
const WHOLE: &str = "anyBytesSizeABlockWholeOrNone()";

/// The reader with the magic compared as signed bytes, which a search climbs as it does the loop.
const SIGNED: &str = "anyBytesSizeABlockSignedOrNone()";

/// The modules a search of the package covers, as `fuzz` covers them unless told.
const COVER: &str = "CodecTests,Codec";

/// Tries in each search of the signed and the whole reader, as the other editions' pages have.
const SHORTER: u64 = 50_000;

/// Random tries in each random search.
const RANDOM_TRIES: u64 = 1_000_000;

/// Where everything here is built and run, kept between runs, so the library builds once.
fn target() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("swift-searches")
}

/// The docs crate's captures of these searches.
fn captures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/output/fuzzing-searches-swift")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `command` without this process's `PROPTASTIC_*` variables or colour settings.
fn clean(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars() {
        if name.starts_with("PROPTASTIC_") || ["NO_COLOR", "FORCE_COLOR", "CI"].contains(&&*name) {
            command.env_remove(name);
        }
    }
    command
}

/// The real `swift`, 6.2 or later, the oldest the library builds with, on the PATH.
fn require_swift() {
    let said = Command::new("swift").arg("--version").output();
    let version = said.ok().map(|said| text(&said.stdout)).unwrap_or_default();
    let found = version
        .split_once("Swift version ")
        .and_then(|(_, rest)| {
            let mut numbers = rest.split(['.', ' ', '-']).map(str::parse::<u32>);
            Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
        })
        .is_some_and(|release| release >= (6, 2));
    assert!(
        found,
        "there's no swift 6.2 or later on the PATH: {version}"
    );
}

/// `from`'s files copied into `to`, but its `.build` and `.proptastic`.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_name() == ".build" || entry.file_name() == ".proptastic" {
            continue;
        }
        if source.is_dir() {
            copied(&source, &target);
        } else {
            std::fs::copy(&source, &target).unwrap();
        }
    }
}

/// The fixture copied into `name`, over what an earlier run built there, without the files of a
/// run before, or sources the fixture no longer has.
fn project(name: &str) -> PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/swift-codec");
    let to = target().join(name);
    for sources in ["Sources", "Tests"] {
        std::fs::remove_dir_all(to.join(sources)).ok();
    }
    copied(&fixture, &to);
    std::fs::remove_dir_all(to.join(".build/proptastic")).ok();
    std::fs::remove_dir_all(to.join(".proptastic")).ok();
    std::fs::canonicalize(to).unwrap()
}

/// The package's test binary, built plainly or, `guided`, with coverage counters as `fuzz` builds
/// it.
fn binary(project: &Path, guided: bool) -> PathBuf {
    let mut args = vec!["build".to_string(), "--build-tests".to_string()];
    if guided {
        let scratch = project.join(swiftpm::COVERAGE).display().to_string();
        args.extend(["--scratch-path".to_string(), scratch]);
        args.extend(
            swiftpm::COVERAGE_FLAGS
                .iter()
                .map(|flag| (*flag).to_string()),
        );
    }
    let swift = |more: &[&str]| {
        let mut swift = Command::new("swift");
        swift.args(&args).args(more).current_dir(project);
        if guided {
            swift.env(swiftpm::INSTRUMENTED, "1");
        }
        clean(&mut swift).output().unwrap()
    };
    let built = swift(&[]);
    assert!(built.status.success(), "{}", text(&built.stdout));
    let bin = swift(&["--show-bin-path"]);
    assert!(bin.status.success(), "{}", text(&bin.stderr));
    Path::new(text(&bin.stdout).trim()).join("codecPackageTests.xctest")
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

/// The bytes the choices of `bytes().ofSize(6...12)` draw, as hex: six bytes, then a byte for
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

/// `hex` as the page shows bytes: `CA FE BA BE 00 00`.
fn spaced(hex: &str) -> String {
    (0..hex.len() / 2)
        .map(|at| hex[at * 2..at * 2 + 2].to_uppercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The inputs a guided search kept in `project`'s fuzz-only area, as hex, in the order it kept
/// them: the try each was first tried at, in `trace`.
fn kept(project: &Path, trace: &[&str]) -> Vec<String> {
    let mut kept: Vec<(usize, String)> = Vec::new();
    let root = project.join(".proptastic/fuzz");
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

/// How a search ended: `searched` to its end, `found` with a counterexample, or `trapped`, its
/// process ended by a signal, as a Swift trap ends it; and the tries it says it took, where it
/// says.
fn ended(output: &Output) -> (&'static str, Option<usize>) {
    let said = text(&output.stdout);
    let answer = said
        .lines()
        .find(|line| line.starts_with("FOUND\t") || line.starts_with("SEARCHED\t"));
    match answer {
        Some(line) => {
            let fields: Vec<&str> = line.split('\t').collect();
            let found = fields[0] == "FOUND";
            let tries = fields[if found { 2 } else { 1 }].parse().unwrap();
            (if found { "found" } else { "searched" }, Some(tries))
        }
        None => {
            let signal = output.status.signal();
            assert!(
                signal.is_some(),
                "{:?}, no answer:\n{said}\n{}",
                output.status,
                text(&output.stderr)
            );
            ("trapped", None)
        }
    }
}

/// Searches of one property in one binary: random tries, or `guided`, at most `most` tries each.
#[derive(Clone, Copy)]
struct Searching<'a> {
    binary: &'a Path,
    guided: bool,
    property: &'a str,
    most: u64,
}

impl Searching<'_> {
    /// The search from `seed`, run in `dir`, its trace there too.
    fn command(self, seed: u64, dir: &Path) -> Command {
        let Self {
            binary,
            guided,
            property,
            most,
        } = self;
        let id = format!("{SUITE}/{property}");
        let mut command = Command::new(binary);
        command.args(swiftpm::alone(&id));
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
                .env("PROPTASTIC_FUZZ", &id)
                .env("PROPTASTIC_FUZZ_SEED", format!("{seed:#x}"))
                .env("PROPTASTIC_FUZZ_COVER", COVER);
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
        let name = property.trim_end_matches("()");
        let dir = target().join(format!("runs/{kind}-{name}-{seed:x}"));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let output = self.command(seed, &dir).output().unwrap();
        let trace = std::fs::read_to_string(dir.join("trace.txt")).unwrap_or_default();
        let trace: Vec<&str> = trace.lines().collect();
        let (end, said) = if guided {
            ended(&output)
        } else {
            assert!(output.status.success(), "{}", text(&output.stdout));
            ("searched", Some(usize::try_from(most).unwrap()))
        };
        let tries = said.unwrap_or(trace.len());
        assert!(
            trace.len() >= tries,
            "{} lines for {tries} tries",
            trace.len()
        );
        let mut trapped = String::new();
        if end == "trapped" {
            let last = trace.last().unwrap();
            assert_eq!(depth(last), 5, "trapped on {last}, which isn't the bug's");
            trapped = spaced(last);
        }
        let first = firsts(&trace, tries);
        json!({
            "seed": seed,
            "found": end == "found",
            "reached": first[4] > 0,
            "ended": end,
            "tries": tries,
            "first": first,
            "hex": trapped,
        })
    }

    /// The inputs the guided search from `seed` kept before it trapped at try `trapped`, in the
    /// order it kept them, as the page shows them: the same search run again, alone, one try
    /// short, so it ends as a search does and writes what it kept to `project`'s fuzz-only area,
    /// which is emptied before and after.
    fn kept_before(self, project: &Path, seed: u64, trapped: usize) -> Vec<Value> {
        let area = project.join(".proptastic/fuzz");
        std::fs::remove_dir_all(&area).ok();
        let short = Self {
            most: u64::try_from(trapped - 1).unwrap(),
            ..self
        };
        let dir = target().join(format!("runs/kept-{seed:x}"));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let output = short.command(seed, &dir).output().unwrap();
        assert_eq!(ended(&output), ("searched", Some(trapped - 1)));
        let again = std::fs::read_to_string(dir.join("trace.txt")).unwrap();
        let first = std::fs::read_to_string(target().join(format!(
            "runs/guided-{}-{seed:x}/trace.txt",
            self.property.trim_end_matches("()")
        )))
        .unwrap();
        let again: Vec<&str> = again.lines().collect();
        let first: Vec<&str> = first.lines().collect();
        assert_eq!(
            again,
            first[..trapped - 1],
            "the search ran otherwise one try short"
        );
        let kept = kept(project, &again);
        std::fs::remove_dir_all(&area).ok();
        kept.iter()
            .map(|hex| json!({ "hex": spaced(hex), "step": depth(hex) }))
            .collect()
    }

    /// The searches from the seeds 0x1 to `seeds`, two at a time.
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
        "{name} isn't what the searches do now: just docs-searches-swift"
    );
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
    if std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some() {
        holds(name, now);
        return;
    }
    let was = std::fs::read_to_string(captures().join(format!("{name}.txt"))).unwrap_or_default();
    assert_eq!(
        untimed(&was),
        untimed(now),
        "{name} isn't what fuzz does now: just docs-searches-swift"
    );
}

/// Five guided searches of `property`, of 50,000 tries each, from the seeds 0x1 to 0x5.
fn briefly(binary: &Path, property: &str) -> Vec<Value> {
    Searching {
        binary,
        guided: true,
        property,
        most: SHORTER,
    }
    .searches(5)
    .iter()
    .map(|search| {
        json!({
            "seed": search["seed"],
            "found": search["found"],
            "reached": search["reached"],
            "ended": search["ended"],
            "tries": search["tries"],
        })
    })
    .collect()
}

#[test]
#[ignore = "ten million random tries of a Swift package, on Linux: just docs-searches-swift"]
fn the_fuzzing_pages_swift_searches() {
    require_swift();
    let project = project("codec");
    let plain = binary(&project, false);
    let guided = binary(&project, true);
    let searching = |binary, guided| Searching {
        binary,
        guided,
        property: PROPERTY,
        most: RANDOM_TRIES,
    };
    let random = searching(&plain, false).searches(10);
    let mut climbed = searching(&guided, true).searches(10);
    let trapped = usize::try_from(climbed[0]["tries"].as_u64().unwrap()).unwrap();
    climbed[0]["kept"] = searching(&guided, true)
        .kept_before(&project, 1, trapped)
        .into();
    assert!(random.iter().all(|search| search["reached"] == false));
    assert!(
        climbed.iter().all(|search| search["reached"] == true),
        "{climbed:?}"
    );
    let signed = briefly(&guided, SIGNED);
    let whole = briefly(&guided, WHOLE);
    assert!(
        signed.iter().all(|search| search["reached"] == true),
        "{signed:?}"
    );
    assert!(
        whole.iter().all(|search| search["reached"] == false),
        "{whole:?}"
    );
    let figures = json!({
        "steps": STEPS,
        "random": { "tries": RANDOM_TRIES, "searches": random.len(), "each": random },
        "guided": { "searches": climbed.len(), "each": climbed },
        "signed": { "tries": SHORTER, "searches": signed.len(), "each": signed },
        "whole": { "tries": SHORTER, "searches": whole.len(), "each": whole },
    });
    holds(
        "searches",
        &format!("{}\n", serde_json::to_string_pretty(&figures).unwrap()),
    );
}

/// What `proptastic` with `args` did in `project`, saying no progress.
fn proptastic(project: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(project);
    clean(&mut command)
        .env("PROPTASTIC_PROGRESS", "none")
        .output()
        .unwrap()
}

/// `proptastic fuzz` on the package, finding nothing in the whole reader, from the seed 0x5eed,
/// with one worker and a count of tries, so it searches the same way each time on one toolchain.
#[test]
#[ignore = "builds a Swift package twice, with counters and without, on Linux: just docs-searches-swift"]
fn the_command_line_on_a_swift_package() {
    require_swift();
    let project = project("codec-fuzz");
    let proptastic = |args: &[&str]| proptastic(&project, args);
    // `fuzz` registers what a run has, then searches.
    let ran = proptastic(&["run"]);
    assert!(ran.status.success(), "{}", text(&ran.stdout));
    let only = format!("--only={WHOLE}");
    let args = [
        "fuzz",
        "--seed=0x5eed",
        "--workers=1",
        "--tries=20000",
        &only,
    ];
    let searched = proptastic(&args);
    let said = text(&searched.stdout);
    assert_eq!(
        searched.status.code(),
        Some(0),
        "{said}{}",
        text(&searched.stderr)
    );
    assert!(
        text(&searched.stderr)
            .contains("fuzz: coverage-guided, counting branches in CodecTests, Codec"),
        "{}",
        text(&searched.stderr)
    );
    let shape = regex::Regex::new(r"(?m)^searched [0-9.]+s · [0-9.,]+K? tries · [0-9,]+ of [0-9,]+ branches in CodecTests, Codec · seed 0x5eed · nothing found$").unwrap();
    assert!(shape.is_match(&said), "{said}");
    holds_untimed("nothing", &said);
}

/// `proptastic fuzz` on the package, finding the bug in the reader that checks the magic in a
/// loop, from the seed 0x5eed, with one worker and a count of tries: the try traps, ending the
/// test binary, and fuzz reports it as its find (S18), the library having replayed and shrunk it
/// in child processes.
#[test]
#[ignore = "builds a Swift package twice, with counters and without, on Linux: just docs-searches-swift"]
fn the_command_line_finds_a_swift_crash() {
    require_swift();
    let project = project("codec-find");
    // `fuzz` registers what a run has, then searches.
    let ran = proptastic(&project, &["run"]);
    assert!(ran.status.success(), "{}", text(&ran.stdout));
    let only = format!("--only={PROPERTY}");
    let args = [
        "fuzz",
        "--seed=0x5eed",
        "--workers=1",
        "--tries=100000",
        &only,
    ];
    let found = proptastic(&project, &args);
    let said = text(&found.stdout).replace(&format!("{}/", project.display()), "");
    assert_eq!(
        found.status.code(),
        Some(1),
        "{said}{}",
        text(&found.stderr)
    );
    let shape = regex::Regex::new(
        r"(?m)^searched [0-9.]+s · [0-9,]+ tries · (.* · )?seed 0x5eed · found c[0-9a-f]{8}$",
    )
    .unwrap();
    assert!(shape.is_match(&said), "{said}");
    assert!(
        said.contains("crashed its test binary with SIGILL on try "),
        "{said}"
    );
    holds_untimed("found", &said);
}
