# Running the properties

Your properties are plain `@Test` methods, so `./gradlew test` or `./mvnw test` already runs them.
What it doesn't do is make a setting reach them: change `PROPTASTIC_SEED` and Gradle calls the test
task up to date, and runs nothing; and neither build runs only your properties, by their names.
`proptastic run` runs them through your build all the same, with the settings you ask for, and says
what each property found.

It runs Gradle and Maven builds. Each output below was captured from a real run, on proptastic's
quickstart (Gradle), whose `Sort` drops duplicates, or on its `sample-maven`, and `tests/run.rs`
holds the command to it, replaying the files that run wrote.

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

## On Maven

Maven's runs read the same. The first runs `./mvnw test` (`mvn` without a wrapper), and `verify`
when a pom names Failsafe, so its integration tests run too. Captured on proptastic's
`sample-maven`, one of whose properties fails on purpose: `SurefireProperties` checks that a
failure prints Maven's own rerun line, which under `proptastic run` is proptastic's instead.

```sh
proptastic run
```

<!-- output: maven-first -->
```text
 ✓ CounterProperties#aCounterOfAdditionsNeverGoesBelowZero  100 tries · seed 0x7914e1b3d0fb5d8e
 ✓ ListsProperties#reversesTwice                            100 tries · seed 0x2cb3c0b5d447b02b
 ✓ ListsProperties#sortsAsTheJdkDoes                        100 tries · seed 0x33d1e03557e72184
 ✓ SurefireProperties#eventsGoUnderTarget                   5 tries · seed 0x2ccf4e74137cd1e6

 Failed ────────────────────────────────────────────────────────────────

  ✗ SurefireProperties#aFailurePrintsMavensRerunLine  counterexample ca1714346
    expected: <2> but was: <1>

    aFailurePrintsMavensRerunLine failed after 3 tries (seed 0xaaa2364ca95a90c)
      shrunk counterexample: xs = [0, 0]
                     pin it: .example(List.of(0, 0))
                      rerun: proptastic run --only='com.example.SurefireProperties#aFailurePrintsMavensRerunLine()' --seed=0xaaa2364ca95a90c

 Next: proptastic run --only='com.example.SurefireProperties#aFailurePrintsMavensRerunLine()' --seed=0xaaa2364ca95a90c

 Properties  ✓ 4 passed · ✗ 1 failed (5)
        Ran  ./mvnw test

registered 5 properties; later runs run only those
```

Its `Next:` line runs that property alone, with `-Dtest`:

```sh
proptastic run --only='com.example.SurefireProperties#aFailurePrintsMavensRerunLine()' --seed=0xaaa2364ca95a90c
```

<!-- output: maven-rerun -->
```text
 Failed ────────────────────────────────────────────────────────────────

  ✗ SurefireProperties#aFailurePrintsMavensRerunLine  counterexample ca1714346
    expected: <2> but was: <1>

    aFailurePrintsMavensRerunLine failed on its saved counterexample (seed 0xaaa2364ca95a90c)
      shrunk counterexample: xs = [0, 0]
                     pin it: .example(List.of(0, 0))
                      rerun: proptastic run --only='com.example.SurefireProperties#aFailurePrintsMavensRerunLine()' --seed=0xaaa2364ca95a90c

 Next: proptastic run --only='com.example.SurefireProperties#aFailurePrintsMavensRerunLine()' --seed=0xaaa2364ca95a90c

 Properties  ✗ 1 failed (1)
        Ran  ./mvnw test -Dtest='com.example.SurefireProperties#aFailurePrintsMavensRerunLine' -Dsurefire.failIfNoSpecifiedTests=false
```

Two properties of one class run in one `-Dtest`, their methods joined by `+`:

```sh
proptastic run --only=reversesTwice --only=sortsAsTheJdkDoes
```

<!-- output: maven-only -->
```text
 ✓ ListsProperties#reversesTwice      100 tries · seed 0x11cffef941685330
 ✓ ListsProperties#sortsAsTheJdkDoes  100 tries · seed 0x40bf76342da8f1c8

 Properties  ✓ 2 passed (2)
        Ran  ./mvnw test -Dtest='com.example.ListsProperties#reversesTwice+sortsAsTheJdkDoes' -Dsurefire.failIfNoSpecifiedTests=false
```

How it selects them, checked on Surefire 3.5's JUnit Platform provider:

- `-Dtest='Class#method'` selects one property, by the class's full name or its own.
- `+` joins methods of one class, `Class#one+two`; a comma joins classes, `A#one,B#two`. `+` doesn't
  join classes: `-Dtest='A#one+B#two'` runs `A#one` alone, and says nothing of `B#two`.
- `-Dsurefire.failIfNoSpecifiedTests=false` lets a module where the filter matches nothing pass. A
  pom that sets `<failIfNoTests>true</failIfNoTests>` itself still fails there, as its own setting
  wins.
- A property in a class Failsafe runs (`IT*`, `*IT`, `*ITCase`, where a pom names Failsafe) runs
  under `verify` with `-Dit.test` and `-Dit.failIfNoSpecifiedTests=false`. Surefire runs in
  `verify` too, and nothing skips it alone (`skipTests` skips Failsafe as well), so when only
  Failsafe's properties are chosen, `-Dtest='!*'` runs none of the unit tests.

Surefire runs only classes named as tests, `*Test`, `Test*`, `*Tests` and `*TestCase`, unless the
pom includes others, so a `*Properties` class doesn't run by default. When a class calls `forAll`,
no run has registered it, and no `<include>` takes it, `run` says so beside its summary, with the
include that runs it:

```text
 ! Surefire didn't run ListsProperties, though it calls forAll: it runs only classes named *Test,
   Test*, *Tests or *TestCase unless the pom includes others. To run it, add
   <include>**/*Properties.java</include> to Surefire's <includes> in pom.xml.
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
go to the build as they are: `proptastic run -- --offline`.

## Choosing properties

- `--only=sortKeepsSize` runs one property: by its id as the manifest has it,
  `SortTest#sortKeepsSize()`; by the name a failure prints, `SortTest#sortKeepsSize`; or by its
  method's name, when only one property has it.
- `--at=src/test/java/SortTest.java:19` runs the property whose `forAll` is on that line.

Both can be given more than once. A name or line that matches nothing is an error, with the close
name or the lines that have a `forAll`: it never runs nothing and calls that a pass.

In a Gradle build of several modules, each module's test task runs only its own properties:
`./gradlew :core:test --rerun --tests … :app:test --rerun --tests …`. Maven's `-Dtest` goes to
every module, and each runs the properties it has.

## How it exits

| Exit | When |
|---|---|
| 0 | Every property it ran passed |
| 1 | A property has a counterexample |
| 2 | A mistake in the command, or nothing it could run |
| 3 | The build failed and no property did: the build itself, or a test that isn't a property |

The summary is made from the events the run wrote, never from the build's output, which goes to
stderr as it comes. Under `--format=jsonl` or `agent`, the run's events are printed a line each,
and the build's output is kept back, its last lines quoted if the build fails.
