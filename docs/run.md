# Running the properties

Your properties are plain `@Test` methods, so `./gradlew test` already runs them. What it doesn't do
is make a setting reach them: change `PROPTASTIC_SEED` and Gradle calls the test task up to date,
and runs nothing. `proptastic run` runs them through your build all the same, with the settings you
ask for, and says what each property found.

It runs Gradle builds today; Maven's comes next. Each output below was captured from a real run on
proptastic's quickstart, whose `Sort` drops duplicates, and `tests/run.rs` holds the command to it,
replaying the files that run wrote.

## The first run

No build can tell a property from a plain test, so the first run runs every test, and the library
writes down which ones were properties (`build/proptastic/properties.json`). From then on,
`proptastic run` runs only those.

```sh
proptastic run
```

<!-- output: first -->
```text
 Failed ────────────────────────────────────────────────────────────────

  ✗ SortTest#sortKeepsSize  counterexample ca97c5d54
    expected: <2> but was: <1>

    sortKeepsSize failed after 1 try (seed 0x2fc03457e2e24c2)
      shrunk counterexample: xs = [0, 0]
                     pin it: .example(List.of(0, 0))
                      rerun: proptastic run --only='SortTest#sortKeepsSize()' --seed=0x2fc03457e2e24c2

 Next: proptastic run --only='SortTest#sortKeepsSize()' --seed=0x2fc03457e2e24c2

 Properties  ✗ 1 failed (1)
        Ran  ./gradlew test --rerun

registered 1 property; later runs run only those
```

It exits 1: a property has a counterexample. The card is proptastic's own report, as the test
printed it, with the check's message above it.

## Running it again

The `Next:` line runs that property alone, from the same seed. It's the failure's own `rerun:` line,
in this command's words, as the run asked the library for them.

```sh
proptastic run --only='SortTest#sortKeepsSize()' --seed=0x2fc03457e2e24c2
```

<!-- output: rerun -->
```text
 Failed ────────────────────────────────────────────────────────────────

  ✗ SortTest#sortKeepsSize  counterexample ca97c5d54
    expected: <2> but was: <1>

    sortKeepsSize failed on its saved counterexample (seed 0x2fc03457e2e24c2)
      shrunk counterexample: xs = [0, 0]
                     pin it: .example(List.of(0, 0))
                      rerun: proptastic run --only='SortTest#sortKeepsSize()' --seed=0x2fc03457e2e24c2

 Next: proptastic run --only='SortTest#sortKeepsSize()' --seed=0x2fc03457e2e24c2

 Properties  ✗ 1 failed (1)
        Ran  ./gradlew test --rerun --tests SortTest.sortKeepsSize
```

It ran only `SortTest.sortKeepsSize`, with `--rerun`, so Gradle ran the test though nothing in the
code had changed. The counterexample it saved came first, and failed again.

## Once it's fixed

With `Sort` keeping every number, `proptastic run` passes, and exits 0. It runs only the property
now, as the first run registered it.

```sh
proptastic run
```

<!-- output: passes -->
```text
 ✓ SortTest#sortKeepsSize  100 tries · seed 0x5b9d79b7fb51deb1

 Properties  ✓ 1 passed (1)
        Ran  ./gradlew test --rerun --tests SortTest.sortKeepsSize
```

## What reaches the tests

Each setting goes to the tests as its variable, the one channel every build passes on, and every
`PROPTASTIC_*` you've set passes through as it is:

| Option | Variable |
|---|---|
| `--seed=0x5eed` | `PROPTASTIC_SEED=0x5eed` |
| `--tries=500` | `PROPTASTIC_TRIES=500` |
| `--profile=nightly` | `PROPTASTIC_PROFILE=nightly` |
| `--replay` | `PROPTASTIC_TRIES=0`: the examples, the saved counterexample and the corpus, no new tries |
| `--no-shrink` | `PROPTASTIC_SHRINK=false` |
| `--statistics` | `PROPTASTIC_STATISTICS=on` |
| `--color=never` | `PROPTASTIC_COLOR=never` |

It also sets `PROPTASTIC_COMMANDS=proptastic`, so a failure's `rerun:` line is a `proptastic run`
line, and takes away `PROPTASTIC_EVENTS`, as the summary is read from the events. Words after `--`
go to Gradle as they are: `proptastic run -- --offline`.

## Choosing properties

- `--only=sortKeepsSize` runs one property: by its id as the manifest has it,
  `SortTest#sortKeepsSize()`; by the name a failure prints, `SortTest#sortKeepsSize`; or by its
  method's name, when only one property has it.
- `--at=src/test/java/SortTest.java:19` runs the property whose `forAll` is on that line.

Both can be given more than once. A name or line that matches nothing is an error, with the close
name or the lines that have a `forAll`: it never runs nothing and calls that a pass.

In a build of several modules, each module's test task runs only its own properties:
`./gradlew :core:test --rerun --tests … :app:test --rerun --tests …`.

## How it exits

| Exit | When |
|---|---|
| 0 | Every property it ran passed |
| 1 | A property has a counterexample |
| 2 | A mistake in the command, or nothing it could run |
| 3 | The build failed and no property did: the build itself, or a test that isn't a property |

The summary is made from the events the run wrote, never from Gradle's output, which goes to
stderr as it comes. Under `--format=jsonl` or `agent`, the run's events are printed a line each,
and Gradle's output is kept back, its last lines quoted if the build fails.
