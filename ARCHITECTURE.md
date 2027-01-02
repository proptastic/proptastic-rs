# Architecture

How proptastic's CLI is built, for people working on it. [README.md](README.md) says what it's for.

## The workspace

A Cargo workspace, so the CLI's parts are crates that can't reach into each other. Today it holds
four; the plan adds the rest as their slices land, each with what it alone knows.

| Crate | What it is | When |
|---|---|---|
| `proptastic-cli` | The binary, `proptastic`: the five commands, routing a directory to its edition, help, errors | Now: the front door |
| `proptastic-hosts` | How to run the tests on each build tool, select one property, pass settings and read the exit: Gradle, Maven, cargo, SwiftPM, Xcode and dotnet | Now: Gradle, Maven, cargo, nextest, SwiftPM, Xcode and dotnet |
| `proptastic-files` | Readers for what the library leaves: the manifest, the events, counterexamples and their ids, corpus entries, `.proptastic/proposals.yaml`; and the writers the Rust library leaves them with. No processes | Now: the readers and the library's writers |
| `proptastic-pin` | Inserting, finding and removing a pinned `.example(…)` line in source, as text: where it goes in the chain, and what it refuses | Now: Java's chains, Rust's and Swift's |
| `proptastic-search` | Fuzz's loop: budgets, rounds, the live block, Ctrl-C | Later: in `proptastic-cli`'s `fuzz` module for now |
| `proptastic` | The library users add to their tests, the Rust edition of proptastic: properties, domains, shrinking, steps, files written through `proptastic-files`. MSRV 1.85 | Now: the run's core, domains, strings and `matching`, byte strings, identifiers with a check, the `internet` module, the `paths` module, the files, the failure report, `classify`, `require`, the health checks, shrinking, `.exhaustively()`, `target`, the explain phase, stateful steps with handles and arguments from the state, async steps, steps on threads and `proptastic::sync`, following a model or a TLA+ spec, building the models, `any::<T>()`, rerun lines, colour, the agent format, `PROPTASTIC_LOG`, how sure a pass is and the coverage-guided search inside `check`; the rest as their slices land |
| `proptastic-macros` | The library's derives and attributes, re-exported by `proptastic`: a proc-macro is a crate of its own. MSRV 1.85 | Now: `#[derive(SourceForm)]`, `#[derive(Arbitrary)]`, `#[step_builder]` with its `#[handle("…")]`, and `#[property]`, the draws' names |
| `proptastic-probes` | The coverage probes (decision 66, E22): the sanitizer-coverage callbacks the instrumented code calls, and a safe interface over its counters, PC table and comparisons; the rules of the `RUSTC_WORKSPACE_WRAPPER` that instruments the workspace's crates. The one crate here with `unsafe` (D13). MSRV 1.85 | Now: the probes, buckets and features, the branches loaded, read by the library's search; the wrapper rules the CLI's instrumented build (RH6) follows |
| `xtask` | The repository's own tasks, `cargo xtask <task>`: `tiers` reads every test and the functions it calls, and holds each to its tier (see [Test tiers](#test-tiers)). Never published | Now: `tiers` |
| `bench` | How long the library takes to run a property, the scenarios every edition of proptastic times by the same names: `just bench`. Never published | Now |
| `docs` and `sort` (in `docs/`) | The Rust code proptastic's docs site shows, as tests that compile and run, and what its properties print, gathered into `docs/rust.json` for the site to pin; `sort` is the quickstart's project. Never published | Now: the overview and the quickstart; each page's code as its Rust side lands |

The order holds: `xtask` reads the code and uses none of it; `bench` and the docs' crates use the library, as a reader's tests do; `cli` uses `search`, `pin`, `hosts` and `files`; `proptastic` uses
`proptastic-macros`, `files` and `proptastic-probes`; nothing reaches up, and no CLI crate uses the
library's, as the CLI reads what the library writes, never its code. `proptastic-probes` sits below
the library and uses nothing: the library's search reads coverage through it, and so every test
binary links its callbacks, and the CLI's `fuzz` builds by its wrapper rules.
`crates/proptastic-cli/tests/e2e/layers.rs` holds it, from Cargo's view of each crate's dependencies,
and places each crate as it lands. The CLI builds with the toolchain `rust-toolchain.toml` pins;
the library's crates, and `proptastic-files` they write through, keep to their own `rust-version`,
which `just msrv` and CI's MSRV job build on, and are tested on macOS and Windows as well as Linux. The name `proptastic` belongs to the Rust library, which users
add with `cargo add proptastic --dev`, so the binary's crate is `proptastic-cli`.

## What comes from mutastic-rs

