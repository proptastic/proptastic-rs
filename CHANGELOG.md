# Changes

What changes from one release of proptastic's Rust edition to the next, written as changes land. The
newest come first. That's the full record: a release's notes on GitHub are a few highlights, written
for it in `release-notes/`.

## Unreleased

What's merged since the last release waits in [`changes/`](changes/), one file for each entry,
until the next release gathers it here.

## 1.4.0 (2027-01-01)

### Breaking changes

- **proptastic-files reads the C# edition's files, and `Edition` is `#[non_exhaustive]`.** The
  manifest and events the C# edition writes name it `csharp`, which `Edition::Csharp` now reads. A
  `match` on `Edition` that lists every edition no longer compiles: give it a `_` arm. This breaks
  a 1.x API on purpose: an exhaustive `Edition` could never gain an edition without a major
  release, the family gains editions, and the enum is how the CLI reads them, not an API anyone
  else is known to match on. Marking it non-exhaustive now means the next edition is no break.

### Security

- **Nothing proptastic hands a build tool can be swapped by another account.** `run` and `fuzz` wrote
  the script Gradle runs, and read the class path Maven gave, at a name in the shared temporary
  folder that anyone on the machine could guess. Someone else with an account there could put their
  own file at that name first, and have it run as you. Each is now in a new folder only you can
  open, as is what TLC runs on.

### Additions

- **`proptastic` runs C# properties.** In a folder with a `.slnx`, `.sln` or `.csproj`, or below
  one, the commands run the C# edition's properties through `dotnet test`: every test on a first
  run, then each property by its test's full name, `--filter-method` where every test project is
  xUnit v3's on the Microsoft Testing Platform and a `--filter` expression elsewhere, with the
  settings as variables. The files are read from each test project's `bin/proptastic`, so `explain`
  and `corpus` read a C# project as any other, `explain`'s advice naming `.Edges(…)` and
  `.Example(…)`, and `example` pins a counterexample as `.Example(…).Via("proptastic: <id>")`, built
  first with `dotnet build`. `--edition=csharp` and `--host=dotnet` choose it.
- **`fuzz` searches C# properties in their test apps.** On the Microsoft Testing Platform, fuzz
  builds the tests with `dotnet build` and searches each property in a process of its own, its
  test project's app started for that test alone and armed through `PROPTASTIC_FUZZ`, answering as
  the Swift and Rust test binaries do. The C# edition counts no branches yet, so the search is
  unguided, each input drawn at random, and the first line says so. On VSTest, whose test projects
  aren't apps fuzz can start, it runs host rounds of `dotnet test` and says why.
- **`fuzz` counts the branches a C# search reaches.** After the build it copies each test app's
  folder to `bin/proptastic-cover` and rewrites the code under test there with probes, by the
  `proptastic-cover` tool in the Proptastic package, so the project's own build is left as it was.
  The search then runs in the copies, and the first line and the summary name the assemblies it
  counts branches in. Where the restore found no Proptastic with the tool, or the tool refuses,
  fuzz searches the apps as built, unguided, and the first line says why.
- **`example` pins an F# counterexample.** It wrote only into C# sources, so an F# property's
  counterexample had to be pasted by hand. In a `.fs`, the pin is the failure's own, `|> example
  ((* totalInCents *) 1L, (* people *) 2)`, then `|> via "proptastic: c8f834ece"`, on a line of its
  own after the pipeline's last example, else after its `forAll`; steps over several lines go in
  whole, and a pipeline on one line is broken to take it. `--remove` takes out all its lines. Where
  `dotnet` isn't on the PATH, an F# project is now said to be one.
- **A stateful test can visit every state of a small model.** `.in_every_state(state)` takes every
  step from every state, in place of random runs, and a pass says so: `passed in every state: 90,
  the furthest 7 steps in`. The states nearest the start come first, so a failure is short. Say what
  the next step depends on, as a value that can be compared; the test fails if it sees that leaves
  something out, or if there are too many states to visit. `.omnistatewise(state)` is the same by
  another name (decision 223).
- **A search of every state can be given more runs.** `.in_every_state(…).limit(1_000_000)` visits
  a model that 100,000 runs, the limit unless it says, don't cover. The failure that runs out
  names it.
- **A failure no pin or seed can bring back prints a replay token.** Where the input has no source
  form, or came from a saved counterexample, the corpus or a coverage-guided search, a `replay:` line
  holds the input itself: `PROPTASTIC_REPLAY=pt1_50f2b393_1_0_1_z3 cargo test … -- --exact …`, or
  `proptastic run --only='…' --replay=pt1_…`, in every edition. It runs that one input, on any
  machine, and is refused if it's from another test or the test's domains have changed. Every
  `property-failed` event for an input has it, as `token`, and `PROPTASTIC_TOKENS=on`, or
  `proptastic run --tokens`, prints it on every one (decision 226).

### Changes

- **Steps written as an enum get tries for each variant.** A stateful test makes 500 tries for each
  step it can take, but the values of `steps_of(…)` counted as one step however many variants there
  are, so such a test made 1,000 tries where the same steps by name made 500 each. Each case its
  domain picks between now counts: a derived enum's variants, `one_of`'s parts, the variants among
  `elements`. A test of three or more makes more tries, so takes longer and can find a failure it
  missed; `.tries(…)` still wins. An enum with an `Arbitrary` written by hand still counts as one.
- **Stateful tests find bugs that need one step many times over.** Each try picked its steps from
  all of them, so a run of nothing but `put`, long enough to fill a buffer, hardly ever came up. Now
  a quarter of the runs leave some steps out, each kept or not as a coin falls. A buffer that breaks
  at its ninth item, seldom found before, is found from every seed tried; a bug that needs every
  step takes at most a third more tries. A stateful seed draws other runs than it did; saved
  failures, corpus entries and pins replay as before (decision 222).
- **A property spends less time on what it never shows.** The choices each try drew were written out
  as text, though only a saved failure needs them, and `.in_every_state(…)` wrote out each run's
  steps as well. Both now wait until something reads them. A model of 2,701 states that took 17.2 s
  in a debug build takes 12.9 s, and 2.6 s in place of 3.7 s in a release build.
- **A long search of every state is about 14 times faster, and holds far less.** Past 100,000 runs,
  `.in_every_state(…)` has a run walk on to the next step not yet taken, in place of starting
  another: a shop of up to 100 gold, 80,601 states, takes 16 seconds and 106 MB, from 3 minutes 35
  seconds and 2.3 GB. It visits the same states, and a failure still takes the fewest steps
  (decision 225).
- **A passing property takes a fraction of the time.** In a debug build, as `cargo test` makes, 100
  tries of a list of integers take 1.3 ms in place of 15.9, a filtered integer 0.8 ms in place of 22
  and a string 1.7 ms in place of 9.9. A pass counted its draws' values one by one to see whether
  `.exhaustively()` could check them all; now the first few say when there are too many. A test
  binary's other properties no longer slow each one down, either: 300 of one try each take 0.2 s in
  place of 1.5 s. The same seed draws the same values.
- **A stateful test writes its steps out only when it fails.** Each step was written as text, and as
  the source that pins it, as it was drawn, though a passing run shows neither. 200,000 random runs
  of a two-step model take 1.0 s in place of 2.3 s in a release build, and `.in_every_state(…)` on a
  model of 2,701 states 0.6 s in place of 2.0 s.

### Fixes

- **The installer says `proptastic run` works in a Swift project.** On macOS and Linux its last line
  named Gradle, Maven and cargo only, though `run` has driven SwiftPM and Xcode since 1.2.1.
- **Large numbers that overflow when added shrink to the smallest pair.** Two `u64`s whose sum goes
  past `u64::MAX`, or a list of `i64`s past `i64::MAX`, could stop at two huge numbers, as shrinking
  ran out of tries on small gains. It now ends at `1, u64::MAX`, whichever seed found it. Such a
  failure's counterexample changes, and so does its id (decision 212).
- **A budget no longer lets a property pass without a try.** Where `PROPTASTIC_BUDGET` ran out
  before the first try, as a short one could on a busy machine, the property passed having checked
  nothing. At least one try now always runs (decision 213).
- **Big numbers shrink to the smallest that fails.** A `BigInt` or an `i128` that had to stay under
  1,000 often stopped at a number like `9223372036854774840`, as shrinking ran out of tries stepping
  down two at a time. It now ends at 1,000, whichever seed found it. A value found at an edge, such
  as the largest decimal, also shrinks sooner beside other large numbers. Such a failure's
  counterexample changes, and so does its id (decision 215).
- **A C# property of a fixture whose type argument is generic itself runs.** For NUnit's
  `Deep<Int32,List<String>>`, or a fixture of an array, `Box<Int32[]>`, the CLI's `--filter` named
  the class as no test is named, so it selected none of its tests; it now names it as NUnit does.
- **A Swift binary that traps at once is still replayed and found.** fuzz and `run` took a
  running file marked `crashed` as this search's only when the file system stamped it at or after
  the search began, but Linux stamps files by a clock that moves a tick at a time, so a try that
  trapped within a few milliseconds of the start was missed and called the binary's failure. A
  running file stamped up to a second before the start now counts.
- **`fuzz` searches coverage-guided on Linux with Swift 6.4.** Swift 6.4 builds a package with
  Swift Build, which makes a `<Target>-test-runner` for each test target instead of one
  `….xctest`, so fuzz found no test binary and ran host rounds. Each property now runs in its own
  test target's runner, or in the package's `….xctest` with Swift 6.3 and before.
- **A value's own `Debug` can't hide anything in a report.** A line feed or an invisible character
  in a `Debug` written by hand, such as U+202E, which reorders the text after it, was printed as it
  is, in a value and in a stateful test's state. It's now escaped, as a string's text already was.
- **Two numbers that start at different minimums shrink to the smallest pair.** One from 1 and one
  from 0 that overflow when added could stop at two huge numbers, as shrinking only moved an amount
  between numbers with the same range. It now also does where both have the same type and the same
  maximum and neither goes below 0. Such a failure's counterexample changes, and so does its id
  (decision 216).
- **A C# property file edited since the last run runs again on xUnit v3 before 4.0.** On the
  Microsoft Testing Platform, `run` selected the properties and a changed file's class together by
  one `--filter` expression, which xUnit v3 refuses before 4.0, so the build stopped with exit 5
  and `run` said it failed before any property ran. It now names the class's methods,
  `--filter-method 'Bank.NewTests.*'`, which every xUnit v3 takes.
- **`--at` says C#'s `ForAll` on C#.** A line with no property on it was refused as having no
  `forAll`, Java's word; on a `.cs` file it now says `ForAll`, as Rust's says `for_all`.
- **`fuzz --cover` names the assemblies counted on C#.** It was never given to `proptastic-cover`,
  so on C# it changed nothing. Its comma-separated names are now the assemblies rewritten with
  probes, in place of the projects the tests reference.
- **`fuzz` starts an xUnit v3 app whose runner is the testing platform.** A C# project that sets
  `UseMicrosoftTestingPlatformRunner` makes its xUnit v3 test app the platform's whatever starts
  it, so the `-method` fuzz selected a property by was refused, the app printed its help, and fuzz
  said the test binary failed. Such an app is now given `--filter-method`, read from the project
  and the `Directory.Build.props` above it.
- **`run --statistics` shows what `Classify` counted.** It only set `PROPTASTIC_STATISTICS=on`,
  and the library printed the counts in the test's own output, which `dotnet test`, and most
  builds, hide on a pass, so nothing was shown. The summary now has a `Classified` section, each
  property's counts read from its event, pass or fail.
- **A counterexample no longer says `_` for a value where part of it mattered.** A list of versions,
  each made from a major and a minor number by `domain_of`, could print `[_]` when only the minor
  didn't matter, though `["0.0"]` passes. It prints `["1.0"]` now (decision 217).
- **A C# pin of steps on threads goes after `.Threads(…)`.** An example of steps on threads is
  `Thread(…)`s, which only the chain after `.Threads(n)` takes, and the pin went in after the
  `ForAll(…)` line, before it, where it didn't compile. It now goes after `.Threads(…)`, as Rust's
  does, and a line that goes on past it, `.Threads(2).Tries(50).Check();`, is broken after it to
  take the pin.
- **A pin that doesn't compile says the build's errors.** It quoted the build's last lines, where a
  project's analyzer warnings could bury the error that mattered; the compiler's errors are now
  kept before other lines, and said alone, each once.
- **`proptastic example` adds the `using static` a C# typed pin needs.** A step builder's pin,
  `.Example(Write([0, 0]))`, calls methods of the generated `<Name>Step` class, and the pin went in
  without the `using static` its failure's note names, so it didn't compile and was taken out
  again. The using now goes in with the pin, after the file's last `using`, else above its
  `namespace`, marked `// proptastic: <id>`, unless the file or the project's global usings have
  it; `--remove` takes the usings it marked out with the file's last pin.
- **`fuzz` names an input that never returns.** A Rust check that looped for ever held its search until
  the time ran out, and without `--for` it never ended, with nothing said of the input. Now an input
  that runs for more than a second ends the search: it's written to `fuzz/hang-<hash>` in
  proptastic's directory, and `fuzz` says which property it was and goes on with the others, as on
  Java. A try that's waiting, and steps on threads, keep their own 10 seconds. The command line reads
  the same from a Swift or C# test process.
- **A property that fails a health check is no longer said not to have run.** A property that
  failed a health check, gave up or was stopped leaves no result behind, and `proptastic run` said
  the build ran no test by its name and to delete the manifest, which changed nothing. It now says
  the property started but ended before its tries were done, and that the build's output says why.
- **`fuzz` names the input that crashed a C# test process.** Where one ended the process, `fuzz` said
  that the test binary failed, with its last lines, and not on what. It now says which file the
  input is in too. Java's worker already had its crashes said.
- **A property that fails with no counterexample is recorded as a failure.** One that failed a
  health check, gave up, or never reached a case it had to check wrote no result, so `proptastic
  run` said the build had failed and exited 3. The library now writes an event for it,
  `property-inconclusive`, with why and the whole message. `run`, `explain`, `example` and the
  reports show it as a failed property, and `run` exits 1. A library from before this still has the
  old message.
- **`explain` says when a failure came from its saved counterexample.** A saved counterexample runs
  before any try, so one that failed again read "after 0 tries". It now reads "on its saved
  counterexample", as the failure itself does.
- **A thread failure whose steps never overlapped says why it can still fail.** It ended with `no two
  of the threads' steps overlapped`, which reads as no race at all. It now goes on to say that the
  steps ended otherwise when run again in that order, so they use something outside their state,
  such as what every run shares, a clock, a random number or the thread they run on (decision 219).
- **`run` runs an F# project.** It looked only for a `.slnx`, `.sln` or `.csproj` depending on
  `Proptastic`, so from an F# project's folder it walked up to a solution above it and ran what
  that held, and an F# project's own solution had "no project in it" that depended on proptastic.
  It now runs a `.fsproj` as a `.csproj`, the nearest first, and takes a reference to
  `Proptastic.FSharp`, its package or its project, as depending on proptastic. An F# test named
  with spaces, `splitting a bill keeps every cent`, which its id writes with a `_` for each, is
  selected by its own name, so its rerun line runs it.
- **`--only` takes an F# test's name with its spaces.** Its id writes each space with a `_`,
  `Codec.Tests.HeaderTests#any_bytes_read_as_a_header_or_none`, and `--only`, `--skip` and
  `explain` took only that spelling of the id, though a failure names the test as it's written.
  They now take a C# property's id, or any of its names, with spaces or with the id's `_` for
  each: `Codec.Tests.HeaderTests#any bytes read as a header or none` too. A name as it's written
  still wins over another property's spelled the id's way, and one that two properties' names
  are, so spelled, asks for an id.
- **A .NET build that fails for want of a test runner says how to fix it.** From the .NET 10 SDK,
  xUnit v3 4.0's tests don't build for VSTest, so `run` and `fuzz` stopped with the build's own
  error, or nothing after it. They now say what to put in `global.json`:
  `{ "test": { "runner": "Microsoft.Testing.Platform" } }`.
- **A build that fails no longer says a property is gone.** When the build failed before a property
  could run, `proptastic run` also said the build ran no test by its name, and to delete the
  manifest if it was renamed. It now says only that the build failed, and names what didn't run
  where other properties did.
- **A step is picked as often wherever it's declared.** With more than four steps, a stateful test
  picked the first four more than the rest, so a bug in the steps declared last could take twenty
  times as many tries to find. Each is now as likely as another (decision 222).
- **Install says how to uninstall the command safely.** It said to remove `~/.local/bin`, where
  other tools keep their commands too. Delete `~/.proptastic` and only our link in
  `~/.local/bin`
