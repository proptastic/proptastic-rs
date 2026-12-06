# The Rust corpus (RV1)

The release-train gate for the Rust edition: properties written, as a user would, on six public
crates, then the library, the CLI and mutastic-rs run over them, each surprise a fixture and a fix
or an issue. Run on 6 December 2026, on Linux, against `main` at 581f1cb (#78).

## The crates

Each was cloned at a pinned tag, with `proptastic` added as a dev-dependency by path. The changes
stayed in the scratch copies; nothing went to the crates' own repositories.

| Crate | Tag | What it exercised | Properties |
|---|---|---|---|
| `semver` | 1.0.28 | integration tests (`tests/properties.rs`), a domain of another crate's type, `written_as`, a planted failure and the whole `example` cycle | 7 |
| `httparse` | v1.10.1 | unit tests in `src` (`mod properties`), `#[derive(Arbitrary, SourceForm)]` with `any::<T>().with(…)`, `strings().matching(…)`, `flat_map`, `bytes()` | 5 |
| `bytes` | v1.12.2 | a stateful model (`steps`), `shared_steps` on two threads with `record`, a planted race | 5 |
| `time` | v0.3.55 | a workspace of three members (properties in `time` and `time-core`), an integration test at a path of its own, `-- --all-features` | 7 |
| `iddqd` | iddqd-0.5.1 | a workspace whose tests run on nextest (`.config/nextest.toml`), `#[step_builder]` over a bijective map, a planted failure | 3 |
| `hexyl` | v0.17.0 | a binary crate with a library: properties in `src/lib.rs` and in `src/main.rs`'s `mod tests` | 5 |

The properties, briefly:

- `semver`: a version written from its parts reads back as itself; `Ord` is a total order over
  three versions; build metadata never changes precedence; a prerelease comes before its release;
  `=`, `^`, `~`, `>=` and `<=` on a version's own parts match it; parsing any printable text never
  panics; and, planted, build metadata never changes `Ord`.
- `httparse`: a request written from drawn parts parses back to them; every strict prefix of one is
  `Partial`; a chunk size in hex reads back; a response's code and reason read back; any bytes
  parse without panicking.
- `bytes`: `BytesMut` behaves as a `Vec<u8>` over `put_slice`, `put_u16`, `split_to`, `split_off`,
  `truncate`, `advance` and `reserve`; a slice of `Bytes` is the slice of its contents; freezing
  and copying keep the contents; `Bytes` cloned, sliced and dropped on two threads keep reading as
  written; and, planted, appends that read the length under one lock and write under another.
- `time`: a date reads back from its calendar date and its Julian day; adding days then taking
  them away is the same day; dates order as their Julian days; RFC 3339 reads back what it writes;
  in `time-core`, the leap-year rule is Gregorian, the months add up to the year, a year has 52 or
  53 weeks.
- `iddqd`: `BiHashMap` behaves as a list of entries over `insert_overwrite`, `insert_unique`,
  `remove1` and `remove2` (typed steps from `#[step_builder]`); `IdOrdMap` iterates in key order;
  and, planted, an overwrite replaces at most one entry.
- `hexyl`: the hex dump reads back as the input, for 1 to 4 panels; each line holds eight bytes a
  panel; a byte offset reads the same in decimal and hex; a unit multiplies or overflows; a sign
  says where the offset counts from.

## What ran, and how long it took

The CLI was built from the checkout, and run with `nice -n 19 taskset -c 0-15` and
`CARGO_BUILD_JOBS=4`. "Under cargo" is with a cargo home that has no `cargo-nextest`, as the CLI
picks nextest wherever it's installed. Times are wall-clock, the crate's own build included where
there was one to do.

| Crate | Command | Exit | Time |
|---|---|---|---|
| semver | `run` (first run, cargo) | 0 | 7.8s |
| semver | `run` after a planted failure | 1 | 7.0s |
| semver | `run --only=… --seed=…` | 1 | 0.2s |
| semver | `run --at=tests/properties.rs:49` | 0 | 0.3s |
| semver | `run --replay` | 1 | 0.2s |
| semver | `explain`, `explain <property>` | 0 | 0.1s |
| semver | `example` (bare), `--propose --reason=…`, `--accept`, `--remove` | 0 | 0.1–0.6s |
| semver | `example <id>` on a one-line chain | 1 | 0.1s |
| semver | `corpus` | 0 | 0.1s |
| semver | `fuzz --for=20s` | 2 | 0.0s |
| semver | `run` on nextest, `run --only=… --seed=0x1234` | 1, 0 | 7.0s, 0.3s |
| httparse | `run` (first run, cargo; 100 unit tests) | 0 | 17.5s |
| httparse | `run --profile=nightly` (1,000 tries each) | 0 | 0.3s |
| httparse | `run --at=src/properties.rs:52` on nextest | 0 | 7.4s |
| bytes | `run` (first run, 13 test binaries) | 1 | 11.4s |
| bytes | `example <id>` of the threaded failure | 1 | 0.2s |
| time | `run -- --all-features`, cargo, then nextest | 0 | 22.0s, 19.6s |
| time | first run on nextest, 7,017 tests | 0 | 2.7s |
| iddqd | first run on nextest, the workspace | 3 | 73.6s |
| iddqd | `example <id>`, `--remove`, of a 3-step failure, nextest | 0 | 1.5s, 0.0s |
| hexyl | first run, cargo | 0 | 0.2s once built |

What each exit meant:

- `fuzz` exits 2 on a Rust project, saying run, explain, corpus and example do; rounds (RH5)
  weren't on `main`, so fuzz wasn't run.
- iddqd's first run exits 3 as it should: its own `trybuild` UI test fails on this toolchain's
  messages, and no property did.
- A first hexyl run under the harness's own `NO_COLOR=1` exited 3, from hexyl's colour tests: the
  CLI passes the environment on, as it should; with `--color=never` alone it passes.

mutastic-rs, built from its `main` at a478286, on two crates:

| Crate | Mutants | Score | Caught by a property | Time |
|---|---|---|---|---|
| semver | 514 | 85.6% (361 caught, 45 missed) | 143 of 361, each with its shrunk input | 37s |
| httparse | 156 | 56.1% (78 caught, 33 missed) | 60 of 78, each with its shrunk input | 2m40s |

Every catch by a property names the shrunk input in `mutation.json`'s `caughtInput`, `V(Version {
major: 0, minor: 0, patch: 0, pre: Prerelease("0") })` or `(Request { method: "GET", path: "/",
minor: 0, headers: [] }, 16)`, and mutastic's runs left the project's `target/proptastic` and
corpus as they were. The planted semver failure stopped the first mutastic run, as a test that
fails without any mutant does, until it was left out with `--exclude-tests`.

## The surprises

| # | Surprise | Where | Issue | Fix |
|---|---|---|---|---|
| 1 | `example` pins a threaded property after `for_all(…)`, where `.example([thread(…)])` can't compile, and takes it out again | bytes | #81 | #82 |
| 2 | A property written after the first run never runs, on cargo or nextest: the changed-source rule looked for Java's `forAll` alone | semver, iddqd | #85 | #86 |
| 3 | `map`, `filter`, `flat_map`, `edges`, `written_as`, `domain(…)` and tuples aren't `Clone` | semver | #87 | #88 |
| 4 | A binary id is misled under cargo by an integration test at a path of its own and by a module of `src/main.rs`; those properties never run again, the advice is wrong, and `.id(…)` is no way out | time, hexyl | #89 | contract |
| 5 | `example` refuses rustfmt's one-line chain, `for_all(…).check(|x| {`; a pin over 100 columns is reflowed by `cargo fmt` and then can't be removed; a step's pin names `step` and `thread` bare | every crate, bytes, iddqd | #90 | contract |
| 6 | A property over another crate's type doesn't compile, `written_as` included, and the error doesn't say to wrap it | semver, time | #91 | contract |
| 7 | `explain` shows a renamed property's old pass, at the new one's line | semver | #92 | — |
| 8 | `lock(name)` can't guard a value; a lock that does is named only by its place | bytes | #93 | — |

A real finding in a crate, not filed: in `bytes`, an empty `BytesMut` freezes to the static empty
`Bytes`, which is never unique, so `try_into_mut` on it is an `Err`. The property found it on its
second try, shrunk to `b"".to_vec()`.

### For the coordinator: what's the contract's

- **The `identity` binding (#89).** Two of six crates hit the layouts it says "can mislead it", and
  its way out, `.id(…)`, doesn't move the binary id the CLI selects by. One property gets two ids,
  one per runner. Reading the target's name from the test binary would settle the first layout;
  the second needs `src/main.rs`'s `mod` lines.
- **The `pin` binding (#90, #82).** "After the `for_all(…)` line" is wrong for threads, where it's
  after `.threads(…)` (#82 does that); and with rustfmt's defaults most chains are on one line,
  which the binding refuses.
- **The `literals` binding (#90).** `step(…)`, `thread(…)` and `first(…)` bare need a `use` in
  the test; `proptastic::step(…)` would always compile.
- **Decision 95 in Rust (#91).** `written_as` is for "a type the edition can't write", Joda's
  `Money`, but the orphan rule keeps every such type from being a `SourceForm`, which `check` and
  `written_as` both require.

## What passed cleanly

- Every library feature tried did what its docs say: derives, `any().with(…)`, `matching`,
  `flat_map`, `edges`, `bytes()`, steps, `#[step_builder]`'s typed steps, `shared_steps` with
  `record` on threads, health checks, and `written_as` through a tuple.
- Shrinking: every counterexample came back small, `[0, 0]`-sized: `0.0.0` with build `0`, three
  `insert_overwrite` steps, a two-thread race of one step each.
- `run`'s ids and selection under both runners, for unit, integration and binary tests in a
  workspace, `--only`, `--at`, `--seed`, `--replay`, `--profile`, and arguments after `--`
  (`--all-features`), both for cargo and nextest.
- The rerun lines, `Next:` lines and saved counterexamples replayed first; `explain`'s card, its
  pin line and its `about` section; `example`'s pin, `--propose`, `--accept` and `--remove` on a
  chain over lines, on both runners, and its refusals, each with the line to paste.
- `corpus` listed every property.
- mutastic-rs read every property's catch with its input.

## Windows and macOS

Not run here; the corpus isn't in CI, as it builds six crates from the network and takes minutes,
and its value is in what it found once. What needs a Windows or a Mac:

- `example` on a file with CRLF endings (the pin crate keeps the ending, and has a unit test for it,
  but no end-to-end run).
- nextest found as `cargo-nextest.exe`, and the manifest's file lock with nextest's processes at
  once.
- A binary id from a path with `\`, and `tests/<stem>/` under it.
- #86's changed-source scan, which reads modification times, on NTFS and APFS.
- The threaded properties' 10-second stuck-thread limit, on a slower Windows runner.

## Is the gate met?

Not yet. The Rust edition runs real crates end to end, and its failures read well, but three things
a user meets on day one are open: a property added after the first run (#86, fixed, to merge), the
misled binary ids that keep properties in two of six crates from running again (#89), and
`example`'s refusal of rustfmt's one-line chain (#90), which makes pinning fail on most Rust
properties. The last two are the contract's to decide. With #82, #86 and #88 merged and decisions
on #89, #90 and #91, the gate is a rerun of this corpus away.