The family's command line is mutastic-rs's `tastic-*` crates, taken from git at one commit, as
mutastic-swift takes mutastic's core, and moved to a tag before a release
([Cargo.toml](Cargo.toml)'s `[workspace.dependencies]`):

- `tastic-cli`: commands, options, environment and exit codes declared once (`Declaring`), help
  written from them, the one close name for a mistyped word, the errors' shape, and which edition
  reads a directory by its build files.
- `tastic-output`: colour roles, glyphs, escaping, help's layout, close names, the progress bar
  and heartbeat, the events' envelope.
- `tastic-terminal`: the terminal's width, keys and Ctrl-C, the family's one crate with unsafe
  code. `run` and `fuzz` catch the first Ctrl-C with it (`catch_interrupts`): `run` waits for the
  build to stop and exits 130; `fuzz` sends its workers `STOP`, says what it searched and exits
  130. A second Ctrl-C ends either at once. `fuzz` shows its progress in the terminal's tab
  where `tab_progress_for` says the terminal draws it, `PROPTASTIC_TERM_PROGRESS` first.

`proptastic-cli`'s `Proptastic` (`declared.rs`) gives its words to `tastic-cli` through
`Declaring`: its name, its tagline, its five commands and their options, its variables and exit
codes, from which `--help` and `docs/commands.json` are written. Inside the crate:

- `line.rs` reads the words after `proptastic` as the declarations say, with the family's close
  names for a mistyped command, option or value;
- `project.rs` puts the words a command takes in their places, checks the directory, and routes
  it to its edition: Java's builds run on Gradle or Maven; a Rust build is read as its Cargo
  workspace, refused (`no-library`) when proptastic isn't in its graph, and run on cargo when it
  is, by every command; a Swift package that depends on proptastic's Swift library is run on
  SwiftPM; an `.xcworkspace` or an `.xcodeproj` is run on Xcode, as is a package that doesn't
  depend on it beside an Xcode project that does; and a Swift build where nothing depends on it
  is refused (`no-library`). A C# solution or project, the nearest `.slnx`, `.sln` or `.csproj`,
  is run on dotnet, refused (`no-library`) when no project in it depends on the C# library; the
  family's routing reads only whole file names, so `project.rs` finds C#'s itself, and the nearer
  of it and another edition's build wins. `--host` routes every command by its own host's build files alone,
  Maven's beside Gradle's, Xcode's for a package with or without an Xcode project beside it, and
  says whether nextest runs a Rust project's tests: where it's installed, unless `--host=cargo`
  says otherwise (decision 132);
- `failure.rs` holds the error codes, a closed list from the contract's `errors`, and writes the
  `run-failed` event;
- `run.rs` runs a Gradle, Maven, cargo, SwiftPM, Xcode or dotnet build's properties, the same way
  on each: the first run runs every test and registers the properties; after, `select.rs` chooses
  them from the manifests, by `--only`, `--at` and `--skip`, turning each `*` pattern into exact
  ids, so a host never sees one (decision 200), and on a host that builds its tests apart, as cargo does, the build comes
  first and only the properties whose binary it built run; the settings go as `PROPTASTIC_*`
  variables, `PROPTASTIC_COMMANDS=proptastic` among them; and the answer is made from the events
  that started since the CLI started the build, never from the build's output: `summary.rs`'s
  summary, or the events a line each under `agent` and `jsonl`. A Rust property is named by its id,
  its test's path, the name its failure prints or its function's; `--at` reads a Rust path from
  where it's typed, as the manifest's are from the workspace's root, and a command the CLI offers
  names a property by its id when its header is another's too (`select::name_in`).
  A Swift property whose try trapped ends its test's process (S10): its running file, marked
  `crashed`, names its place, and `run` runs that test once more with the same variables, so the
  library replays the crash in child processes and reports it; every test, when the manifest
  doesn't have the property yet.
- `explain.rs` says what a property's last run left, a card in mutastic's shape: the manifest, its
  event, a saved counterexample, its proposals and its corpus, with `how_sure.rs`'s long form of
  decision 41 worked from the event's numbers, word for word the library's; an outcome of a
  followed model from the event's `outcomes`. It runs the property alone only when there's no last
  run of it and the host can run it alone, and exits 0 whatever it finds. A Rust card shows the
  `for_all` line from its path in the workspace, and the test binary that runs it.
- `example.rs` keeps a counterexample as an `.example(…)` when a person says so: bare, what's
  waiting; with an id, the pin line from the failure's event, put in by `proptastic-pin`, then the
  property alone with `--replay`, the line taken out again when the build fails before it runs
  (`pin-not-compiling`); `--propose` into `.proptastic/proposals.yaml` with all it takes to pin
  after a clean, `--accept`, `--remove` and `--prune`. With `CI` set it pins nothing
  (`ci-refused`). On cargo, the chain is `for_all(…)`'s, in the file the manifest names from the
  workspace's root, refused inside a macro or outside the test function (`proptastic_pin::rust`,
  which reads the file up to the call for the brackets open there), the pin laid out as rustfmt
  lays it, a one-line chain broken to take it, and found again by its tokens; and the property's
  own test binary is compiled first, `cargo test --no-run`, so a line that doesn't compile is told
  from a property that fails.
  On SwiftPM, the chain is `forAll(…)`'s, in the file the manifest's `#fileID` names under the
  module's `Tests` or `Sources`; one `swift format` kept on one line is broken, the rest two
  spaces in from the statement, to take the pin (`proptastic_pin::swift`); and `swift build
  --build-tests` builds the tests first, so a line that doesn't compile is taken out. On Xcode
  the file is found anywhere in the project, in a folder named for the module first, and
  `xcodebuild build-for-testing` builds the tests first.
- `corpus.rs` shows each property's inputs kept, the stale ones and the orphans with their likely
  cause; `--merge` copies another corpus's entries in by name; `--prune` drops the orphans, runs
  the properties with stale entries under `PROPTASTIC_CORPUS_REKEY=true` so the library re-keys
  those that still decode and drops the rest, keeps a minimal cover from mutastic's record
  (`PROPTASTIC_CORPUS_MATRIX`), and holds each property to 16 entries. A property's corpus is
  where its tests run, the host's `home` for it: its module's directory, or on cargo its package's,
  and the roots read are the host's `homes`, so a package with no property left still shows its
  orphans.
- `doctor.rs` says what's wrong with how a project uses proptastic (decision 228), and runs
  nothing: its eleven checks go by the settings (`doctor/settings.rs`), the test sources that make
  a property (`doctor/calls.rs`, by their words alone, comments and strings left out), the
  manifests and the events. `doctor/text.rs` says what they found, in the words Java's build
  plugins use.