- **`--help` says when exit 3 is given.** It's when the build, or a test that isn't a property,
  failed and no property did, whether or not properties ran. It said only before any had run
- **The `↳` line keeps the bracket a statement starts with.** Dividing by zero in
  `(items + per_page - 1) / per_page` was shown as `items + per_page - 1) / per_page`
- **A pass never suggests `.exhaustively()` where it would refuse.** Its hint, `this draws 40 ways`,
  counted as many ways as there were tries, holding each in memory, so a long run could name more
  than the 100,000 `.exhaustively()` runs. It now counts no further than those.
- **Date-times and instants shrink past midnight.** A check that fails from part way through a day,
  such as `instants()` saved as 32-bit seconds, which breaks at 2038-01-19T03:14:08Z, stopped
  shrinking at the next midnight, 2038-01-20T00:00:00Z. It now goes on to the earliest time that
  fails, in `date_times()`, `instants()`, `.in_zones(…)` and `.in_serials(…)`. What a seed draws is
  unchanged, and saved counterexamples and replay tokens bring back the same input.

### Internal

- **Numbers are checked against the contract's own model.** The contract says how a failure writes a
  number at its type's bound, `u64::MAX`, and that rule is now also a program with its promises
  proved. CI draws 10,000 numbers of each of the 12 types, half at the rule's edges, and compares.
- **The Swift tests run on proptastic-swift 1.3.0.** The three Swift packages the CLI's tests build
  were pinned before Swift named a property by its suites, `Balances/sharesAreFair()`, so the tests
  and the run page's output now expect those names, and a new test holds that a Swift property is
  still chosen by its test's name alone and its innermost suite's.
- **Scenario C11, `assume` in a step.** The contract's new scenario pins a run whose first step
  assumes and doesn't hold: the step is skipped, the run goes on, and the failure lists the two
  steps taken. The conformance test's masks now take a fact stacked under its key, as a stateful
  failure prints it.
- **`just bench` times a property's run.** It runs the scenarios every edition of proptastic times by
  the same names, each in a process of its own, and prints its first check and the median of those
  after it. `just bench list` picks some, `--release` builds optimised and `--slow` adds those that
  take minutes.

## 1.3.0 (2026-12-24)

### Additions

- **A property whose Lean model isn't built is skipped, not failed, off CI.** Where Lean isn't
  installed or `lake build` hasn't run, a property following `lean(…)` makes no tries and writes
  no event, so `run` lists it among those that didn't run. libtest can't skip a test once it has
  started, so the test passes, and one line naming the model, its program and `lake build` goes
  to the process's stderr, past libtest's capture, where `cargo test` shows it beside the test's
  `ok`. Under `CI` it fails as before, so a pipeline can't go green with a model unchecked;
  `PROPTASTIC_MODEL_UNAVAILABLE_SKIP=on` or `off` chooses either way. A model that starts and
  then goes wrong, and a `command(…)` model that can't start, still fail.
- **The commands show the name a test is shown by.** Where a Java test has JUnit's `@DisplayName`
  or a TestNG `@Test`'s `description`, or a Swift test `@Test("…")`, `explain`, `example`, `corpus`
  and the reports show it after the property's name, quoted as a string of the test's language:
  `SortTest#keepsSizeNamed ("sorting keeps every element")`. `--only` and `explain` take it as a
  property's name. The manifest and the events carry it as `displayName`, a field added within
  v1; libtest gives a Rust test none (decision 180). proptastic-files reads it with
  `manifest::read_display_names` and `events::read_display_name`, rather than as a field of
  `manifest::Property` or `events::Stamp`: code using the crate may build those structs whole,
  and a new field would break that build within 1.x.
- **`PROPTASTIC_BUDGET` takes ISO-8601's durations, as Java's does.** `PT2S`, `PT1M30S`, `P1DT2H`
  and `PT0.5S` are budgets now, in any case, beside `500ms`, `2s`, `1m` and `1h`, so a budget set
  for a Java build works on a Rust one. A duration below zero is refused, as no budget can be.
- **`fuzz --for` and `PROPTASTIC_HEARTBEAT` take ISO-8601's durations, as the budget does.**
  `--for=PT30M` and `PROPTASTIC_HEARTBEAT=PT30S` read as `30m` and `30s` do, in any case, as Java
  reads them, so one duration works for every edition and every setting that takes one. A duration
  of no time or below zero is refused, as `0m` was; `PROPTASTIC_HEARTBEAT=0` is still none.
- **The API reference shows each word at work.** On docs.rs, each word of the vocabulary has an
  `# Examples` section where it's declared, from `for_all` and `.check` to the domains, their
  bounds and sizes, the identifiers and the internet's, run as a doctest by `cargo test`, and the
  crate's page opens with a quick start. A doc comment's link to an item that isn't there fails
  `cargo doc` (D9).
- **The API reference says when a function panics, and what its errors mean.** Each public
  function of `proptastic` and `proptastic-files` that can panic has a `# Panics` section, and each
  that returns a `Result` an `# Errors` section, as docs.rs readers look for them: a bound that
  leaves nothing to draw, an id that isn't one, a lock a panicking thread poisoned, a file that
  can't be read. Clippy's `missing_panics_doc` and `missing_errors_doc` hold every new one to it.
- **A spec with no graph is followed by TLC traces (decision 110).** Where a spec has more states
  than a graph holds, `BigCounter.tla` beside its config and no `BigCounter.dot`, `.follows(spec)`
  keeps each run's steps, and once the runs are done sends each distinct step to TLC in one job.
  If TLC doesn't allow one, the runs are run again, each step judged as it's taken, so the first
  run that took it fails there and shrinks as any failure does, saying what the spec allowed,
  what the code did and which invariants its state keeps, as a graph's failure does. A pass says
  `followed spec BigCounter sha256:685ac333 on 1,000 runs (TLC traces: 7,228 steps, 19 distinct)`,
  then the actions and the share that left the model. The state must give every variable the
  spec declares, and a number past TLC's 32-bit integers leaves the model. Without
  `PROPTASTIC_TLC` the steps are counted but not judged, and the pass says so.
- **docs.rs links running examples of following a model.** `.follows(model, answer)`, `command`
  and `lean` link an integration test each that follows a model as a project of yours would: a
  model in any language, a binary of the package's, and a Lean model Lake built. A model starts a
  process, which a doctest doesn't, so these run as tests, in CI, Lean's where Lean is installed.
- **A failure shows the line it failed on.** `assert_eq!` says `left` and `right`, not what they
  were, so a failure said what was compared but not what was asserted. A failure now leads with
  the line of your test the check panicked on, read from its source, then the panic's own
  message: `↳ assert_eq!(sort(&xs).len(), xs.len())   sort.rs:19`. A statement over several lines
  reads as one, and one too wide for the output is cut with `…`. A panic in another crate's code
  or the standard library's adds nothing, and nor does a file that can't be read (decision 191).
- **A failure leaves out what didn't matter, and says how its draws relate.** A shrunk
  counterexample is small, but small isn't relevant: `Trade { symbol: "", side: Side::Buy,
  quantity: 2, price_in_cents: 0x4000_0000 }` doesn't say the symbol and side played no part. The
  explain phase now draws each field of a struct or tuple and each element of a list afresh, as it
  draws each value, and leaves out those the failure holds for any of: `Trade { quantity: 2,
  price_in_cents: 0x4000_0000, .. }`, `[_, _, 0]` (decision 192). A named draw that follows an
  earlier one of its type, equal, one more, one less or negated, is said by it where the failure
  holds whatever the earlier one is: `a = 0, b = a + 1` (decision 193). Shrinking brings two draws
  drawn alike together where that still fails and is smaller, so `a = i32::MAX, b = i32::MIN`
  shrinks on to `a = 0, b = 1`. The pin line keeps every value, and `PROPTASTIC_REDRAWS=0` turns
  both checks off.
- **You can see that a search covers what you meant.** After the line that says which search it
  runs, `fuzz` says how many of your properties it searches and what ends each one's search:
  `searching 6 of 214 properties, 5m each`.
- **Search or run some of your properties without listing them.** `--only='*RoundTrip*'` chooses
  every property with an id or a name the pattern matches, where `*` is any run of characters, and
  `--skip='*Slow*'` leaves properties out, whatever `--only` and `--at` choose. Both work on `run`,
  `fuzz` and `corpus`, on every edition. A property called exactly what you typed still wins, and a
  pattern that matches nothing, or a `--skip` that leaves nothing, is an error. Quote a pattern, as
  a shell reads `*` itself.
- **`run` says when a `require` label's share couldn't be told.** A property passes when its tries
  can't tell whether a label came up often enough, and only the library's own output said so. Now
  the pass's line in the summary names the label, a line below gives its count and which way it
  leans, the agent format says the same in a `note:`, and `run-finished` lists the properties
  under `incomplete`.
- **`explain --format=jsonl` has a [schema](https://docs.proptastic.io/reference/schemas/#explain).**
  Each line says `proptastic.explain/v1`. For a test renamed since its last run, `event` is `null`
  and `replacedBy` names the test at its line now, so a tool never reads an old pass as a last run.
- **`PROPTASTIC_NUMBERS=decimal` writes every number in decimal.** A failure names a number at its
  type's bound, `u64::MAX`, and writes one near a power of two in hex. To compare a failure with
  another tool's, or with numbers you've written down, ask for decimal: the counterexample reads
  `18446744073709551615` and the pin `18446744073709551615_u64`. The default is `named`, as before
  (decision 206).
- **`recursive(…)` draws values that hold others like them,** such as JSON, folders and expressions.
  Give it a domain for the leaves and a closure that makes a value from its branches:
  `recursive(numbers, |inner| domain_of((inner.clone(), inner), add))`. Every draw ends, and stays
  small. Where a branch depends on where it is, tell it: `recursive_from(height, |left, inner| …)`
  draws each branch from `inner(left - 1)`, so a balanced tree comes out balanced. A failure shrinks
  further than the same tree drawn by hand: its shape can change, a level lower or a branch in place
  of another, and the rest of the tree stays as it was (decision 207).
- **A test on threads can follow a model:** `.threads(2).follows(|| Box::new(Plain::new()))`, and
  on tasks, `.tasks(2).follows(…)` and `.follows_async(…).await`. Steps on threads were compared
  with the same steps taken one at a time on the code, so a step that's wrong on one thread as well
  passed. Give a plain version of the state, with no locks, and what each step recorded must also
  fit some order of the steps on it. Races are found and said as before, and a failure that only
  the model shows says it isn't one (decision 209).

### Changes

- **The `slow` warning names the work that's slow.** Drawing is seldom slow for its sizes: it's
  usually costly work in a `map`, `filter` or `flat_map`, such as hashing a password, which each
  try and each shrink candidate pays again. The warning said only to bound the sizes. It's now laid
  out as `nondeterministic`'s, with the seed and the rerun line, and says to look for that work
  first: do it once, outside the domain, or in the check. Bounding the sizes comes second.
- **A property in a nested module is named from its outermost one.** An event's `property`, a
  report's `name` and the commands named `tests::inner::keeps_size_deep` as
  `inner::keeps_size_deep`, so two `inner` modules in different outer ones shared a name; they now
  name it by its whole path within its test binary. `--only` and `explain` take that form, and
  still take `inner::keeps_size_deep` and the function's name when one property has it. A Java
  property is named from its outermost class, `NestedTest$Inner#keepsSize`, and a Swift one from
  its outermost suite, `Outer.Inner/keepsSize()`. Only that text changes: the id, what a seed
  draws, saved counterexamples and the corpus are as they were (decision 180).
- **A failure only a few inputs cause shrinks to the nearest one.** `for_all(dates::<Date>())`
  failing on the month ends `+ 1.month()` clamps shrank to 2001-01-29 from about two seeds in three,
  and stopped at a 31 May from the rest; a year failing every 400th stopped at 1200, 2000 or 2800
  about two times in three. Both now reach 2001-01-29 and 400 from every seed tried, at about 20%
  more shrink runs (decision 182). A seed draws the same inputs as before, but the counterexample it
  shrinks to, its pin line and the counterexample it saves can differ: a rerun line printed before
  this release finds the same failure and may report a smaller one.
- **A failure under a strict filter shrinks to the least value the filter keeps.**
  `integers::<i32>().filter(|n| n % 10 == 0)` failing over 100 shrank to `110` from 22 of 300
  seeds; it stopped at `150` and the like from some and past 10,000 from about two in three, as a
  value the filter rejects read to the shrinker as a pass. Once the other passes are stuck, each
  value a filter drew is now lowered by a binary search whose candidates draw the filter's attempt
  again after them, one higher each time, so one run finds the least value at or above a candidate
  the filter keeps. It reaches `110` from all 300, alone or in a list (decision 183). A filter that
  keeps fewer than one value in a hundred can still stop short. A seed draws the same inputs as
  before, but under a filter the counterexample it shrinks to, its pin line and the counterexample
  it saves can differ.
- **A stateful property makes 500 tries for each step it can take, and at least 1,000.** A bug in
  a stateful test needs a few steps in an order, and 100 tries seldom drew them: the guides' race
  of three orders comes up about once in 300 tries, and 100 tries found it from 84 of seeds 1 to
  300; at the 2,000 its four steps now make, from every one (decision 185). Steps of an enum,
  `steps_of(…)`, are one step, so they make 1,000. A property that says `.tries(n)`
  and `PROPTASTIC_TRIES` win as before, the `nightly` profile makes ten times the
  new default, steps on threads or tasks keep 100, and a property of values keeps 100. What a seed
  draws is unchanged: a stateful property's first 100 tries are the ones it drew before, so every
  printed rerun line still reproduces its failure; the tries after them are new, and a property
  that calls `target()` begins its targeted tries later, a quarter of the way into its new count. A
  `.follows(spec(…))` pass now says it followed the spec on its new count of runs.
