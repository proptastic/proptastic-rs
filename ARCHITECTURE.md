# Architecture

How proptastic's CLI is built, for people working on it. [README.md](README.md) says what it's for.

## The workspace

A Cargo workspace, so the CLI's parts are crates that can't reach into each other. Today it holds
one; the plan adds the rest as their slices land, each with what it alone knows.

| Crate | What it is | When |
|---|---|---|
| `proptastic-cli` | The binary, `proptastic`: the five commands, routing a directory to its edition, help, errors | Now: the front door |
| `proptastic-hosts` | How to run the tests on each build tool, select one property, pass settings and read the exit: Gradle and Maven for 1.0 | `run` |
| `proptastic-files` | Readers and writers for what the library leaves: the manifest, the events, counterexamples, corpus entries, `.proptastic/proposals.yaml` | With `run` |
| `proptastic-pin` | Inserting, finding and removing a pinned `.example(…)` line in source, per language | `example` |
| `proptastic-search` | Fuzz's loop: budgets, rounds, the live block, Ctrl-C | `fuzz` |

The order holds: `cli` uses `search`, `pin`, `hosts` and `files`; nothing reaches up. A layers test,
as mutastic-rs's `tests/layers.rs`, holds it once there's a second crate. The name `proptastic`
belongs to the Rust library, which users add with `cargo add proptastic --dev`, so the binary's
crate is `proptastic-cli`.

## What comes from mutastic-rs

The family's command line is mutastic-rs's `tastic-*` crates, taken from git at one commit, as
mutastic-swift takes mutastic's core, and moved to a tag before a release
([Cargo.toml](Cargo.toml)'s `[workspace.dependencies]`):

- `tastic-cli`: commands, options, environment and exit codes declared once (`Declaring`), help
  written from them, the one close name for a mistyped word, the errors' shape, and which edition
  reads a directory by its build files.
- `tastic-output`: colour roles, glyphs, escaping, help's layout, close names, the progress bar
  and heartbeat, the events' envelope.
- `tastic-terminal`: the terminal's width, keys and Ctrl-C, the family's one crate with unsafe
  code. Taken with `fuzz`.

`proptastic-cli`'s `Proptastic` (`declared.rs`) gives its words to `tastic-cli` through
`Declaring`: its name, its tagline, its five commands and their options, its variables and exit
codes, from which `--help` and `docs/commands.json` are written. Inside the crate:

- `line.rs` reads the words after `proptastic` as the declarations say, with the family's close
  names for a mistyped command, option or value;
- `project.rs` puts the words a command takes in their places, checks the directory, and routes
  it to its edition: Java's builds run on Gradle or Maven, Rust's and Swift's wait for their
  editions (`edition-not-released`);
- `failure.rs` holds the error codes, a closed list from the contract's `errors`, and writes the
  `run-failed` event.

A change the CLI needs in the family's crates is a pull request to mutastic-rs, then a move of the
rev here.

## The contract

proptastic's contract, `contract/v1.json` in proptastic/proptastic, states what every edition and
the CLI share. It's kept here as a copy at a pinned commit ([contract/README.md](contract/README.md)),
and `crates/proptastic-cli/tests/contract.rs` checks the CLI against it: the copy against its pin;
the commands, options, variables, exit codes and error codes against the CLI section; the help's
layout, proptastic's and each command's; and each of the contract's `errorCases`, run against the
binary, to its exit, code and first line. `tests/docs.rs` holds `docs/commands.json` and
`docs/reference/commands.md` to the declarations (`just docs-output` writes them again).
