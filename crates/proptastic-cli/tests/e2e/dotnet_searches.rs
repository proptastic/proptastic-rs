//! The fuzzing page's C# figures, from real searches of its header reader in C#:
//! `tests/fixtures/dotnet-codec`, a solution whose `Codec` project is the reader, as the Rust and
//! Swift editions' fixtures have it, and whose `Codec.Tests` properties write what they were given
//! to a trace, from the test project, which `proptastic-cover` never rewrites, so no search counts
//! it. As `swift_searches.rs` does for Swift: ten searches of random tries, a million each, and ten
//! guided searches, of at most a million tries, from the seeds 0x1 to 0xa, of the reader that
//! checks the magic in a loop, read from the traces: when each search first got a byte further
//! into the header, and which inputs the first guided search kept. Five guided searches each, of
//! 50,000 tries, of the reader comparing signed bytes and of the one comparing one `uint`. And
//! `proptastic fuzz` itself, finding the bug, and finding nothing in the whole reader, each from
//! the seed 0x5eed, one worker and a count of tries.
//!
//! A guided search runs as `fuzz` runs it: the test app built, its folder copied to the test
//! project's `bin/proptastic-cover` and rewritten there with probes by the library's
//! `proptastic-cover`, then started for one test with the property's id in `PROPTASTIC_FUZZ`. The
//! reader throws on a division by zero, which fails the property, so a guided search that reaches
//! the bug says `FOUND`, shrinks it, and writes what it kept, as a Rust search does.
//!
//! The library isn't on NuGet yet, so the solution references its source, proptastic-dotnet at
//! one commit ([`CSHARP`]'s), cloned beside the solution: a new commit moves the branches a search
//! counts, and the figures are taken again.
//!
//! The figures are `docs/output/fuzzing-searches-csharp/`, which the docs crate exports with its
//! other captures. They need the .NET SDK, 10 or later, and take minutes, so this runs only when
//! asked: `just docs-searches-csharp` writes them again, and without `PROPTASTIC_DOCS_WRITE` it
//! fails while the searches from fixed seeds do other than the figures say.
//!
//! The page's F# twin is `tests/fixtures/fsharp-codec`, the same reader in F#, returning an option
//! as the F# docs' reader does, on the F# library: `proptastic fuzz` finds its bug and finds
//! nothing in its whole reader as on the C# solution, into `docs/output/fuzzing-searches-fsharp/`.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use proptastic_hosts::dotnet;
use serde_json::{Value, json};

/// proptastic-dotnet, the C# and F# edition.
const LIBRARY: &str = "https://github.com/proptastic/proptastic-dotnet.git";

/// A solution of the reader, on proptastic-dotnet at one commit, cloned beside its copies.
struct Solution {
    /// Its fixture, in `tests/fixtures`.
    fixture: &'static str,
    /// The folder of the target its copies and the library are in.
    folder: &'static str,
    /// The commit of proptastic-dotnet it builds on: a new one moves the branches a search counts.
    commit: &'static str,
    /// The class its properties are in, as an id begins.
    class: &'static str,
    /// The property the page searches, the magic checked in a loop, and the whole reader's, as an
    /// id ends: an F# name's spaces are underscores there.
    properties: [&'static str; 2],
    /// Its captures, in `docs/output`, and the recipe that writes them again.
    captures: &'static str,
}

/// The C# solution.
const CSHARP: Solution = Solution {
    fixture: "dotnet-codec",
    folder: "dotnet-searches",
    commit: "3a326c80bef43f1b47ed96b80f72b47a36aaeb51",
    class: CLASS,
    properties: [PROPERTY, WHOLE],
    captures: "fuzzing-searches-csharp",
};

/// The F# solution: the F# library came after the C# solution's commit.
const FSHARP: Solution = Solution {
    fixture: "fsharp-codec",
    folder: "fsharp-searches",
    commit: "1ba017aaa7eb67526564224991d0b211bef710cf",
    class: CLASS,
    properties: [
        "any_bytes_read_as_a_header_or_none",
        "any_bytes_size_a_block_whole_or_none",
    ],
    captures: "fuzzing-searches-fsharp",
};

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

/// The class the properties are in, as an id begins.
const CLASS: &str = "Codec.Tests.HeaderTests";

/// The property the page searches: the magic checked in a loop.
const PROPERTY: &str = "AnyBytesReadAsAHeaderOrNone";

/// The same reader with the magic compared as one `uint`.
const WHOLE: &str = "AnyBytesSizeABlockWholeOrNone";

/// The reader with the magic compared as signed bytes.
const SIGNED: &str = "AnyBytesSizeABlockSignedOrNone";

/// The test project, in the solution's folder.
const TESTS: &str = "Codec.Tests";

/// Tries in each search of the signed and the whole reader, as the other editions' pages have.
const SHORTER: u64 = 50_000;

/// Random tries in each random search, and the most a guided search of the page's reader takes.
const RANDOM_TRIES: u64 = 1_000_000;

/// Where everything here is built and run, kept between runs, so the library builds once.
fn target() -> PathBuf {
    root(&CSHARP)
}

/// Where `solution` is built and run, kept between runs.
fn root(solution: &Solution) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(solution.folder)
}