- **A draw with no name says which of how many it is, and how to name it.** Where a failure named
  a draw it has no name for by its place, `value 2`, under `fails for any:`, in the `sizes` table
  and in events, it now says `value 2 of 3`, so you needn't count the counterexample's values to
  find it. A failure of two or more draws, one with no name, ends with a line saying how to name
  one: the first with no name that `fails for any:` names, else the first with no name, `! value
  2 of 3 has no name: put #[proptastic::property] beside #[test] to name each by the check's
  parameters, or name its domain with .named("…")`. Under the attribute, where the check's
  parameters bind the draw to `_` or a pattern that isn't a name, it says `name it in the check's
  parameters, or name its domain with .named("…")` (decision 190). A stateful test, a property
  of one draw and one whose draws all have names print no such line. What a seed draws is
  unchanged, so every printed rerun line still reproduces its failure (decision 187).
- **A number at its type's bound reads as the bound's name.** A whole number at its type's largest
  or least value, or 99 or fewer from it, prints as Rust names it, `u64::MAX`, `i32::MIN + 2`,
  `usize::MAX`, on the counterexample line and the pin line alike, where it printed
  `18446744073709551615`. One within one of a power of two from 2^17 prints in hex, its digits in
  capitals and in fours: a `u64` of 2^32 − 1 is `0xFFFF_FFFF`, pinned as `0xFFFF_FFFF_u64`. A
  number of five digits or fewer prints as before, so an `i8`, a `u8`, an `i16` and a `u16` never
  change, and an event's `values` keep every number in decimal. The pin line still compiles to the
  value that failed. What a seed draws is unchanged (decision 188).
- **`fails for any` tries each draw's simplest value first.** A draw that fails only from some
  threshold up was named by `fails for any` though it mattered: five waits of 0 to 100 ms that must
  add up to less than 9 ms shrank to `[0, 0, 0, 0, 9]` and said `fails for any: waits`, as hardly a
  fresh five adds up to less. Each draw is now tried at its simplest value, five 0s here, before
  it's drawn afresh, so the waits mattered, and the failure prints `waits = [_, _, _, _, 9]`
  (decision 197). It costs one try more for each draw. A seed draws the same inputs and shrinks to
  the same counterexample as before, and its pin line is unchanged; only the `fails for any` fact,
  and the parts it no longer hides, can differ.
- **A night of fuzzing no longer ends at its first bug, and a bug it finds fails every run until
  it's fixed.** With `--for` or `--tries`, a find ends its own property's search and the others
  go on, sharing the time it left; the exit is still 1. Each find goes into the property's corpus,
  which every run replays, so a pull request with that corpus fails on it too;
  `PROPTASTIC_CORPUS_RECORD=false` keeps finds out. A property that already fails, on a pinned
  example, its saved counterexample or an input in its corpus, is said and not searched: with
  nothing new found, `fuzz` exits 3. `report.json` lists both, as `fuzz.found` and
  `fuzz.alreadyFailing`. With neither `--for` nor `--tries`, the first find still ends the search.
- **Failures shrink further where two things must change at once.** Numbers one apart, `(59, 60)`,
  reach `(10, 9)`; an index into a list drops with the element before it, `[0, 5, 0, 0, 0, 1]` to
  `[1, 0]`; an amount moves from one number to the next; and a tree's branches swap. The public
  [shrinking challenge](https://github.com/jlink/shrinking-challenge)'s eleven failures now each
  end at one answer, from every one of 300 seeds. Such a failure's counterexample changes, and so
  does its id (decisions 193 and 202).
- **Two lists or records that depend on each other shrink the same in every edition.** From `[1]` and
  `[2]`, which must stay one apart, Java reached `[0]` and `[1]` where Rust and Swift stopped; for two
  records it could be the other way round. Each now tries both ways. Such a failure's counterexample
  can change, and so its id (decision 193).
- **More failures shrink to the smallest, in fewer runs.** Numbers that only have to stay in order,
  such as a search tree's keys, drop to `1`, `2`, `3` in one step, where each went down a notch at a
  time. A number can also go down as a later one goes up, so a failure that needs `b = a + 1` ends at
  `a = 0`, not `a = -1`. A failure near a clock change ends at the same date from almost every
  seed. Such a failure's counterexample changes, and so does its id (decision 203).
- **A failure in one module no longer hides the others.** Gradle and Maven stop at the first module
  that fails, so `proptastic run` left the properties after it unrun, and on a fresh machine unknown
  to `fuzz`. Where several modules or test tasks run, it now passes Gradle `--continue` and Maven
  `--fail-at-end`. Maven still leaves out a module that depends on the one that failed. Cargo and
  Swift already ran them all.
- **Failures in nested structures, such as a parser's terms, shrink further.** Deleting one part can
  leave a number after it off by one, such as a variable that counts the scopes around it. Shrinking
  now deletes the part and moves that number by one together, where each alone made the failure go
  away. Such a failure's counterexample changes, and so does its id (decision 204).
- **The `pr` profile makes each property's own tries.** It ran the corpus and then 10 random tries,
  whatever the property said, and 10 is too few: over 278 pairs of a property and a planted bug,
  10 tries found 45% and 100 found 74%. Now it runs every corpus entry and then the property's
  tries: `.tries(…)`, else 100, and 500 a step for a stateful property (decision 208). To keep a
  pull request's run as short as it was, set `PROPTASTIC_TRIES=10`; to hold back only the slow
  properties, set `PROPTASTIC_BUDGET`, `2s` say.

### Fixes

- **A bound after `.excluding(…)` keeps what it left out.** A domain such as
  `integers::<i32>().excluding([0]).at_least(-5)` could draw 0, and shrink to it: a bound written
  after `.excluding(…)` built the range again and dropped the values it left out, without a word.
  It now keeps them, one outside the range before as well, so it draws what
  `integers::<i32>().at_least(-5).excluding([0])` draws, and a bound that leaves no value is
  refused, naming the domain as written. *Draws change* for integers bounded after
  `.excluding(…)`: the same seed draws other values. Bounds written first draw as before.
- **A step on a thread whose precondition doesn't hold draws no arguments.** Where the steps draw
  as the run goes, as they do when one draws handles or `from_state(…)`, a first step's
  precondition was checked once it was picked, and one that didn't hold drew nothing, but a step
  on a thread or a task drew its arguments anyway: a `from_state(…)` domain that relied on the
  precondition, such as `1..=balance` behind `.when(|account| account.balance() > 0)`, could be
  asked on a state it refuses. A thread's step is now checked as it's drawn too, on the state it's
  drawn on, and when its precondition doesn't hold it draws no arguments and isn't placed on its
  thread, so no failure, pin or step number shows it (decisions 106 and 109); a step that is
  placed is checked again when it's taken, as before. *Draws change* for steps on threads or tasks
  that draw as the run goes and have a precondition: the same seed draws other steps and values.
  Steps that draw only from domains draw as before.
- **A crash in a round of a Swift search is a find.** Where `proptastic fuzz` searches a Swift
  package by rounds of `swift test`, as on macOS, a try that trapped ended the round with no event,
  and fuzz said the build failed in a round, and no property did. fuzz now runs the crashed test
  once more, so the library replays the try in child processes, shrinks it and saves it, and
  reports it as the search's find, exit 1, with a line saying it crashed in a round.
- **A property that follows a model shrinks to the smallest failure.** An answer the model doesn't
  give printed both answers, so a shorter input that failed too said a message of another shape, or
  reached another outcome, and shrinking took it for another bug: the counter in Lean's guide
  stopped at 30 operations. Such a failure is now keyed on the model it follows, as Java's and
  Swift's are, and shrinks to Java's 4. A seed draws the same inputs as before, but the
  counterexample it shrinks to, its pin line and the counterexample it saves can be smaller.
- **A chain split over lines shows from its start.** A failure in a chain of calls rustfmt splits
  over lines showed only the last call on the line it failed on, `↳ expect("overflow")`. It now
  shows the chain from its receiver, `↳ price.checked_add(fee).expect("overflow")`, and so does a
  chain on one line after a `let` or in a closure.
- **An email at a long host stays within 254 characters.** `emails_at(hosts)` kept one character
  of local part however long the host, so at a host of 253 characters, which
  `domains_under(top_level)` and a test's own hosts can give, it drew an email of 255. Such a host
  now loses its leading labels, as `domains_under` drops them, until one local character fits
  (decision 194). It draws nothing more: a seed draws the same choices, and only an email
  at such a host is drawn differently, at a shorter host under the same domain.
- **A double prints as every edition prints it.** A failure wrote a finite `f64` or `f32` as Rust's
  `Debug` does, `1e-5`, `0.0001`, `10000000.0`, `5e-324`, where Java and the contract write
  `1.0E-5`, `1.0E-4`, `1.0E7` and `4.9E-324`, and rounded a tie up, `0.00024414063` for the `f32`
  2^-12, where Java takes the even digit, `2.4414062E-4`. The counterexample, `fails for any` and
  an event's `text` now write it as JDK 19's `Double.toString` does (decision 195); the pin line
  keeps Rust's literal, `1e-5_f64`. What a seed draws doesn't change, nor do counterexample ids,
  which come from the choices.
- **The `.exhaustively()` hint counts ways, not values.** A random pass over few enough draws
  hinted `this draws 258 values: .exhaustively() checks them all` for `one_of` a byte or one of
  its ends, though a byte has 256 values: it counts the choice sequences `.exhaustively()` would
  run, and two can draw one value. It now says `this draws 258 ways`, `1 way` for one (decision
  196).
- **A pass of every value counts ways, as the hint does.** `.exhaustively()` printed
  `passed every value, all 258` for `one_of` a byte or one of its ends, though a byte has 256
  values: it counts the choice sequences it ran, and two can draw one value. It now says
  `passed all 258 ways it draws`, `the 1 way it draws` for one (decision 198).
- **The help no longer says `CI` picks the `pr` profile.** `proptastic run --help` said a run in CI
  uses `pr` when no profile is given. It never did: the profile is `local` unless you set
  `--profile` or `PROPTASTIC_PROFILE`. The help now says so.
- **A download that meets a busy server is tried again.** GitHub or Maven Central answering with a
  429 or a 5xx for a moment ended the installers, `install.sh` and `install.ps1`, and the fetch of
  the agent `proptastic fuzz` guides Java with. Each now asks up to three more times, a second or
  more apart, before it says it couldn't.
- **`corpus --merge` copies in only the properties chosen.** `corpus --merge=DIR --only=NAME` copied
  every property's inputs. It now leaves out those of the properties `--only` or `--skip` does.
- **A step that takes a map can follow a TLA+ spec.** A `HashMap` or a `BTreeMap` given to a step
  never matched the function or the record in the spec's `last`, so the spec allowed no such step.
  It now matches by its keys' text and each key's value, and an empty map matches `<<>>`, which is
  how TLC prints an empty function.
- **`example` pins two counterexamples in one file without a run between.** A pin moves every
  property below it down a line, and `example` looked for the next one on the line its last run
  recorded, so it refused with "that line has no forAll( now". It now allows for the lines its own
  pins added, and `--accept` and `--prune` do the same for a proposal. Code moved by hand is still
  refused.

### Internal

- **A release waits for its API reference.** Once the crates are on crates.io, the release
  workflow asks docs.rs for the version's reference, at the address the contract names, longer
  apart each time, and fails after an hour without it (D7).
- **Each word is held to an example.** The contract test fails on a word of the contract's that
  has no example under `# Examples` in the doc comment of a public declaration spelling it, in a
  block rustdoc runs, and the doctests deny warnings but dead code (D9).
- **A release's GitHub notes are written for the reader.** They were its section of CHANGELOG.md,
  every change in the words of someone working on proptastic. Each release now publishes
  `release-notes/X.Y.Z.md` instead, a few highlights written in the release commit, benefit first
  and with no pull request or decision numbers, then a link to the changelog's section.
  `scripts/changelog.sh notes` fails without them, so the release workflow stops a tag before
  anything is built; RELEASING.md's "Release notes" says how to write them.
- **A pull request's mutants run in shares.** A crate with many mutants on a change's lines runs
  them in up to 6 jobs side by side, each held to the crate's baseline, and one `mutants` check
  passes when they all do, so a large change fits each job's 30 minutes. The jobs' caches no
  longer mix one crate's build with another's whose name starts with it. The Lean models' tests
  take turns on the models they build, as tests run in processes of their own raced each other.
- **The API reference no longer cites decisions by number.** Its pages said "(decision 120)" and
  "(E27)", from a contract docs.rs has no link to. The reasons stay and the numbers are gone, and
  CI reads the built pages so they don't come back.

## 1.2.1 (2026-12-18)

### Additions

- **`run` replays a Swift property that crashed its test.** A trap, an index out of range or a
  force unwrap of `nil`, ends a Swift test's process, so its property can't report the crash
  there. When a property's running file says its try crashed, `run` runs that test once more,
  with the same settings, and the library replays the crashing try in child processes, shrinks
  it there and reports it as any failure.
- **`example` pins a Swift counterexample in its chain.** The pin line goes after the chain's last
  `.example(…)`, else after its `forAll(…)` line, as in Java's; a chain `swift format` kept on one
  line is broken before its next call, the rest two spaces in. SwiftPM builds the tests first,
  `swift build --build-tests`, so a line that doesn't compile is taken out again.
- **`fuzz` searches a Swift package's properties, coverage-guided on Linux.** SwiftPM builds the
  tests with sanitizer coverage in `.build/proptastic-coverage`, and each property is searched in
  the package's test binary, inside `check`, as Rust's are; `--cover` names the modules whose
  branches count. Where the build fails or the system isn't Linux, `fuzz` says why and runs
  rounds of `swift test` instead.
- **`run` runs a Swift package's properties on SwiftPM.** A package whose `Package.swift` depends on
  proptastic's Swift library is run with `swift test`: every test on a first run, which registers
  the properties, then each property chosen by `--filter` and its id as an anchored regex, as the
  Swift edition's rerun line writes it.
- **`run` runs an Xcode project's properties with `xcodebuild`.** A directory with an
  `.xcworkspace` or `.xcodeproj` that depends on proptastic's Swift library, or a Swift package
  with `--host=xcode`, is run with `xcodebuild test` on this Mac: every test on a first run, then
  each property chosen by `-only-testing`. The settings reach the tests as
  `TEST_RUNNER_PROPTASTIC_*`, as only those reach a test under xcodebuild, and the library's files
  go to the project's `.build/proptastic`, where `explain`, `example`, `corpus` and `fuzz` read
  them. It builds in `.build/proptastic-xcode`, not Xcode's own DerivedData. A project with one
  scheme, or one named as the project, needs nothing more; otherwise name it once,
  `proptastic run -- -scheme <scheme>`, and later commands use it. Words after `--` replace the
  destination, the DerivedData folder, or what's built.

### Fixes

- **`run --only` on a property whose test the runner didn't select says so.** When the build passed
  and the host's filter matched no test, as a nested test the runner names otherwise can, the
  error advised deleting the manifest, though the property is there. It now says the test runner
  selected no test for it, with the command that ran, so the filter made from its id is the one
  to suspect; deleting the manifest stays the advice only if the test is gone or renamed.
- **`run --only` on properties of which the runner selected only some says why the rest didn't
  run.** The summary's `! didn't run` line, in the full and concise formats, and the agent's
  `note:`, advised deleting the manifest for a property named that the host's filter selected no
  test for, though the manifest has it. With `--only` or `--at` they now say the test runner
  selected no test for it, as the error does when none ran, so the filter made from its id is the
  one to suspect; deleting the manifest stays the advice only if the test is gone or renamed. A
  bare run says what it did.
- **A run's rerun lines name the host `--host` chose.** `proptastic run --host=maven` beside a
  Gradle build printed `rerun: proptastic run --only=… --seed=…`, which ran on Gradle, as the
  build files choose. Each line that runs a property again, in the summary, the agent and jsonl
  formats and the reports, now carries the `--host` typed, as `fuzz`'s `search again` line does.
- **`explain` says how sure a Swift pass is.** The Swift edition's events didn't say, and `explain`
  read that as a run with no random tries. The Swift library now writes `howSure` on a pass, and
  `explain` prints the same `how sure:` line and long form for it as for Java and Rust.
- **A crash in a Swift search is a find.** A guided search of a Swift package whose try trapped,
  as a division by zero does, ended its test binary with no answer, and `proptastic fuzz` said
  only that the binary failed, with no counterexample and nothing kept. fuzz now runs the binary
  once more for that test, unarmed, so the library replays the try its running file names in
  child processes, shrinks it and saves it, and reports it as the search's find, exit 1, with a
  line saying the signal that killed the binary, on which try, and what the runtime said.
- **A crash in a round of a Swift search is a find.** Where `proptastic fuzz` searches a Swift
  package by rounds of `swift test`, as on macOS, a try that trapped ended the round with no event,
  and fuzz said the build failed in a round, and no property did. fuzz now runs the crashed test
  once more, so the library replays the try in child processes, shrinks it and saves it, and
  reports it as the search's find, exit 1, with a line saying it crashed in a round.

## 1.2.0 (2026-12-12)

### Additions

- **`.non_canonical()` draws base64 cut off part way through a group.** It set a pad bit or got the
  padding wrong, but never left one character over, as `A`, `A=` and `AAAAA` do, so a decoder that
  dropped that character passed. Now it draws that too, and such a failure shrinks to `A`. *Draws
  change* for `.non_canonical()` base64: the same seed draws other texts. Counterexamples already
  saved replay the same text.
- **`target()` climbs much faster.** It changed one to three choices of the best try and hoped. Now
  it also joins the best try to another good one, takes whichever of the two has been paying off,
  and makes a change that helped again, twice as far each time. Over 200 seeds, a basket that must
  reach 15,000 of prices up to 1,000 is found in 100 tries from 92% of seeds, up from 22%, and a
  list of 60 in 400 tries from every seed, up from 2%. *Draws change* for a property with a
  `target`: after its random quarter, the same seed runs other tries.

### Changes

- **The generated `.gitignore` leaves the corpus out.** `.proptastic/.gitignore` now lists
  `corpus/` beside `fuzz/`: the corpus is a cache, so a new project doesn't commit it by accident,
  and machines each grow their own. A team that wants git as the corpus's channel removes the
  line; `proposals.yaml` stays where git sees it.
- **A long list shrinks to the fewest items, in order.** A failure of many items could run out of
  its 2,000 runs part way: a basket that must reach 15,000 of prices up to 1,000 ended at 35 items
  in no order. It now shrinks to fifteen 1,000s, and twenty different numbers to 0 to 19. A size
  picked by `flat_map` shrinks with the list it sizes, and what's left of a sum goes in one item,
  `[500, 1000]`. *Counterexamples change:* the same seed draws the same tries, but may shrink to a
  simpler input than it did.

### Fixes

- **`corpus --prune` keeps the fewest entries that catch every mutant, as it says.** It picked them
  greedily, so entries catching {1,2,3,4}, {1,2,5} and {3,4,6} kept all three where the last two
  do. A search now finds the fewest, the first in order on a tie. When no 16 entries catch every
  mutant it keeps 16 picked greedily and names the mutants they miss, and a search past 1,000,000
  steps says its cover may not be the fewest.

### Internal

- **Setup points git blame at .git-blame-ignore-revs.** git skips the commits listed there only
  when told to, and fails when the config names a missing file; `just setup` now sets
  blame.ignoreRevsFile where the file exists, so local blame looks past any reformat listed.

## 1.1.0 (2026-12-08)

### Additions

- **`proptastic` knows its five commands.** `run`, `fuzz`, `explain`, `example` and `corpus` are
  declared with every option the contract gives them, and `proptastic --help` and
  `proptastic <command> --help` are written from them. A mistyped command, option or value gets
  the family's error: what's wrong in your words, the one close name, and your line again to copy,
  on stderr with exit 2, and as a `run-failed` event under `--format=agent` or `jsonl`. A
  directory is routed by its build files: a Gradle or Maven build is Java's; a Swift build is
  refused until its edition is released, and a directory with two editions' builds asks for
  `--edition`. Each command's own work comes in the slices after this one.
- **`proptastic run` runs a Gradle build's properties.** The first run runs every test, through
  the build's wrapper with `--rerun`, and registers the properties it finds; later runs run only
  those, each by `--tests 'Class.method'`, or the ones `--only` (an id, the name a failure prints,
  or a method's name) and `--at` (the line a `forAll` is on) choose. The settings reach the tests
  as `PROPTASTIC_*` variables, with `PROPTASTIC_COMMANDS=proptastic`, so a failure's rerun line is
  `proptastic run --only='<id>' --seed=0x…`. The summary is made from the run's events: a line for
  each pass, a card for each counterexample with the `Next:` line, and the facts. It exits 0 when
  every property passed, 1 for a counterexample, and 3 when the build failed and no property did;
  a name or line that matches nothing is an error with the close name, never a run that passes.
- **`proptastic run` runs a Maven build's properties.** The first run is `./mvnw test` (`mvn`
  without a wrapper), or `verify` when a pom names Failsafe; later runs choose the properties with
  one `-Dtest`, each class's methods joined by `+` and the classes by commas, as Surefire reads
  them, and `-Dit.test` for Failsafe's. Each module's files are under its `target/proptastic`. A
  class that calls `forAll` and that Surefire doesn't include, as a `*Properties` class isn't by
  default, is named with the `<include>` that runs it.
- **`proptastic run` answers a tool or an agent in mutastic's shapes.** `--format=jsonl` writes
  `run-started`, each property's event, then `run-finished` with the counts, what didn't run, the
  warnings and each setting the build beat. `--format=agent` (or `PROPTASTIC_AGENT=1`) writes the
  verdict first, `note:` lines, then each failure fenced as data with what to run and
  `or propose:`.
- **`proptastic run` says when the build beats an option.** A build file's own
  `proptastic.tries`, seed or profile wins over `--tries`, `--seed`, `--profile` or `--replay`; the
  run compares what each property ran with and says so: `! the build sets proptastic.tries=1000,
  which wins over --tries=50`. A chain's `.seed(…)` is named the same way. Counts have their
  thousands separated, `1,000 tries`.
- **`proptastic run` runs each Gradle property under the task that ran it, by its project's real
  path.** A first run asks Gradle for the build's projects and runs every test task, so a property
  under `docsTest` is registered and later run there; a project whose directory isn't its path,
  `project(":app").projectDir = file("applications/app")`, is run as `:app`. Gradle older than 7.6
  runs with `--rerun-tasks`, as it has no `--rerun`. A property whose saved counterexample failed
  again no longer reads as the build overriding `--seed`.
- **`proptastic run` registers a property added after the first run.** A bare run also runs,
  whole, each test class whose source calls `forAll` and changed since its module's manifest, so
  a new property there runs and is registered: `registered 2 new properties: …`. A property the
  manifest has and the build didn't run is said plainly, `didn't run`.