- `fuzz.rs` searches for as long as it's given. `fuzz/guided.rs` asks the host for the test
  task's JVM and class path (`proptastic-hosts`' `runtime`: a Gradle init script, or Maven's
  dependency plugin), finds `proptastic-fuzz` and `proptastic-agent` at the project's proptastic
  version in the local Maven repository, else in proptastic's cache, fetched from Maven Central by
  curl and kept only when its SHA-256 is the one `fuzz/jars.rs` pins, and starts the worker with
  the agent on `--cover`'s packages; it speaks protocol 1 to `--workers` of them, each on its own
  properties, a thread each. Anything that keeps a worker from starting, a JDK below 24, a jar it
  can't find or fetch, or `NOT-READY`, is said, and `fuzz/rounds.rs` runs the build in rounds
  instead. On a Rust project, `fuzz/binaries.rs` has
  cargo build the test binaries once (`cargo test --no-run`) and runs rounds of them, each property
  in a process of its own, `<binary> <path> --exact` in its package's directory, with its share of
  the round as `PROPTASTIC_BUDGET` and the variables cargo and nextest give a test, so its id is
  the manifest's; one still running well past its share, or when Ctrl-C stops the search, is
  stopped (`process::start`). Those are the fallback: first, `fuzz/armed.rs` has cargo build the
  properties' targets with coverage counters, `cargo test --no-run` with proptastic itself as
  `RUSTC_WORKSPACE_WRAPPER` (`main.rs` runs `armed::wrap` when `PROPTASTIC_FUZZ_WRAPPING` is set)
  in `target/proptastic/fuzz`, again with the probes' rlib for the linker when a binary beside the
  tests failed to link, and arms each property in a process of its own, `--workers` at once, a
  scoped thread each, reading protocol 1's answers through `guided.rs`'s. Where the build fails, a
  `RUSTC_WORKSPACE_WRAPPER` of the person's own is set, or the first binary says `NOT-READY`, it
  says why, and the rounds run. On a Swift package, `fuzz/swift.rs` has SwiftPM build the tests
  with sanitizer coverage in `.build/proptastic-coverage` (`swift build --build-tests` with the
  flags proptastic-swift's `just probes` uses, `PROPTASTIC_INSTRUMENTED=1` leaving the library's
  macros out) and arms each property in the package's test binary, started as `swift test`
  starts it on Linux for that test alone, through the same processes as Rust's armed binaries,
  `PROPTASTIC_FUZZ_COVER` naming the modules; where the build fails, it makes no binary, the
  binary says `NOT-READY`, or the system isn't Linux, it says why and runs host rounds of `swift
  test`. However it searches, a find ends its own property's search and the others go on, under
  `--for` or `--tries`: `fuzz/turns.rs` gives each worker's properties their turns, and what one that
  ended early left goes to the rest. The library adds each find to the corpus, as the search sets
  `PROPTASTIC_CORPUS_RECORD=true` unless the environment has it. `fuzz/already.rs` tells a find from a
  failure the property already had, by the library's event and by what its corpus held before the
  search, so the corpus alone is enough on a fresh machine. `fuzz/opening.rs` says how many
  properties it chose and what ends each one's search, and `fuzz/live.rs` draws the live line or the heartbeat.

## The hosts

`proptastic-hosts` is the one crate that knows a build tool. Each is a `Host`: the modules with a
manifest, the command for a first run, and the command for the properties chosen, so `run` drives
either the same way. `gradle` finds the build's settings, its wrapper (in the project or above it,
to the top of its repository; `sh gradlew` when the bit is lost; `gradle` on the PATH without one),
and each module with a manifest under its `build/proptastic`, or `PROPTASTIC_DIR`. It asks Gradle
for the build's projects (their paths, directories and test tasks) with an init script, on a first
run and in a build of several modules; it writes every test task with `--rerun` for a first run
(`--rerun-tasks` before Gradle 7.6), and for chosen properties each module's task that ran them once
(the manifest's `task`), by its path in a build of several, with a `--tests 'Class.method'` for each
property: a filter given to every module's task would fail the modules where it matches nothing.
`maven` finds the wrapper (`mvnw`, or `mvn` on the PATH), each module's `target/proptastic`, and
whether a pom names Failsafe. It writes `test`, or `verify` with Failsafe, and for chosen properties
one `-Dtest` with each class's methods joined by `+` and the classes by commas (`+` doesn't join
classes), `-Dit.test` for Failsafe's, and `-Dsurefire.failIfNoSpecifiedTests=false`. It also names
the classes that call `forAll` that Surefire doesn't include, as a `*Properties` class isn't by
default. `cargo` reads the workspace a Rust project is in with `cargo metadata`: its root, its
target directory, its members, and whether `proptastic` is in its dependency graph, by the members'
own dependencies (`--no-deps`, which resolves nothing) and by the whole graph only when a member
depends on another package that might bring it in. Its host (`cargo/host.rs`) runs the members in
scope, `--workspace` from the root or `-p` for a member's directory, with `--no-fail-fast`: every
test on a first run; for chosen properties, first `cargo test --no-run
--message-format=json-render-diagnostics`, whose JSON `cargo/built.rs` reads for the test binaries
by their binary ids (decision 116), then one call with each property's package and target flag
(`--lib`, `--test <stem>`, `--bin <name>`…) and `-- --exact` with each test's path. The manifest is
the workspace's, `target/proptastic`, shared by its members, so each property is the scope's by its
binary id's package. Where `cargo nextest` runs (`cargo-nextest` in cargo's home's `bin` or on the
PATH, `cargo/nextest.rs`), nextest runs the tests instead, after the same build: `cargo nextest run
--no-fail-fast --no-tests=warn` with the same packages and targets, and the properties chosen by a
filterset, `-E 'binary_id(<id>) & test(=<path>)'` for each, joined by `|`; `--host=cargo` keeps
cargo where nextest is installed, so doctests run. `swiftpm` runs a Swift package's tests in its root: `swift test` on a first run, and for chosen
properties a `--filter` for each, its id as the anchored regex the library's rerun line writes,
`'LedgerTests.Balances/sharesAreFair\('` for Swift Testing's, `'LedgerTests.LedgerCase/testTotal$'`
for an XCTest method; a test target with a property written since the manifest runs whole,
`--filter '^LedgerTests\.'`. The files are the package's `.build/proptastic`, and a manifest's `at`
is a `#fileID`, `LedgerTests/Balances.swift`, which `swiftpm::source` finds under the module's
`Tests` or `Sources` directory. `xcode` runs an Xcode project's tests in its directory with
`xcodebuild test`: what it builds is the workspace, else the project, else the `Package.swift`;
the scheme is the one `-scheme` after `--` names, which it keeps in `.build/proptastic-xcode/scheme`
for the commands that take no build words, else the only one `xcodebuild -list -json` lists, else
the one named as the workspace or project; the destination is `platform=macOS`; and it builds in
`.build/proptastic-xcode`, never the person's DerivedData, each unless the words after `--` say.
Chosen properties are each an `-only-testing:LedgerTests/Balances/sharesAreFair()`, the id's
module then its suites, and a source that calls `forAll(` changed since the manifest runs every
test, as only the project file says which target a file is in. Settings reach a test under
xcodebuild only as `TEST_RUNNER_PROPTASTIC_*` (S12), so `process` sets each `PROPTASTIC_*` again
so, the run's and this process's own; and as a project with no `Package.swift` would leave the
library's files in the temporary folder (E4), the command is `env
TEST_RUNNER_PROPTASTIC_DIR=<project>/.build/proptastic xcodebuild …`, whole, which the CLI reads.
`process` runs the command with the variables, its output on stderr as it
comes, or kept back with its last lines held for an error to quote, its stdout read whole when it's
for proptastic, as cargo's JSON is, and says how it exited; or starts it for a caller that watches
it as it runs and may stop it, as `fuzz` does a test binary.

A change the CLI needs in the family's crates is a pull request to mutastic-rs, then a move of the
rev here.

## The library

`proptastic` is what users add to their tests: a property is a chain in a plain `#[test]`,
`for_all(domain)…check(|x| …)`, run there and then. Its modules:

- `property`: the chain, and the order its run takes, as Java's: stale corpus entries re-keyed,
  the examples, the saved counterexample, the manifest's line, mutastic's record, the tries.
- `run`: the run itself: the examples first, uncounted (decision 5); the counterexample the last
  run saved, which fails again or goes; the corpus entries, counted among the tries but in the
  `pr` profile or a replay; then the random tries, each drawn from a stream mixed from the seed and
  the test function's name (decision 12), a draw an entry already ran skipped. With no tries
  asked for, as a replay asks, no random try is drawn (decision 53). With `.exhaustively()`, every
  value runs in place of the random tries, and with `target`, the tries from a quarter of the way
  in are changes of the best-scoring one. `run::replayed` is a run given a replay token (decision
  226): its one input and nothing else, refused if this property didn't draw it. A failure is replayed and
  shrunk (`shrinking`), then saves the shrunk input, draws it again from its choices to show it,
  adds it to the corpus as shown when `PROPTASTIC_CORPUS_RECORD` says, and writes its event with
  its report and the shrink steps; a pass writes its own, with `howSure` (decision 61).
  `run::counted` is what a run counts besides passes and failures: each counted try's labels, the
  health checks over its first random draws, and the shares `require` asked for, which draw more
  tries while unsure.
