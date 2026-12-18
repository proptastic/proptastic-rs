#!/bin/sh
# Pins proptastic's contract, contract/v1.json in proptastic/proptastic, at a commit: copies the
# file as it is at that commit to contract/v1.json here, with the two scripts every edition runs
# against it beside it, contract.mjs (the adoption and the release rule) and docs-check.mjs (the
# docs the contract asks of every edition, decision 184), and writes contract/pin.json with the
# commit, its committer date and each copy's SHA-256. crates/proptastic-cli/tests/contract.rs
# reads the copy, and checks each copy is the file the pin names.
#
#   scripts/pin-contract.sh [<commit or branch>]   # proptastic main when not given
#
# The copies are kept here, not fetched by the tests, so a build reads the contract it was pinned
# to, offline. It needs gh, signed in with access to proptastic/proptastic.
set -eu
cd "$(dirname "$0")/.."
ref=${1:-main}
repo=proptastic/proptastic
path=contract/v1.json
commit=$(gh api "repos/$repo/commits/$ref" --jq .sha)
date=$(gh api "repos/$repo/commits/$commit" --jq .commit.committer.date)
fetch() {
  gh api -H 'Accept: application/vnd.github.raw' "repos/$repo/contents/$1?ref=$commit" > "$2"
}
sum() {
  if command -v sha256sum > /dev/null; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}
fetch "$path" contract/v1.json
fetch scripts/contract.mjs contract/contract.mjs
fetch scripts/docs-check.mjs contract/docs-check.mjs
printf '{\n  "repository": "https://github.com/%s",\n  "path": "%s",\n  "commit": "%s",\n  "date": "%s",\n  "sha256": "%s",\n  "scripts": {\n    "contract.mjs": "%s",\n    "docs-check.mjs": "%s"\n  }\n}\n' \
  "$repo" "$path" "$commit" "$date" "$(sum contract/v1.json)" \
  "$(sum contract/contract.mjs)" "$(sum contract/docs-check.mjs)" > contract/pin.json
echo "pin-contract: $path and its scripts at ${commit%"${commit#???????}"} ($date)"
