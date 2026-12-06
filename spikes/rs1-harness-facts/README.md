# RS1: harness facts

The Rust edition keys a property's random stream, ids, the manifest, rerun lines and mutastic's
view of it on the test's name. It also needs a quiet panic hook, `failed at` from
`#[track_caller]`, and colour that is right when output is captured. The plan said all of these
came from docs and experience, so this spike checks them on the toolchains the library supports:
1.85.0, the library's MSRV (D1), and 1.100.0, the pinned one.

```sh
OUT=/some/dir spikes/rs1-harness-facts/run.sh   # needs 1.85.0, 1.100.0, cargo-nextest, script(1)
```

Each probe appends a line to `$OUT/facts.tsv`. Each run's output is kept beside it as
`$OUT/<scenario>.log`. The scenarios, on each toolchain:
- `cargo test`;
- `--test-threads=1`;
- `RUST_TEST_THREADS=1`;
- `--nocapture`;
- `--exact`;
- one test failing beside the quiet ones.

On 1.100.0 they also run:
- `cargo nextest run` 0.9.152;
- the same on a pseudo-terminal;
- `CARGO_TERM_COLOR=always`;
- `CLICOLOR_FORCE=1` piped.

Checked on Linux, 5 Dec 2026. All 21 runs did what's below.

## The test's name

| Where the test runs | `thread::current().name()` |
|---|---|
| `#[test]` at the top of an integration test | `a_top_level_test` |
| `#[test]` in `mod nested { mod deeper { … } }` | `nested::deeper::a_nested_test` |
| `#[test]` in the library's `mod tests` | `tests::a_unit_test` |
| `#[should_panic]` | its name, as above |
| `--test-threads=1` or `RUST_TEST_THREADS=1` | its name, as above, on both toolchains |
| `--exact` and nextest (one process per test, run through libtest) | its name, as above |
| a thread the test spawns | `None`, or the name the test gave it |
| `harness = false` | `main` |
| a doctest, edition 2021 or 2024 (merged on 1.100.0, separate on 1.85.0) | `main` |

1. **The thread is named on every libtest path, `--test-threads=1` included.** E2 needs no
   contract change for that.
2. **The name is the test's whole path in its crate (`nested::deeper::a_nested_test`).** The
   contract's identity binding takes both parts from it: the random stream is keyed on the last
   part, the function's name, as decision 12 keys every edition's on the name alone so that
   mutastic's renamed copies draw the same inputs; the manifest's `id` is the whole path, and
   `class` the path before the name. Two `fn sorts()` in different modules share a stream, as two
   Java methods of one name in different classes do, and keep their own ids. The binary isn't part
   of the name. The same path can exist in the library's tests and in an integration test, and RL9
   settles that for files (`NEXTEST_BINARY_ID` names the binary under nextest; under cargo, only
   `current_exe`'s name does, with its hash).
3. **Doctests and `harness = false` say `main`.** That's no test's name, so the library must not
   key on it. `check` there needs `.id(…)`, and without one it should stop with an error that
   says so, never run on a stream keyed on `main`. A thread the property spawns is unnamed, so
   the name is read once in `check`, on the test's own thread, and carried along.

## The quiet panic hook

One hook for the process, installed once, stays quiet only while a thread-local "inside a try"
flag is set (`quietly` in `facts/src/lib.rs`):
- **Under capture:** 500 quiet panics printed nothing, and a failing test beside them on another
  thread still printed its panic, once.
- **Under `--nocapture`:** the same.
- **Under nextest:** the same.
- **The previous hook is kept,** so libtest's capture still holds what a loud panic prints.

One gap: **a thread the property spawns doesn't inherit the flag.** Its panic is printed under
`--nocapture`. Under capture it is shown only if the test fails. RL15's scheduler spawns its own
threads, so it sets the flag on each of them.

## `#[track_caller]` through the chain

`Location::caller()` gave the user's line every time:
- for `property()`, and for `.check(…)` on its own line after `.tries(5)` in a chain over three
  lines (each its own line);
- through a generic helper of the library's;
- through a trait method, called statically and through `&dyn`;
- through a `macro_rules!` of the user's (the line of the macro's call).

So `at` (E2) and `failed at` (R6) come from `#[track_caller]` alone. A closure can't carry it on
stable, so `check` takes the place, not the closure.

## Colour and the terminal

| Run | stdout / stderr a terminal | Colour variables the test sees |
|---|---|---|
| `cargo test` on a terminal, captured | yes / yes | those the user set |
| `cargo test -- --nocapture` on a terminal | yes / yes | those the user set |
| doctests on a terminal | no / no | those the user set |
| `cargo nextest run` on a terminal | no / no | those the user set, plus `NEXTEST=1` |
| any run piped | no / no | those the user set |

1. **cargo doesn't hand its colour choice to the test.** `--color=always` reaches no test.
   `CARGO_TERM_COLOR` is seen only when it's in the user's environment, and the same goes for
   `CLICOLOR_FORCE`.
2. **Captured output still sees a terminal.** libtest captures in-process, so it doesn't touch
   the file descriptors. Colour picked by `is_terminal()` is then right when the failure is shown
   on that terminal, which is what E5 says.
3. **Under nextest a test never sees a terminal.** A failure there is plain unless
   `CLICOLOR_FORCE` or `CARGO_TERM_COLOR=always` is set. RL8's colour reads both.
4. **Rerun lines can tell nextest from cargo.** `NEXTEST=1` and `NEXTEST_TEST_NAME` (the whole
   path) tell nextest apart, and `NEXTEST_BINARY_ID` (`harness-facts::harness`) gives the
   `--binary-id`-style name for its rerun line. Under cargo, the binary's file name
   (`harness-<hash>`, `harness_facts-<hash>` for the library) says lib or integration test, as
   the plan's risk 3 expected.

## Not checked here

- **macOS and Windows:** the plan's "Mac check".
- **`#[tokio::test]`, `rstest` and `test-case`:** these wrap the test in libtest's thread and
  name it from the generated function, so the name rule above should hold. RV1's corpus checks
  them.
- **`panic = "abort"`:** refused by RL1 with a message, as planned.
