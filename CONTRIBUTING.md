# Contributing to proptastic-rs

This page is how the work on proptastic-rs is done, so that it reads the same as in mutastic-rs
and mutastic-swift.

## Reporting a bug or asking for something

Open an [issue](https://github.com/proptastic/proptastic-rs/issues/new/choose). For a bug, the
form asks for what helps most: proptastic's version, your `rustc`, how you ran the property
(`cargo test`, nextest or the `proptastic` command), and what it printed. The failure's seed, and
a small crate that shows the problem, are best of all.

For a security problem, don't open an issue: see [SECURITY.md](SECURITY.md).

Everyone taking part in issues, pull requests and discussions agrees to the
[Code of Conduct](CODE_OF_CONDUCT.md). To report a breach of it, see its
[Enforcement](CODE_OF_CONDUCT.md#enforcement) section.

## Setting up

You need the Rust toolchain [rust-toolchain.toml](rust-toolchain.toml) pins, with `rustfmt` and
`clippy` (rustup installs it the first time `cargo` runs here), and [just](https://just.systems)
1.59.0 or later.

```sh
git clone https://github.com/proptastic/proptastic-rs.git
cd proptastic-rs
just setup
just check
```

`just setup` turns on the commit message hook, once per clone. `just check` runs everything a pull
request needs to pass: the format, every lint as an error, and the tests.

## Commands

The everyday jobs are recipes in the [justfile](justfile), a word each, meaning the same across the
family: `just --list` shows them.

| Verb | What it does |
|---|---|
| `setup` | Turns on the commit message hook |
| `start-here` | Says what this repository is, how to try it and where things are |
| `run` | Builds proptastic and runs it with the words after it: `just run --help` |
| `build` | Compiles proptastic |
| `install` | Installs the proptastic command built from here |
| `lock` | Writes `Cargo.lock` again, after changing a version |
| `fmt` | Formats the code |
| `lint` | The format and every lint, as errors |
| `clippy` | Clippy alone, warnings as errors |
| `test` | The tests, or those the arguments pick: `just test --test contract` |
| `test-unit` | The unit tier: every test that starts no process, opens no connection and never waits on the clock |
| `test-e2e` | The end-to-end tier: every other test |
| `test-swift` | The end-to-end tests of the real `swift`, 6.2 or later, which the others leave ignored: minutes a test, and CI's Swift job runs them |
| `test-xcode` | The end-to-end tests of the real `xcodebuild`, on macOS with Xcode, which the others leave ignored: a minute or more a test, run by `xcode.yml` when the Xcode host changes |
| `tiers` | Each test held to its tier: `cargo xtask tiers` ([ARCHITECTURE.md](ARCHITECTURE.md#test-tiers)) |
| `check` | `lint`, `tiers` and `test`: everything a pull request needs |
| `ci` | What CI runs |
| `audit` | The dependencies' advisories, licences and sources, with cargo-deny |
| `contract` | The CLI and the library checked against proptastic's contract at its pin |
| `pin-contract` | Moves the contract's pin, and its copy |
| `changelog-check`, `changelog-preview` | The changelog's entries checked, and the next release's section |
| `merge` | Merges a pull request, its message checked first |
| `justfile-check` | The justfile's format, and that its verbs are those `.github/just-verbs.txt` lists |

After adding or removing a recipe, run `just --summary | tr ' ' '\n' > .github/just-verbs.txt`:
people and agents type these words, so none goes or comes unseen.

## Making a change

- **Follow [AGENTS.md](AGENTS.md):** the conventions the code is held to, and why.
- **Tests:** a change in behaviour comes with a test that fails without it.
- **The changelog:** a change someone using proptastic would notice gets an entry, as a file of
  its own in `changes/<section>/` ([changes/README.md](changes/README.md)). Don't edit
  `CHANGELOG.md`: a release gathers the files into it.
- **Dependencies:** commit `Cargo.lock` with the change (`just lock`). A new dependency's licence
  must be one [deny.toml](deny.toml) allows.

## Pull requests

- One change per pull request, with a description of what it changes and why. The template asks.
- CI must pass.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org) and 50/72:

- **Subject:** `type(scope): subject`, at most 50 characters, imperative ("add", not "adds" or
  "added") and lower case, no full stop at the end.
- **Type:** `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore` or `revert`.
  A breaking change adds `!` before the colon, or a `BREAKING CHANGE:` footer.
- **Scope:** optional and lower case: `cli`, `hosts`, `files`, `pin`, `search`, `contract`, `docs`,
  `ci` or `release`. Leave it out when a change spans several.
- **Body:** after a blank line, wrapped at 72, saying why: what was wrong or missing, and what the
  change does about it. URLs, indented or fenced code, and trailers such as `Co-Authored-By:`
  (last) may run longer.

```text
build: set up the workspace and its checks

proptastic's CLI ships with Java 1.0, and reads as mutastic does. So
it starts from the family's conventions: the hooks, the verbs, CI on
Linux and the audit, with the command line from tastic-cli.
```

`.githooks/commit-msg` checks each message as you commit, and lets merge, revert, `fixup!` and
`squash!` commits through as git writes them. CI runs the same check on each new commit
(`.githooks/check-commits`); `sh .githooks/test-commit-msg` tests the hook. The hooks are
mutastic-rs's, copied as they are: keep them the same.

A pull request is squash-merged, and its title and " (#<number>)" become the subject on `main`,
where the check counts the whole line: at most 45 characters for #1 to #9, 44 for #10 to #99.
CI checks it (`.githooks/check-title`), again whenever the title is edited.

Merge with `just merge` (`.githooks/merge-pr`), not `gh pr merge` by hand. It writes the subject
from the title, takes the body from a file (wrapped at 72) or leaves it empty, checks the whole
message with `commit-msg`, and merges once every check has passed: through the merge queue when
`main` has one, straight away otherwise.

```sh
just merge 12                   # subject "<title> (#12)", no body
just merge 12 body.txt          # with a body that says why
just merge 12 body.txt --wait   # with a merge queue: wait for it to land on main
```

## Licence

proptastic is under the [Apache License 2.0](LICENSE). Contributions are accepted under the same
licence: by opening a pull request, you agree yours is offered under it.
