#!/bin/sh
# Publishes the library's crates to crates.io, as mutastic-rs's script of the same name publishes
# its own: `proptastic-files`, `proptastic-probes` and `proptastic-macros`, which `proptastic`
# depends on, then `proptastic`. All four are at the workspace's version, each naming the others'
# exactly. The command line isn't among them: it ships as archives on GitHub (RELEASING.md).
#
# Each crate whose version crates.io already has is skipped, not failed, so a re-run after one
# failed publishes only the rest. crates.io never takes a version twice, nor gives one back: a yank
# only stops new lockfiles taking it.
#
#   sh .github/crates-publish.sh --dry-run    # packages and builds every crate, uploads nothing
#   CARGO_REGISTRY_TOKEN=... sh .github/crates-publish.sh X.Y.Z
#
# --dry-run is CI's check, on every pull request, that every crate still packages and builds from
# its package alone, as a user's build gets it: a file outside a crate's `include`, or a dependency
# without a version, fails it there rather than at a release. Cargo packages the four together, so
# each builds against the others' packages, not crates.io's: a crate's new version isn't there
# yet. It's also the release job's first step, before any token exists.
#
# The release job runs it with a version, once the GitHub release is published, and with
# CARGO_REGISTRY_TOKEN from crates.io's trusted publishing: a token for that run alone, gone when
# the job ends. Nothing else runs it so: never by hand, never with a token of your own.
set -eu

# In the order crates.io needs them: each after those it depends on.
crates="proptastic-files proptastic-probes proptastic-macros proptastic"
agent="proptastic-rs release (https://github.com/proptastic/proptastic-rs)"

if [ "${1:-}" = --dry-run ]; then
  set --
  for crate in $crates; do set -- "$@" -p "$crate"; done
  cargo publish --dry-run --locked "$@"
  exit 0
fi

version=${1:?"usage: crates-publish.sh X.Y.Z | --dry-run"}
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
note() {
  printf '%s\n' "$@"
  printf '%s\n' "$@" >> "$summary"
}

workspace=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ "$version" = "$workspace" ] || {
  echo "::error::asked to publish $version, but Cargo.toml's version is $workspace"
  exit 1
}
[ -n "${CARGO_REGISTRY_TOKEN:-}" ] || {
  echo "::error::no CARGO_REGISTRY_TOKEN: release.yml's crates job gets one from crates.io's trusted publishing (RELEASING.md, crates.io)"
  exit 1
}

# Whether crates.io has NAME at VERSION: 200 it has, 404 it hasn't; anything else stops the run,
# rather than guess.
published() {
  code=$(curl -sS -o /dev/null -w '%{http_code}' --max-time 30 -A "$agent" \
    "https://crates.io/api/v1/crates/$1/$2") || code=none
  case $code in
    200) return 0 ;;
    404) return 1 ;;
    *)
      echo "::error::crates.io answered $code for $1 $2, so whether it's published isn't known: re-run the job"
      exit 1
      ;;
  esac
}

note "## crates.io" ""
for crate in $crates; do
  if published "$crate" "$version"; then
    note "- $crate $version is on crates.io already: skipped"
  else
    # Uploaded without building: the job's "Package the crates" built each one, without the token
    # (--dry-run), and a dependency's build script never runs beside it. cargo publish waits until
    # crates.io's index has the crate, so the next one finds it.
    cargo publish --locked --no-verify -p "$crate"
    note "- $crate $version published: https://crates.io/crates/$crate/$version"
  fi
done
