#!/bin/sh
# Pins proptastic's contract, contract/v1.json in proptastic/proptastic, at a commit: copies the
# file as it is at that commit to contract/v1.json here, and writes contract/pin.json with the
# commit, its committer date and the copy's SHA-256. crates/proptastic-cli/tests/contract.rs reads
# the copy, and checks it's the file the pin names.
#
#   scripts/pin-contract.sh [<commit or branch>]   # proptastic main when not given
#
# The copy is kept here, not fetched by the tests, because proptastic/proptastic is private and a
# workflow's token reads only its own repository. It needs gh, signed in with access to it.
set -eu
cd "$(dirname "$0")/.."
ref=${1:-main}
repo=proptastic/proptastic
path=contract/v1.json
commit=$(gh api "repos/$repo/commits/$ref" --jq .sha)
date=$(gh api "repos/$repo/commits/$commit" --jq .commit.committer.date)
gh api -H 'Accept: application/vnd.github.raw' "repos/$repo/contents/$path?ref=$commit" > contract/v1.json
if command -v sha256sum > /dev/null; then
  sum=$(sha256sum contract/v1.json | cut -d ' ' -f 1)
else
  sum=$(shasum -a 256 contract/v1.json | cut -d ' ' -f 1)
fi
printf '{\n  "repository": "https://github.com/%s",\n  "path": "%s",\n  "commit": "%s",\n  "date": "%s",\n  "sha256": "%s"\n}\n' \
  "$repo" "$path" "$commit" "$date" "$sum" > contract/pin.json
echo "pin-contract: $path at ${commit%"${commit#???????}"} ($date)"
