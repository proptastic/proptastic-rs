# Releasing proptastic's command line

A release is a version tag, `v<version>`, matching the version in `Cargo.toml`. The release
workflow ([.github/workflows/release.yml](.github/workflows/release.yml)) builds `proptastic` for
each system from it, installs each archive with the installers as a person would, and publishes
the GitHub release with the archives and `SHA256SUMS`. That release is what
`curl -fsSL https://proptastic.io/install.sh | sh` and `irm https://proptastic.io/install.ps1 | iex`
install. Nothing goes to crates.io.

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
   `Cargo.toml` (and `Cargo.lock`, `just lock`), and the changelog's section for it,
   `scripts/changelog.sh release X.Y.Z` ([changes/README.md](changes/README.md)). The first
   release creates `CHANGELOG.md`, with a `## Unreleased` section above its own.
2. **The tag,** once the pull request is merged and `main` is green. Tags are the owner's alone
   (the repository's "release tags" ruleset), so only Brian pushes one:
   ```sh
   git tag vX.Y.Z <release commit> && git push origin vX.Y.Z
   ```
3. **The workflow** checks the tag is `Cargo.toml`'s version and that `CHANGELOG.md` has its
   section, builds, sums and attests the archives, installs them on Linux, macOS and Windows, and
   publishes the release as the latest. A failure before the last job publishes nothing.
4. **Check it:** `curl -fsSL https://proptastic.io/install.sh | sh` installs it, and
   `proptastic --version` says `proptastic X.Y.Z`.

## Before a tag

Every job but the release runs without one: run the workflow by hand
(`gh workflow run release.yml`), and it builds and installs everything, keeping the archives as
the run's artifacts. A pull request that changes the workflow or an installer runs it too.
`cargo test --test install` tests `scripts/install.sh` on a release laid out on disk and on a
server that redirects `latest` as GitHub does, including before the first release.

## The installers

`scripts/install.sh` and `scripts/install.ps1` are mutastic-rs's, for proptastic: the same layout,
settings named the same way (`PROPTASTIC_NATIVE_VERSION`, `PROPTASTIC_HOME`, `PROPTASTIC_BIN_DIR`,
`PROPTASTIC_NATIVE_RELEASES`), and the same checks. docs.proptastic.io serves a copy of each, at
`/install.sh` and `/install.ps1`, from the proptastic repository's `docs/public/`, and
proptastic.io redirects there. The copies are pinned with the CLI's docs, by commit:
`scripts/pin-cli.sh` in the proptastic repository fetches them, and its docs tests fail when a copy
isn't the file the pin names. So after a change to an installer here, move that pin.