- **`proptastic run` writes proptastic's own report.** Beside the build's test report,
  `build/proptastic/report/report.json` (`target/` on Maven) holds the run and, for each
  property, its verdict, its event as the library wrote it, its saved counterexample and its
  corpus, with what changed since the last report: `proptastic.report/v1`. `--report=json:PATH`
  writes it elsewhere, `--report=none` writes none, and the summary's `Reports` fact says where.
- **`proptastic run` writes its report as a page, and as SARIF.** `index.html` beside
  `report.json`, by default: the run and a card for each property in mutastic's look, offline and
  with no script. `--report=sarif` writes `report.sarif`, each counterexample an error at its
  `forAll`, for GitHub's code scanning and Jenkins' Warnings NG to annotate.
- **`proptastic explain` says what a run knows of a property.** Bare, it lists every property and
  how its last run went. With a property, a card in mutastic's shape: where its `forAll` is, the
  last run, how sure a pass is in full (the long form the library prints under
  `PROPTASTIC_EXPLAIN`), the model it followed and each outcome's share, what `classify` counted,
  the counterexample saved, the corpus and the proposals. With an outcome too, where it sits in the
  model, its share of the last run and the smallest input that reached it. It runs the property
  only when there's no last run of it, and exits 0 whatever it finds; `--format=jsonl` gives a
  line of JSON a property.
- **`proptastic example` keeps a counterexample as an `.example(…)`.** Bare, it lists the
  counterexamples saved and the examples proposed. `example ID` puts the failure's pin line in
  the property's chain with `.via("proptastic: ID")`, then runs the property alone with `--replay`:
  a line that doesn't compile is taken out again, else it says whether the example still fails or
  passes. `--propose --reason=WHY` records it in `.proptastic/proposals.yaml`, committed, for a
  person to `--accept`; `--remove` takes back a proposal or the line pinned, and `--prune` drops
  what no property has any more. With `CI` set it pins nothing, and a chain it can't edit is
  refused with the line to paste.
- **`proptastic corpus` shows, merges and prunes the inputs kept.** Bare, each property's entries
  and how many are stale, and the orphans, directories no property uses any more, each with its
  likely cause (`renamed tests? give them .id(…)`), never dropped unsaid. `--merge=DIR` copies in
  another corpus's entries, such as CI's, by name. `--prune` drops the orphans, keeps the stale
  entries that still decode under the domains as they are now (the library re-keys them) and
  drops the rest, keeps a minimal cover from mutastic's record in `PROPTASTIC_CORPUS_MATRIX` or
  says it needs one, and holds each property to 16 entries. It says `inputs kept`, never coverage.
- **`proptastic fuzz` searches for longer, coverage-guided where it can.** It asks the build for
  the tests' JVM and class path, and starts proptastic's fuzz worker on them with the agent
  counting branches in `--cover`'s packages (the properties' test classes' packages by default);
  `--workers=N` runs N at once. A counterexample ends the search with the library's own report
  and `Next: proptastic example c…`, exit 1; a search that finds nothing says what it searched,
  `searched 10s · 388,375 tries · 5 of 41 branches in codec · nothing found`, never a pass. Where
  no worker can start, a test JDK below 24 say, it runs the build in rounds and its first line
  says why. A hung input exits 3 and names the file it was written to; the report gains `fuzz`.
- **Ctrl-C stops `fuzz` and `run` cleanly, and colour follows decision 22.** The first Ctrl-C
  tells `fuzz`'s workers to stop, and it says what it searched and exits 130, the corpus kept;
  `run` waits for the build to stop and exits 130 with the command to run again. A second ends
  either at once. `fuzz` shows its progress in the terminal's tab where the terminal draws it, or
  as `PROPTASTIC_TERM_PROGRESS` says. Colour is never on with `NO_COLOR`, a `dumb` terminal, an
  agent reading or a mutant's run, `FORCE_COLOR=0` doesn't force it, and a `PROPTASTIC_COLOR` that
  isn't `auto`, `always` or `never` is refused.
- **`--help` links to the docs site.** Its `Docs:` line is `https://docs.proptastic.io/`, and each
  command's is its page there, `https://docs.proptastic.io/reference/run/`, not the pages' source
  on GitHub.
- **An installer, and a release for each system.** On macOS or Linux,
  `curl -fsSL https://proptastic.io/install.sh | sh`, or in PowerShell,
  `irm https://proptastic.io/install.ps1 | iex`, installs the latest release into `~/.proptastic`,
  checked against its `SHA256SUMS`, and puts `proptastic` on the `PATH`; run it again to update.
  Each release has the command for macOS, Linux and Windows, on Arm64 and x86-64.
- **`.proptastic/` ignores a search's inputs for you.** The first time `proptastic` makes the
  project's `.proptastic/` folder, writing proposals or merging a corpus, it writes a `.gitignore`
  there listing `fuzz/`, the same file the Java library writes. A `.gitignore` already there is
  never touched (decision 97).
- **The Rust library runs a property.** `for_all(domain)` in a `#[test]`, then `.tries(n)`,
  `.seed(0x…)`, `.id("…")`, `.example(…)`, `.examples(…)` and `.via(…)`, and `.check(|x| …)`, whose
  closure returns `()` or a `Result`, so `?` works in it. Examples run first, uncounted; the random
  tries are drawn from a stream keyed on the seed and the test function's name, and `assume(…)`
  discards a try quietly. A failure panics with the assertion's message, then
  `<test> failed after N tries (seed 0x…)`. Every `PROPTASTIC_*` variable is read and checked as
  each property starts, a blank one counting as not set: `PROPTASTIC_SEED` (`0x` and hex only, a
  `.seed(…)` winning over it), `PROPTASTIC_TRIES` and `PROPTASTIC_PROFILE` set the tries. A
  doctest, or any test whose name the library can't see, names its property with `.id(…)`.
- **The Rust library leaves the files the CLI reads.** Each property records its line in
  `properties.json`, test processes taking turns under a lock as nextest runs them, and writes its
  last event, stamped with the run and when it started, in `target/proptastic` in the workspace's
  target directory, or `PROPTASTIC_DIR`. A failing input is saved with its id, replayed first next
  time and deleted once it passes; the corpus in `.proptastic/corpus/` runs before the random
  tries, `PROPTASTIC_CORPUS_RECORD` adds each failing input to it, `PROPTASTIC_CORPUS_REKEY`
  re-keys stale entries that still decode, and a mutant's run with `PROPTASTIC_CORPUS_MATRIX`
  records what each entry caught. `PROPTASTIC_EVENTS=false` writes no event or manifest line.
- **The Rust library draws numbers and collections.** `integers::<T>()` for every integer type
  from `i8` to `u128`, `isize` and `usize`, and `doubles::<f64>()` and `doubles::<f32>()`, NaN and
  the infinities among them unless `.finite()`; bounded by `.at_least(n)`, `.at_most(n)`,
  `.greater_than(n)` and `.less_than(n)`, or by a range, `1..=100`, wherever a domain goes.
  `booleans()`, `elements([…])`, `one_of((…))` with `weighted(n, …)`, and `.edges([…])` of your
  own; `lists`, `sets`, `maps` and `optionals`, as `Vec`, `HashSet`, `HashMap` and `Option`, sized
  by `.of_size(…)`, which takes `3`, `at_most(50)`, `(at_least(1), at_most(50))` or `1..=50`, and
  `.non_empty()`; `.map`, `.filter` and `.flat_map`; and your own, named, `domain(|source| …)`, or
  combined, `domain_of((a, b), |(x, y)| …)`. Each draws the choices the Java edition draws for the
  same value, so a counterexample's choices are one input in both.
- **A failing Rust property says what failed and how to pin it.** Under the check's own message
  and the header, its facts align on the colon as Java's do: the counterexample, the pin line in
  Rust source that compiles where it's pasted, `.example(vec![0_i32, i32::MIN])`, where the check
  failed, and the event it saved. A value too wide for `COLUMNS` stacks the facts and breaks as
  rustfmt breaks a call. `#[derive(SourceForm)]` writes a struct or an enum as its literal, and a
  value with no source form pins its seed. The event and the corpus entry carry the input as
  shown, the pin line and where it failed.
- **A Rust property counts what it tried, asks for shares and checks its draws.**
  `classify(condition, label)` counts each try under its labels, printed as a table under a
  failure, or on a pass with `PROPTASTIC_STATISTICS=on`, and recorded in the events.
  `require(percent, condition, label)` asks for a share of tries: the run draws more, up to 64
  times its tries, while it can't tell; fails, with no counterexample, once a label is surely too
  rare; and says when its coverage is incomplete, or fails on it with
  `PROPTASTIC_INCOMPLETE=fail`, sure to `PROPTASTIC_CERTAINTY`. Health checks over the first
  random draws fail a run that discards most of them (`filter`) or draws over 10,000 choices for
  more than 1 in 4 (`large`), and warn when drawing is slow; `.allow(name, reason)` says one is
  fine.
- **The Rust library shrinks a failure.** A failing input is replayed once, then shrunk as the
  Java edition shrinks it, pass for pass, to the smallest input that fails the same way: a list to
  its fewest and smallest elements, a number to the boundary, both parts of a tuple, through
  `.filter` and `.flat_map`, and an edge of `.edges([…])` among the edges, then to any smaller
  value. The saved counterexample is the shrunk input, and the event counts the steps.
  `PROPTASTIC_SHRINK=false` turns it off. An input that passes when it runs again isn't shrunk:
  the failure says it passed when it ran again, with a `! flaky:` line. `PROPTASTIC_TRIES=0` runs
  the pinned examples, the saved counterexample and the corpus, and draws nothing at random. A
  property that gives up names what rejected its tries: `assume`, `a filter`, `sets(…)` or
  `maps(…)`. `.edges([…])` now needs values that are `PartialEq`.
- **A Rust property's id names its test binary,** `bank::transfers a_transfer_keeps_the_total`:
  the binary id as nextest names it, a space and the test's path, so a unit test and an integration
  test with the same path, or two packages' `tests/integration.rs`, never share a counterexample,
  an event, a corpus or a manifest line. It's `NEXTEST_BINARY_ID` under nextest, and worked out
  from the package and the test's file under cargo. The random stream and the failure's header go
  by the test function's name. `floats()` draws an `f32`, as `doubles::<f32>()` does, and a failure
  shows an infinite double as `Infinity`, as every edition prints it.
- **A Rust property checks every value, climbs toward a score and says which values mattered.**
  `.exhaustively()` on the chain runs every value of a small domain once, simplest first, in place
  of random tries, and a pass says `passed every value, all <n>`; draws with more than 100,000
  values are refused, a `require` share over every value is judged exactly, and a random pass over
  draws with no more values than it tried says how to check them all. `target(score)`, or
  `target((score, "label"))` for one of several, inside a check makes the tries after the first
  quarter climb from each label's best-scoring try, from the Java edition's own stream, and a
  pass's event records each label's best score. After shrinking, each draw is drawn afresh
  `PROPTASTIC_REDRAWS` times, 20 unless said, and a failure names the draws that fail whatever
  their value: `fails for any: value 2`, recorded as the event's `failsForAny`.
- **A Rust stateful test takes steps on a state.** `steps(Bank::default)` with `.step("deposit",
  (people(), amounts()), |bank, (to, amount)| …)`, `.when(…)` for the step before it and
  `.invariant("money is conserved", …)`, or `steps_of(start, domain, take)` for an enum's values,
  runs with `for_all(steps).check()`: each try draws up to 50 steps and takes them on a new state,
  skipping a step whose precondition doesn't hold or that calls `assume`, and checks every invariant
  at the start and after each step. A failure leads with the broken invariant, or the step's own
  message and `step 3 failed: withdraw("alice", 1)` (`threw` for a returned `Err`), shows the steps
  taken, shrunk to the fewest and simplest, the state after the last with `.show()` for a `Debug`
  state, and pins them as `.example([proptastic::step("deposit", ("alice".to_string(), 1_i64)),
  …])`, each argument typed exactly, or as the enum's values.
- **A Rust stateful test runs its steps on threads.** `shared_steps(Account::new)` takes steps over
  a state the threads share, each `Fn(&S, …) + Send + Sync`, and `for_all(steps).threads(2)` draws
  each try's steps for two threads, and some to take first, then runs them on every schedule with up
  to 2 preemptions, fewest first, up to 1,000 a try. proptastic's own scheduler runs one thread at a
  time, on real threads kept from one schedule to the next, and switches only before each step and
  each `lock("account")`, a lock that reads as `std::sync::Mutex` and is a plain one off a schedule.
  A schedule fails on a deadlock, named lock by lock; on a thread that doesn't come back in 10
  seconds, left running and said so; on a step's own failure, `step 1 of thread 2 failed:
  withdraw(60)`; and on an invariant broken after the threads' steps. A failure shows the
  interleaving, a column for each thread, and pins it as `.example([proptastic::first([…]),
  proptastic::thread([…]), proptastic::thread([…])])`; a pass says what it searched, `passed on 2
  threads, 100 runs (every schedule with up to 2 preemptions: 2,811) · no deadlock · held "never
  overdrawn"`, and how sure it is.
