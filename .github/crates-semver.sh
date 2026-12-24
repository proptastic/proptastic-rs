#!/bin/sh
# Checks each library crate's public API against its last release on crates.io with
# cargo-semver-checks: a change that would break a user's build needs a major version, so it fails
# here, in the pull request that makes it, rather than in a user's `cargo update`.
#
# The baseline is each crate's newest release at 1.0 or later. Below that there's nothing to hold
# a crate to: the 0.0.1 on crates.io only holds the name (D2), and proptastic-rs's own versions
# before 1.1.0 were never published. So until 1.1.0 is on crates.io each crate says so and passes;
# from the run after it's published, each is checked, with nothing to switch on by hand. A version
# the same as the baseline's, between releases, is checked as a minor one: additions pass, breaks
# fail. The release commit that moves to a new major version is the one place a break passes.
#
# A break made on purpose within a major version is one patch to the release it breaks, kept as
# .github/semver-accepted/<crate>-<release>.patch: that crate is checked against its release, as
# crates.io has it and its checksum says, with the patch applied, so the break the patch makes
# passes and any other still fails. The file names its release, so once the next release is the
# baseline the crate is held to everything again, and the file can go. Each patch says above its
# diff why the break was taken.
#
# proptastic-macros isn't in the list: it's a proc-macro crate, which has no library target, so
# cargo-semver-checks has no API of it to read and stops the run. Its macros reach users through
# proptastic, which re-exports them.
#
#   sh .github/crates-semver.sh
set -eu

crates="proptastic-files proptastic-probes proptastic"
agent="proptastic-rs CI (https://github.com/proptastic/proptastic-rs)"

cargo semver-checks --version > /dev/null 2>&1 || {
  echo "crates-semver: cargo-semver-checks isn't installed: cargo install --locked cargo-semver-checks" >&2
  exit 2
}

# The newest release of NAME at 1.0 or later, from crates.io's index, not yanked and not a
# pre-release; empty when there's none, or no crate of that name. Anything but an answer stops the
# run, rather than pass a check it couldn't make.
baseline() {
  index="https://index.crates.io/$(printf '%s' "$1" | cut -c1-2)/$(printf '%s' "$1" | cut -c3-4)/$1"
  file=$(mktemp)
  code=$(curl -sS -o "$file" -w '%{http_code}' --max-time 30 -A "$agent" "$index") || code=none
  case $code in
    200)
      sed -n 's/.*"vers":"\([0-9]*\.[0-9]*\.[0-9]*\)".*"yanked":false.*/\1/p' "$file" |
        grep -v '^0\.' | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1
      ;;
    404) ;;
    *)
      echo "crates-semver: crates.io's index answered $code for $1, so its last release isn't known: run it again" >&2
      rm -f "$file"
      exit 1
      ;;
  esac
  rm -f "$file"
}

# The SHA-256 crates.io's index gives for release $2 of NAME $1.
checksum() {
  index="https://index.crates.io/$(printf '%s' "$1" | cut -c1-2)/$(printf '%s' "$1" | cut -c3-4)/$1"
  curl -sS --fail --max-time 30 -A "$agent" "$index" |
    grep "\"vers\":\"$2\"" | sed -n 's/.*"cksum":"\([0-9a-f]*\)".*/\1/p'
}

# Release $2 of crate $1, from crates.io, checked against its index's checksum, with PATCH $3
# applied: the folder its Cargo.toml is in.
patched() {
  folder=$(mktemp -d)
  curl -sS --fail --max-time 60 -A "$agent" -o "$folder/crate.tar.gz" \
    "https://static.crates.io/crates/$1/$1-$2.crate"
  expected=$(checksum "$1" "$2")
  actual=$(sha256sum "$folder/crate.tar.gz" | cut -d' ' -f1)
  if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
    echo "crates-semver: $1 $2 from crates.io isn't what its index says ($actual, not $expected): run it again" >&2
    exit 1
  fi
  tar xzf "$folder/crate.tar.gz" -C "$folder"
  patch --quiet -p1 -d "$folder/$1-$2" < "$3" >&2
  echo "$folder/$1-$2"
}

for crate in $crates; do
  release=$(baseline "$crate")
  accepted=".github/semver-accepted/$crate-$release.patch"
  if [ -z "$release" ]; then
    echo "$crate: no release at 1.0 or later on crates.io yet, so nothing to check its API against"
  elif [ -f "$accepted" ]; then
    echo "$crate: checked against $release with the break $accepted accepts"
    cargo semver-checks check-release --package "$crate" --baseline-root "$(patched "$crate" "$release" "$accepted")"
  else
    cargo semver-checks check-release --package "$crate" --baseline-version "$release"
  fi
done
