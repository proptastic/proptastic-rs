# Searching for longer

A run tries each property a hundred times or so, at random. Some bugs need an input with a shape
random tries almost never draw: a header whose first four bytes are a magic number, the third of
five nested options set. `proptastic fuzz` searches for as long as you give it, the corpus first,
and stops at the first counterexample.

When it can start its worker, the search is coverage-guided: the worker runs on the tests' own
class path and JVM, with proptastic's agent counting the branches the code under test reaches in
`--cover`'s packages (by default the properties' test classes' packages), and it keeps and changes
the inputs that reach a branch none before them did. So it climbs into the code rather than
sampling around its entrance. It needs a test JDK of 24 or later, and `proptastic-fuzz` and
`proptastic-agent` at the project's proptastic version. Otherwise it runs the build in rounds, a
fresh seed each, and its first line says it isn't coverage-guided, and why.

It never says a property passed: a search that finds nothing says what it searched.

On a Cargo workspace there's no worker: the test binary searches. `fuzz` has cargo build the test
targets that hold the properties with coverage counters, on stable, in a target directory of its
own, `target/proptastic/fuzz`, with proptastic as the build's `RUSTC_WORKSPACE_WRAPPER` adding them
to the workspace's own crates. It then runs each property in a process of its own, `--workers` at
once, and counts the branches reached over those loaded in the workspace's crates, never
proptastic's own: its engine, compiled into your test crate as it's generic, is told apart by the
test binary's symbols, and where those can't be read, as on Windows, the count is said to be the
test binary's, `branches in codec's test binary`. Where that build fails, a
`RUSTC_WORKSPACE_WRAPPER` of your own is set, or a binary has no counters, it runs rounds of the
plain test binaries instead, and its first line says why.

Each output below was captured from a real search of a header reader (Gradle, JDK 25) that
divides by a count of blocks only the magic bytes `CA FE BA BE` reach: proptastic's own
[`codec.HeaderReader`](https://github.com/proptastic/proptastic/tree/main/agent/src/test/java/codec),
which its docs' fuzzing page searches too. `tests/e2e/fuzz.rs` holds the command to it, replaying what
that search's worker said and left.

## A counterexample

```sh
proptastic fuzz --seed=0x5eed --for=20s --only=anyBytesReadAsAHeaderOrNone
```

<!-- output: found -->
```text
 Found ─────────────────────────────────────────────────────────────────

  ✗ HeaderTest#anyBytesReadAsAHeaderOrNone  counterexample c657fb13a
    anyBytesReadAsAHeaderOrNone failed after 3,112 tries of a search (seed 0xcd66f10181a3a6e4)
      shrunk counterexample: bytes = HexFormat.of().parseHex("cafebabe0000")
                     pin it: .example(HexFormat.of().parseHex("cafebabe0000"))
                      rerun: proptastic run --only='codec.HeaderTest#anyBytesReadAsAHeaderOrNone()' --seed=0xcd66f10181a3a6e4

 Next: proptastic example c657fb13a · or propose: proptastic example c657fb13a --propose --reason="<why>" · search again: proptastic fuzz --seed=0x5eed --for=20s --only=anyBytesReadAsAHeaderOrNone

 Reports  build/proptastic/report/report.json · build/proptastic/report/index.html

searched 1.0s · 3,112 tries · seed 0x5eed · found c657fb13a
```

## Nothing found

```sh
proptastic fuzz --seed=0x5eed --for=4s
```

<!-- output: nothing -->
```text
searched 1.0s · 83,645 tries · 11 of 43 branches in codec · seed 0x5eed · nothing found
```

## Searching the same way again

Every search's seed comes from one seed, `--seed`'s, or one drawn at random when it isn't given;
the first line and the summary both say it. Each worker draws its own searches' seeds from it, in
turn, so the same seed searches the same way again: on the same build, from the same corpus and
`.proptastic/fuzz/`, with the same `--workers`, and with `--tries` rather than `--for` as its
limit. `--tries` alone searches each property once, for that many tries, and then fuzz ends.

```sh
proptastic fuzz --seed=0x5eed --tries=100000 --workers=1
```

What can still change it: the branches a search reaches move with the machine, the compiler and
any commit of your code or proptastic's, and what a search keeps is what it changes next. Each
search writes `.proptastic/fuzz/`, so a second starts from what the first kept; time limits cut a
search wherever it is; and with more than one worker, a counterexample one finds stops the others
wherever they are. On a Cargo workspace a search is guided only by the branches it counts, never
proptastic's own code nor core's checks of an address, which branch on where the process's memory
falls; where the test binary's symbols can't be read, as on Windows, every branch guides it, so
there a path or a setting of another length can move it too. A find's `Next:` line says how to
search the same way again, once it's fixed.

## Stopping it

Without `--for`, it searches until you stop it. The first Ctrl-C tells the worker to stop, and
`fuzz` says what it searched and exits 130; the corpus is kept. A second Ctrl-C ends it at once.

```sh
proptastic fuzz --seed=0x5eed --only=aShortHeaderIsNone
```

<!-- output: ctrl-c -->
```text
searched 1.0s · 30,123 tries · 3 of 43 branches in codec · seed 0x5eed · stopped with Ctrl-C, nothing found
```

## Host rounds

On a test JDK below 24 the agent can't run, so `fuzz` runs the build in rounds instead:

```sh
proptastic fuzz --seed=0x5eed --for=20s --only=aShortHeaderIsNone
```

<!-- output: rounds -->
```text
 ! host rounds, not coverage-guided: the test JDK is 17, and the agent needs 24
 Reports  build/proptastic/report/report.json · build/proptastic/report/index.html

searched 1.0s · 40.8M tries · seed 0x5eed · nothing found
```
