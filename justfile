# The build's verbs, one word each, the same as mutastic-rs's and mutastic-swift's where they have
# them: `just` lists them. A recipe is one line over cargo or a script, so the words outlive the
# tools beneath.

set minimum-version := "1.59.0"
set default-list
# A recipe's arguments reach its commands as "$@", each as it was typed: a glob or a space in one
# isn't split or expanded again.
set positional-arguments

# Turns on the commit message hook
[group('setup')]
setup:
    git config core.hooksPath .githooks
    # git blame reads .git-blame-ignore-revs only when told to, and fails when
    # the file is named but missing; set it where the file exists.
    if [ -f .git-blame-ignore-revs ]; then git config blame.ignoreRevsFile .git-blame-ignore-revs; fi

# Says what this repository is, how to try it and where things are
[group('setup')]
start-here:
    @cat .github/start-here.txt

# Runs proptastic built from here, with the words after it: just run --help
[group('run')]
run *args:
    cargo run --locked --quiet --bin proptastic -- "$@"

# Times the library's run of a property, scenario by scenario, or those the arguments pick, in a
# debug build as cargo test makes: just bench list --slow, or just bench --release
[group('run')]
[script('bash')]
bench *args:
    set -euo pipefail
    words=() profile=debug
    for word in "$@"; do
        if [ "$word" = --release ]; then profile=release; else words+=("$word"); fi
    done
    if [ "$profile" = release ]; then
        cargo run --locked --quiet --release --package bench -- "${words[@]}"
    else
        cargo run --locked --quiet --package bench -- "${words[@]}"
    fi

# Compiles proptastic
[group('build')]
build:
    cargo build --locked

# Installs the proptastic command built from here
[group('build')]
install:
    cargo install --locked --path crates/proptastic-cli

# Writes Cargo.lock again, after changing a version
[group('build')]
lock:
    cargo update --workspace

# Formats the code
[group('check')]
fmt:
    cargo fmt --all

# Checks the format and every lint, as errors, without the tests
[group('check')]
lint: && clippy
    cargo fmt --all --check

# Lints every target, with every feature, warnings as errors
[group('check')]
clippy:
    cargo clippy --all-targets --all-features --locked -- -D warnings

# Runs the tests, or those the arguments pick: just test --test contract
[group('check')]
test *args:
    cargo test --locked "$@"

# Runs the unit tier, every test but the end-to-end tier's, or those of it the arguments pick:
# just test-unit -p proptastic
[group('check')]
[script('bash')]
test-unit *args:
    set -euo pipefail
    mapfile -t names < <(cargo xtask tiers --skips)
    skips=()
    for name in "${names[@]}"; do skips+=(--skip "$name"); done
    cargo test --locked --workspace "$@" -- --skip e2e:: "${skips[@]}"

# Runs the end-to-end tier: tests/e2e, each `mod e2e`, the binaries that are their build's rustc,
# and the docs' tests that start a process, by name
[group('check')]
[script('bash')]
test-e2e *args:
    set -euo pipefail
    mapfile -t names < <(cargo xtask tiers --skips)
    cargo test --locked --workspace "$@" -- e2e:: "${names[@]}"

# Runs the end-to-end tests of the real `swift`, 6.2 or later, which the others leave ignored as
# each builds a Swift package and proptastic's library, minutes a test; they fail without one
[group('check')]
test-swift:
    cargo test --locked -p proptastic-cli --test e2e -- --include-ignored e2e::swift::

# The CLI's end-to-end tests on the real xcodebuild, on macOS with Xcode: tests/e2e/xcode.rs runs
# tests/fixtures/xcode-ledger, an Xcode project with no Package.swift, building it and proptastic's
# library, a minute or more a test; they fail without Xcode
[group('check')]
test-xcode:
    cargo test --locked -p proptastic-cli --test e2e -- --include-ignored e2e::xcode::

# Checks each test is in its tier: no unit test starts a process, opens a connection, waits on the
# clock or writes into the sources, and each end-to-end test does (xtask/src/tiers.rs)
[group('check')]
tiers:
    cargo xtask tiers

# Everything a pull request needs to pass: the format, the lints, the tiers and the tests
[group('check')]
check: lint tiers test

# Builds the library's crates, with every feature, on the oldest toolchain their rust-version names,
# then the code the docs show, its tests too, as a reader copying it would build it
[group('check')]
msrv:
    #!/usr/bin/env sh
    set -eu
    oldest=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' crates/proptastic/Cargo.toml)
    cargo +"$oldest" build --locked --lib --all-features -p proptastic -p proptastic-macros -p proptastic-files -p proptastic-probes
    for manifest in docs/Cargo.toml docs/quickstart/Cargo.toml; do
        grep -qx "rust-version = \"$oldest\"" "$manifest" || { echo "$manifest: rust-version isn't the library's, $oldest" >&2; exit 1; }
    done
    cargo +"$oldest" build --locked --lib --bins --tests -p docs -p sort

