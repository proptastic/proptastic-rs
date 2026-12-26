//! `proptastic` on a C# project, end to end, with a stand-in `dotnet` on the PATH, which writes
//! the files a real run of `tests/fixtures/dotnet-sort` wrote (`tests/fixtures/dotnet-runs`), its
//! events stamped as started now, and records the words and variables it was run with: what the
//! CLI asks `dotnet test`, and what it reads back.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-in for `dotnet`: what a real run wrote, as if it ran now, to `bin/proptastic`; a
/// build, which passes unless `FAKE_BUILD_EXIT` says, stopped as by Ctrl-C where
/// `FAKE_BUILD_INTERRUPT` says, and its test app; and that app, armed,
/// searching as the C# edition answers, `FAKE_FIND` the counterexample it finds.
const DOTNET: &str = r#"#!/bin/sh
printf '%s\n' "$@" > dotnet-args.txt
echo "$*" >> dotnet-calls.txt
printf '%s\n' "$PROPTASTIC_COMMANDS" "${PROPTASTIC_SEED:-}" "${PROPTASTIC_TRIES:-}" > dotnet-env.txt
if [ "$1" = build ]; then
  mkdir -p bin/Debug/net10.0/runtimes
  : > bin/Debug/net10.0/Sort.Tests.dll
  : > bin/Debug/net10.0/runtimes/native.so
  if [ -n "$FAKE_COVER" ]; then
    mkdir -p obj packages/proptastic/1.4.0/tools/cover
    : > packages/proptastic/1.4.0/tools/cover/proptastic-cover.dll
    printf '{"libraries": {"Proptastic/1.4.0": {"type": "package", "path": "proptastic/1.4.0"}}, "packageFolders": {"%s/packages/": {}}}' "$PWD" > obj/project.assets.json
  fi
  [ -n "$FAKE_BUILD_INTERRUPT" ] && kill -INT "$PPID"
  if [ -n "$FAKE_BUILD_EXIT" ]; then
    echo "SortTests.cs(1,1): error CS1002: an earlier error"
    echo "SortTests.cs(3,1): error CS0103: The name 'Sorted' does not exist"
    echo "Build FAILED."
    exit "$FAKE_BUILD_EXIT"
  fi
  echo "Build succeeded."
  exit 0
fi
case "$1" in *proptastic-cover.dll)
  printf '%s\n' "$@" > dotnet-cover.txt
  if [ -n "$FAKE_COVER_EXIT" ]; then
    echo "proptastic-cover: the rewritten code wouldn't compile" >&2
    exit "$FAKE_COVER_EXIT"
  fi
  printf 'covered\tSort\t12\ncovered\tShapes\t0\ncovered\tLists\t3\n'
  exit 0
esac
case "$1" in *.dll)
  printf '%s\n' "$PROPTASTIC_FUZZ" "$PROPTASTIC_FUZZ_SEED" "${PROPTASTIC_TRIES:-}" \
    "${PROPTASTIC_BUDGET:-}" > dotnet-fuzz.txt
  printf 'STARTED\t%s\t0\n' "$PROPTASTIC_FUZZ"
  printf 'PROGRESS\t%s\t%s\t0\t0\t%s\t%s\n' "$PROPTASTIC_TRIES" "$PROPTASTIC_TRIES" "${FAKE_EDGES:-0}" "${FAKE_LOADED:-0}"
  if [ -n "$FAKE_FIND" ]; then
    printf 'FOUND\t%s\t17\n' "$FAKE_FIND"
    exit 1
  fi
  printf 'SEARCHED\t%s\t%s\t0\t%s\t%s\n' "$PROPTASTIC_TRIES" "$PROPTASTIC_TRIES" "${FAKE_EDGES:-0}" "${FAKE_LOADED:-0}"
  exit 0