- `statistics`: `classify` and `require`, which mark the try that's running through a
  thread-local, and the labels a run counted, in the order first used, as the `classify` table
  prints them under a failure, or on a pass with `PROPTASTIC_STATISTICS` (decision 23).
  `statistics::sizes` is how big the counted tries' sized values came out (decision 100): each
  collection and string says its size to the `Source` as it's drawn, under the property's draw it
  belongs to, and the run keeps the 50th, 90th and 99th percentiles of each draw's, and of each kind
  inside it, for the `sizes` table under the `classify` one and the events.
- `coverage`: the sequential test a `require` label is judged by (decision 107): nine tenths of
  the share asked as the line, Chernoff and Hoeffding's bound at each of at most 7 looks, so a
  label is too rare, enough, or, at 64 times the tries, incomplete.
- `health`: the health checks (decision 46), `filter` and `large` failing the run and `slow`
  warning, over the first 100 random draws, or all of them from 20; `.allow(…)`'s names.
- `shares`: shares and chances written digit for digit as Java writes them.
- `how_sure`: how sure a pass is (decisions 37, 40 and 41): the `how sure:` line under a pass's
  claim, worked from the random tries or runs it passed, its long form under `PROPTASTIC_EXPLAIN`,
  word for word as the CLI's `explain` gives it, and the `why:` line pointing to the docs' guide,
  under the first `how sure:` line a process prints and no later one.
- `found`: a failing input as the run hands it to the report, where the search and shrinking meet
  what a failure says.
- `exhaustive`: every value of a small domain for `.exhaustively()` (decision 47), found by
  counting through the choices that draw them as an odometer turns, each bound found as it's
  drawn; at most 100,000 sequences of at most 1,000 choices each. The run runs them after the
  corpus entries in place of random tries, judges `require` exactly over them, and says `passed
  every value`; a random pass over draws with no more values than it tried says how to check them
  all.