- **Steps on threads in Rust check the threads' answers fit some order of the steps.** A step says
  what it saw with `record(value)`, and each schedule fails when no order of the steps that keeps
  real time, taken one at a time on a new state after the same first steps, gives every step what
  it recorded and keeps every invariant; with `.compared()` on a `PartialEq` and `Debug` state,
  that order must also leave the state equal to the one the threads left, so a lost update shows
  even in steps that record nothing. The failure leads with `no order of the threads' steps, one at
  a time, gives what they saw`, then what each thread saw, the orders tried, the four that got
  furthest lined up, and which two steps overlapped; a pass adds `each fits an order of its steps,
  one at a time`.
- **The Rust library draws strings.** `strings()` draws `String`s, sized by `.of_length(…)` in
  characters, as `chars().count()` counts them, with `.non_empty()` and `.average_length(n)`;
  `.from("ACGT")` or `.from([alphabets::LETTERS, alphabets::DIGITS])` draws an alphabet's
  characters evenly, the first the simplest, with eight alphabets named; `.non_blank()` and
  `.single_line()` are built so, never filtered. Each character is one choice in the order the
  Java edition draws, `a` first, leaning at random to the characters where text handling breaks.
  A failure shrinks to everyday characters first: `len() > 5` to `"aaaaaa"`, never `"aa😀"`.
  Values, pin lines and events escape what a reader can't see, `\u{202e}`, by Unicode 16.0.0's
  table, whatever the toolchain.
- **A Rust property draws a type by its type: `any::<Trade>()`.** The `Arbitrary` trait draws every
  number type, `bool`, `String`, `Option`, `Vec`, `HashSet`, `HashMap`, `BTreeSet` and `BTreeMap`,
  tuples, arrays, `Box`, `Rc`, `Arc`, `Result` (`Ok` first) and the `NonZero` integers, each as its
  word draws it. `#[derive(Arbitrary)]` draws a struct field by field and an enum's variants in the
  order declared, `#[proptastic(weighted = 3)]` weighing one, and a type that holds itself ends past
  4 levels. It also makes a token for each field, `Trade::QUANTITY`, so
  `any::<Order>().with(Line::QUANTITY, 1..=9)` gives that field its own domain wherever a `Line` is
  drawn, and a renamed field breaks at compile time.
- **`proptastic-probes` reads coverage from a test binary built on stable Rust.** It defines the
  callbacks of the compiler's sanitizer coverage, so a test binary built with
  `-Cpasses=sancov-module` at level 3, with no pruning, inline 8-bit counters, the PC table and
  trace-compares links and runs on Linux, macOS and Windows, with no nightly. A search reads each
  edge's counter, the comparisons with constants, and the branches loaded and reached of code you
  can act on: less those the linker dropped, and less proptastic's own, its engine compiled into
  your crate as it's generic and std's code compiled for its types, told apart by the test
  binary's ELF or Mach-O symbol table, read by hand; std's code compiled for your types still
  counts. Where the symbols can't be read, a Windows binary among them, every probe counts. The
  coverage is your workspace's crates', never your dependencies', proptastic's own, build scripts'
  or proc macros'. Probe ids last one build, and a count wraps at 256.
- **A failing Rust property says how to run it again, in colour on a terminal, and fenced for an
  agent.** A `rerun:` line runs the one test that failed from its seed: `PROPTASTIC_SEED=0x… cargo
  test -p <package> --lib -- --exact <path>`, `--test <stem>` and the like by its test binary, or
  `cargo nextest run -E 'binary_id(…) & test(=…)'` under nextest, and `proptastic run --only='<id>'
  --seed=0x…` when the CLI runs it; health checks, coverage and a bad `PROPTASTIC_SEED` end in it
  too. A failure on the test's own terminal is coloured as mutastic's output is, and plain
  anywhere else, `PROPTASTIC_COLOR`, `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR_FORCE` and
  `CARGO_TERM_COLOR=always` choosing; stripping the colour gives the plain text back.
  `PROPTASTIC_AGENT=1` leads a failure with its verdict and the rules for an agent and fences the
  rest as data, and `PROPTASTIC_LOG` appends a line for each property run.
- **The Rust library draws strings a regular expression matches.**
  `strings().matching(r"[A-Z]{3}-\d{4}")` reads the `regex` crate's own syntax with `regex-syntax`,
  the parser that crate uses, and checks every draw with that crate. Each alternative is as likely
  as another, a repeat is its least and about 7 more, and each character is as likely as another
  its class holds, so a counterexample shrinks to the first alternative, the fewest repeats and the
  plainest characters: `"AAA-0000"`. `.` and other classes that hold most of Unicode lean as
  `strings()` does. A part that limits a match without drawing a character, such as a lookaround, a
  back reference, `\b`, a flag or a Unicode property, is refused when the domain is made, naming it.
- **A Rust trait of steps gets typed steps and pins: `#[step_builder]`.** On `trait Banking`, it
  writes `BankingSteps`, whose `BankingSteps::steps(Bank::default).deposit(people(), amounts())`
  takes a domain for each of the method's arguments and calls it on the state, with `.when(…)`,
  `.invariant(…)`, `.show()` and steps by hand among them; and `banking_step`, whose functions pin
  each step, so a failure's pin line reads `.example([deposit("alice".to_string(), 1_i64)])`,
  noted `// use crate::bank::banking_step::*`, and a renamed step breaks its test and its pins when
  they compile; `BankingStep::deposit(…)` pins it too. Each method without a body that takes
  `&mut self` or `&self` is a step, drawn and shrunk as the same step by hand; a pin by name
  replays it too. A method that can't be a step, a generic one, one past six arguments or one that
  borrows an argument, is a compile error at its own tokens, saying why.
- **A Rust pass says where its `how sure:` line is explained, and explains it on request.** The
  first `how sure:` line a test process prints is followed by `why:` and the docs' guide "How sure
  is a pass?", and later ones aren't, however many tests run at once. `PROPTASTIC_EXPLAIN=1` adds
  the long form under each: what was counted, how the bound is worked out, what "drawn this way"
  covers and doesn't, and why shrinking has no part in it, word for word as `proptastic explain`
  gives it. On a terminal the labels are dim and the guide's address cyan.
- **`proptastic::sync` lets steps on threads switch inside the code under test.** Its `Mutex`,
  `RwLock`, `Condvar`, `Once` and atomics read and behave as std's, at std's cost, and the code
  takes them in place of std's by a cfg, as with loom: `#[cfg(proptastic)] use
  proptastic::sync::Mutex;`, built with `RUSTFLAGS="--cfg proptastic"`, and
  `unexpected_cfgs = { level = "warn", check-cfg = ["cfg(proptastic)"] }` under `[lints.rust]`.
  On a schedule each is a point: an atomic's operation is named by its place, `paused before it
  stores at counter.rs:12`, and a lock by where it was made, `waits for Mutex made at bank.rs:9`;
  an `RwLock`'s read lock is held by many threads at once, a `Condvar`'s wait lets its lock go
  until a notify, a timed wait's time runs out when no thread could go on, and a thread waiting
  for a notify no thread will give is a deadlock. A lock a step panics holding is poisoned, as
  std's is, and the interleaving says which: `poisons Mutex made at purse.rs:14`.
- **The Rust library draws identifiers with a check digit.** `luhn_numbers()`, `ibans()`,
  `isins()` and `isbns()` draw each identifier's body, then the check it makes, so every value
  passes its check, as does every value a failure shrinks to: `"000000000000"`,
  `"NL54AAAA0000000000"` and `"9780000000002"`. `.mistyped()` on any of them changes one character
  to another of its kind, a digit for a digit and a letter for a letter, so its check catches it:
  the value a validator must refuse. Each draws the choices the Java edition draws.
- **`proptastic` routes a Cargo project to the Rust edition.** A directory with a `Cargo.toml`,
  there or above it, is read with `cargo metadata`: the workspace's root, its target directory, and
  whether `proptastic` is in its dependency graph, the members' own dependencies first and the
  whole graph only when they can't say. A project without it is refused, `no-library`, with the
  `cargo add --dev proptastic` that adds it; `--edition=rust` chooses the Cargo project beside a
  `pom.xml`, and says when there's no `Cargo.toml` to choose. Running a Rust project's properties
  on cargo comes next; until then the error says `cargo test` runs them. A Swift project still
  waits for its edition.
- **A Rust property draws IP addresses, host names, emails and URLs: `proptastic::internet`.**
  `ip_addresses()` draws `std::net::IpAddr`, version 4 first, with edges at loopback, the private
  ranges and the version 6 forms; `domains()` RFC 1123 host names; `emails()` addresses both RFC
  5322's dot-atom and HTML accept; and `urls()` `http` and `https` URLs a WHATWG parser leaves as
  they are. Each is built, never filtered, so a failure shrinks to `0.0.0.0`, `a.com`, `a@a.com`
  or `https://a.com/`. `domains_under(…)`, `emails_at(…)` and `urls_at(…)` take the test's own
  top-level domains or hosts. The words are provisional: a profile may change in a minor release.
- **A Rust property searches guided by coverage when `fuzz` arms it.** A test binary built with
  sanitizer coverage runs the armed property's examples, saved counterexample and corpus, then,
  in place of its random tries, changes the inputs that reached new branches, puts in the
  integers the code compared with, as written and byte-swapped, and keeps what it reached in
  `.proptastic/fuzz/` for the next search, at most `PROPTASTIC_FUZZ_KEEP` of them. A failure is
  shrunk and saved as any other, `failed after <n> tries of a search`; a search that finds nothing
  claims no pass. `PROPTASTIC_FUZZ` arms it, `PROPTASTIC_FUZZ_SEED` seeds it, `PROPTASTIC_BUDGET`
  and `PROPTASTIC_TRIES` end it, as does `STOP` on stdin, and it answers in the fuzz protocol's
  words on stdout. A binary built without coverage says `NOT-READY` and why, and runs its tries
  as a round.
- **A Rust domain can say how to write its values: `.written_as(…)`.** For a type proptastic can't
  write, `cents.written_as(|amount| format!("Cents::parse(\"{}\")", amount.0))` makes a failure pin
  `.example(Cents::parse("7"))` rather than its seed, the counterexample line showing the value as
  before. A value keeps its form inside a list or a struct another domain builds, through a `.map`
  that returns it, and as a step's argument; a value `.map` makes anew has none unless its own
  domain says. It draws as the domain does, so no seed, shrink or corpus entry changes, and the
  form is asked only when a pin line is written; one that panics leaves the seed as the pin.
- **`proptastic run` runs a Cargo workspace's properties.** The first run is `cargo test
  --no-fail-fast` on the members in scope, `--workspace` from the workspace's root or `-p` for a
  member's directory, and registers the properties from `target/proptastic/properties.json`. Later
  runs build the test binaries first, with `cargo test --no-run
  --message-format=json-render-diagnostics`, then run the properties chosen in one call: `-p
  <package>` and `--lib`, `--test <stem>`, `--bin`, `--example` or `--bench` as each one's binary
  is, and `-- --exact` with each test's path. `--only` takes a property's id, `bank::transfers
  a_transfer_keeps_the_total`, its test's path, the name its failure prints, or its function's
  name. The settings go as `PROPTASTIC_*` variables, `--replay` as `PROPTASTIC_TRIES=0`, and the
  answer, its exit and `--format=jsonl` and `agent` come from the events, as on Gradle and Maven. A
  build that fails is `host-failed`, with its last lines. `fuzz`, `explain`, `example` and `corpus`
  on a Rust project say they don't run on cargo yet, and that `run` does.
- **The Rust library draws byte strings, and their base64 and hex.** `bytes()` draws `Vec<u8>`s,
  sized by `.of_size(…)` and `.non_empty()`, each byte from 0x00 to 0xFF, and one try in 8 an
  edge, empty, all zero or all 0xFF. `.in_base64()` draws them as base64 text, the standard
  alphabet padded unless `.url_safe()` or `.unpadded()` says, and `.in_hex()` as hex, lower case
  or upper; the text is encoded from the drawn bytes, so a shrink stays canonical, and
  `.non_canonical()` draws text a strict decoder must refuse, non-zero pad bits or wrong padding
  in base64, a digit too many in hex. Each draws the choices the Java edition draws. A `Vec<u8>`
  shows in hex, as a byte string, `b"\x00\xff".to_vec()`, on the counterexample line and the pin
  line alike.
- **`proptastic run` runs a Cargo workspace's properties on nextest where it's installed.** When
  `cargo nextest` runs, from `cargo-nextest` in cargo's home or on the PATH, the first run is
  `cargo nextest run --no-fail-fast --no-tests=warn` on the members in scope, and later runs build
  the test binaries as on cargo, then run the properties chosen in one call with a filterset,
  `-E 'binary_id(bank::transfers) & test(=a_transfer_keeps_the_total)'` for each, joined by `|`.
  The settings, `--replay`, the exits and the answer are as on cargo, and the events and reports
  name the host `nextest`.
- **A Rust property follows a model.** `.follows(model, answer)` in place of `.check` runs each
  try's values past a model, `command(["python3", "model.py"])` or `lean("Trading")`, the program
  Lake built in `models/lean` (`PROPTASTIC_MODELS` moves it), and fails where the code's answer
  isn't the model's: `does not follow model <name> <version> (<kind>)`, then what each said,
  shrunk as any failure. Values and answers are serde's data model in proptastic's own JSON,
  whole numbers exact up to `i128` and `u128`, a set marked with `#[serde(with =
  "proptastic::json::set")]` or `proptastic::Set(…)`. A pass fails when an outcome never came up,
  with its seed, unless `.unreachable(outcome, reason)` says why; otherwise it says what it
  followed, with the model's version, each outcome's count and how sure it is, and its event
  records the model and its outcomes.
- **A Rust collection takes an average size, and a run says how big its values came out.**
  `lists`, `sets`, `maps` and `bytes()` take `.average_size(n)`, about `n` elements on average
  within their bounds, as `strings()` takes `.average_length(n)`. A run's statistics now have a
  `sizes` table under the `classify` table: the 50th, 90th and 99th percentiles of each sized
  draw's sizes, and of the sized values inside it, `strings in value 1`, over the tries that ran.
  It prints on a failure with labels, on a coverage failure, and on a pass with
  `PROPTASTIC_STATISTICS=on`, and the events record it under `sizes`.
- **`proptastic explain` and `proptastic corpus` read what a Cargo workspace's run left.** They
  read `target/proptastic` and each package's `.proptastic/corpus`, where cargo runs its tests, as
  they read Java's files. A property is named by its id, `bank::transfers
  a_transfer_keeps_the_total`, its test's path, the name its failure prints or its function's, and
  a command offered names it by its id when another property has that name too. `explain` shows
  the `for_all` line from its path in the workspace, and says what runs it, `the test binary
  bank::transfers, of package bank`; with no last run, it runs the property once by cargo or
  nextest, and says when it can't, for one named by its `.id(…)` alone. `--at` reads a path from
  where it's typed, so `src/lib.rs:18` in a package is that package's file, and says `for_all`
  when no property is on the line, on `run` too. `corpus --prune` re-keys the stale entries by
  running their properties with `PROPTASTIC_CORPUS_REKEY=true`, among every test when one is
  named by its `.id(…)` alone. A member's directory reads its own properties alone.
- **`proptastic example` pins a counterexample in a Rust property's chain.** On a Cargo
  workspace, `example ID` puts the failure's pin line, `.example(0_i64).via("proptastic: ID")`, on
  a line of its own after `for_all(…)` or the chain's last `.example(…)`, in the file the manifest
  names. It refuses, with the line to paste, a `for_all(…)` across lines, a chain inside a macro,
  and one built outside the test function. It compiles the property's own test binary with `cargo
  test --no-run -p <package>` and its target, takes the line out again when that fails
  (`pin-not-compiling`), then runs the property alone to say whether the example still fails or
  passes. Listing, `--propose`, `--accept`, `--remove`, `--prune` and the `CI` refusal work as on
  Java.
- **`proptastic fuzz` searches a Cargo workspace's properties in rounds of its test binaries.**
  cargo builds them once, `cargo test --no-run`, and each round runs each property chosen in a
  process of its own, `<binary> <path> --exact` in its package's directory, with a fresh seed, its
  share of the round as `PROPTASTIC_BUDGET`, and its corpus first and recorded. It runs where the
  coverage-guided search can't, and the first line says why, `fuzz: rounds of the test binaries, not
  coverage-guided: the build with coverage counters failed: …`, and the answer is the same as on
  Gradle and Maven: a counterexample's card and `Next: proptastic example c…`, exit 1, or what it
  searched and `nothing found`, never a pass. A test binary still running 10s past its share, or as
  long again as its share, is stopped and said; Ctrl-C stops the one running and the search, exit
  130.
- **A Rust step can use what an earlier step made, and draw from the state: `handles` and
  `from_state`.** `let accounts = handles::<AccountId>("account")` names them; a step keeps one with
  `accounts.keep(bank.open())`, and is done with one with `accounts.drop(&account)`; in a step's
  arguments, `.step("deposit", (accounts, amounts()), …)` draws one the run kept and hasn't dropped,
  and a step with none live is skipped. `from_state(|purse: &Purse| …)` draws from the domain the
  state gives as the run reaches the step, after its precondition. A failure shows `let account1 =
  open()` then `deposit(account1, 1)`, and pins `proptastic::handle("account", 1)`, which replays on
  its own run's values; shrinking keeps every run it tries valid. In `#[step_builder]`,
  `#[handle("account")]` on a method keeps what it returns, and on an argument draws it, and the
  trait gets `account(1)`: its pins read as the steps do, `.example([open(), deposit(account(1),
  1_i64)])`, noted with the `use` they need. On threads, the first steps keep handles that the
  threads' steps draw.