/// The docs crate's captures of `solution`'s searches.
fn captures(solution: &Solution) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/output")
        .join(solution.captures)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `command` without this process's `PROPTASTIC_*` variables or colour settings, and without
/// .NET's first-run words.
fn clean(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars() {
        if name.starts_with("PROPTASTIC_") || ["NO_COLOR", "FORCE_COLOR", "CI"].contains(&&*name) {
            command.env_remove(name);
        }
    }
    command
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
}

/// The real `dotnet`, with an SDK of 10 or later, the oldest the library builds with, on the PATH.
fn require_dotnet() {
    let said = Command::new("dotnet").arg("--version").output();
    let version = said.ok().map(|said| text(&said.stdout)).unwrap_or_default();
    let major = version
        .split('.')
        .next()
        .and_then(|major| major.trim().parse::<u32>().ok());
    assert!(
        major.is_some_and(|major| major >= 10),
        "there's no .NET SDK 10 or later on the PATH: {version}"
    );
}

/// `git` with `args` in `dir`, which must pass.
fn git(dir: &Path, args: &[&str]) {
    let ran = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {}", text(&ran.stderr));
}

/// Held while one test fetches the library, so the two that run at once never fetch it into
/// the same folder together, as they did the first time after the C# solution's commit moved.
static FETCHING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// proptastic-dotnet at `solution`'s commit, beside its copies, fetched the first time.
fn library(solution: &Solution) {
    let _fetching = FETCHING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (url, commit) = (LIBRARY, solution.commit);
    let dir = root(solution).join("proptastic-dotnet");
    let at = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&dir)
        .output();
    if at.is_ok_and(|at| text(&at.stdout).trim() == commit) {
        return;
    }
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--quiet"]);
    git(&dir, &["fetch", "--quiet", "--depth=1", url, commit]);
    git(&dir, &["checkout", "--quiet", "FETCH_HEAD"]);
}

/// `from`'s files copied into `to`, but what a build or a run wrote.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if ["bin", "obj", ".proptastic"].contains(&&*entry.file_name().to_string_lossy()) {
            continue;
        }
        if source.is_dir() {
            copied(&source, &target);
        } else {
            std::fs::copy(&source, &target).unwrap();
        }
    }
}

/// `solution`'s fixture copied into `name`, over what an earlier run built there, without the
/// files of a run before; the library beside it.
fn project(solution: &Solution, name: &str) -> PathBuf {
    library(solution);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(solution.fixture);
    let to = root(solution).join(name);
    for sources in ["Codec", TESTS] {
        for file in std::fs::read_dir(to.join(sources)).into_iter().flatten() {
            let file = file.unwrap().path();
            if file.is_file() {
                std::fs::remove_file(file).unwrap();
            }
        }
    }
    copied(&fixture, &to);
    let tests = to.join(TESTS);
    for left in [".proptastic", "bin/proptastic", "bin/proptastic-cover"] {
        std::fs::remove_dir_all(tests.join(left)).ok();
    }
    std::fs::canonicalize(to).unwrap()
}

/// The solution's test app, built: as built, or, `guided`, its folder copied to
/// `bin/proptastic-cover` and rewritten there with probes, as `fuzz` does.
fn app(project: &Path, guided: bool) -> PathBuf {
    let mut build = Command::new("dotnet");
    build.args(["build", "Codec.slnx"]).current_dir(project);
    let built = clean(&mut build).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stdout));
    let tests = project.join(TESTS);
    let app = dotnet::app(&tests).unwrap();
    if !guided {
        return app;
    }
    let tool = dotnet::cover_tool(&tests, &app).unwrap();
    let copy = tests.join("bin/proptastic-cover");
    std::fs::remove_dir_all(&copy).ok();
    copied(app.parent().unwrap(), &copy);
    let mut cover = Command::new("dotnet");
    cover.arg(tool).arg(&copy).arg(TESTS);
    let covered = clean(&mut cover).output().unwrap();
    assert!(covered.status.success(), "{}", text(&covered.stderr));
    assert_eq!(text(&covered.stdout).split('\t').nth(1), Some("Codec"));
    copy.join(app.file_name().unwrap())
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