- `targeting`: `target(score)` and the climb (decision 62). A try's scores are kept through a
  thread-local as `classify`'s labels are; from a quarter of the way in, once a try has scored,
  each try takes a label's best try in turn and changes one to three of its choices
  (`mutations`, Java's `Mutations.changed`), from `splittable`, Java's `SplittableRandom` value for
  value, keyed on the run's seed; only the random tries count toward how sure a pass is.
- `search`: the coverage-guided search inside `check` (decision 69, D6), in place of the random
  tries when `fuzz` arms it through the process's environment (`armed`, R15: `PROPTASTIC_FUZZ`
  names the property's id, `PROPTASTIC_FUZZ_SEED` the seed; `PROPTASTIC_BUDGET` and
  `PROPTASTIC_TRIES` end it, as does a `STOP` line on stdin). It answers in protocol 1's words on
  stdout (decision 70): `STARTED`, or `NOT-READY` where the binary has no counters, and the
  property runs its tries as a round; `PROGRESS` each second; `FOUND`, `SEARCHED`, or `ERROR` for
  an example or saved counterexample that failed first. It runs what the last search kept
  (`.proptastic/fuzz/<name>/`) and the corpus first, then kept inputs changed (`changes`, Java's
  `Mutations`) or one in sixteen fresh, an input kept for each new feature (`proptastic-probes`'
  `Features`). The loop is this crate's code, but the draw's generic code is compiled into the
  user's crate and instrumented with it, so the counters are reset before the draw and the
  comparisons armed only around the check (`run::checked`). `dictionary` counts the values the
  check compared with across inputs, the constant of a comparison with one, and one input in
  three takes one of the 16 most counted, as written or byte-swapped, into an integer's choice as
  the choice that draws it, from the range `Source` noted for it (`domains::Whole`'s encodings),
  else as it fits the choice's bound (decision 71; R23: no string comparisons). `probes` is the
  one door to the counters, which the tests stand a hand-made coverage in for (`fake`);
  `run::searched` saves a failure as any other, its header `failed after <n> tries of a search`,
  writes no pass's event, and keeps what it kept in the fuzz-only area. `tests/searched.rs` builds
  `tests/fixture` with sanitizer coverage and finds its bug behind four compared bytes in a few
  thousand tries, where 20,000 random tries miss it.
- `explain`: which draws of a shrunk failure mattered (decision 60). Each draw's own choices are
  found by drawing the tuple apart (`Domain::draw_apart`, hidden, from `Apart`'s sources); each in
  turn is drawn afresh `PROPTASTIC_REDRAWS` times from a stream of its own, the others held, and a
  draw for which every counted try fails as the same `bug` is named in the `fails for any` fact
  and the event's `failsForAny`, `value <n> of <m>` or `the value` (decision 187). A failure of
  two or more draws, one with no name, ends with a `!` line saying how to name the first.
- `steps`: stateful tests (decision 32): `Steps`, its named steps or an enum's values
  (`steps_of`), preconditions and invariants, and a domain of runs, each step a span of its flag,
  its pick and its arguments, at most 50, each step's arguments drawn with their shown and source
  forms and taken once. `play` takes a run on a new state, skipping a step whose precondition
  doesn't hold or that calls `assume`, and unwinds with a `Trace` on a broken invariant, a step's
  panic (`failed`) or its `Err` (`threw`); `trace` shows the steps, the state with `.show()`, and
  the pin. `property::stateful` is `for_all(steps)`'s own `.example([…])` and `.check()`, which take
  `&mut self` so a plain property's are found first wherever they apply. A broken invariant is the
  bug of its name alone (`bug`). `Steps::built`, hidden, is a step `#[step_builder]` made from a
  trait's method (decision 38): taken as a step by hand is, but shown and pinned as its pin
  function's call, `deposit(…)`, each argument apart, noting the `use` it needs; the pin function
  returns a `Step`, so a typed pin and one by name replay alike, and mix in one `.example([…])`.
  A step's arguments are an `Argument` (`argument`) in each place: a domain, a range, `Handles`,
  `from_state(…)` or a tuple of them, its marker parameter the compiler infers keeping the
  domains' blanket implementation apart from the others'. What a step draws, a domain's value or
  a handle (`Kept`), is what it shows and pins, resolved to its value when it's taken, from the
  run's own `handles::Pool`, which `keep` and `drop` reach through a thread-local while a step is
  taken (decision 105). When a step draws handles or from the state, the steps are drawn as the
  run takes them (decisions 106 and 167): a try's draw (`Domain::draw_for_check`) draws nothing
  but asks for the try's source (`Source::lending`), which the run lends to the check once the
  value is drawn and takes back after it (`Source::lent`, `Source::returned`, `source::Lent`), so
  `play` draws each step from it on the one state `start` made, its precondition checked before
  its arguments, takes it there once, and draws none after the run ends; the spans of the steps
  end however the run does (`source::Opened`). `#[step_builder]` pins its steps through `banking_step`'s functions,
  `deposit(account(1), 1_i64)`, and the pin line's `use` names the module from `crate` when the
  test binary is the trait's crate. Every step is taken by a future that borrows the state
  (`play::Taking`): one that returns is taken when it's called, its future ready; an async step,
  `Steps::step_async` or a step builder's `async fn` (R37), as its future is polled, so `play`
  awaits each. `play::take_on` takes one inside the pool's and `record`'s scopes, entered for each
  poll (`handles::Taking`, `threads::Recording`). Steps with an async step are `Steps<S, Awaits>`,
  `Steps<S>` being `Steps<S, Returns>`, and `.check()` and `.follows(…)` ask for
  `EveryStepReturns`, whose diagnostic says to use `.check_async().await`, so the refusal is a
  compile error. Steps drawn as the run goes are drawn in the try's play, so an async step is
  awaited before the next is drawn, timed by the try's deadline; `Domain::draw`, for the draws
  outside a try (a corpus entry re-keyed, `.exhaustively()`, the explain phase, a redraw to show),
  draws them on a state of its own, each drawn twice from the same choices, once to keep and once
  to take there, polled once, and one not ready ends the run there.
- `threads`: steps on threads (decisions 39, 40 and 109). `shared_steps` (`threads::script`) takes
  steps over a state the threads share, each `Fn(&S, …) + Send + Sync`, their arguments `Send` and
  `Clone`, as a run is played on every schedule; `.threads(n)` (`property::threaded`) draws each
  try's steps, each with its part before it, 0 for the steps taken first, so shrinking moves a step
  off the threads by lowering one choice. `play` runs a run on every schedule within 2
  preemptions, fewest first, up to 1,000 (`explorer`, CHESS's bounded search, depth first), and
  `searched` says what a pass searched. `schedule` is proptastic's own scheduler: the first steps
  on the test's thread, then real threads from `pool`, kept from one schedule to the next, passing
  a baton under one mutex and condition, so one runs at a time; a thread asking for a lock another
  holds waits, none able to go on is a deadlock, named lock by lock, and one that reaches no point
  for 10 seconds is stuck, left running holding its `Arc` of the state, as a thread can't be
  stopped from outside. `points` is the one door into it, `Points` (R13), a function for each
  operation `proptastic::sync`'s types stand before, each nothing off a schedule; `locks` is what a
  schedule knows of the locks it met: their names, numbered when two share one, and who holds
  each, one writer or many readers. A wait on a `Condvar` lets its lock go until a notify, the
  first to wait woken first, and a timed one's time runs out when no thread could go on.
  `interleaving` shows what a schedule that went wrong did, a
  column per thread, locks taken and let go with nothing between on one line, and pins it, `[first(
  […]), thread([…]), …]`. A failure's `Played` is one thread's `Trace` or an `Interleaving`; a
  deadlock, a stuck thread or an invariant keys its bug. `recorded` is `record(value)`, a slot on
  the step's thread while it runs; `linearizer` is Wing and Gong's search for an order of a
  schedule's steps that keeps real time and gives each step its ending one at a time, with Lowe's
  cache keyed by the state's `PartialEq` when the steps are `.compared()` (the `stateEquality`
  binding); `noorder` says why none fits (decision 111): what each thread saw, the orders tried,
  the furthest four lined up, and which steps overlapped. Steps that draw handles or from the state
  are drawn by a try's first schedule, from the try's source lent to its check (decision 167):
  each first step taken on the schedule's state as it's drawn (`schedule::scheduled_drawing`, and
  `tasks::play::drawn_played` on tasks), a thread's steps drawn on it and not taken, and every
  later schedule plays the run as drawn; their handles are resolved from the first steps' pool
  when the threads start, so what a step on a thread keeps or drops no other step sees. Drawn
  outside a try, the first steps are taken on a state of their own.
- `sync`: std's `Mutex`, `RwLock`, `Condvar`, `Once` and atomics, which the code under test takes
  by `cfg(proptastic)` (R13, decision 65), each std's off a schedule and, on one, calling
  `threads::points` before what it does: a lock named by where it was made, from
  `#[track_caller]`, or by `lock_of(name, value)`, whose `lock(name)` is `lock_of(name, ())`
  (decision 129, R32), an atomic's operation by its place. A guard let go as a panic unwinds
  poisons its lock, as std's does, and the interleaving says so (D5). Decision 65's test kit is
  `tests/races.rs`: each race found the same way twice and held against its capture.
- `tokio`, behind the feature of that name: `tokio::sync`'s `Mutex`, `RwLock`, `Notify`,
  `Semaphore`, `mpsc`, `oneshot` and `watch`, and `spawn`, which the code under test takes by
  `cfg(proptastic)` (R41). Each is tokio's inside, and derefs to it; an operation that awaits
  first awaits a `Point`, which inside a task the executor polls waits once, woken at once, naming
  itself to the executor through `threads::tasks::hooks`, a thread-local set for each poll, so
  another task may go on there. `spawn` there hands the future to the executor, which plays it
  beside the steps' tasks, a column of its own, until they're done; anywhere else it's
  `tokio::spawn`. A step taken one at a time, first or by the linearizer, is polled by
  `hooks::Accompanied`, which plays the tasks it spawns beside it and hears no points.
  `threads::tasks::alone` is what a play under `.check()` noticed of a runtime around it: a wake
  deferred, seen at a second look, or a task that spins, which refuse the check.
- `model`, `json` and `following`: following a model (decisions 33, 36 and 37).
  `property::follows` is `.follows(model, answer)`, which runs the property as `.check` does with
  a check that asks the model, and `.unreachable(…)`. `model` starts a `command(…)` or `lean(…)`
  model, a process once a property, Lake's program found in `models/lean` (`PROPTASTIC_MODELS`),
  and speaks its JSON lines. A `lean(…)` program that can't start skips the property (decision
  179, E35) unless `CI` or `PROPTASTIC_MODEL_UNAVAILABLE_SKIP=off` says fail: libtest can't skip a
  started test, so it passes with no tries and no event, its line written to the process's stderr
  past libtest's capture; `model::version` is a Lean model's version when it gives none, its
  Lake package's or a hash of its sources. `json` is a model's JSON over serde's data model
  (E15), never `serde_json`'s: whole numbers as their digits, at any size, and a set marked by
  `json::set` or `Set` compared as one. `following` counts each outcome, and after the tries
  fails an outcome that never came up, with the seed (decision 77), before a pass says what it
  followed and its event names the model. `tests/lean.rs` builds `tests/lean`, a Lake project, with
  a real `lake build` and follows its program by path and by name; CI's Lean job installs Lean
  and sets `PROPTASTIC_TEST_LEAN=required`, so there it never skips.
- `tla` and `models`: following a TLA+ spec (decisions 34, 36 and 37) and building the models
  before the tests (E31, D10). `property::stateful`'s `.follows(spec(…))` runs the steps with a
  `steps::Watch` that `tla` makes: it reads TLC's graph (`tla::graph`), its values as data
  (`tla::value`, which compares the code's serde values with the spec's, E30), and after every step
  checks the step reached a state the spec's edge for it, named by `last`, reaches. A step it
  doesn't allow ends the run, keyed on the spec's name, and its failure says, once shown, which of
  the config's invariants (`tla::config`) the state keeps, by TLC (`tla::invariants`, `tla::tlc`,
  E18). `tla::followed` is Java's `Followed`, ported: the module that adds `last` to a spec's
  `Next`, and the one TLC dumps its graph from. `models::build` runs it and TLC on each spec in
  `models/tla` and writes its graph beside it, then `lake build` in `models/lean`;
  `models::check` fails while a graph there isn't TLC's. A spec with a config and no graph is
  followed by TLC traces (decision 110) instead: `tla::traces` keeps each run's steps
  (`tla::traced`), and once the runs are done `run` asks its floor whether TLC
  (`tla::traced_spec`, which writes one module of every distinct step) allows them all; if not,
  the tries run again, each step judged as it's taken, and a failure's detail comes from one more
  TLC run (`tla::traced_step`). `tla::Route` is either way's watch, floor and claim.