- **The Rust library is on crates.io.** `cargo add proptastic --dev` adds it, with its docs on
  docs.rs. `proptastic-macros`, `proptastic-files` and `proptastic-probes` come with it, each at the
  same version; depend on `proptastic` alone.
- **`--host` chooses the host.** Every command takes `--host=cargo` to run a Cargo workspace on
  cargo where nextest is installed, so its doctests run and a first run registers their
  properties, and `--host=maven` to run Maven beside a Gradle build, and to read what it wrote;
  `gradle` and `nextest` too. The host chooses the edition with it, and the project is found by
  that host's build files alone: one that isn't there says what it looked for, one at odds with
  `--edition` says to name one of them, and `--host=nextest` where nextest isn't installed gives
  the line on cargo.
- **A named lock can guard a value: `lock_of("balance", 100)`.** It returns a
  `proptastic::sync::Mutex<T>` holding the value, which steps on threads see taken and let go as
  they see `lock(name)`'s, and a failure names it by its name, `waits for "balance"`, not by where
  it was made. Off a schedule it's a plain lock, and it's poisoned as std's is. `lock(name)` is now
  `lock_of(name, ())`, and works as it did (decision 129, R32).
- **`proptastic fuzz` searches a Cargo workspace's properties coverage-guided.** cargo builds the
  test targets that hold them with sanitizer coverage on stable, `cargo test --no-run` in a target
  directory of its own, `target/proptastic/fuzz`, with proptastic as its `RUSTC_WORKSPACE_WRAPPER`
  instrumenting the workspace's own crates, but never proptastic's; a binary built beside the tests
  that doesn't depend on the library is handed the probes to link. Each property is then searched in
  a process of its own, armed through its environment, `--workers` at once, and the line counts
  branches reached over branches loaded in the workspace's crates, never proptastic's own: its
  engine, compiled into your test crate as it's generic, and std's code compiled for its types are
  told apart by the test binary's symbols, `searched 31s · 191,323 tries · 95 of 629 branches in
  magic · found cda19b609`, however soon it finds. Where a binary's symbols can't be read, as on
  Windows, the count is every probe's, and says so: `branches in magic's test binary`. What it finds
  is saved and shrunk as any counterexample, and what each search reached is kept in
  `.proptastic/fuzz/` for the next. Where the build with the counters fails, a
  `RUSTC_WORKSPACE_WRAPPER` of your own is set, or a binary says it has no counters, it runs rounds
  of the plain test binaries instead, and its first line says why.
- **A Rust stateful test follows a TLA+ spec.** `for_all(steps).follows(spec("Reserve",
  variables, within))` in place of `.check()` reads the state graph TLC dumped,
  `models/tla/Reserve.dot`, and after every step checks the step taken reaches a state the spec's
  step for it reaches: `does not follow spec Reserve 1 (TLA+)`, then the step, what the spec
  allowed, what the code did and what differs, and which of the config's invariants the state
  keeps, as TLC says when `PROPTASTIC_TLC` is set. The state's variables are written through serde
  and compared by the spec's own values, a set with an array of its members once each. A step's
  arguments are compared with its `last` each only with its own kind (decision 133): a number with a whole
  number, a string or a model value with a string or an enum's unit variant of that name, a
  boolean with a boolean, a sequence with a list in order and a set with a set, so `"1"` is never
  `1`; an argument of no such kind, a float or a struct, is never the spec's. A state
  outside the constants TLC checked left the model, counted and not checked; every action must
  come up, or `.unreachable(action, reason)` says why. `proptastic::models::build()` writes each
  spec's graph beside it, adding the `last` history variable a graph needs, and builds the Lean
  models, before the tests; `proptastic::models::check()` fails while a graph there isn't the one
  TLC dumps. TLC runs on the `java` of `JAVA_HOME`, else the `PATH`.
- **The Rust library draws UUIDs, behind the `uuid` feature.** `uuids()` and `any::<Uuid>()` draw
  the `uuid` crate's `Uuid`s of version 4 and 7, their version and variant set by construction, and
  about one try in five the nil UUID or the max. A failure shrinks to
  `00000000-0000-4000-8000-000000000000`, never to the nil UUID, and pins it as
  `"…".parse::<Uuid>().unwrap()`. Each draws from its choices what the Java edition draws, and the
  shares of each kind are the domains catalogue's. CI builds, lints, tests and mutates the library
  with every feature, and tests it with none.
- **A Rust property draws a `char` by its type: `any::<char>()`.** One Unicode scalar value, drawn
  as `strings()` draws each of its characters: one choice, its place in strings' order, so `a` is
  the simplest and a counterexample shrinks toward it, and at random an edge character one time in
  four. A struct's `char` field draws the same way under `#[derive(Arbitrary)]`.
- **The Rust library draws exact decimals, behind the `rust_decimal` feature.** `decimals()` and
  `any::<Decimal>()` draw the `rust_decimal` crate's `Decimal`: its places after the point, up to
  `.places(n)`'s most, 10 unless said and refused past the 28 a `Decimal` holds (R33), then its
  unscaled value in one 64-bit choice, so a failure shrinks toward fewer places, then toward zero,
  or the bound nearest it. `.at_least`, `.at_most`, `.greater_than` and `.less_than` bound it;
  bounds that need an unscaled value past 64 bits are refused, naming the limit. About one try in
  five is an edge: zero at the most places, a tie ending in 5, the value's digits at the most
  places, or the value at one place more, `1.0` beside `1.00`. A failure pins it as
  `"1.50".parse::<Decimal>().unwrap()`, keeping its places. Each draws from its choices what the
  Java edition draws, and the shares of each kind are the domains catalogue's.
- **The Rust library draws lengths of time.** `durations::<Duration>()` and `any::<Duration>()`
  draw std's `Duration`, with no feature: whole seconds most tries, a fraction of a second one try
  in 8, and about one try in five an edge, zero, a nanosecond, a second, 23 hours, a day or 25
  hours. Unbounded, a length is at most the dates' window, 73,414 days, and `.at_least`,
  `.at_most`, `.greater_than` and `.less_than` take any bound a `Duration` holds. A failure shrinks
  toward zero, or the bound nearest it, and from an edge on to the true minimum, pinned as
  `Duration::from_secs(7201)`. std's `Duration` is unsigned, so where the Java edition draws a
  length either way, Rust draws from zero up: the domains catalogue's shares for it are Java's for
  `durations().atLeast(Duration.ZERO)`, zero 9.2%, 23 hours, a day or 25 hours 10.1%, another under
  a minute 32.0% and any other 48.8%, not those of Java's signed `durations()`.
- **The Rust library draws integers of any size, behind the `num-bigint` feature.**
  `big_integers()` draws `num_bigint::BigInt`s, -2^127 to 2^127-1 unless bounded, so it draws the
  same values from the same choices as `integers::<i128>()` and the Java edition's
  `bigIntegers()`; `.at_least(…)`, `.at_most(…)`, `.greater_than(…)` and `.less_than(…)` take any
  integer, past `i128`'s ends too. A number takes one choice for each 64 bits of its range and
  shrinks toward 0, or the bound nearest it: a failure past 2^100 shrinks to exactly 2^100.
  `any::<BigInt>()` draws the same, and a counterexample's pin line is `BigInt::from(…)`.
- **A failure names its draws.** `#[proptastic::property]` beside `#[test]` reads the check
  closure's pattern as the test is compiled, `|sku|` or `|(sku, quantity)|`, and `.named("sku")`
  gives a domain's draw a label, which wins over the attribute's name and which `.edges`,
  `.excluding` and `.written_as` keep. The counterexample line
  reads `sku = "AAA-0000"`, `fails for any` and the sizes table name the draw, the event carries
  the name, and the pin line names each of several values in a block comment,
  `.example((/* sku */ "AAA-0000".to_string(), /* quantity */ 0_u32))`. Names change nothing
  else: the same calls run, with the same ids, streams and choices. A label is refused if it's
  empty, holds `*/` or `/*`, or breaks a line.
- **The Rust library leaves values out of any domain.** `.excluding([0])` takes the values as an
  array, a slice, a `Vec` or a set, through `IntoExcluding`, and tells them apart by `PartialEq`.
  `integers()` and `elements(…)` step over them by their index, so none is ever drawn and a shrink
  never lands on one, an end left out passing its edge to the next number in; any other domain
  rejects one as a filter does, and the discard health check counts it. A domain left with no value
  is refused when it's built. Each draws from its choices what the Java edition draws.
- **A step's range takes its number type from the step.** `.deposit(1..=100)` for
  `fn deposit(&mut self, cents: i64)`, and `.step("pay", 1..=100, |purse, cents: i64| …)`, draw
  `i64`s: the range needs no `_i64` suffix. Before, an unsuffixed range was an `i32` and didn't
  compile there. A range nothing types, as in `for_all(1..=100)` with an untyped check, is still an
  `i32`, as Rust's literals are.
- **The Rust library draws dates, behind the `jiff` feature.** `dates::<jiff::civil::Date>()` and
  `any::<Date>()` draw on proptastic's own calendar, so the same choices draw the same date as the
  Java edition: from 1900 to 2100 unless bounded, any bound a `Date` holds taken, and about one try
  in five a calendar edge, a leap day, a month end, the ISO week-year's seam or a quarter end.
  `.excluding(…)` takes jiff's `Weekday`s, a test's own dates as an array, a slice, a `Vec` or a
  set, or a closure, and `.on([Weekday::Monday])` keeps only the days of the week given: each is
  drawn by construction, so no try is discarded and no shrink lands on a day left out, and three
  more edges turn up, the days a business calendar turns on. A failure shrinks toward Monday 1
  January 2001, or the allowed day nearest it, and is pinned as `Date::constant(2000, 2, 29)`.
  `IntoExcluding` takes a rule as well as values, so a closure or days of the week work wherever a
  domain rejects the values it leaves out, as `any::<Date>().excluding(…)` does.
- **The Rust library draws times, date-times and offsets, behind the `jiff` feature.**
  `times::<jiff::civil::Time>()`, `date_times::<jiff::civil::DateTime>()` and
  `offsets::<jiff::tz::Offset>()`, and each by type, `any::<Time>()`, draw on proptastic's own
  calendar, so the same choices draw the same value as the Java edition. A time is its second of
  the day, then one try in 8 a fraction, shrinking toward midnight; a date-time is a date as
  `dates()` draws it, with its edges, then a time on it, shrinking toward `2001-01-01T00:00`, a
  bound holding the time only on its own date; an offset is whole minutes from -18:00 to +18:00,
  about one try in five an edge such as +05:45 or -09:30, shrinking toward UTC. `.every(step)`
  keeps times and date-times on a grid of whole steps from midnight, taking a `Duration`, and
  refuses a step that doesn't divide a day. Each is pinned as source that compiles:
  `Time::constant(9, 30, 0, 0)`, `DateTime::constant(2001, 1, 1, 9, 30, 0, 0)`,
  `Offset::constant(5)` or `Offset::from_seconds(19800).unwrap()`.
- **A Rust property's check can await.** `.check_async(async |x| …)` returns a future the test's
  own runtime awaits, inside `#[tokio::test]` of either flavour or any other runtime's test
  attribute, and panics with the same report as `.check` when it fails: the same counterexample
  from the same seed, the same pin and rerun line. The check may borrow what it captures across
  its `.await`s. proptastic depends on no runtime. `classify`, `require` and `target` count for
  the try being polled, so a task the check spawns isn't counted. A try still waiting after 10
  seconds of the wall clock is dropped and fails as stuck, which a paused clock can't hide. A
  stateful test is awaited with `for_all(steps).check_async().await`. An async check given to
  `.check` doesn't compile, and its error says to use `.check_async`.
- **The Rust library draws instants, and signed lengths behind `jiff`.**
  `instants::<SystemTime>()` and `any::<SystemTime>()` draw std's instants with no feature, and
  `instants::<jiff::Timestamp>()` jiff's: a date and a time on it in UTC, as `date_times()` draws
  them, with the calendar's edges, in 1900 to 2100 unless bounded, shrinking toward
  `2001-01-01T00:00:00Z`, and `.every(step)` keeps them on a grid from midnight UTC. A
  `SystemTime` is shown in UTC and pinned as `SystemTime::UNIX_EPOCH +
  Duration::from_secs(978307200)`, a `Timestamp` as its text parsed. `durations::<SignedDuration>()`
  draws jiff's signed lengths either way, as the Java edition's `durations()` does, with the
  domains catalogue's shares, pinned as `SignedDuration::from_secs(-5)`; `.every` takes one as a
  step too.
- **The Rust library draws spreadsheet serial dates, behind the `serials` feature.**
  `dates::<Date>().in_serials(Serial::Excel1900)` and `date_times::<DateTime>().in_serials(…)`
  draw each value's serial in Excel 1900, Excel 1904 or OLE Automation as an `f64`, so
  `.excluding`, `.every`, the calendar's edges and the anchor all carry over, and a counterexample
  shrinks with its date, to 36,892.0 in Excel 1900 and OLE Automation and 35,430.0 in Excel 1904.
  About as often as one calendar class, it draws a serial no real date gives, or one where the
  systems meet, Excel 1900's fictitious 60 first, and for date-times the fractions 0, 0.5, a
  millisecond and under half a millisecond before 1. Each serial is the contract's
  `calendar.serials.golden`'s, and draws what the Java edition draws from the same choices. The
  feature has no dependency; the dates come from a date type's feature, such as `jiff`.
- **A Rust property draws path text with the names that broke real tools, behind the `paths`
  feature.** `proptastic::paths::paths()` draws one to five names joined by `/`, about one name in
  four a hostile one: `..`, `.git` in another case or with a code point HFS+ ignores, `git~1`,
  `CON` and `aux.txt`, trailing dots and spaces, an accent as NFC or NFD writes it, the other
  separator inside a name, and names past 255 characters; one try in 8, a path such as
  `.Git/config`. `paths_under(PathProfile::Posix)` and `paths_under(PathProfile::Windows)` draw
  one system's. Each is a `String`, never a `PathBuf`, and the same choices draw the same path as
  the Java edition's. A failure shrinks toward `a`. Provisional: a minor release may change what
  it draws.
- **A Rust stateful test's steps can await.** `.step_async(name, arguments, async |state, …| …)`
  beside `.step`, and an `async fn` in a `#[step_builder]` trait, are steps the run awaits, one
  after another, on the runtime that awaits `for_all(steps).check_async().await`. Neither the state
  nor a step's future need be `Send`. They shrink, pin and replay as a step that returns does, a
  step builder's typed pins among them, and mix with such steps in one run, drawn from handles or
  the state as the run goes. `.check()` on steps with an async step doesn't compile, and its error
  says to use `.check_async().await`. A step still waiting after 10 seconds fails as stuck.
- **The Rust library draws date-times in zones, and region zones behind the `zones` feature.**
  `date_times::<DateTime>().in_zones(offsets::<Offset>())` places each date-time in a fixed offset,
  a `jiff::ZonedDateTime`, the same on every machine. The `zones` feature adds the
  `proptastic::zones` module: `zones()` draws `jiff::tz::TimeZone`s from the contract's list, UTC
  first, so a failure shrinks to UTC, and `.in_zones(zones())` draws about one try in five as an
  edge of a zone's transitions, a second, an hour or a day either side of one, found from its rules
  as the run draws it, nearest 2001 first. A wall time a zone skips moves later by the gap; one it
  repeats takes the earlier offset, or the later as a choice, which the pin's RFC 9557 text keeps:
  `proptastic::zones::zoned("2026-10-25T01:30:00+00:00[Europe/London]")`, and a zone is pinned as
  `proptastic::zones::zone("Europe/London")`, both read through the copy the value was drawn from,
  so a pin replays the same value whatever the system's copy says. Every zone's rules come from
  jiff's bundled tz database, never the system's, and a failure in a region zone names its version
  in a `tzdb` fact and its counterexample file's `tzdb=` line; a counterexample saved under another
  version says so when it fails again. The same choices draw what the Java edition draws. `in_zones`
  is provisional.
