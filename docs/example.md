# Keeping a counterexample

A property that fails saves the input it failed on, and replays it first next run, until it
passes. That's in the build's directory, so a clean deletes it, and once the code is fixed nothing
keeps checking that input. `proptastic example` keeps it: the failure's pin line goes into the
property's chain as an `.example(…)`, with `.via("proptastic: <id>")` saying where it came from,
so the input is checked first on every run, on every machine.

The code changes only when a person says so. A person pins a counterexample with
`proptastic example ID`; a coding agent, or CI, proposes it instead, with `--propose`, into
`.proptastic/proposals.yaml`, which is committed, and a person reviewing the pull request accepts
it with `--accept`. With `CI` set, pinning and accepting are refused. Every action says how to undo
it.

Each output below was captured from a real run of the calendar sample (Gradle) whose November has
31 days, and `tests/e2e/example.rs` holds the command to it, replaying the files that run left.

## What's waiting

```sh
proptastic example
```

<!-- output: list -->
```text
 Counterexamples ───────────────────────────────────────────────────────

  c890c8808  CalendarTest#novemberHas30Days  year = 1
             pin it: .example(1)

 Next: proptastic example c890c8808 · or propose: proptastic example c890c8808 --propose --reason="<why>"
```

## Proposing it, for a person to accept

```sh
proptastic example c890c8808 --propose --reason="November has 30 days in every year"
```

<!-- output: propose -->
```text
proposed c890c8808 for CalendarTest#novemberHas30Days, in .proptastic/proposals.yaml:
  .example(1).via("proptastic: c890c8808")
for a person to accept, once the pull request is reviewed:
  proptastic example c890c8808 --accept
To take it back:
  proptastic example c890c8808 --remove
```

## Accepting it

The line goes after the chain's last `.example(…)`, or straight after the `forAll(…)` line,
indented as the chain. Then the property runs alone with `--replay`: a line that doesn't compile is
taken out again; otherwise it says whether the example still fails, as here, or passes, the fix
being in.

```sh
proptastic example c890c8808 --accept
```

<!-- output: accept -->
```text
pinned c890c8808 in src/test/java/calendar/CalendarTest.java:30, CalendarTest#novemberHas30Days:
  .example(1).via("proptastic: c890c8808")
and ./gradlew test --rerun --tests calendar.CalendarTest.novemberHas30Days still fails on it, as saved: fix the code, and it's checked first every run until then.

To take it out again:
  proptastic example c890c8808 --remove
```

## Taking it out again

```sh
proptastic example c890c8808 --remove
```

<!-- output: remove -->
```text
took out the line pinning c890c8808, src/test/java/calendar/CalendarTest.java:30:
  .example(1).via("proptastic: c890c8808")
To put it back, paste it into the chain again.
```

## In CI

```sh
CI=true proptastic example c890c8808 --accept
```

<!-- output: ci -->
```text
proptastic: CI is set, and CI doesn't edit source, so c890c8808 wasn't pinned: pin it on your machine. To propose it for a person to accept instead:
  proptastic example c890c8808 --propose --reason="<why>"
```

## On a Rust project

On a Cargo workspace, the chain starts with `for_all(…)`, and the pin goes on lines of its own
after it, or after the chain's last `.example(…)`, in the file the manifest names from the
workspace's root. Rust's code is rustfmt's, so the pin goes in as rustfmt would have it: a chain
rustfmt kept on one line, `for_all(…).check(…)`, is broken before the pin, each call on a line of
its own, and the pin is laid out as rustfmt lays a call, `.via(…)` on a line of its own:

```rust
#[test]
fn a_fee_is_never_more_than_the_amount() {
    for_all(0..1_000_000_i64)
        .example(0_i64)
        .via("proptastic: cf8318a86")
        .check(|amount| assert!(fee(amount) <= amount));
}
```

So `cargo fmt` leaves the pin be, and `--remove` finds it by its `.via(…)` and its code, not its
layout, wherever `cargo fmt` has moved it since. A pin of steps writes proptastic's own functions
by their path, `proptastic::step(…)`, `proptastic::thread([…])`, `proptastic::first([…])` and
`proptastic::handle(…)`, so it compiles in a test that doesn't `use` them.

A `for_all(…)` across lines, a chain inside a macro, and one built outside the test function, in
a helper every property calling it shares, are refused with the line to paste. cargo compiles the
property's own test binary first, `cargo test --no-run -p bank --lib`, and a line that doesn't
compile is taken out again, with the compiler's last lines; then the property runs alone, as on
Java. `tests/e2e/cargo.rs` holds the command to this on a real workspace.