- `shrinking`: a failing input replayed once, flaky if it passes (decision 18), then shrunk unless
  `PROPTASTIC_SHRINK=false` says, keeping only candidates that fail as the same `bug`: both panics
  at one place or with one message shape, or both returned `Err`s of one shape.
- `shrink`: Java's shrinker, pass for pass (`delete`, `lower`, `gather`, `wide`, `everyday`), over
  `typed` choices: each with its bound, the draws' `spans`, which a replay for the shrinker
  records, and, where `.edges(…)` found an edge, the plain choices of the same value, so a
  counterexample is ordered by its value (`simpler`), and a plain value that is an edge shrinks
  among the edges. Fewer characters past printable ASCII come first, known by a character's bound
  (decision 43), and `everyday` swaps one for as many `a`s as its UTF-8 bytes, as `len()` counts
  them (E17).
- `report`: what a failure says after the check's own message (decisions 13 to 15, 19 to 21): the
  header, then the counterexample, the pin line, `failed at`, `replay`, `rerun` and `saved` (R6), keys
  right-aligned on the colon, stacked when a value passes the width (`COLUMNS`, else 100). A
  closure's parameters can't be named when it runs, so a draw is named by its `.named(…)` label
  (`domains::labelled`) or by `#[proptastic::property]`, which reads the check's pattern as the
  test compiles and passes the names in a hidden `.draw_names(&[…])`; else it's bare (E8,
  decision 141). The run resolves each draw's name once, and `Shown`, `fails for any` and the
  sizes table say it.
- `rerun`: the command that runs the one test again (decisions 14, 16 and 63, E3), from the test
  binary's id: `cargo test -p <package> --lib -- --exact <path>`, `--test <stem>` and the rest, or
  nextest's `-E 'binary_id(…) & test(=…)'`, after `PROPTASTIC_SEED=0x…`; the CLI's
  `proptastic run --only='<id>' --seed=0x…` under `PROPTASTIC_COMMANDS=proptastic`. None where it
  can't tell, or the chain fixes the seed. And the `replay` line's, with `PROPTASTIC_REPLAY=pt1_…`
  or `--replay=pt1_…` in the seed's place, printed where neither the pin nor the seed brings the
  input back, or on every failure under `PROPTASTIC_TOKENS` (decision 226).
- `colour`: `PROPTASTIC_COLOR`'s choice (decision 22, E5), `auto` colouring the test's own
  terminal unless `NO_COLOR`, `TERM=dumb`, an agent or a mutant's run, and where `FORCE_COLOR`,
  `CLICOLOR_FORCE` or `CARGO_TERM_COLOR=always` asks; and the painter, which adds mutastic's SGR
  codes to the shapes it knows in plain text, so stripping them gives the text back byte for byte.
- `agent`: a failure for a coding agent, `PROPTASTIC_AGENT`: the verdict, the rules, then the
  plain failure fenced as data under a random token.
- `log`: `PROPTASTIC_LOG`'s tab-separated line, appended for each property run.
- `source_form` and `form`: `SourceForm`, how a value is written for people and as the Rust
  source of its pin line (E6, decision 30), with `#[derive(SourceForm)]` from `proptastic-macros`
  and a note naming a tuple struct's fields (decision 35); `written`, the values a domain's
  `.written_as(…)` noted while a failure's pin line is written, found again by their type and
  their `Debug` wherever they end up (decision 95); `by_domain`, how a domain writes its values,
  `Writes` (decision 127): proptastic's own by their type, and a list, set, map or option through
  its parts' domain, so a property over another crate's type, which the orphan rule keeps from
  being a `SourceForm`, is written by its `.written_as(…)`; `Form`, a value written out, broken
  over lines as rustfmt breaks a call when it's too wide.
- `files`: where one property's files go and which it writes, through `proptastic-files` (D12):
  `PROPTASTIC_EVENTS=false` writes no event or manifest line, `PROPTASTIC_REPLAY=false` neither
  replays nor saves, and a write that fails never fails a test. The run's stamp, drawn once a
  process.
- `place`: proptastic's directory, `PROPTASTIC_DIR`, else `target/proptastic` in the workspace's
  target directory, found from `CARGO_TARGET_DIR` or the test binary's path (E4).
- `identity`: which test the property runs in, from the name libtest gives the test's thread
  (`path::name`), after its test binary's id and a space (decision 116), or the property's own
  `.id(…)` where there's none; `at` from `for_all`'s `#[track_caller]` (E2).
- `binary`: the test binary's id as nextest names it, `bank::transfers`: `NEXTEST_BINARY_ID`, else
  `CARGO_PKG_NAME` and the test binary's own name, matched with the package's targets from its
  `Cargo.toml` and cargo's layout; the file `for_all` was called from tells a binary from a library
  of one name, by the `mod` lines `proptastic_files::modules` follows (decision 125).
- `settings`: every `PROPTASTIC_*` variable the contract lists, read and checked as each property
  starts, a blank one as not set (E1); the seed (decision 11), the tries and the profile are acted
  on now, the rest held for the slices that act on them.
- `attempt`: one try, its panic caught and kept quiet by one hook for the process that's quiet
  only on a thread inside a try (RS1), which keeps where it panicked; a discard, saying what
  discarded it (`assume`, `a filter`), and `CheckResult`, which lets a check return `()` or a
  `Result`.