esac
if [ -n "$FAKE_RUN" ] && [ "$1" = test ]; then
  mkdir -p bin/proptastic
  cp -R "$FAKE_RUN"/. bin/proptastic/
  for event in bin/proptastic/events/*.json; do
    [ -f "$event" ] || continue
    sed 's/"started":"[^"]*"/"started":"2999-01-01T00:00:00.000Z"/' "$event" > "$event.new"
    mv "$event.new" "$event"
  done
fi
echo "Test run summary: ${FAKE_SAYS:-Passed!}"
exit "${FAKE_EXIT:-0}"
"#;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A copy of the fixture's project of its own, called `name`, with a `tools` folder holding the
/// stand-in `dotnet`: its folder.
fn project(name: &str) -> PathBuf {
    project_of("dotnet-sort", name)
}

/// A copy of the fixture `fixture`'s project of its own, called `name`, with a `tools` folder
/// holding the stand-in `dotnet`: its folder.
fn project_of(fixture: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proptastic-dotnet-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("tools")).unwrap();
    for entry in std::fs::read_dir(fixtures().join(fixture)).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    script(&dir.join("tools/dotnet"), DOTNET);
    std::fs::canonicalize(dir).unwrap()
}

/// Writes `text` to `file` as an executable script, by way of `sh`, so this process never holds
/// the file open for writing, which would make exec'ing it from another thread's child fail.
fn script(file: &Path, text: &str) {
    use std::io::Write as _;
    let mut writer = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(file)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = writer.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    assert!(writer.wait().unwrap().success(), "couldn't write {file:?}");
}

/// `proptastic` run in `dir` with `args` and the stand-in first on the PATH, writing the files of
/// the run `run` of `dotnet-runs`, with `env` beside; none of this process's `PROPTASTIC_*`
/// variables or colour settings passed on.
fn stand_in(dir: &Path, args: &[&str], run: Option<&str>, env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command.args(args).current_dir(dir);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("PROPTASTIC_")) {
        command.env_remove(name);
    }
    for name in [
        "NO_COLOR",
        "FORCE_COLOR",
        "CI",
        "FAKE_RUN",
        "FAKE_EXIT",
        "FAKE_SAYS",
        "FAKE_COVER",
        "FAKE_COVER_EXIT",
        "FAKE_EDGES",
        "FAKE_LOADED",
    ] {
        command.env_remove(name);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(dir.join("tools")).chain(std::env::split_paths(&path));
    command.env("PATH", std::env::join_paths(dirs).unwrap());
    if let Some(run) = run {
        command.env("FAKE_RUN", fixtures().join("dotnet-runs").join(run));
    }
    command.envs(env.iter().copied());
    command.output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn lines(file: PathBuf) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

/// Each line of `stdout` as JSON.
fn json_lines(stdout: &[u8]) -> Vec<serde_json::Value> {
    text(stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The failing run's words: `dotnet test` exits 2 when a test fails.
const FAILING: [(&str, &str); 2] = [("FAKE_EXIT", "2"), ("FAKE_SAYS", "Failed!")];

#[test]
fn a_first_run_tests_the_project_and_reads_what_the_csharp_edition_wrote() {
    let dir = project("first");
    let first = stand_in(&dir, &["run", "--format=jsonl"], Some("first"), &FAILING);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    assert_eq!(
        lines(dir.join("dotnet-args.txt")),
        ["test", "--project", "Sort.Tests.csproj"]
    );
    assert_eq!(lines(dir.join("dotnet-env.txt")), ["proptastic", "", ""]);
    let events = json_lines(&first.stdout);
    assert_eq!(events[0]["reason"], "run-started");
    assert_eq!(events[0]["edition"], "csharp");
    assert_eq!(events[0]["host"], "dotnet");
    assert_eq!(
        events[0]["command"],
        "dotnet test --project Sort.Tests.csproj"
    );
    let failed: Vec<&serde_json::Value> = events
        .iter()
        .filter(|event| event["reason"] == "property-failed")
        .collect();
    assert_eq!(failed.len(), 1, "{events:#?}");
    assert_eq!(failed[0]["property"], "SortTests#Reverses");
    assert_eq!(failed[0]["edition"], "csharp");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_rerun_line_selects_the_one_test_by_its_full_name_with_the_seed() {
    let dir = project("only");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let again = stand_in(
        &dir,
        &[
            "run",
            "--only=Sort.Tests.SortTests#Reverses",
            "--seed=0x2ca310bf6277ed17",
        ],
        Some("first"),
        &FAILING,
    );
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    assert_eq!(
        lines(dir.join("dotnet-args.txt")),
        [
            "test",
            "--project",
            "Sort.Tests.csproj",
            "--filter-method",
            "Sort.Tests.SortTests.Reverses",
            "--ignore-exit-code",
            "8"
        ]
    );
    assert_eq!(
        lines(dir.join("dotnet-env.txt")),
        ["proptastic", "0x2ca310bf6277ed17", ""]
    );
    let said = text(&again.stdout);
    assert!(said.contains("SortTests#Reverses"), "{said}");
    let card = stand_in(&dir, &["explain", "SortTests#KeepsSize"], None, &[]);
    assert_eq!(card.status.code(), Some(0), "{}", text(&card.stderr));
    let card = text(&card.stdout);
    assert!(card.contains(".Edges(…) or .Example(…)"), "{card}");
    std::fs::remove_dir_all(dir).ok();
}

/// The F# bill, `tests/fixtures/dotnet-bill`, run as `tests/fixtures/dotnet-runs/fsharp` wrote: its
/// test named with spaces, which its id writes with a `_` for each.
#[test]
fn an_fsharp_project_runs_and_its_rerun_line_selects_its_test_named_with_spaces() {
    let dir = project_of("dotnet-bill", "fsharp");
    let first = stand_in(&dir, &["run"], Some("fsharp"), &FAILING);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    assert_eq!(
        lines(dir.join("dotnet-args.txt")),
        ["test", "--project", "Billing.Tests.fsproj"]
    );
    let said = text(&first.stdout);
    let rerun = "proptastic run --only='Billing.BillTests#splitting_a_bill_keeps_every_cent' \
                 --seed=0xf07143f5d9494965";
    assert!(said.contains(rerun), "{said}");
    let again = stand_in(
        &dir,
        &[
            "run",
            "--only=Billing.BillTests#splitting_a_bill_keeps_every_cent",
            "--seed=0xf07143f5d9494965",
        ],
        Some("fsharp"),
        &FAILING,
    );
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    assert_eq!(
        lines(dir.join("dotnet-args.txt")),
        [
            "test",
            "--project",
            "Billing.Tests.fsproj",
            "--filter-method",
            "Billing.BillTests.splitting a bill keeps every cent",
            "--ignore-exit-code",
            "8"
        ]
    );
    let said = text(&again.stdout);
    assert!(
        said.contains(
            "dotnet test --project Billing.Tests.fsproj --filter-method 'Billing.BillTests.\
             splitting a bill keeps every cent' --ignore-exit-code 8"
        ),
        "{said}"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// The F# bill's test named as it's written, `Billing.BillTests#splitting a bill keeps every
/// cent`, or by its header as its id spells it: `--only` takes each as it takes the id.
#[test]
fn an_fsharp_test_named_with_spaces_is_chosen_as_written_or_as_its_id_spells_it() {
    let dir = project_of("dotnet-bill", "fsharp-spaced");
    let first = stand_in(&dir, &["run"], Some("fsharp"), &FAILING);
    assert_eq!(first.status.code(), Some(1), "{}", text(&first.stderr));
    for name in [
        "Billing.BillTests#splitting a bill keeps every cent",
        "BillTests#splitting_a_bill_keeps_every_cent",
    ] {
        let only = format!("--only={name}");
        let again = stand_in(&dir, &["run", &only], Some("fsharp"), &FAILING);
        assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
        assert_eq!(
            lines(dir.join("dotnet-args.txt")),
            [
                "test",
                "--project",
                "Billing.Tests.fsproj",
                "--filter-method",
                "Billing.BillTests.splitting a bill keeps every cent",
                "--ignore-exit-code",
                "8"
            ],
            "{name}"
        );
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn explain_lists_the_csharp_properties_by_their_names() {
    let dir = project("explain");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let explained = stand_in(&dir, &["explain"], None, &[]);
    assert_eq!(
        explained.status.code(),
        Some(0),
        "{}",
        text(&explained.stderr)
    );
    let said = text(&explained.stdout);
    assert!(said.contains("SortTests#KeepsSize"), "{said}");
    assert!(said.contains("SortTests#Reverses"), "{said}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn no_dotnet_on_the_path_is_said() {
    let dir = project("no-dotnet");
    std::fs::remove_file(dir.join("tools/dotnet")).unwrap();
    for verb in ["run", "fuzz"] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
        command
            .args([verb])
            .current_dir(&dir)
            .env("PATH", dir.join("tools"));
        let run = command.output().unwrap();
        assert_eq!(run.status.code(), Some(2), "{verb}");
        assert_eq!(
            text(&run.stderr),
            format!(
                "proptastic: {} is a C# project, by its Sort.Tests.csproj, and there's no dotnet \
                 on the PATH to run its tests with. Install the .NET SDK, which puts dotnet on the \
                 PATH, and run again.\n",
                dir.display()
            ),
            "{verb}"
        );
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn no_dotnet_on_the_path_is_said_of_an_fsharp_project() {
    let dir = project_of("dotnet-bill", "no-dotnet-fsharp");
    std::fs::remove_file(dir.join("tools/dotnet")).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_proptastic"))
        .arg("run")
        .current_dir(&dir)
        .env("PATH", dir.join("tools"))
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(2));
    assert!(
        text(&run.stderr).starts_with(&format!(
            "proptastic: {} is an F# project, by its Billing.Tests.fsproj, and there's no dotnet",
            dir.display()
        )),
        "{}",
        text(&run.stderr)
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fuzz_searches_each_property_unguided_in_its_test_app() {
    let dir = project("fuzz");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let fuzz = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=5000",
            "--seed=0x5eed",
        ],
        None,
        &[],
    );
    let said = text(&fuzz.stdout);
    assert_eq!(fuzz.status.code(), Some(0), "{said}{}", text(&fuzz.stderr));
    let first = text(&fuzz.stderr);
    assert!(
        first.contains(&format!(
            "\nfuzz: unguided, in the test processes: 1 worker, a test app drawing at random, \
             as the restore of {} found no Proptastic with proptastic-cover, which rewrites the \
             code under test to count its branches · seed 0x5eed\n",
            dir.display()
        )),
        "{first}"
    );
    assert!(
        said.contains("5,000 tries · seed 0x5eed · nothing found"),
        "{said}"
    );
    assert!(!said.contains("branches in"), "{said}");
    let app = dir.join("bin/Debug/net10.0/Sort.Tests.dll");
    assert_eq!(
        lines(dir.join("dotnet-args.txt")),
        [
            app.display().to_string().as_str(),
            "-method",
            "Sort.Tests.SortTests.KeepsSize"
        ]
    );
    let armed = lines(dir.join("dotnet-fuzz.txt"));
    assert_eq!(armed[0], "Sort.Tests.SortTests#KeepsSize");
    assert!(armed[1].starts_with("0x"), "{armed:?}");
    assert_eq!(armed[2], "5000");
    assert!(first.contains("proptastic: building "), "{first}");
    // An agent's answer streams, with nothing else said on stderr.
    let streamed = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=5000",
            "--format=jsonl",
        ],
        None,
        &[],
    );
    let quiet = text(&streamed.stderr);
    assert!(!quiet.contains("proptastic: building"), "{quiet}");
    std::fs::remove_dir_all(dir).ok();
}

/// Where the restore found a library with `proptastic-cover`, fuzz rewrites a copy of the test
/// app's folder, all of it, and searches there, counting branches in the assemblies rewritten
/// with a probe or more.
#[test]
fn fuzz_searches_a_covered_copy_of_each_test_app() {
    let dir = project("fuzz-covered");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let fuzz = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--only=Sort.Tests.SortTests#Reverses",
            "--tries=5000",
            "--seed=0x5eed",
        ],
        None,
        &[
            ("FAKE_COVER", "1"),
            ("FAKE_EDGES", "1204"),
            ("FAKE_LOADED", "3977"),
        ],
    );
    let said = text(&fuzz.stdout);
    let first = text(&fuzz.stderr);
    assert_eq!(fuzz.status.code(), Some(0), "{said}{first}");
    assert!(
        first.contains(
            "\nfuzz: coverage-guided, counting branches in Lists and Sort: 1 worker, a test app \
             rewritten with probes · seed 0x5eed\n"
        ),
        "{first}"
    );
    assert!(
        said.contains("10,000 tries · 1,204 of 3,977 branches in Lists and Sort · seed 0x5eed"),
        "{said}"
    );
    let copy = dir.join("bin/proptastic-cover");
    assert!(copy.join("runtimes/native.so").is_file());
    let covers = lines(dir.join("dotnet-calls.txt"))
        .into_iter()
        .filter(|call| call.contains("proptastic-cover.dll"))
        .count();
    assert_eq!(covers, 1, "one app, rewritten once for both its properties");
    assert_eq!(
        lines(dir.join("dotnet-cover.txt")),
        [
            dir.join("packages/proptastic/1.4.0/tools/cover/proptastic-cover.dll")
                .display()
                .to_string(),
            copy.display().to_string(),
            "Sort.Tests".to_string(),
        ]
    );
    assert_eq!(
        lines(dir.join("dotnet-args.txt"))[0],
        copy.join("Sort.Tests.dll").display().to_string()
    );
    std::fs::remove_dir_all(dir).ok();
}

/// An agent's answer streams, with nothing else said on stderr, the rewrite too; and the copy
/// is made new, nothing of a search before left in it.
#[test]
fn fuzz_rewrites_quietly_for_an_agent() {
    let dir = project("fuzz-covered-quiet");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let stale = dir.join("bin/proptastic-cover/Stale.dll");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "from a search before").unwrap();
    let streamed = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=50",
            "--format=jsonl",
        ],
        None,
        &[("FAKE_COVER", "1")],
    );
    let quiet = text(&streamed.stderr);
    assert_eq!(streamed.status.code(), Some(0), "{quiet}");
    assert!(dir.join("bin/proptastic-cover/Sort.Tests.dll").is_file());
    assert!(!quiet.contains("proptastic: rewriting"), "{quiet}");
    assert!(!stale.exists(), "the copy is made new");
    std::fs::remove_dir_all(dir).ok();
}

/// An app that can't be copied whole is searched as built, unguided, saying why.
#[cfg(unix)]
#[test]
fn fuzz_searches_unguided_where_the_app_cant_be_copied() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project("fuzz-uncopied");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let unread = dir.join("bin/Debug/net10.0/Locked.dll");
    std::fs::create_dir_all(unread.parent().unwrap()).unwrap();
    std::fs::write(&unread, "locked").unwrap();
    std::fs::set_permissions(&unread, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&unread).is_ok() {
        // Run as root, every file reads, and there's nothing to see.
        std::fs::remove_dir_all(dir).ok();
        return;
    }
    let fuzz = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=50",
        ],
        None,
        &[("FAKE_COVER", "1")],
    );
    let first = text(&fuzz.stderr);
    assert_eq!(fuzz.status.code(), Some(0), "{first}");
    assert!(
        first.contains(&format!(
            "a test app drawing at random, as couldn't copy {} to {}",
            dir.join("bin/Debug/net10.0").display(),
            dir.join("bin/proptastic-cover").display()
        )),
        "{first}"
    );
    std::fs::remove_dir_all(dir).ok();
}

/// Where `proptastic-cover` refuses, fuzz searches the apps as built, unguided, saying why.
#[test]
fn fuzz_searches_unguided_where_the_app_cant_be_covered() {
    let dir = project("fuzz-uncovered");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let fuzz = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=50",
        ],
        None,
        &[("FAKE_COVER", "1"), ("FAKE_COVER_EXIT", "1")],
    );
    let first = text(&fuzz.stderr);
    assert_eq!(fuzz.status.code(), Some(0), "{first}");
    assert!(
        first.contains(&format!(
            "a test app drawing at random, as proptastic-cover couldn't rewrite {}: \
             proptastic-cover: the rewritten code wouldn't compile",
            dir.join("bin/proptastic-cover").display()
        )),
        "{first}"
    );
    let copy = dir.join("bin/proptastic-cover");
    let said = format!("proptastic: rewriting {} to count", copy.display());
    assert!(first.contains(&said), "{first}");
    assert_eq!(
        lines(dir.join("dotnet-args.txt"))[0],
        dir.join("bin/Debug/net10.0/Sort.Tests.dll")
            .display()
            .to_string()
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fuzz_says_what_its_test_app_found() {
    let dir = project("fuzz-found");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let fuzz = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=5000",
        ],
        None,
        &[("FAKE_FIND", "c0ffee123")],
    );
    let said = text(&fuzz.stdout);
    assert_eq!(fuzz.status.code(), Some(1), "{said}{}", text(&fuzz.stderr));
    assert!(said.contains("found c0ffee123"), "{said}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fuzz_on_vstest_runs_rounds_and_says_why() {
    let dir = project("fuzz-vstest");
    std::fs::remove_file(dir.join("global.json")).unwrap();
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let fuzz = stand_in(
        &dir,
        &[
            "fuzz",
            "--only=Sort.Tests.SortTests#KeepsSize",
            "--tries=10",
        ],
        None,
        &[],
    );
    let said = text(&fuzz.stdout);
    assert!(
        said.contains("not coverage-guided: on VSTest a test project isn't an app fuzz can start"),
        "{said}{}",
        text(&fuzz.stderr)
    );
    assert_eq!(lines(dir.join("dotnet-args.txt"))[0], "test");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn example_pins_a_csharp_counterexample_and_takes_it_out() {
    let dir = project("example");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let source = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    let pinned = stand_in(&dir, &["example", "cda70c181"], Some("first"), &FAILING);
    let said = text(&pinned.stdout);
    assert_eq!(
        pinned.status.code(),
        Some(0),
        "{said}{}",
        text(&pinned.stderr)
    );
    assert!(
        said.contains(".Example([0, 1]).Via(\"proptastic: cda70c181\")"),
        "{said}"
    );
    let calls = lines(dir.join("dotnet-calls.txt"));
    assert!(
        calls.contains(&"build Sort.Tests.csproj".to_string()),
        "{calls:?}"
    );
    let with_pin = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    assert!(with_pin.contains("proptastic: cda70c181"), "{with_pin}");
    let removed = stand_in(&dir, &["example", "cda70c181", "--remove"], None, &[]);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert!(text(&removed.stdout).starts_with("took out the line pinning cda70c181"));
    // The chain the pin broke over two lines stays broken: only the pin's line goes.
    let without = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    assert!(!without.contains("proptastic: cda70c181"), "{without}");
    assert_eq!(without.replace("\n        .Check(", ".Check("), source);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn example_pins_an_fsharp_counterexample_in_its_pipeline_and_takes_it_out() {
    let dir = project_of("dotnet-bill", "fsharp-example");
    let run = stand_in(&dir, &["run"], Some("fsharp"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let source = std::fs::read_to_string(dir.join("BillTests.fs")).unwrap();
    let pinned = stand_in(&dir, &["example", "c8f834ece"], Some("fsharp"), &FAILING);
    let said = text(&pinned.stdout);
    assert_eq!(
        pinned.status.code(),
        Some(0),
        "{said}{}",
        text(&pinned.stderr)
    );
    let pin = "|> example ((* totalInCents *) 1L, (* people *) 2) |> via \"proptastic: c8f834ece\"";
    assert!(
        said.starts_with(&format!(
            "pinned c8f834ece in BillTests.fs:15, BillTests#splitting a bill keeps every \
             cent:\n  {pin}\n"
        )),
        "{said}"
    );
    let calls = lines(dir.join("dotnet-calls.txt"));
    assert!(
        calls.contains(&"build Billing.Tests.fsproj".to_string()),
        "{calls:?}"
    );
    assert!(
        calls
            .last()
            .unwrap()
            .contains("--filter-method Billing.BillTests.splitting a bill keeps every cent"),
        "{calls:?}"
    );
    let with_pin = std::fs::read_to_string(dir.join("BillTests.fs")).unwrap();
    assert_eq!(
        with_pin,
        source.replace(
            "    forAll (bills, people)\n",
            &format!("    forAll (bills, people)\n    {pin}\n")
        )
    );
    let removed = stand_in(&dir, &["example", "c8f834ece", "--remove"], None, &[]);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert!(
        text(&removed.stdout).starts_with("took out the line pinning c8f834ece, BillTests.fs:15"),
        "{}",
        text(&removed.stdout)
    );
    let without = std::fs::read_to_string(dir.join("BillTests.fs")).unwrap();
    assert_eq!(without, source);
    std::fs::remove_dir_all(dir).ok();
}

/// The first run's files, its failure's pin a step builder's typed one, whose note names the
/// `using static` it needs: the folder, of `dir`'s own.
fn typed_run(dir: &Path) -> PathBuf {
    let run = dir.join("typed-run");
    let first = fixtures().join("dotnet-runs/first");
    for folder in ["", "counterexamples", "events"] {
        std::fs::create_dir_all(run.join(folder)).unwrap();
        for entry in std::fs::read_dir(first.join(folder)).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_file() {
                std::fs::copy(entry.path(), run.join(folder).join(entry.file_name())).unwrap();
            }
        }
    }
    let event = run.join("events/Sort.Tests.SortTests_Reverses-c5f28334.json");
    let typed = std::fs::read_to_string(&event)
        .unwrap()
        .replace(
            "pin it: .Example([0, 1])",
            "pin it: .Example(Write([0, 1]))  // using static Sort.Tests.WrittenStep;",
        )
        .replace(
            "\"pin\":\".Example([0, 1])\"",
            "\"pin\":\".Example(Write([0, 1]))\"",
        );
    std::fs::write(&event, typed).unwrap();
    run
}

#[test]
fn example_pins_a_typed_csharp_pin_with_its_using_and_takes_both_out() {
    let dir = project("example-typed");
    let run = typed_run(&dir);
    let typed = [("FAKE_RUN", run.to_str().unwrap()), FAILING[0], FAILING[1]];
    let ran = stand_in(&dir, &["run"], None, &typed);
    assert_eq!(ran.status.code(), Some(1), "{}", text(&ran.stderr));
    let source = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    let pinned = stand_in(&dir, &["example", "cda70c181"], None, &typed);
    let said = text(&pinned.stdout);
    assert_eq!(
        pinned.status.code(),
        Some(0),
        "{said}{}",
        text(&pinned.stderr)
    );
    let using = "using static Sort.Tests.WrittenStep; // proptastic: cda70c181";
    assert!(
        said.contains(&format!("SortTests.cs:4:\n  {using}")),
        "{said}"
    );
    let with_pin = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    let lines: Vec<&str> = with_pin.lines().collect();
    assert_eq!(lines[2..4], ["using static Proptastic.Properties;", using]);
    assert!(
        with_pin.contains(".Example(Write([0, 1])).Via(\"proptastic: cda70c181\")"),
        "{with_pin}"
    );
    let removed = stand_in(&dir, &["example", "cda70c181", "--remove"], None, &[]);
    let said = text(&removed.stdout);
    assert_eq!(removed.status.code(), Some(0), "{}", text(&removed.stderr));
    assert!(said.contains("and the using it added"), "{said}");
    let without = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    assert_eq!(without.replace("\n        .Check(", ".Check("), source);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn example_adds_no_using_the_projects_global_usings_have() {
    let dir = project("example-global");
    std::fs::write(
        dir.join("Usings.cs"),
        "global using static Sort.Tests.WrittenStep;\n",
    )
    .unwrap();
    let run = typed_run(&dir);
    let typed = [("FAKE_RUN", run.to_str().unwrap()), FAILING[0], FAILING[1]];
    stand_in(&dir, &["run"], None, &typed);
    let pinned = stand_in(&dir, &["example", "cda70c181"], None, &typed);
    assert_eq!(pinned.status.code(), Some(0), "{}", text(&pinned.stderr));
    let with_pin = std::fs::read_to_string(dir.join("SortTests.cs")).unwrap();
    assert!(!with_pin.contains("WrittenStep"), "{with_pin}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_command_that_reads_the_files_says_when_theres_no_dotnet() {
    let dir = project("explain-no-dotnet");
    std::fs::remove_file(dir.join("tools/dotnet")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_proptastic"));
    command
        .args(["explain"])
        .current_dir(&dir)
        .env("PATH", dir.join("tools"));
    let explained = command.output().unwrap();
    assert_eq!(explained.status.code(), Some(2));
    assert!(
        text(&explained.stderr).contains("there's no dotnet on the PATH"),
        "{}",
        text(&explained.stderr)
    );
    std::fs::remove_dir_all(dir).ok();
}

/// A build that fails sends fuzz to rounds, saying the build's error; one stopped by Ctrl-C ends
/// the search with nothing started; and a dotnet that can't start is said.
#[cfg(unix)]
#[test]
fn fuzz_on_a_build_that_fails_stops_or_cant_start() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project("fuzz-unbuilt");
    let run = stand_in(&dir, &["run"], Some("first"), &FAILING);
    assert_eq!(run.status.code(), Some(1), "{}", text(&run.stderr));
    let only = [
        "fuzz",
        "--only=Sort.Tests.SortTests#KeepsSize",
        "--tries=10",
    ];
    let failed = stand_in(&dir, &only, Some("first"), &[("FAKE_BUILD_EXIT", "1")]);
    let first = text(&failed.stderr);
    assert!(
        first.contains("the build failed: SortTests.cs(3,1): error CS0103"),
        "{first}"
    );
    std::fs::remove_file(dir.join("dotnet-calls.txt")).unwrap();
    let env = [
        ("FAKE_BUILD_INTERRUPT", "1"),
        ("FAKE_BUILD_EXIT", "1"),
        ("FAKE_COVER", "1"),
    ];
    let stopped = stand_in(&dir, &only, None, &env);
    assert_eq!(
        stopped.status.code(),
        Some(130),
        "{}",
        text(&stopped.stderr)
    );
    assert_eq!(
        lines(dir.join("dotnet-calls.txt")),
        ["build Sort.Tests.csproj"],
        "the build alone, nothing copied or rewritten"
    );
    let broken = dir.join("tools/dotnet");
    std::fs::write(&broken, "#!/nonexistent/sh\n").unwrap();
    std::fs::set_permissions(&broken, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Only the stand-in: a real dotnet further on the PATH would run in its place.
    let tools = dir.join("tools").display().to_string();
    let unstarted = stand_in(&dir, &only, None, &[("PATH", tools.as_str())]);
    let said = text(&unstarted.stderr);
    assert_eq!(unstarted.status.code(), Some(2), "{said}");
    assert!(
        said.contains(
            "\nfuzz: host rounds, not coverage-guided: couldn't run dotnet build Sort.Tests.csproj: "
        ),
        "{said}"
    );
    std::fs::remove_dir_all(dir).ok();
}
