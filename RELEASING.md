# Releasing proptastic-rs

A release is a version tag, `v<version>`, matching the version in `Cargo.toml`. The release
workflow ([.github/workflows/release.yml](.github/workflows/release.yml)) builds `proptastic` for
each system from it, installs each archive with the installers as a person would, and publishes
the GitHub release with the archives, `SHA256SUMS` and the notes written for it
([Release notes](#release-notes)). That release is what
`curl -fsSL https://proptastic.io/install.sh | sh` and `irm https://proptastic.io/install.ps1 | iex`
install. Then, once its reviewer approves, it publishes the library's four crates to crates.io
([below](#cratesio)).

| System | Archive |
|---|---|
| macOS on Apple silicon | `proptastic-<version>-macos-arm64.tar.gz` |
| macOS on Intel | `proptastic-<version>-macos-x86_64.tar.gz` |
| Linux on x86-64 (static, musl) | `proptastic-<version>-linux-x86_64.tar.gz` |
| Linux on Arm64 (static, musl) | `proptastic-<version>-linux-arm64.tar.gz` |
| Windows on x64 | `proptastic-<version>-windows-x86_64.zip` |
| Windows on Arm64 | `proptastic-<version>-windows-arm64.zip` |

## Each release

1. **The release commit,** `chore(release): version X.Y.Z`, in a pull request: the version in
   `Cargo.toml`, both the workspace's and the `=X.Y.Z` the library's crates pin each other at in
   `[workspace.dependencies]` (and `Cargo.lock`, `just lock`), and the changelog's section for it,
   `scripts/changelog.sh release X.Y.Z` ([changes/README.md](changes/README.md)); and the release
   notes, `release-notes/X.Y.Z.md`, written from that section ([Release notes](#release-notes)).
   The first release creates `CHANGELOG.md`, with a `## Unreleased` section above its own.
2. **The full run,** on the release commit once it's merged: pull requests run on no Mac, so run
   every system by hand, and the release workflow stops at once unless both passed on the commit it
   was tagged at:
   ```sh
   gh workflow run ci.yml --ref main && gh workflow run xcode.yml --ref main
   ```
3. **The tag,** once those are green. Tags are the owner's alone
   (the repository's "release tags" ruleset), so only Brian pushes one:
   ```sh
   git tag vX.Y.Z <release commit> && git push origin vX.Y.Z
   ```
4. **The workflow** checks the commit passed the full run (`scripts/full-run.sh`), that the tag is `Cargo.toml`'s version, that `CHANGELOG.md` has its section
   and that `release-notes/X.Y.Z.md` keeps its rules, builds, sums and attests the archives,
   installs them on Linux, macOS and Windows, and publishes the release as the latest. A failure
   before the release job publishes nothing.
5. **The approval:** the crates job waits in the `release` environment. Approve it in the run's
   page (Review deployments), and it publishes the four crates to crates.io. The reference job
   then waits for docs.rs to build the API reference, asking for
   `https://docs.rs/proptastic/X.Y.Z/proptastic/` again, longer apart each time, and fails after
   an hour without a 200 (`scripts/reference-serves.sh`, the contract's D7): docs.rs's build log
   for the version says why.
6. **Check it:** `curl -fsSL https://proptastic.io/install.sh | sh` installs it, and
   `proptastic --version` says `proptastic X.Y.Z`; `cargo add proptastic@X.Y.Z --dev` adds the
   library, and docs.rs builds its docs.

## Release notes

The changelog is the complete record: every change, said plainly and exactly. The release notes are
what a developer reads on the release's page: the few changes they'll feel, said warmly. So they're
written for each release, as `release-notes/X.Y.Z.md` in the release commit, and the release
publishes that file, never the changelog's section. `scripts/changelog.sh notes X.Y.Z` prints them,
with a link to the changelog's section after, and fails when the file is missing, has no item, or
names a pull request, an issue or a decision by number; `scripts/changelog.sh check` holds every
file in `release-notes/` to the same.

Write them from the changelog's section (`scripts/changelog.sh preview X.Y.Z`), for someone who
uses proptastic and has never seen this repository:

- **Benefit first, for something new.** Say what the reader can now do, not how it works, and vary
  the voice: "Now you can …", "Meet …", "Your failing test now …".
- **Before and after, for a fix.** "Previously …; now …".
- **Only shipped bugs.** A fix is in the notes only if its bug was in a release someone could
  install. A bug made and fixed between two releases gets no line, so compare with the release
  before this one, not with `main` last week.
- **Curated, not complete.** The changes a reader will feel, the most felt first; the changelog has
  the rest. Leave out what only someone working on proptastic sees.
- **Plain words.** No file names, issue or pull request numbers, decision numbers, contract ids or
  card names. Name a type, setting or command where the reader needs it to use the change.
- **Warm and short.** Each item is a bold headline of a few words, then one or two sentences. An
  optional sentence above the items can say what the release is about.

The same change, in both registers:

Changelog, `changes/fixes/rerun-lines-name-the-host.md`:

```markdown
- **A run's rerun lines name the host `--host` chose.** `proptastic run --host=maven` beside a
  Gradle build printed `rerun: proptastic run --only=… --seed=…`, which ran on Gradle, as the
  build files choose. Each line that runs a property again, in the summary, the agent and jsonl
  formats and the reports, now carries the `--host` typed, as `fuzz`'s `search again` line does.
```

Release notes, `release-notes/X.Y.Z.md`:

```markdown
- **Rerun lines keep your `--host`.** Previously `proptastic run --host=maven` printed rerun lines
  that ran the property again on Gradle; now every rerun line carries the `--host` you chose.
```

## Before a tag

Every job but the release runs without one: run the workflow by hand
(`gh workflow run release.yml`), and it builds and installs everything, keeping the archives as
the run's artifacts. A pull request that changes the workflow or an installer runs it too.
`cargo test --test e2e -- e2e::install::` tests `scripts/install.sh` on a release laid out on disk and on a
server that redirects `latest` as GitHub does, including before the first release.

## The installers

`scripts/install.sh` and `scripts/install.ps1` are mutastic-rs's, for proptastic: the same layout,
settings named the same way (`PROPTASTIC_NATIVE_VERSION`, `PROPTASTIC_HOME`, `PROPTASTIC_BIN_DIR`,
`PROPTASTIC_NATIVE_RELEASES`), and the same checks. docs.proptastic.io serves a copy of each, at
`/install.sh` and `/install.ps1`, from the proptastic repository's `docs/public/`. The copies are
pinned with the CLI's docs, by commit: `scripts/pin-cli.sh` in the proptastic repository fetches
them, and its docs tests fail when a copy isn't the file the pin names. proptastic.io serves its
own copies of those, at the same paths. So after a change to an installer here, move that pin,
then run `just sync-cli` in the proptastic.io repository.

## crates.io

The library is four crates, at the workspace's version, each pinning the others exactly:
`proptastic-files`, `proptastic-probes` and `proptastic-macros`, which `proptastic` depends on,
then `proptastic`, the one users add. `.github/crates-publish.sh` publishes them in that order,
skipping any whose version crates.io has already, so a re-run after a failure publishes only the
rest. The command line's crates stay `publish = false`: `proptastic-cli` and `cargo-proptastic`
are reserved on crates.io, and the command ships as archives.

**The token.** The crates job publishes with a crates.io API token, the `release` environment's
secret `CARGO_REGISTRY_TOKEN`, as mutastic-rs's publish job does. Only the upload step reads it:
the crates are packaged and built before it, without it. Brian makes it, once, before the first
release that publishes: on crates.io (Account Settings, API Tokens), with the scopes
`publish-new` and `publish-update`, limited to the four crates and mutastic-rs's, and with an
expiry. `.github/secrets.yml` names the secret and the Bitwarden item that keeps it, which his
secrets tool reads to set it in the environment. A token that has expired fails the upload, and a
re-run after it's replaced publishes what crates.io lacks.

**What can start it.** Only a pushed `v*` tag, which only the owner can push (the "release tags"
ruleset), then the `release` environment's required reviewer's approval; the job refuses if the
environment has no reviewer, and the environment deploys only from a `v*` tag, so no other ref
can read its token. A run by hand, or a pull request's run, skips the job.

**Before a tag,** every pull request checks what the release would publish: CI's Linux job packages
the four crates and builds each from its package alone (`cargo publish --dry-run`), and its
"Library's API and docs" job builds their docs as docs.rs does and checks their API with
cargo-semver-checks against each crate's newest release at 1.0 or later, which starts with 1.1.0.
A break needs a major version. `just crates` runs the three.