- **A Rust stateful test races its steps on tasks.** `for_all(steps).tasks(2)`, the async
  counterpart of `.threads(2)`, takes `shared_steps(…)` with `.step_async(name, arguments, async
  |state: &S, …| …)` beside `.step`, and plays each try's steps on every schedule with up to 2
  preemptions, fewest first, by proptastic's own executor: it polls one task at a time and
  switches wherever a task waits and between two of its steps, so `tokio::sync`'s locks, channels
  and `Notify` work unchanged, and the state needs neither `Send` nor `Sync`. It finds a lost
  update on a `tokio::sync::Mutex` across an `.await` that tokio's own order never shows, a
  `notify_waiters` wakeup lost, two locks taken in opposite orders, and a channel's messages in
  either order. `.check()` plays the tasks alone, so a deadlock is found at once and names each
  task left waiting; `.check_async().await` plays them within the test's runtime, so a step may
  await its timers, and a play still waiting after 10 seconds fails as stuck. A schedule that
  can't be replayed, as a task waited on something outside the tasks, says so. A failure shows a
  column for each task and pins it as `.example([proptastic::task([…]), proptastic::task([…])])`.
  A task the code under test starts with `tokio::spawn` isn't scheduled yet. `.threads(n)` refuses
  steps with an async one.
- **Steps on tasks see inside the code's own `tokio::sync` and `spawn`.** The `tokio` feature adds
  `proptastic::tokio`, which the code under test takes in place of tokio's under `cfg(proptastic)`,
  as it takes `proptastic::sync` for std's: `sync::Mutex`, `RwLock`, `Notify`, `Semaphore`, `mpsc`,
  `oneshot` and `watch` are tokio's inside, and inside a task `.tasks(n)` plays, each operation
  that awaits is a point first, `paused before it locks at counter.rs:12`, so a race between two
  uncontended `lock().await`s is found. `spawn` there makes the future one of the executor's
  tasks, played beside the steps' on every schedule, a column of its own, `spawned 1`, named in a
  deadlock, and cut off when the steps' tasks are done; a step taken alone plays the tasks it
  spawns beside it. Anywhere else each is tokio's, at the cost of one look at a thread-local. The
  feature is never a default one, takes tokio's `sync` and `rt`, and starts no runtime.
- **`proptastic fuzz --seed=0x…` searches the same way again.** Every search's seed comes from one
  seed, `--seed`'s or one drawn at random, which the first line and the summary now say; each
  worker draws its searches' seeds from a stream of its own, split from it as Java's edition splits
  it. With `--tries` and the same `--workers`, on the same build, from the same corpus and
  `.proptastic/fuzz/`, the same seed makes the same tries and finds the same counterexample. A
  find's `Next:` line says how to search the same way again, and the report's `fuzz` has `seed`.
- **A Rust failure shows dates, times and lengths as the Java edition does.** A counterexample
  and every fact write jiff's values, and std's `Duration`, as Java's `java.time` types print
  them: a time `09:30`, `09:30:15` or `09:30:15.500`, its fraction in groups of three digits; a
  date-time `2001-01-01T09:30`; an offset `Z`, `+05:00` or `+05:30`, with its seconds where it has
  any, `+05:41:16`; an instant `2001-01-01T09:30:15.500Z`; a year before 0 `-0001`; a zoned value
  `2026-10-25T01:30Z[Europe/London]`, a fixed offset's with no zone in brackets; and a length
  `PT25H` or `PT-1.5S`. Only a pin line writes them as Rust source (decision 117). A fixed offset
  of zero still shows its zone as `[UTC]`, as jiff names it.
- **`check_eq`, `check_ord` and `check_ord_by` check equality's laws and an order's.** They end a
  `for_all` chain, as `.check(…)` does, and draw three values, `a`, `b` and `c`, from its domain
  under its settings. `for_all(versions()).check_ord_by(Version::cmp)` fails naming the law an
  order breaks: `reflexive`, `antisymmetric` or `transitive`, which since Rust 1.81 can make
  `sort` panic; `.check_ord()` checks the type's own `Ord`. An order that says `Equal` where `==`
  doesn't, or the reverse, only warns. `for_all(any::<Order>()).check_eq()` checks `reflexive`,
  `symmetric`, `transitive` and `hash`, that equal values hash the same, so a `HashMap` finds a
  key again. Each try draws `b` again from `a`'s choices, near `a`, or on its own, and `c` from
  `b` the same way: near is a string with one letter's case swapped, a double or float the next
  one along or a power of two away, or else one of the value's choices moved. A failure is pinned
  as `.example_abc(a, b, c)`, which only these checks take.
- **A health check warns when the same choices give another outcome, `nondeterministic`.** After a
  run passes, up to 10 of its tries are run again from their own choices, and while shrinking every
  10th candidate, up to 10; one that fails where it passed, or the reverse, is said on stderr with
  what to look for, a `HashMap`'s order the commonest, and the run's outcome stands. A seed draws
  the same tries as before. `.allow("nondeterministic", "…")` says it's fine.
- **`numerals()` draws text that looks like a number, for code that parses one.** Plainly a whole
  number, sometimes with a point and up to three digits, shrinking toward `"0"`; one try in 8 the
  text parsers disagree on: a sign or a point alone, `1.`, `.5`, `-0`, `00`, `1e5`, `0x1F`,
  `0X80000000`, `1L`, `NaN`, `Infinity`, ` 1 `, `1_000` and digits other than ASCII's.
- **Domains lean to the values the edge survey found breaking real code.** `strings()` draws
  letters whose case mapping changes their length or script (`ß`, `İ`, `ı`, the Kelvin sign), the
  characters regexes and templates read as syntax (`$`, `{`, `.`), digits other than ASCII's
  (`٣`, `１`, `²`), look-alikes (`Ａ`, Cyrillic `а`) and whole grapheme clusters (👨‍👩‍👧, 🇺🇸, 👍🏽,
  1️⃣), and leans a first character to a spreadsheet's formula triggers (`=`, `+`, `-`, `@`).
  `doubles()` and `floats()` draw the amounts of money binary can't hold (0.1, 1.15, 4.35),
  rounding ties and the values printing turns on; `times()` draws the times of day where 12- and
  24-hour clocks and rounding break; `bytes()` draws invalid UTF-8; whole numbers draw the widths
  where narrowing overflows (127/128, 2^31, 2^53 + 1); `decimals()` draws ties at every place;
  `zones()` gains America/Sao_Paulo, where some days had no midnight; dates lean to the GPS and NTP
  rollovers; and a `Vec<u16>` drawn by type leans to UTF-16 with a surrogate unpaired, for
  `String::from_utf16`. A seed draws other values than it did, and a counterexample saved from
  `times()` or `doubles()` before may replay as another value, as each gains a choice.

### Changes

- **`fuzz --tries=N` without `--for` searches each property once, then ends.** It searched round
  after round until Ctrl-C, a fresh search every N tries. Now each search has no time limit but
  `--for`'s, so the count decides where it stops, and rounds of the build run once with that many
  tries. A worker of 1.1.0 or later is sent the tries and stops at exactly that many.

### Fixes

- **The corpus page says where a search's inputs are.** It said the corpus holds what a fuzz run
  kept, but a coverage-guided search keeps its inputs beside it in `.proptastic/fuzz/`, and only
  the counterexamples a fuzz run's rounds find go into the corpus (decision 56).
- **The CLI finds each property's files by the library's one naming rule.** A counterexample's
  file, an event's and a corpus's folder are named from the property's id, made safe on every
  system, then `-` and a hash of the id exactly, as the library names them now:
  `events/bank.BankAccountTest_aTransferWithAFeeKeepsTheTotal__-64373114.json`. The CLI looked for
  the old names, so `explain`, `example` and `corpus` missed what the library saved, and two tests
  whose names differ only in case or punctuation could share a file.
- **A property that fails on its saved counterexample still writes its manifest line.** The
  library wrote the line only once the saved counterexample passed, so one that failed again left
  the last run's `tries` and seed in the manifest, which `run` then reported as a build override.
- **`example` pins a counterexample of steps on threads where it compiles.** The pin went straight
  after the `for_all(…)` line, but `.example([thread(…), …])` is a method of the property that
  `.threads(n)` makes, so the line never compiled and `example` took it out again. It now goes
  after the chain's `.threads(…)` line, or after its last `.example(…)` if that comes later.
- **A domain made with `map`, `filter`, `flat_map`, `edges`, `written_as`, `domain(…)` or a tuple
  can be cloned.** proptastic's own domains could, but the ones made from them couldn't, so a
  helper returning `impl Domain<T> + Clone` didn't compile, and drawing one domain twice, as
  `for_all((versions(), versions()))` does, meant building it twice. Each is `Clone` when what it's
  made of is.