- `checker`: how the run calls the check. The run, from the examples to shrinking and the redraws,
  is written `async` over a `Checker`, whose one method runs a try as a future: a check that
  returns is `Synchronous`, its futures ready on their first poll, so `.check` drives the whole run
  with one poll under a waker that does nothing (`now`), with no runtime. A check that waits,
  `.check_async(async |x| …)`, is `Asynchronous`, and the run's future is handed to the test's
  runtime to await (R36, decision 137). What a try sets on its thread, `classify`'s labels,
  `target`'s scores and a pin line's notes, is a `Scope` entered for each poll of the try and left
  after it (`within`), so a task the check spawned, run between the polls, isn't the try's
  (decision 138). A try's draw (`Domain::draw_for_check`) returns, and is measured and caught;
  steps drawn as the run goes are drawn in the check, from the try's source, lent to it. An async
  try still
  waiting after 10 seconds of the wall clock is dropped and fails as stuck (R39): `deadline` keeps
  one thread for the process that wakes each try at its deadline, so it needs no runtime, and a
  paused runtime's clock can't hide it. The test's identity and the wait are read where
  `.check_async` is called, on libtest's thread, never in the future.
- `stuck`: how long a thread of steps or an async try may wait before it's stuck, 10 seconds, or
  shorter in proptastic's own tests of a stuck one.
- `source` and `domain`: the choices a try draws, each with its bound, at random or replayed from
  `proptastic-files`' `Choices`, a 128-bit index as two of them (decision 87); `Domain`, which
  draws a value from them, with `.map`, `.filter`, `.flat_map` and `.edges`; and `IntoDomain`,
  which lets a range or a tuple go where a domain goes (R1, R3).
- `domains`: the domains, each drawing the choices Java's draws for the same value, so a
  counterexample's choices are one input in both editions. `whole` orders a range's integers from
  0 outwards, 0, 1, -1, 2, -2…, by an unsigned key that keeps their order, so every width from
  `i8` to `u128` draws by one law; `integers` and `doubles` bound them by the words of decision 8;
  `sizes` reads `of_size(…)`; `collections` draws `Vec`, `HashSet`, `HashMap` and `Option`, a flag
  before each element; `strings` draws `String`s, a flag before each character, each character
  one choice, its place in strings' order (`characters`: printable ASCII, the controls, then the
  rest), an alphabet's evenly, and `alphabets` names eight; `matching` reads a regex with
  `regex-syntax`, the `regex` crate's parser, into alternatives, repeats and classes, refusing what
  draws no character, and checks each draw with `regex` (decision 42); `bytes` draws `Vec<u8>`,
  after an edge's choice kept with itself as its bound (`Source::edge`), and `bytes::encoded` its
  base64 and hex, encoded from the bytes, and the text a strict decoder refuses; `picks` has
  `booleans`, `elements`, `one_of` and `weighted`; `combinators` the domains made from others, and
  `domain` and `domain_of` (R4); `identifiers` draws Luhn numbers, IBANs, ISINs and ISBN-13s as a
  body and then its check (`checks`), and `.mistyped()` one character off, which the check catches
  (decision 98).
- `internet`: the `internet` module (decision 94), built on the public words alone as a user's
  domain would be: `ip_addresses`, `domains`, `emails` and `urls`, each a value drawn by
  construction in its profile, so whatever a failure shrinks to is in it too, and the forms that
  take the test's own top-level domains or hosts, `domains_under`, `emails_at` and `urls_at` (R4).
- `paths`, behind the `paths` feature (E32): the `paths` module (decision 120), path text under a
  `PathProfile`, each name an ordinary one or, one in four, a hostile one from the profile's rules
  (`rules`), each hazard a rule that draws a name from the ordinary one before it and says the
  choices it draws one from (`hazards`, `names`), so an edge is drawn as its plain path and shrinks
  as one; `paths_under` takes the profile (R4).
