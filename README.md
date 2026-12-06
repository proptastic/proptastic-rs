# proptastic's command line

<img src=".github/pom.webp" alt="Pom, proptastic's pomegranate mascot, looking determined" width="150" align="right">

*Say what must hold for every input, and proptastic finds the input where it doesn't.*

[![CI](https://github.com/proptastic/proptastic-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/proptastic/proptastic-rs/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-docs.proptastic.io-blue)](https://docs.proptastic.io/)
[![Licence](https://img.shields.io/badge/licence-Apache%202.0-blue)](LICENSE)

Your properties already run: they sit in plain `@Test` methods, and `./gradlew test` or
`mvn test` runs them. What the build leaves to you is everything around them. Change the seed
and Gradle calls the test task up to date, so the setting never reaches a test and nothing says
so. A long search needs a live display and a clean stop on Ctrl-C. A counterexample worth keeping
has to be copied into the code by hand.

`proptastic`, the command this repository builds, does those jobs. It runs your properties
through your project's own build, searches for longer when you ask it to, says what a run knows of
each property, and keeps a counterexample as a test once you say so. It changes your code only
then.

**[Documentation](https://docs.proptastic.io/)** ·
[Commands](https://docs.proptastic.io/reference/run/) ·
[Searching longer](https://docs.proptastic.io/guides/searching-longer/) ·
[Keeping an example](https://docs.proptastic.io/guides/keeping-an-example/) ·
[Java library](https://github.com/proptastic/proptastic)

## What it does

| Command | What it's for |
|---|---|
| [`proptastic run`](https://docs.proptastic.io/reference/run/) | Runs the properties through the build's own test runner, with the settings asked for, and sums up what each found |
| [`proptastic fuzz`](https://docs.proptastic.io/reference/fuzz/) | Searches for a counterexample for as long as you allow, starting from the inputs kept before |
| [`proptastic explain`](https://docs.proptastic.io/reference/explain/) | Says everything the last run knows of a property |
| [`proptastic example`](https://docs.proptastic.io/reference/example/) | Keeps a saved counterexample as an `.example(…)` in the property's code, or proposes it for a person to accept |
| [`proptastic corpus`](https://docs.proptastic.io/reference/corpus/) | Shows, merges and prunes the inputs kept for each property |

Every command reads as [mutastic](https://github.com/mutastic/mutastic-rs)'s do: the same help
layout, the same errors, and output for people, coding agents and tools.

## One library, one command

proptastic is a library your tests call, with an edition for each language, and this command,
which runs any of them.

- **The Java library**, for Java and Kotlin, is
  [proptastic/proptastic](https://github.com/proptastic/proptastic). It's what this command runs
  today, under Gradle or Maven.
- **The Rust library** is being built to the same contract. It will be the crate `proptastic`,
  which you add with `cargo add proptastic --dev`; the command's own crate is `proptastic-cli`, so
  that name stays the library's.
- **The Swift library** is planned.

This command is written in Rust, but it isn't the Rust library. It picks the edition a project
uses from its build files, so the same `proptastic run` works in each. A Cargo project is read as
its workspace, and one that doesn't depend on `proptastic` is told how to add it; running a Rust
project's properties comes next. In a Swift project today, it says that edition isn't released
yet. [Editions](https://docs.proptastic.io/editions/)
says how far along each one is.

## Install

From the first release, on macOS or Linux, the installer puts the latest release in
`~/.proptastic` and links `proptastic` into `~/.local/bin`:

```sh
curl -fsSL https://proptastic.io/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://proptastic.io/install.ps1 | iex
```

Each checks the download against the release's `SHA256SUMS`. Run it again to update; remove the
two directories to uninstall. [Install](https://docs.proptastic.io/getting-started/install/) has
the details, and your project needs the Java library too, which that page also covers.

It isn't released yet: it ships with the Java library's first release, and until then the
installer says so and installs nothing. Nothing is on crates.io, where the names are reserved.
Until then, build it from a clone. You need the Rust toolchain
[rust-toolchain.toml](rust-toolchain.toml) pins, which rustup installs on first use, and
[just](https://just.systems):

```sh
git clone https://github.com/proptastic/proptastic-rs.git
cd proptastic-rs
just install
```

That puts `proptastic` in Cargo's `bin` directory.

## Quick start

In a Gradle or Maven project with properties:

```sh
proptastic run
```

The first run runs every test, as no build can tell a property from a plain test, and the library
writes down which ones were properties; from then on, `proptastic run` runs only those. When one
fails, the `Next:` line is the command that runs it alone, from the same seed. Then:

```sh
proptastic explain                  # what the last run knows of each property
proptastic example                  # the counterexamples waiting to be kept
proptastic fuzz --for=30m           # search for longer
```

[proptastic run](https://docs.proptastic.io/reference/run/) and the pages beside it have every
option, and the output of a real run.

## Status

`run`, `fuzz`, `explain`, `example` and `corpus` work on Gradle and Maven projects. Nothing here
is released or promised yet: the changes waiting for the first release are in
[changes/](changes/).

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). In short, the
build's commands are [just](https://just.systems) recipes (`just --list`), and `just check` runs
the format, every lint as an error, and the tests; [AGENTS.md](AGENTS.md) has the conventions the
code is held to, and [ARCHITECTURE.md](ARCHITECTURE.md) how it's built. The shared command line
comes from mutastic-rs's `tastic-*` crates, and the contract every edition is checked against
from the Java library's repository.

## Licence

[Apache License 2.0](LICENSE).