# Checks the library's crates as crates.io takes them: each packaged and built alone, the API
# against the last release, and the docs as docs.rs builds them
[group('check')]
crates:
    sh .github/crates-publish.sh --dry-run
    sh .github/crates-semver.sh
    sh .github/crates-docs.sh

# Runs the tests measured, with every feature, and fails below the coverage floor: set where the
# code was, then held
[group('check')]
coverage:
    cargo llvm-cov --locked --all-features --fail-under-lines 95

# What CI runs on a pull request: the format, the lints, and the tests above the coverage floor
[group('check')]
ci: lint tiers coverage

# Checks the dependencies' advisories, licences and sources with cargo-deny
[group('check')]
audit:
    @cargo deny --version > /dev/null 2>&1 || { echo "audit: cargo-deny isn't installed: brew install cargo-deny, or cargo install --locked cargo-deny" >&2; exit 2; }
    cargo deny check

# Writes the docs' outputs again: the command reference from the declarations, run's captures,
# and the Rust snippets and captures proptastic's docs site pins (docs/rust.json), gathered last
[group('contract')]
docs-output:
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked --test docs --test run
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p proptastic-cli --test e2e -- e2e::run:: e2e::explain:: e2e::example:: e2e::corpus:: e2e::doctor:: e2e::fuzz::
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p docs -p sort
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p docs --test export

# Writes the fuzzing page's Rust figures again, from real searches of its reader in a crate of its
# own (crates/proptastic-cli/tests/e2e/searches.rs): ten million random tries, so minutes, then the
# export that carries them to the docs site
[group('contract')]
docs-searches:
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p proptastic-cli --test e2e -- --ignored e2e::searches::
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p docs --test export

# Writes the fuzzing page's Swift figures again, from real searches of its reader in a Swift package
# (crates/proptastic-cli/tests/e2e/swift_searches.rs), on Linux with swift 6.2 or later, where fuzz
# searches a Swift package coverage-guided: minutes, then the export that carries them to the site
[group('contract')]
docs-searches-swift:
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p proptastic-cli --test e2e -- --ignored e2e::swift_searches::
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p docs --test export

# Writes the fuzzing page's C# figures again, from real searches of its reader in a C# solution
# (crates/proptastic-cli/tests/e2e/dotnet_searches.rs), with the .NET SDK 10 or later, on
# proptastic-dotnet's source at one commit: minutes, then the export that carries them to the site
[group('contract')]
docs-searches-csharp:
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p proptastic-cli --test e2e -- --ignored e2e::dotnet_searches::
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p docs --test export

# Writes the fuzzing page's F# figures again, from `proptastic fuzz` on its reader in an F# solution
# (crates/proptastic-cli/tests/e2e/dotnet_searches.rs), with the .NET SDK 10 or later, on
# proptastic-dotnet's source at one commit, then the export that carries them to the site
[group('contract')]
docs-searches-fsharp:
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p proptastic-cli --test e2e -- --ignored e2e::dotnet_searches::the_command_line_on_an_fsharp_solution
    PROPTASTIC_DOCS_WRITE=1 cargo test --locked -p docs --test export

# Checks the CLI and the library against proptastic's contract at its pin, and says what the
# contract has yet to mark implemented for Rust
[group('contract')]
contract:
    cargo test --locked --test contract -- --show-output

# Pins proptastic's contract at a commit or branch of proptastic, main by default
[group('contract')]
pin-contract *REF:
    sh scripts/pin-contract.sh "$@"

# Prints the next release's changelog section, as it would read
[group('merge')]
changelog-preview *args:
    sh scripts/changelog.sh preview "$@"

# Checks the changelog's entries, and that only a release edits CHANGELOG.md
[group('merge')]
changelog-check *args:
    sh scripts/changelog.sh check "$@"

# Merges a pull request once its checks pass, through the merge queue if main has one: just merge 7 body.txt
[group('merge')]
merge N *body:
    sh .githooks/merge-pr "$@"

# Checks the justfile's format, that its verbs are those .github/just-verbs.txt lists, and that
# `just start-here` names only verbs and paths that are here
[group('ci')]
[script('bash')]
justfile-check:
    set -euo pipefail
    just="{{ just_executable() }}"
    "$just" --justfile justfile --fmt --check
    if ! "$just" --justfile justfile --summary | tr ' ' '\n' | diff -u .github/just-verbs.txt -; then
      echo "The verbs aren't those .github/just-verbs.txt lists (-), but the justfile's (+)." >&2
      echo "People and agents type them: keep a verb, or say it's gone in the list and the docs." >&2
      exit 1
    fi
    sh scripts/start-here-check.sh "$just"
