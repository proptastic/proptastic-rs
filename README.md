# proptastic for Rust, and the proptastic command

<img src=".github/pom.webp" alt="Pom, proptastic's pomegranate mascot, looking determined" width="150" align="right">

*Say what must hold for every input, and proptastic finds the input where it doesn't.*

[![CI](https://github.com/proptastic/proptastic-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/proptastic/proptastic-rs/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-docs.proptastic.io-blue)](https://docs.proptastic.io/)
[![Licence](https://img.shields.io/badge/licence-Apache%202.0-blue)](LICENSE)

An example-based test checks the inputs you thought of, and the bug is often in one you didn't.
A property says what must hold for every input, and proptastic draws input after input, shrinks a
failure to the smallest input that still fails, prints the line that pins it as an example, and
gives you the seed that replays it.

This repository holds two things:

- **The Rust library,** the crate `proptastic` in [crates/proptastic](crates/proptastic), with
  `proptastic-macros`, `proptastic-probes` and `proptastic-files` beside it. It's the Rust edition
  of proptastic, built to the one contract every edition keeps.
- **The `proptastic` command,** which runs any edition's properties through the project's own build:
  Rust's on cargo or nextest, Java's on Gradle or Maven, Swift's on SwiftPM or Xcode, C#'s and
  F#'s on dotnet. It makes the settings reach the tests, searches for longer when you ask, says
  what a run knows of each property, and keeps a counterexample as an example once you say so. It
  changes your code only then.

**[Documentation](https://docs.proptastic.io/)** ·
[Editions](https://docs.proptastic.io/editions/) ·
[Commands](https://docs.proptastic.io/reference/run/) ·
[Searching longer](https://docs.proptastic.io/guides/searching-longer/) ·
[Keeping an example](https://docs.proptastic.io/guides/keeping-an-example/)

## A property in Rust

Add the library from crates.io:

```sh
cargo add --dev proptastic
```

It builds on Rust 1.85 and later. A property is a chain inside a plain `#[test]`, so `cargo test`
and nextest run it as they run any other test:

<!-- snippet: readme-use readme-sorting -->
```rust
use proptastic::{for_all, integers, lists};

#[test]
fn sorting_keeps_every_element() {
    for_all(lists(integers::<i32>())).check(|list| {
        let mut sorted = list.clone();
        sorted.sort();
        assert_eq!(sorted.len(), list.len());
    });
}
```

Here is one that doesn't hold, under the same `use`:

<!-- snippet: readme-failing -->
```rust
#[test]
fn failing() {
    for_all(integers::<i32>()).check(|n| assert!(n.unsigned_abs() < 1_000, "{n} is too big"));
}
```

It fails with the line it failed on and the check's own message, then which property failed
and how, the smallest input that fails, the `.example(…)` that pins it, where it failed, the
command that runs it again from its seed, and the file the run saved. This is the library's
own test of it, `crates/proptastic/tests/report/rerun.rs`, as its golden,
[rerun.txt](crates/proptastic/tests/goldens/rerun.txt), holds it:

<!-- capture: crates/proptastic/tests/goldens/rerun.txt -->
```text
↳ assert!(n.unsigned_abs() < 1_000, "{n} is too big")   rerun.rs:15
1000 is too big

failing failed after 1 try (seed 0x5eed)
  shrunk counterexample: 1000
                 pin it: .example(1000_i32)
              failed at: crates/proptastic/tests/report/rerun.rs:15:42
                  rerun: PROPTASTIC_SEED=0x5eed cargo test -p proptastic --test report -- --exact rerun::failing
                  saved: target/proptastic/events/proptastic__report_rerun__failing-33772523.json
```

The next run tries that input first. The [crate's README](crates/proptastic/README.md) and its
[API reference on docs.rs](https://docs.rs/proptastic/latest/proptastic/) have the rest.

## Running it with the command

In a Cargo workspace that depends on `proptastic`:

```sh
proptastic run
```

It runs the properties through cargo, or through nextest where `cargo nextest` is installed. The
first run runs every test, as no build can tell a property from a plain test, and the library
writes down which ones were properties; from then on, `proptastic run` builds the test binaries
and runs only those. When one fails, the `Next:` line is the command that runs it alone, from the
same seed. A workspace that doesn't depend on `proptastic` is told how to add it. Then:

```sh
proptastic explain                  # what the last run knows of each property
proptastic example                  # the counterexamples waiting to be kept
proptastic fuzz --for=30m           # search for longer
```

On cargo, `fuzz` builds the tests with sanitizer coverage, on stable Rust, and steers its search
toward inputs that reach new code. Where it can't, it runs rounds of the test binaries, and its
first line says why. In a Gradle or Maven project the same commands run the Java library's
properties, in a Swift package or an Xcode project the Swift library's, and in a C# or F#
solution or project the C# or F# library's.

## What the command does

It works on cargo, nextest, Gradle, Maven, SwiftPM, Xcode and dotnet.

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
which runs any of them. The command is written in Rust, but it isn't the Rust library: it reads
the files a library writes, never its code. It picks the edition a project uses from its build
files, so the same `proptastic run` works in each.
[Editions](https://docs.proptastic.io/editions/) lists the editions.

## Install

On macOS or Linux, the installer puts the latest release in `~/.proptastic` and links
`proptastic` into `~/.local/bin`:

```sh
curl -fsSL https://proptastic.io/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://proptastic.io/install.ps1 | iex
```

Each checks the download against the release's `SHA256SUMS`. Run it again to update. To uninstall,
delete `~/.proptastic` and the link `~/.local/bin/proptastic`; on Windows, delete
`%USERPROFILE%\.proptastic` and take its `bin` folder out of your user `Path`.
[Install](https://docs.proptastic.io/getting-started/install/) has the details.

To build it from a clone instead, you need the Rust toolchain
[rust-toolchain.toml](rust-toolchain.toml) pins, which rustup installs on first use, and
[just](https://just.systems):

```sh
git clone https://github.com/proptastic/proptastic-rs.git
cd proptastic-rs
just install
```

That puts `proptastic` in Cargo's `bin` directory.

## Status

Each release is on GitHub, with the command built for macOS, Linux and Windows, and the
library's crates are on crates.io: `proptastic`, `proptastic-macros`, `proptastic-probes` and
`proptastic-files`. [CHANGELOG.md](CHANGELOG.md) says what each release changed, and the changes
waiting for the next are in [changes/](changes/).

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). In short, the
build's commands are [just](https://just.systems) recipes (`just --list`), and `just check` runs
the format, every lint as an error, and the tests; `just msrv` builds the library's crates on
their oldest Rust. [AGENTS.md](AGENTS.md) has the conventions the code is held to, and
[ARCHITECTURE.md](ARCHITECTURE.md) how it's built. The shared command line comes from
mutastic-rs's `tastic-*` crates, and the contract every edition is checked against from the Java
library's repository. To report a vulnerability, see [SECURITY.md](SECURITY.md). Everyone taking
part agrees to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence

[Apache License 2.0](LICENSE).
