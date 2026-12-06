#!/bin/sh
# TLC, TLA+'s model checker, for the tests that follow a spec and dump its graph: TLA+'s release
# tla2tools.jar at the version the Java edition's build pins, fetched into the directory given and
# refused unless its SHA-256 is the pinned one. It prints the jar's path, which CI gives the tests
# as PROPTASTIC_TEST_TLC, so there they never skip.
#
#   sh scripts/tlc.sh "$RUNNER_TEMP/tlc"
set -eu

version=1.7.4
sha256=936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
directory=${1:?usage: sh scripts/tlc.sh <directory>}
jar="$directory/tla2tools-$version.jar"

mkdir -p "$directory"
if [ ! -f "$jar" ]; then
  curl -fsSL -o "$jar.part" "https://github.com/tlaplus/tlaplus/releases/download/v$version/tla2tools.jar"
  mv "$jar.part" "$jar"
fi
if ! echo "$sha256  $jar" | sha256sum -c - > /dev/null 2>&1; then
  echo "tlc.sh: $jar isn't TLC $version: its sha256 isn't $sha256" >&2
  rm -f "$jar"
  exit 1
fi
echo "$jar"
