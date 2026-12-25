# Working on proptastic-rs

proptastic-rs builds proptastic's Rust library (`proptastic`, `proptastic-macros`,
`proptastic-probes` and `proptastic-files`) and `proptastic`, the command line, which runs the Java
edition's properties on Gradle and Maven, the Rust edition's on cargo and nextest, the Swift
edition's on SwiftPM and Xcode, and the C# edition's on dotnet. Neither is
released yet: the first release is 1.1.0, the two together. Read the [README](README.md) for what
they do and [ARCHITECTURE.md](ARCHITECTURE.md) for how they're built. This file is the conventions
the code is held to, and why. Some are enforced by CI; the rest are judgement, written down so
they're designed around rather than met as a failure in review.

Use `just <verb>`: `just --list` shows them. Run `just check` before a pull request; `just ci` is
what CI runs. Call `cargo` directly only when no recipe exists. The words are the same in mutastic
and its editions, so a command learned there works here.

## Build

```sh
just setup        # once per clone: the commit message hook
just check        # the format, every lint as an error, the tiers, and the tests
just tiers        # each test in its tier: cargo xtask tiers (ARCHITECTURE.md, Test tiers)
just test-unit    # the unit tier; just test-e2e, the end-to-end tier
just fmt          # format the code
just lint         # the format and every lint, without the tests
just test         # the tests, or those the arguments pick: just test --test contract
just run --help   # build proptastic, and run it with the words after it
```

## Linux first, but the library everywhere

The CLI drives Gradle, Maven, cargo, nextest, SwiftPM, Xcode and dotnet and reads the files the
library writes. All but Xcode runs on Linux, so CI builds and tests the CLI there alone, but for
Xcode's host: `xcodebuild` is macOS's alone, so `.github/workflows/xcode.yml` runs `just test-xcode`
on macOS, every night and by hand, never on a pull request: when the Xcode host or its fixture
changes, run it on the branch (`gh workflow run xcode.yml --ref <branch>`). A macOS job for the rest
comes with the code that needs one, the terminal and Ctrl-C for `fuzz`, and runs the same way.

The library, `proptastic` and `proptastic-macros`, is built by its users, on every system and with
their own toolchain. So its crates, and `proptastic-files` they write through, are tested on Windows
too, and nightly on macOS, and built on their MSRV, 1.85 (`just msrv`): a feature newer than that needs a
reason and a raised `rust-version`, never a quiet one. The code the docs show, `docs` and
`docs/quickstart`, is held to the same: a reader copies it into a project built on that toolchain.

## Code conventions

Formatting is rustfmt's, with its defaults: that is the spec, not taste.

1. Every warning fails the build: `cargo clippy -- -D warnings`. A warning nobody acts on hides
   the next one.
2. One formatter. Layout is not a conversation.
3. A snippet must stand alone. Code is read without its imports or its file — in a review, a chat,
   an article. Prefer the form that survives being torn out.
4. Limits are set where the code already is, then held. Here they were set before the code, from
   "Code That Sparks Joy for Readers": a function of at most 60 lines, at most 5 arguments, and
   blocks nested at most 4 deep (`clippy.toml`). Never lower a floor or raise a limit to make a
   build pass: fix what moved it.
5. When something grows past what reads well, split it and name the pieces.
6. When you switch a lint off, write the reason beside it, not in a config file:
   `#[expect(lint, reason = "…")]`, so one that stops firing says so.
7. Name and structure carefully; let the formatter handle whitespace.
8. Boundaries are asserted in tests, not described in comments.
9. A test that skips when its inputs are missing has checked nothing. Let the everyday task skip;
   make CI run one that fails.
10. A line should read as a sentence. Name locals for what they hold.
11. No unsafe code (`unsafe_code = "forbid"`), and no `unwrap` or `expect` outside tests. The
    family's crates with unsafe code are `tastic-terminal`, audited in mutastic-rs, and
    `proptastic-probes`, whose coverage callbacks LLVM names (D13): each place says why beside it.
12. Commits follow Conventional Commits and 42/72: `type(scope): subject` in at most 42
    characters, imperative and lower case; a blank line; then a body wrapped at 72 that says why.
    `.githooks/commit-msg` checks each message (`just setup` turns it on), and CI checks every new
    commit. A pull request's title becomes its squash merge's subject with " (#<number>)" added;
    CI checks it. Merge with `just merge <number> [body-file]`, never `gh pr merge` by hand. See
    [CONTRIBUTING.md](CONTRIBUTING.md#commit-messages).

## proptastic's own rules

- **The words are the family's.** Help, errors, formats and verbs read as mutastic's, from the
  shared `tastic-*` crates. What the CLI needs changed there is a pull request to mutastic-rs, then
  a move of the rev in [Cargo.toml](Cargo.toml).
- **The contract decides.** proptastic's contract, pinned in [contract/](contract/README.md), says
  what the CLI's commands, settings and files are. A contract change the CLI depends on merges
  first, then the pull request that moves the pin, back to back.
- **The code changes only when a person says so.** `example` pins a counterexample on a person's
  word; CI and agents propose.
- **Say what it isn't.** `fuzz` says which search it ran: coverage-guided by its worker, counting
  branches reached over branches loaded, or host rounds, and why; a corpus count never poses as
  coverage, and a search that finds nothing never says a property passed.
- **Errors end in commands.** An error is `proptastic: ` and one sentence naming what's wrong in
  the user's words, then the command to run, with the user's values, on stderr, exit 2.
- **Never name a private project** in the repository, a commit or a pull request.
- **The changelog is files until a release.** An entry is `changes/<section>/<slug>.md`, the entry
  exactly as `CHANGELOG.md` will show it ([changes/README.md](changes/README.md)); never edit
  `CHANGELOG.md` outside a `chore(release)` commit.