- **A property written after the first run runs on cargo and nextest.** Once the manifest existed,
  `run` ran only the properties it named, and looked for changed sources that call `forAll` in
  Java's directories alone, so a Rust property added later never ran, and cargo said only `1
  filtered out`. A changed `.rs` file that calls `for_all(` now has its test binary run whole
  beside the properties, and what it adds is registered.
- **`explain` no longer shows a renamed property's old pass.** The manifest keeps a property's line
  until it's deleted, so after a test was renamed at the same line, `explain` listed the old name
  as passing at the new one's place, from an event written before the rename. A property whose
  test is named nowhere in its file, while another at its line has run since, is now said not to
  have run, `didn't run: <new name> is at its line now`, as `run` says it.
- **A scheduled thread is found stuck only once its whole wait has passed.** Steps on threads
  counted each wake of the condition the schedule waits on as a tenth of the 10-second wait, but a
  condition variable can wake with no notify, and on Windows a thread was called stuck seconds
  into the wait. Only a tenth that times out counts now.
- **`PROPTASTIC_BUDGET` ends a property's tries.** The budget was written to the manifest but only
  the coverage-guided search stopped on it, so a test run with `PROPTASTIC_BUDGET=600ms` was still
  trying at 20 seconds, and `fuzz` in host rounds overran each round. The tries now stop once it's
  spent, as Java's do: the pass prints `proptastic: <test> passed 40 of 1,000 tries before its
  budget of 600ms ran out` on stderr, its event's `budget` says it, and its `how sure:` counts the
  tries it made.
- **A property over another crate's type compiles.** `check` and `.written_as(…)` asked every
  drawn type to be a `SourceForm`, which the orphan rule lets a test crate give only its own types,
  so a property over `semver::Version` or `time::Date` didn't compile, and only a newtype got
  through. Now the domain says how its values are written (decision 127): `.written_as(…)` asks
  nothing of the type, a list, set, map, option or tuple writes through its parts' domains, and
  `check` asks only that the input is `Debug`. A function that makes such a domain returns
  `impl Writes<Version>`. Properties over `SourceForm` values print as before.
- **A Rust property's binary id is its test binary's under cargo too.** It was worked out from the
  file `for_all(…)` was called in, so an integration test at a path of its own, as `time`'s
  `[[test]] name = "tests"` at `tests/integration/main.rs`, was `time::integration` where nextest
  says `time::tests`, and a module of `src/main.rs` in a package with a library of the same name,
  as `hexyl`'s, was taken for the library's; `run` then chose a target that held no such test, and
  those properties never ran again. The id now comes from the test binary's own name, matched with
  the package's targets, and the `mod` lines of a binary's root tell it from a library of its name,
  so cargo and nextest give a property one id. `.id(…)` names a property, never its binary. When
  the manifest names a test binary the build didn't make, `run` says so and names those it made,
  rather than that the property is gone or renamed.
- **`fuzz` fetches Java's worker from Maven Central.** It looked for `proptastic-agent` and
  `proptastic-fuzz` only in `~/.m2/repository`, so on a fresh CI runner a Java project's search
  fell back to host rounds, saying the jars were found there "until it's on Maven Central". It
  now fetches them from Maven Central with curl into `~/.cache/proptastic/jars` when they aren't
  installed, and uses one only when its SHA-256 is the one pinned for its version; a jar that
  isn't, or no network, is said as why it ran host rounds. Versions 1.0.0 and 1.1.0 are pinned.
- **A failure on threads no longer says typed pins come from `#[step_builder]`.** Steps on
  threads are built by `shared_steps`, which `#[step_builder]` doesn't type, so a pin by name is
  the only pin there, and the note pointed at one that doesn't exist.
- **`example` pins into Rust chains as rustfmt writes them.** rustfmt keeps a short chain on one
  line, `for_all(…).check(|x| {`, and `example` refused every such chain. It now breaks the chain
  before the call the pin goes in front of, each call on a line of its own four spaces in from the
  statement, as rustfmt breaks a chain. The pin is laid out as rustfmt lays it, within 100 columns,
  so `cargo fmt` leaves it be, and `--remove` finds it by its `.via("proptastic: ID")` wherever
  `cargo fmt` has moved it, comparing tokens, not layout. A pin of steps writes proptastic's own
  functions by their path, `proptastic::step(…)`, `proptastic::thread([…])`,
  `proptastic::first([…])` and `proptastic::handle(…)`, so it compiles in a test that has no `use`
  for them.
- **A range with no values is refused as it was written.** `for_all(10..=1_i32)` said
  `integers::<i32>().at_least(10).at_most(1)` has no values and offered the fluent form with its
  bounds swapped, words the test never used; `of_size(5..5)` said 5 is above 4. A range now names
  itself, `10..=1`, and offers the range that holds values: `1..=10` for a backward one, `1..10`
  for `10..1`, `5..=5` for `5..5` and `..=0` for `..0_u8`, as a domain, a step's argument, a size
  or a length.
- **`#[step_builder]` builds in a crate that denies clippy's pedantic and nursery lints.** The
  enum it writes beside the trait for the pins, `BankingStep`, has no variants, and clippy's
  `empty_enums` (and `exhaustive_enums`, for a public trait) refused it under `-D warnings`. It now
  allows those groups on that enum alone.
- **A run with a target triple saves where the CLI reads.** cargo marks `target/<triple>` as a
  target directory too, so with `--target` or `build.target` a failure was saved in
  `target/<triple>/proptastic`, and `proptastic run` said the build failed and exited 3. The
  library now takes the outermost of nested marked directories, `target`.
- **Two specs checked at once no longer read each other's half-written modules.** TLC copies
  `TLC.tla`, `Naturals.tla` and the other standard modules out of its jar into the JVM's
  temporary directory, so two TLC runs sharing it, from tests running in parallel, could parse a
  module the other was still writing and fail with a lexical error at its end. Each TLC run now has
  its own temporary directory, the one its modules are written into.
- **`.tasks(n).check()` inside a `#[tokio::test]` no longer reports a deadlock that isn't one.**
  Inside a runtime, tokio defers the wake of a `yield_now` or of a task whose budget ran out until
  the test's own task waits, which `.check()` never does, so the executor saw a task waiting with
  no wake, and on a multi-thread runtime a task waking itself with no end. A task left waiting is
  now polled once more: one that goes on had its wake deferred, and the check is refused, as is one
  that wakes itself 10,000 times in a row, both saying to run it there with `.check_async().await`.
  A deadlock it can't tell from a deferred wake says that it may be one. proptastic still depends
  on no runtime.
- **An async property no longer overflows its test's stack in a debug build.** Each wrapper
  around a run's future, the try's scope and watch and the panic `.check_async()` ends with, held
  the future it wrapped twice, so the future doubled at every layer, and a debug build, which polls
  each layer in a frame of its own, needed over 1 MiB of libtest's 2 MiB for steps that await and
  shrink: a little more in the test, or a build that adds to every frame, aborted with a stack
  overflow. Each wrapper now keeps the future on the heap, and the same run fits in under 192 KiB.
- **A stateful try takes each step once.** Steps drawn as the run goes, with handles or
  `from_state`, were drawn on a state of their own and then taken again on the try's, so a service,
  a server or a global that outlives `start` saw each step twice, and a try could fail on what the
  drawing left. They're now drawn in the try's own play, on the one state `start` made, and on
  threads and tasks in the try's first schedule (decision 167). Seeds and saved counterexamples
  draw the same steps as before.
- **A Rust failure's `rerun:` line keeps the tries it was found in.** A seed draws the same tries
  only under the same tries asked, so a failure at try 6,840 of `PROPTASTIC_TRIES=20000` never
  came back from a line that gave only the seed. The line, and a bad seed's suggested one, now
  keep `PROPTASTIC_TRIES`, `PROPTASTIC_PROFILE`, `PROPTASTIC_CERTAINTY` and
  `PROPTASTIC_INCOMPLETE` when the run was given them: as variables after the seed on cargo's
  line, and `--tries` and `--profile` after the seed on the CLI's and a build plugin's, with
  the other two as variables before the command (decision 142).
- **`example`, `explain` and `corpus` find what a `cargo llvm-cov` run saved.** cargo-llvm-cov
  builds and runs the tests in a target directory of its own, `target/llvm-cov-target`, so a
  failure it found was saved there, and `proptastic example` said nothing was waiting. They now
  read where the tests last ran: the workspace's target directory, as `CARGO_TARGET_DIR` or
  `build.target-dir` says, or a target directory of its own inside it, whichever was written
  last. `PROPTASTIC_DIR`, where it's set, still says where.
- **Following a TLA+ spec can no longer run out of memory reading it.** The reader that splits a
  spec into tokens took each token's length on trust, and one of no characters would have kept it
  in place, adding the same token until memory ran out. It now stops there with a panic naming
  the byte it couldn't read past.
- **A coverage-guided search from a seed searches the same way wherever its memory falls.** It was
  guided by every branch the test binary reached, proptastic's own code compiled into it and core's
  checks of a pointer among them, and those branch on where the process's memory falls: a path or a
  setting of another length, or one more property in the manifest, sent the same seed another way.
  It is now guided only by the branches it counts, and core's checks of an address guide it no
  more. Where the test binary's symbols can't be read, as on Windows, every branch still guides it.
- **Shrinking never runs a check past its budget.** The pass that tries an unusual character as
  an `a` tried it two ways in one step, so a shrink whose budget ran out between them ran one
  check more than its budget allowed.
- **A target directory cargo didn't make gets proptastic's files again on cargo 1.100.** Cargo
  marks only a target directory it creates, so one made before it ran, such as a mounted volume,
  is found from where the test binary is. Cargo 1.100 builds a test under
  `<profile>/build/<package>/<hash>/out/`, with no `deps`, and the files went to `target/` in the
  package's directory, where the CLI doesn't look (#198).

### Internal

- **The repository is set up.** A Cargo workspace with the `proptastic` command as a stub that
  answers `--help` and `--version`, the family's command line from mutastic-rs's `tastic-cli` at a
  commit, proptastic's contract pinned and checked, the commit hooks, CI on Linux, and the
  dependencies audited with cargo-deny.
- **The CLI can read what a run leaves.** A `proptastic-files` crate reads the manifest, the
  events, the counterexamples and their ids, the corpus and `.proptastic/proposals.yaml`, held to
  the contract's events and manifest schemas, closed, and to files the Java library wrote.
- **The readers keep proptastic's latest contract.** Choices are read to the contract's grammar and
  refused otherwise; a counterexample file with a `format=` line or a malformed `id=` is refused;
  the proposals have a writer, held to the new proposals schema; and the contract test checks the
  golden counterexample ids, corpus names and choices' texts, and that the CLI's own `run-failed`
  is the events schema's.
- **A refused counterexample file no longer hides the others.** Reading every counterexample skips
  a file it refuses, and says which, as the contract counts it as none saved.
- **The fuzz page's header reader draws `bytes()`.** Its search drew a list of ints, so its
  counterexample read `[202, 254, 186, 190, 0, 0]`; recaptured from a real search of a reader
  that draws `bytes()`, it reads `HexFormat.of().parseHex("cafebabe0000")`, as proptastic
  shows a byte string now (its decision 93).
- **mutastic runs on proptastic-rs's own crates.** Each crate has a baseline of the mutants its
  tests miss today, in `crates/<crate>/.mutastic/baseline.yaml`. A pull request fails on a new
  miss on the lines it changed; main and every night run every mutant, with no new miss and each
  crate's score at or above its floor (`.github/workflows/mutants.yml`).
- **The fuzz page's header reader is proptastic's own.** Its captures came from a reader no one
  could read; recaptured from real searches of `codec.HeaderReader` in proptastic's test kit,
  the one its fuzzing page searches, the stand-in worker now says what that reader's worker
  said, line for line: the counterexample is found after 3,112 tries from its seed, the same
  count proptastic's own docs get from that seed.
- **The contract is pinned at proptastic b37d28a.** It brings decisions 98 to 102: the identifiers
  module, the fuzz keep cap, size percentiles, one Unicode version for escaping, and the Java
  build plugins, whose commands take each host's spelling in `output.agent`, the CLI's unchanged.
- **The Rust library's crates have their places.** `proptastic` and `proptastic-macros` join the
  workspace, empty until the run's core lands, below the CLI's crates and used by none of them.
  They and `proptastic-files` build on Rust 1.85 (`just msrv`), and CI tests them on macOS and
  Windows as well as Linux.
- **The contract is pinned at proptastic 30c95f6.** It brings the per-edition adoption rule and the
  release rule, Rust's settings, identity and files bindings implemented, and decision 107's
  `incomplete` on a pass, which the events reader now keeps.
- **The contract is pinned at proptastic 5b0c2fb.** It brings decision 116's binary ids, `floats()`
  in E28's types, and decision 117's `Infinity`, with conformance scenario C7.
- **The contract is pinned at proptastic e8c40cc.** It brings E29 (what makes a failure the same),
  decision 118 (spans, and a flaky saved counterexample's header, which the library already
  prints as decided), R16 (`target`'s labelled tuple) and R17 (`steps_of`), with Rust's E2, E6, E9,
  E11, E28, C7, R11, R16 and R17 now implemented.
- **The contract is pinned at proptastic 89a47c1.** It brings decision 119, Rust's runtime
  bindings: steps on threads (R18 to R21), the search inside the test binary, and coverage from
  sanitizer coverage on stable, whose probe ids last one build and whose counters wrap (R22), with
  no string comparisons fed back (R23); and E30 and E31, for TLA+ values and building models.
- **The library is held to proptastic's contract, as the Java edition is.** Its contract test
  checks every word Rust has is a public name in snake case and every public name is the
  contract's or registered, holds each binding and difference the contract marks implemented,
  runs the conformance scenarios and compares their reports, and sends the golden ids, corpus
  names and file names through the library's own store. `just contract` prints what the contract
  still marks pending for Rust that the library already holds.
- **The hosts' tests no longer fail with "Text file busy".** A test that wrote a stand-in
  `gradlew` or `mvn` held it open while another test's thread forked, and the child's copy of the
  descriptor made running the script fail with ETXTBSY. The tests now write their scripts through
  `sh`, so the file is never open in the test process.
- **The contract is pinned at proptastic 281590c.** It brings decision 121, the CLI running Rust
  projects, with its error `no-library` and new error cases; decision 120's `paths` module, which
  the library lists as not built yet; and decision 43 clarified for Rust's E17, now implemented.
- **The contract is pinned at proptastic 4f8dedd, RC6.** It brings decision 122, Rust catching up
  with its library, and registers Rust's own names as differences: R13's `proptastic::sync`, R24's
  `Source` and `Choice`, R25's `Property`, `Run` and `CheckResult`, R27's `url_safe` and
  `unpadded` and R28's `domains_under`, `emails_at` and `urls_at`, so the library's ledger no
  longer lists them as its own. R13 names `try_lock`, so `proptastic::sync::Mutex` has it again,
  std's off a schedule and a point on one, as `RwLock`'s `try_read` and `try_write` are.
- **`lean(…)` is tested against a real Lean.** `tests/lean.rs` builds a Lake project of its own
  with `lake build` and follows the program Lake built, by its path and by its name where models
  go. CI's Lean job installs the Lean its `lean-toolchain` names, pinned by checksum, and sets
  `PROPTASTIC_TEST_LEAN=required`, so there the tests never skip; elsewhere they skip without
  `lake`.
- **The contract is pinned at proptastic 9e8199b, RC7.** The events and report schemas' `host`
  takes `cargo` and `nextest`, so the CLI's tests now hold each event a Rust run writes with
  `--format=jsonl` or `--format=agent` to the events schema. E19's nextest form is
  `binary_id(…) & test(=…)`, and R29 registers how a `.written_as(…)` value is followed into the
  pin line, by its type and its shown text. Rust's E6, E15, E19, R12, R15, R26, R27 and R29 are
  now implemented, and the library's ledger names the tests that hold E19, R15, R26 and R29.
- **The library's crates are checked as crates.io and docs.rs take them.** `proptastic`,
  `proptastic-macros`, `proptastic-files` and `proptastic-probes` carry their crates.io metadata, a
  README each and the licence, and name each other's exact version. Every pull request packages
  the four and builds each from its package alone (`cargo publish --dry-run`), builds their docs
  as docs.rs does, and checks their API with cargo-semver-checks against the last release, which
  starts with 1.1.0. `just crates` runs the three.
- **The contract is pinned at proptastic's decision 132.** It adds `--host` to every command, two
  error cases the CLI's contract test runs, `host` and `hostedition`, and says in each hosts
  binding what `--host` chooses. It also brings decision 124, where the corpus is and when the
  manifest line is written, and decisions 125 to 128, from the Rust corpus and RL28; R30 names
  `FromState` and `Kept`.
- **R31 is held.** Decision 127's difference registers `Writes`, held by the test that pastes a
  foreign type's pin line. A value `.written_as(…)` draws is now followed by its type and its
  `Debug`, which a value of any type has, not by how its `SourceForm` shows it.
- **The contract is pinned at proptastic d5ea874, RC10.** It brings decision 129 and R32
  (`lock_of`, which the library now has), decision 130 (`explain`'s jsonl for a property the last
  run didn't run, left for 1.2.0), decision 131 (what a pass cut short by its budget says, which
  the library already says), and the search binding's `--nocapture`, which the coverage-guided
  search on cargo is to run.
- **main's whole mutation runs queue.** A push to main, the nightly run and a run by hand share
  one group: one runs and only the newest waits, so pushes no longer stack hour-long jobs that
  hold up every other run in the organisation.
- **The contract is pinned at proptastic fa6d3f9, RC11.** Rust's E2, E21, R31 and R32 are now
  implemented: R31's `Writes` and R32's `lock_of` are held by their items, as R30's `FromState` and
  `Kept` are, and the library's ledger names the test that holds E21. R29 now says a written value
  is followed by its `Debug`, decision 131 quotes the budget's line as it's printed, and decision
  133, that a step's arguments match a spec's `last` by kind, comes with RL18 (proptastic-rs#80).
- **The Rust library has a calendar of its own to draw dates and times by.** Days are numbers
  counted from 1970, with the proleptic Gregorian calendar's arithmetic on them; a date domain lists
  the days its refinements allow and draws one by its index from the anchor, Monday 1 January 2001,
  or about one try in five one of decision 80's calendar edges, said to the shrinker as its plain
  choices. A time of day is its second, then one try in 8 a fraction, or a point on a grid of
  whole steps; a date-time is a day, then a time on it, held to its bounds only on their own days;
  an offset is whole minutes within 18 hours, or one of its edges. Each crate's types will convert
  to and from these, so every feature, and none, draws by one engine. Its edges, its draws from
  given choices and its shares are the Java edition's.
- **The contract is pinned at proptastic ff928fd, RC15.** It marks E18, E30, E31 and R9, with
  `spec(("Reserve", "specs/Reserve.dot"), …)`, implemented by RL18 (#80), and R17 records
  `steps_of` refused under `.follows(spec(…))`. It brings decisions 134 to 141: `jiff` before
  `time` and never `chrono`, `zones` on `jiff`, portable choices, async checks on no runtime, and
  `.named`; R33 to R41, of which R35 (`any::<Vec<u8>>()` draws a list of `u8`s) is implemented,
  R33's refusal is held since #120, and the rest are pending; and E8 pending again, for the
  attribute's names and `.named` (RL33).
- **A property's run is one engine written `async`.** The tries, the saved counterexample, the
  corpus, the search, shrinking and the redraws that name what fails for any value are futures
  over a check that returns one, and `.check` drives them with a single poll under a waker that
  does nothing: no runtime and no thread. A stateful test's steps are played as such a check.
  Nothing a property does or prints changes; this is what `.check_async` will be built on.
- **The contract is pinned at proptastic 729d582.** It brings decision 142, that the rerun line
  keeps the settings that shaped the run (E3, pending); the edge survey's decisions 143 to 164,
  whose words `order_laws`, `equality_laws` and `numerals` aren't built yet and `ambient` and
  `lone_surrogates` are Java's alone; RH6c's count of a guided search's branches (165); a shrink
  pass that deletes an element with the next one's flag (166); a stateful try taking each step
  once (167); pins resolving a zone in the bundled tz database (168, R44); and decision 71 keeping
  a compared constant alone (RC17). It marks E6, E8, E20, E24, E26, E32, R33, R34, R36 to R40,
  R42, R43 and R45 to R49 implemented, the pin's E20 held by `proptastic-pin`'s tests, registers
  `paths_under` (R43) and `Awaits` and `Returns` (R37), so they leave the ledger's own names, and
  registers the tokio shims' names (R41), pending.
- **Excel 1900's serial 0 reads back as no date.** It read as 31 December 1899, a day before the
  system's first, 1 January 1900; decision 85 lists it among the serials no real date gives, with
  the fictitious 60. Any system's serial before its first day now reads as none. No domain drew
  such a date, so no draw, shrink or plain choice changes.
- **The whole mutation runs are nightly and by hand, and the long ones run in shares.**
  `proptastic`'s needed about three hours and `proptastic-cli`'s more than one, and each was cut at
  the hour a job may take on every push to main. Each now runs in shares side by side, 8 and 6,
  and one more job puts them together as the whole run, held to the same baseline and floor. A
  push to main no longer starts one.
- **A pull request's mutation jobs run one crate each, side by side.** One job ran every crate in
  turn within its 30 minutes, and #182's took 29. `armed.rs`'s fuzz searches are now bounded at 30
  seconds, so a mutant that keeps one from ending fails the test in half a minute.
- **The contract is pinned at proptastic 6c15652.** It brings Java's halves of the edge survey's
  laws and number decisions: `orderLaws`, `equalityLaws` and `numerals` lose their planned mark,
  so Rust's laws are built against it, and the scalars' rows list the width and float edges.
- **The edge survey's laws, numerals and health check pages have Rust tabs.** The laws page, the
  formats page's numerals and the health checks page's `nondeterministic` warning each have a Rust
  snippet and its capture in `docs/rust.json`.
- **The contract is pinned at proptastic 3519a37.** It brings Java's halves of the edge survey:
  `calendar.zones` with America/Sao_Paulo, class 7's rollovers, the scalars' width and float edges
  and `bytes`' invalid UTF-8, which this edition's tests hold, and the laws', `numerals`' and
  `nondeterministic`'s words out of planned.
- **The release publishes the library's crates with a token.** The crates job reads
  `CARGO_REGISTRY_TOKEN` from the `release` environment, as mutastic-rs's does, in place of
  crates.io's exchange of the run's identity for one; the environment still needs its reviewer
  and deploys only from a `v*` tag.
- **The contract is pinned at proptastic 1e5096b.** It brings decision 171, amending 150 and 151:
  the laws' draw near the value before, choice by choice, and `strings.casePairs`, the Unicode
  16.0.0 table of letters whose case a near draw swaps, which `cargo xtask case-pairs` writes and
  a test holds to the contract's count and SHA-256. E33, how the nudge moves a choice, and E34,
  which domains have a neighbour, are Rust's to bind, and the ledger names the tests that hold
  them.
- **The contract is pinned at proptastic de4d119.** It brings decision 172: the laws are checks
  that end a `for_all` chain, Rust's `check_eq`, `check_ord` and `check_ord_by` (R54), and
  `order_laws` and `equality_laws` are gone, as no release had them. The ledger lists Java's
  `checkEquals` and `checkOrdering` as R54's, and `example_abc` as Rust's own.
- **The contract is pinned at proptastic 78695a7.** It marks Rust's coverage probes implemented:
  E22's coverage, the sanitizer-coverage callbacks in `proptastic-probes` (R14), counters that wrap
  at 256 (R22) and no string comparisons fed back (R23). The ledger names the test that holds each.
- **The contract ledger binds `Probes` and `Compares` by R14.** proptastic-probes defines the
  sanitizer-coverage callbacks and the safe interface over them, now that the coverage probes
  are marked implemented.