- `arbitrary`: `Arbitrary` and `any::<T>()` (R5), each standard type drawn as its word draws it
  (`standard`, `collections`, the BTree kinds by type alone, D3), and a struct or an enum of
  yours by `#[derive(Arbitrary)]`, whose field tokens, `Trade::QUANTITY`, name a field for
  `.with(…)` (E25, D7). Each draw hands every type a `ByType` (`by_type`), which carries the
  fields given their own domains, keyed by their struct's `TypeId` and their place, so a `with`
  reaches its field at any depth; and how many ways back into a type that holds itself the draw
  is, so an enum past 4 levels draws only the variants that end it, a collection a quarter as
  many each level, and an `Option` `None` (Java's `ByType`). `Parts`, the types a type holds,
  refuses a `with` whose field is never drawn.

## The coverage probes

`proptastic-probes` is what a coverage-guided search reads, from a test binary built with the
compiler's sanitizer coverage on stable: `-Cpasses=sancov-module` at level 3, with inline 8-bit
counters, the PC table and trace-compares (RS2, `spikes/rs2-coverage-on-stable`). It defines every
callback such a build can call, as a link fails with one missing, and is never instrumented
itself, or each comparison callback would call itself.

- `callbacks`: the C functions LLVM names. The two init callbacks run before `main`, from each
  module's constructor, and hand their regions to `regions`, which keeps each once: macOS hands
  the binary's one region over once for each codegen unit. The comparison and switch callbacks
  keep what they see in `compares`, only while armed.
- `counters`: the counters read safely, a word at a time where aligned: `counters()`, `snapshot()`,
  `reached()` and `reset()`; the PC table; and `loaded()` and `edges()`, the branches loaded and
  reached that count: the PC table's entries the linker kept, less those `owned` says are
  proptastic's, and including std's code inlined into the workspace's crates for their own types.
  A probe is its counter's index, valid for one build (R22).
- `symbols` and `owned`: decision 165. proptastic's engine is generic, so it's compiled into the
  crate under test and instrumented with it, as is std's code compiled for its types: 19,765 of
  the 20,454 branches the fuzzing page's reader loaded. `symbols` reads the test binary's functions
  by hand, from a 64-bit little-endian ELF file's `.symtab` or a 64-bit Mach-O file's
  `LC_SYMTAB`, and `owned` leaves out each PC table entry whose function's v0 name names one of
  proptastic's crates, as its path or in a type it was compiled for; the wrapper builds with v0
  names, which 1.85's default isn't. Where the symbols can't be read, a Windows binary among
  them, every probe counts, and `fuzz` says the count is the test binary's.
- `features`: decision 66's buckets, read from a count that wraps at 256 (R22), and `Features`,
  each counter at a bucket, which says whether an input reached anything new.
- `wrapper`: which crates the `RUSTC_WORKSPACE_WRAPPER` instruments, every one cargo hands it but
  proptastic's, build scripts and proc macros, and the flags. `tests/instrumented.rs` is such a
  wrapper for `tests/fixture`, and checks on Linux, macOS and Windows that its counters move.
- `coff`: on Windows MSVC, the markers that bound the counters' and the PC table's sections,
  which link.exe doesn't make.

## The files a run leaves

`proptastic-files` reads what the library writes, writes it for the Rust library, and starts no
process. The manifest, the events and the counterexamples are in proptastic's directory in the
build's output, which `proptastic-hosts` will find; the corpus and the proposals are under the
project. Each reader and writer takes the directory it reads or writes. A writer writes a whole
file beside the old one and moves it into place, so a reader never sees half of one.

- `manifest`: `properties.json`, every property a run started, and where its `forAll` is (`at`).
  `record` puts a property's line in its place, test processes taking turns under `lock`'s lock
  file: made with `create_new`, removed when dropped, and taken from a dead process by age, as
  std's `File::lock` is past the library's MSRV.
- `events`: each property's last event, `events/<name>.json`. An event is the CLI's run's when
  it started at or after the CLI started the host (`Event::started_since`), never by a file's
  time. `write` writes one, `Event::line` as its line, what a reader can't see escaped.
- `escaping`: which characters a value, a pin line or an event escapes (decisions 17 and 101),
  from a table of Unicode 16.0.0's Cc, Cf, Cs, Co, Cn, Zl and Zp, never the toolchain's own
  data. The table is written from Unicode's `DerivedGeneralCategory.txt`, kept in `unicode/`, by
  `BLESS=1 cargo test -p proptastic-files escaping`, and the tests hold it to that file and the
  contract's `escaping`.
- `modules`: the source files a Rust crate's root reaches through its `mod` lines and their
  `#[path]`, read a line at a time: the library tells a binary's unit tests from its library's of
  one name by it, and the CLI which test binary a changed source is built into (decision 125).
- `name`: the name of every file and folder named after a property, an event's, a
  counterexample's and a corpus's, made from its id or its corpus key by the contract's one rule
  (decision 90): safe on every system, and no other property's.
- `counterexamples` and `id`: the counterexample a run saved, with the `id=` the library wrote;
  `read_all` skips a file it refuses, and says which, as the contract counts it as none saved.
  An id is made once and kept (decision 67), so it's trusted, never worked out again from a
  property that may have been renamed; `id::compute` gives decision 52's id for a file that has
  none, from its `choices=` text as written. A file with a `format=` line or a malformed `id=` is
  refused. `save` is the one place ids are made: saving the same choices again keeps the id.
- `token`: a replay token, `pt1_`, the check of the property and its choices, and the choices with
  no bounds, read and written to the contract's grammar, one spelling for each (decision 226).
- `choices`: the choices' text, to the contract's grammar: read exactly, refused otherwise, and
  written with every bound.
- `corpus`: each property's directory, its entries in the library's order, their hashes, and the
  domains' fingerprint that marks one stale; `describe`, `add` and `rekey` keep it, and
  `measured` writes mutastic's record of which entry caught which mutant.
- `fuzz`: the inputs a coverage-guided search kept, `.proptastic/fuzz/<name>/`, each a
  `choices=` line in a file named by its choices' hash, as the Java worker writes them; at most
  `PROPTASTIC_FUZZ_KEEP`, the least useful dropped first (decision 99).
- `folder`: the project's `.proptastic/`, given its `.gitignore` the first time the CLI or the
  library makes it (decision 97).
- `proposals`: `.proptastic/proposals.yaml`, in mutastic's proposals' shape, read leniently and
  written as `proptastic.proposals/v1` says (decision 68).

Within v1 the events and the manifest only gain fields, so the readers ignore a field they don't
know, and an event with a reason they don't know is `Event::Other`. The tests are stricter:
`tests/schemas.rs` keeps a copy of each schema, checked against the pinned contract's SHA-256,
closes every object in it, and reads every fixture through the crate and back to the same JSON;
what the proposals' writer writes is the closed proposals schema's, and what the library writes,
in `proptastic`'s `tests/files.rs`, the closed events and manifest schemas'. `tests/java.rs` reads
files the Java library wrote, and `tests/store.rs` saves each golden id and corpus name.

## The contract

proptastic's contract, `contract/v1.json` in proptastic/proptastic, states what every edition and
the CLI share. It's kept here as a copy at a pinned commit
([contract/README.md](contract/README.md)), and `crates/proptastic-cli/tests/contract.rs` checks the
CLI against it: the copy against its pin; the commands, options, variables, exit codes and error
codes against the CLI section; the help's layout, proptastic's and each command's; and each of the
contract's `errorCases`, run against the binary, to its exit, code and first line, its `run-failed`
the events schema's. It also holds the readers to the contract's counterexamples section, Rust's
`goldenIds` binding (E23): each golden id, each golden corpus entry name, and each of the choices'
texts read, written back or refused. `tests/docs.rs` holds `docs/commands.json` and
`docs/reference/commands.md` to the declarations (`just docs-output` writes them again).

`crates/proptastic/tests/contract.rs` holds the library to the same copy, as Java's `ContractTest`
holds Java's. Every contract word Rust has is a public name in snake case, and every public name is
a word, a type, an item of a Rust difference, or one of Rust's own in `tests/contract/ledger.rs`,
which also lists the words not built yet and the test that holds each binding and difference Rust
has. The public names are read from the sources as rustfmt lays them out
(`tests/contract/surface.rs`), since rustdoc's JSON needs a nightly toolchain. Each entry the
contract marks implemented for Rust must be held, and one it still marks pending that is held is
printed for the contract to catch up (`just contract` shows it). The conformance scenarios run in
child processes, their reports masked and compared with the contract's, and their files validated
against the schemas, whose copies are held to the pinned hashes. The settings and the golden ids,
corpus names and file names go through the library's own reader and store, in the unit tests of
`settings` and `files`.

## Test tiers

Every test is in one of two tiers. A **unit** test starts no process (cargo, the CLI, a build
tool, a model, TLC, git), opens no connection, never sleeps or waits on the clock, and writes only
under a temporary directory or the build directory; it may read the checked-in fixtures. Every
other test is an **end-to-end** test. Size decides, not intent: a test that calls a helper that
starts a process is an end-to-end test.

- The end-to-end tests are each crate's one test crate, `tests/e2e/main.rs`, whose modules are
  inside `mod e2e`; or, where a test needs a crate's private items, or runs its own test binary
  again for a test beside it, a `mod e2e` beside them. Either way each one's name has `e2e::` in it.
- `just test-unit` runs the unit tier, `cargo test -- --skip e2e::`, and `just test-e2e` the
  end-to-end tier, `cargo test -- e2e::`. Plain `cargo test` runs both, as mutation does.
- `cargo xtask tiers` (`xtask/`, `just tiers`, in `just check` and CI) holds each test to its
  tier: it reads every test, and the functions it calls in the workspace's own crates, and fails
  on a unit test that can reach a banned call, saying the way there, and on an end-to-end test
  that can't. Its rules, and the closed list of exceptions with the reason for each, are in
  `xtask/src/tiers/rules.rs`: the binaries that are their build's `rustc` (`searched`,
  `instrumented`), and the `docs` crate, whose pages show its tests' names, so its tests that run
  a model keep their names and places and the tiers run them by name
  (`cargo xtask tiers --skips`). A write inside an `if` that reads an environment variable is a
  bless mode's, which no tier's recipe may set; and an `#[ignore]`d test is in neither tier, so it
  says why, or an end-to-end test runs it again.

