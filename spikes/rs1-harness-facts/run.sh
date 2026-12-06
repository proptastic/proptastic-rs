#!/bin/sh
# Runs RS1's probes under each harness and toolchain, and writes what they recorded to
# $OUT/facts.tsv, with each run's output beside it. Needs the 1.85.0 toolchain (the library's
# MSRV), the pinned one, cargo-nextest and script(1) for a terminal.
#
#   OUT=/some/dir spikes/rs1-harness-facts/run.sh
set -u
cd "$(dirname "$0")" || exit 2
out=${OUT:?say where the facts go}
mkdir -p "$out"
: > "$out/facts.tsv"
export FACTS_DIR="$out"

# run SCENARIO TOOLCHAIN COMMAND...: one run, its output kept as $out/SCENARIO.log.
run() {
  scenario=$1 toolchain=$2
  shift 2
  echo "== $scenario"
  FACTS_SCENARIO=$scenario RUSTUP_TOOLCHAIN=$toolchain "$@" > "$out/$scenario.log" 2>&1
  echo "exit=$?" >> "$out/$scenario.log"
}

# in_terminal COMMAND: runs it with stdout and stderr on a pseudo-terminal.
in_terminal() {
  script -qec "$*" /dev/null
}

for toolchain in 1.85.0 1.100.0; do
  t=$(echo "$toolchain" | tr -d .)
  run "cargo-$t" "$toolchain" cargo test --workspace
  run "threads1-$t" "$toolchain" cargo test --workspace -- --test-threads=1
  run "envthreads1-$t" "$toolchain" env RUST_TEST_THREADS=1 cargo test --workspace
  run "nocapture-$t" "$toolchain" cargo test --workspace -- --nocapture
  run "loud-$t" "$toolchain" env FACTS_LOUD=1 cargo test -p harness-facts --test harness
  run "loud-nocapture-$t" "$toolchain" env FACTS_LOUD=1 \
    cargo test -p harness-facts --test harness -- --nocapture
  run "exact-$t" "$toolchain" \
    cargo test -p harness-facts --test harness -- --exact nested::deeper::a_nested_test
done

run nextest 1.100.0 cargo nextest run --workspace --no-fail-fast
run nextest-loud 1.100.0 env FACTS_LOUD=1 cargo nextest run -p harness-facts --no-fail-fast
run terminal 1.100.0 in_terminal cargo test --workspace
run terminal-nocapture 1.100.0 in_terminal cargo test --workspace -- --nocapture
run terminal-color 1.100.0 in_terminal env CARGO_TERM_COLOR=always cargo test --workspace
run terminal-nextest 1.100.0 in_terminal cargo nextest run --workspace
run piped-clicolor 1.100.0 env CLICOLOR_FORCE=1 cargo test --workspace
