#!/bin/sh
# Fetches the contract's models, as the program `serve`, for an edition's tests, and prints its
# path. No Lean needed. Copy this file into the edition, and beside it the SHA256SUMS of the release
# it follows: that file is the pin. To move to another release, replace it with that release's.
#
#   scripts/fetch-serve.sh <SHA256SUMS>
#   scripts/fetch-serve.sh --system    # what this system's archive is called: linux-x86_64
#
# The archive's name in the pin says its version, and one whose SHA-256 isn't the pinned one is
# refused. It's fetched once, then kept in ~/.cache/proptastic-contract, or in $CONTRACT_CACHE.
# $CONTRACT_RELEASES is where releases are fetched from, for a mirror or a test.
set -eu
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) system=linux-x86_64 ;;
  Linux-aarch64) system=linux-arm64 ;;
  Darwin-arm64) system=macos-arm64 ;;
  *)
    echo "fetch-serve: there's no serve for $(uname -s) $(uname -m)" >&2
    exit 1
    ;;
esac
pin=${1:?usage: fetch-serve.sh <SHA256SUMS>}
if [ "$pin" = --system ]; then
  echo "$system"
  exit 0
fi
line=$(grep -E "^[0-9a-f]{64}  serve-[0-9][0-9A-Za-z.-]*-$system\.tar\.gz$" "$pin") || {
  echo "fetch-serve: $pin names no serve for $system. It has to be the SHA256SUMS of a release:" >&2
  echo "fetch-serve: https://github.com/proptastic/proptastic-contract/releases" >&2
  exit 1
}
if [ "$(printf '%s\n' "$line" | wc -l | tr -d ' ')" != 1 ]; then
  echo "fetch-serve: $pin names more than one serve for $system" >&2
  exit 1
fi
sha256=${line%% *}
archive=${line##* }
name=${archive%.tar.gz}
version=${name#serve-}
version=${version%-"$system"}
kept=${CONTRACT_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/proptastic-contract}/$sha256
if [ ! -x "$kept/serve" ]; then
  mkdir -p "$(dirname "$kept")"
  work=$(mktemp -d "$(dirname "$kept")/fetch.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  releases=${CONTRACT_RELEASES:-https://github.com/proptastic/proptastic-contract/releases/download}
  curl -fsSL --retry 3 -o "$work/$archive" "$releases/v$version/$archive"
  if command -v sha256sum > /dev/null; then
    sum=$(sha256sum "$work/$archive" | cut -d ' ' -f 1)
  else
    sum=$(shasum -a 256 "$work/$archive" | cut -d ' ' -f 1)
  fi
  if [ "$sum" != "$sha256" ]; then
    echo "fetch-serve: $archive isn't the one pinned: its sha256 is $sum, not $sha256" >&2
    exit 1
  fi
  tar -xzf "$work/$archive" -C "$work"
  # Tests can fetch at the same time: the first to finish is kept, and the others are the same.
  [ -d "$kept" ] || mv "$work/$name" "$kept"
fi
echo "$kept/serve"