/// The bytes the choices of `Bytes().OfSize(atLeast: 6, atMost: 12)` draw, as hex: six bytes,
/// then a byte for each `1` before it, until a `0` or twelve; choices that run out are read as 0.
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

/// The bytes a shrunk counterexample such as `bytes = [0xCA, 0xFE]` spells, as hex.
fn written(counterexample: &str) -> String {
    counterexample
        .split("0x")
        .skip(1)
        .map(|part| part[..2].to_lowercase())
        .collect()
}

/// `hex` as the page shows bytes: `CA FE BA BE 00 00`.
fn spaced(hex: &str) -> String {
    (0..hex.len() / 2)
        .map(|at| hex[at * 2..at * 2 + 2].to_uppercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The inputs a guided search kept under `dir`, as hex, in the order it kept them: the try each
/// was first tried at, in `trace`.
fn kept(dir: &Path, trace: &[&str]) -> Vec<String> {
    let mut kept: Vec<(usize, String)> = Vec::new();
    for property in std::fs::read_dir(dir.join("files/fuzz"))
        .into_iter()
        .flatten()
    {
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

/// Searches of one property in one test app: random tries, or `guided`, at most `most` tries each.
#[derive(Clone, Copy)]
struct Searching<'a> {
    app: &'a Path,
    guided: bool,
    property: &'a str,
    most: u64,
}

impl Searching<'_> {
    /// The search from `seed`, run in `dir`, its trace there too, and, guided, what it keeps.
    fn command(self, seed: u64, dir: &Path) -> Command {
        let Self {
            app,
            guided,
            property,
            most,
        } = self;
        let id = format!("{CLASS}#{property}");
        let mut command = Command::new("dotnet");
        command
            .arg(app)
            .args(dotnet::alone("xunit.v3", &dotnet::full_name(&id)))
            .current_dir(dir);
        clean(&mut command)
            .env("PROPTASTIC_TRIES", most.to_string())
            .env("PROPTASTIC_BUDGET", "1h")
            .env("PROPTASTIC_DIR", dir.join("files"))
            .env("PROPTASTIC_REPLAY", "false")
            .env("CODEC_TRACE", dir.join("trace.txt"))
            .stdin(std::process::Stdio::null());
        if guided {
            command
                .env("PROPTASTIC_CORPUS", dir.join("files/corpus"))
                .env("PROPTASTIC_FUZZ", &id)
                .env("PROPTASTIC_FUZZ_SEED", format!("{seed:#x}"));
        } else {
            command
                .env("PROPTASTIC_CORPUS", "off")
                .env("PROPTASTIC_SEED", format!("{seed:#x}"));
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
        let counterexample = said
            .lines()
            .find_map(|line| Some(line.split_once("shrunk counterexample: ")?.1.trim()))
            .unwrap_or_default();
        let first = firsts(&trace, tries);
        json!({
            "seed": seed,
            "found": found,
            "reached": first[4] > 0,
            "tries": tries,
            "first": first,
            "kept": kept.iter().map(|hex| json!({ "hex": spaced(hex), "step": depth(hex) })).collect::<Vec<_>>(),
            "counterexample": counterexample,
            "hex": spaced(&written(counterexample)),
        })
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

/// The capture `name` of `solution` is `now`; with `PROPTASTIC_DOCS_WRITE=1`, written so.
fn holds(solution: &Solution, name: &str, now: &str) {
    let path = captures(solution).join(format!("{name}.txt"));
    if std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some() {
        std::fs::create_dir_all(captures(solution)).unwrap();
        std::fs::write(&path, now).unwrap();
        return;
    }
    let was = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        was,
        now,
        "{name} isn't what the searches do now: {}",
        recipe(solution)
    );
}

/// `said` with how long it searched left out, which no search holds still.
fn untimed(said: &str) -> String {
    regex::Regex::new(r"searched [0-9.]+[smh][0-9ms]*")
        .unwrap()
        .replace_all(said, "searched _")
        .into_owned()
}

/// The recipe that writes `solution`'s captures again.
fn recipe(solution: &Solution) -> String {
    let language = solution.captures.trim_start_matches("fuzzing-searches-");
    format!("just docs-searches-{language}")
}

/// The capture `name` of `solution` is `now`, but for how long it searched; with
/// `PROPTASTIC_DOCS_WRITE=1`, written so.
fn holds_untimed(solution: &Solution, name: &str, now: &str) {
    if std::env::var_os("PROPTASTIC_DOCS_WRITE").is_some() {
        holds(solution, name, now);
        return;
    }
    let path = captures(solution).join(format!("{name}.txt"));
    let was = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(
        untimed(&was),
        untimed(now),
        "{name} isn't what fuzz does now: {}",
        recipe(solution)
    );
}

/// Five guided searches of `property`, of 50,000 tries each, from the seeds 0x1 to 0x5.
fn briefly(app: &Path, property: &str) -> Vec<Value> {
    Searching {
        app,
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
            "tries": search["tries"],
        })
    })
    .collect()
}

#[test]
#[ignore = "ten million random tries of a C# solution: just docs-searches-csharp"]
fn the_fuzzing_pages_csharp_searches() {
    require_dotnet();
    let project = project(&CSHARP, "codec");
    let plain = app(&project, false);
    let guided = app(&project, true);
    let searching = |app, guided| Searching {
        app,
        guided,
        property: PROPERTY,
        most: RANDOM_TRIES,
    };
    let random = searching(&plain, false).searches(10);
    let climbed = searching(&guided, true).searches(10);
    assert!(random.iter().all(|search| search["reached"] == false));
    assert!(
        climbed.iter().all(|search| search["found"] == true),
        "{climbed:?}"
    );
    assert!(
        climbed
            .iter()
            .all(|search| search["hex"] == "CA FE BA BE 00 00"),
        "{climbed:?}"
    );
    let signed = briefly(&guided, SIGNED);
    let whole = briefly(&guided, WHOLE);
    let figures = json!({
        "steps": STEPS,
        "random": { "tries": RANDOM_TRIES, "searches": random.len(), "each": random },
        "guided": { "searches": climbed.len(), "each": climbed },
        "signed": { "tries": SHORTER, "searches": signed.len(), "each": signed },
        "whole": { "tries": SHORTER, "searches": whole.len(), "each": whole },
    });
    holds(
        &CSHARP,
        "searches",
        &format!("{}\n", serde_json::to_string_pretty(&figures).unwrap()),
    );
}

/// What `proptastic` with `args` did in `project`, saying no progress, with the project's path
/// left out of what it said, as a reader's would be theirs.
fn proptastic(project: &Path, args: &[&str]) -> (Output, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(project);
    let output = clean(&mut command)
        .env("PROPTASTIC_PROGRESS", "none")
        .output()
        .unwrap();
    let said = text(&output.stdout).replace(&format!("{}/", project.display()), "");
    (output, said)
}

/// `proptastic fuzz` on `solution`, from the seed 0x5eed, with one worker and a count of tries,
/// so it searches the same way each time on one commit of the library: the reader that checks
/// the magic in a loop, where it finds the bug, and the whole reader, where it finds nothing.
fn the_command_line_on(solution: &Solution, name: &str) {
    require_dotnet();
    let project = project(solution, name);
    // `fuzz` registers what a run has, then searches.
    let (ran, said) = proptastic(&project, &["run"]);
    assert!(ran.status.success(), "{said}{}", text(&ran.stderr));
    let seeded = ["fuzz", "--seed=0x5eed", "--workers=1"];
    let [property, whole] = solution.properties;
    let only = format!("--only={}#{property}", solution.class);
    let (found, said) = proptastic(
        &project,
        &[&seeded[..], &["--tries=1000000", &only]].concat(),
    );
    let stderr = text(&found.stderr);
    assert_eq!(found.status.code(), Some(1), "{said}{stderr}");
    assert!(
        stderr.contains("fuzz: coverage-guided, counting branches in Codec"),
        "{stderr}"
    );
    let shape = regex::Regex::new(
        r"(?m)^searched [0-9.]+s · [0-9,.]+K? tries · [0-9,]+ of [0-9,]+ branches in Codec · seed 0x5eed · found c[0-9a-f]{8}$",
    )
    .unwrap();
    assert!(shape.is_match(&said), "{said}");
    holds_untimed(solution, "found", &said);
    let only = format!("--only={}#{whole}", solution.class);
    let (searched, said) = proptastic(&project, &[&seeded[..], &["--tries=20000", &only]].concat());
    let stderr = text(&searched.stderr);
    assert_eq!(searched.status.code(), Some(0), "{said}{stderr}");
    let shape = regex::Regex::new(
        r"(?m)^searched [0-9.]+s · [0-9,.]+K? tries · [0-9,]+ of [0-9,]+ branches in Codec · seed 0x5eed · nothing found$",
    )
    .unwrap();
    assert!(shape.is_match(&said), "{said}");
    holds_untimed(solution, "nothing", &said);
}

#[test]
#[ignore = "builds a C# solution and rewrites it with probes: just docs-searches-csharp"]
fn the_command_line_on_a_csharp_solution() {
    the_command_line_on(&CSHARP, "codec-fuzz");
}

#[test]
#[ignore = "builds an F# solution and rewrites it with probes: just docs-searches-fsharp"]
fn the_command_line_on_an_fsharp_solution() {
    the_command_line_on(&FSHARP, "codec-fuzz");
}
