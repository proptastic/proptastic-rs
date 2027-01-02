# What's wrong with the setup

`proptastic doctor` says what's wrong with how a project uses proptastic, and what its last run
says of its properties, each with what fixes it. It reads the settings, the test sources and what
the last run left: it builds nothing, runs no test and writes nothing, so it's quick, and safe to
run anywhere.

The output below was captured from a real run on the calendar sample (Gradle) with a few things
wrong, and `tests/e2e/doctor.rs` holds the command to it.

```sh
proptastic doctor
```

<!-- output: found -->
```text
 ✗ PROPTASTIC_TRIES is 1k, which isn't a whole number, so every property fails  settings-unreadable
     fix  export PROPTASTIC_TRIES=1000

 ! 1 test file has properties that no run on record had  not-run
     FeeTest.java
     forAll tries nothing until .check(…) ends its chain.
     fix  end each forAll with .check(…)
     open https://docs.proptastic.io/help/troubleshooting/#the-build-ran-no-properties

 ! Every property tries the same inputs every run, as PROPTASTIC_SEED is set  fixed-seed
     fix  unset PROPTASTIC_SEED   a failure prints the seed to run it again with
     open https://docs.proptastic.io/concepts/seeds-and-replay/

      From  the run on 3 December, 2 days ago
    Doctor  [FAIL] 1 broken · 2 to improve · 8 fine
```

`✗` marks what's broken: proptastic can't do what the project asks. That alone makes `doctor` exit
1, so a CI step fails on it and not on what there is to improve, marked `!`. A check with no run to
go by waits, and the summary says how many.

## What it looks for

| Check | Finds | Needs a run |
| --- | --- | --- |
| `settings-unreadable` | a `PROPTASTIC_` setting whose value no property can read: broken | |
| `proposals-unreadable` | proposed examples that don't read: broken | |
| `no-properties` | no test that makes a property | |
| `no-run` | properties in the code, and no run of them on record | |
| `not-run` | test files with properties that no run on record had, and the likely cause | yes |
| `fixed-seed` | a seed in the code or the settings, so every run tries the same inputs | yes |
| `few-tries` | `PROPTASTIC_TRIES` set to fewer than 100, over whatever the code asks for | |
| `many-discards` | properties that throw away half or more of what they draw | yes |
| `slow-properties` | a few properties that take most of the time | yes |
| `corpus-unused` | saved inputs no property uses | yes |
| `proposals-waiting` | proposed examples, which wait for a person | |

It finds properties in the test sources by the word that makes one, `for_all`, `forAll` or
`ForAll`, outside comments and strings. Nothing is compiled, so a function of the same name from
elsewhere counts as one.

Where no property has run, `no-run` and `not-run` name what keeps them out, when the text shows it:

- a class whose name Maven doesn't run
- a Rust file no `mod` names, or one compiled only with a feature that's off
- tests marked to be passed over: `#[ignore]`, `@Disabled`, `@Ignore`, `.disabled(…)`, `Skip`,
  `[Ignore]`
- a tag the build file leaves out
- a function that makes a property, isn't marked as a test and isn't called by one
- JUnit 5's tests in a Gradle build with no `useJUnitPlatform()`
- a chain nothing ends

Each is said only where it's true of every property in the file. A `proptastic run` that passes with
no property in it ends with `To see why: proptastic doctor`.

## For an agent, and for a tool

`--format=agent` puts the verdict first, then each finding with its evidence, its fix and when it's
done. `--format=jsonl` prints a `doctor-finding` event for each, then `doctor-finished` with the
counts, in the events schema's shape.
