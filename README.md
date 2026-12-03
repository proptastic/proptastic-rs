# proptastic-rs

A Java team can already run proptastic: its properties sit in plain `@Test` methods, and
`./gradlew test` or `mvn test` runs them. Three jobs are still left to the person:

- making settings reach the tests (the seed, the tries, the profile), which goes wrong silently on
  Gradle when it calls the test task up to date;
- searching for a long time, with a live display and Ctrl-C handled;
- turning a counterexample into a pinned `.example(…)`, with a person deciding.

`proptastic`, the command this repository builds, does those three jobs, and `explain` says what a
run knows. It drives the project's own build, reads the files the library writes, and changes the
code only when a person says so. It ships with proptastic for Java 1.0.

**It isn't finished.** The front door is: every command and option is declared, `--help` and
each command's help are written from them, a mistyped line gets the family's errors (with a
`run-failed` event under `--format=agent` or `jsonl`), and a directory is routed to its edition by
its build files. `proptastic run` runs a Gradle or Maven build's properties, as
[docs/run.md](docs/run.md) shows, `proptastic explain` says what a run knows of each, as [docs/explain.md](docs/explain.md) shows,
`proptastic example` keeps a counterexample as an `.example(…)`, as
[docs/example.md](docs/example.md) shows, and `proptastic corpus` shows, merges and prunes the
inputs kept, as [docs/corpus.md](docs/corpus.md) shows, and `proptastic fuzz` searches for longer,
coverage-guided where its worker runs, as [docs/fuzz.md](docs/fuzz.md) shows. Nothing
here is released or promised.

## What it will do

| Command | Job |
|---|---|
| `proptastic run` | Runs the properties through the build's own test runner, with the settings asked for, and summarises them |
| `proptastic fuzz --for=30m` | Searches for a counterexample within a time budget, corpus first; coverage-guided where its worker runs, else rounds of the build |
| `proptastic example ID` | Pins a saved counterexample as an `.example(…)`, or proposes it for a person to accept |
| `proptastic explain PROPERTY` | Says everything the last run knows of a property |
| `proptastic corpus` | Shows, merges and prunes the inputs kept |

## Building it

```sh
just setup        # once per clone: the commit message hook
just check        # the format, every lint as an error, and the tests
just run --help   # build proptastic and run it
```

You need the Rust toolchain [rust-toolchain.toml](rust-toolchain.toml) pins (rustup installs it on
first use) and [just](https://just.systems) 1.59.0 or later. [CONTRIBUTING.md](CONTRIBUTING.md) says
how a change is made, [AGENTS.md](AGENTS.md) the conventions the code is held to, and
[ARCHITECTURE.md](ARCHITECTURE.md) how it's built.

## The family

proptastic is a sibling of [mutastic](https://github.com/mutastic/mutastic-rs), and reads as it
does: the same help layout, errors, formats and verbs. The shared command line comes from
mutastic-rs's `tastic-*` crates, taken from git at a commit. The library and its contract are in
[proptastic/proptastic](https://github.com/proptastic/proptastic).

## Licence

[Apache License 2.0](LICENSE).
