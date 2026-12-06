#!/bin/sh
# Runs RS2's probes and writes what they found to $OUT: the flags each toolchain takes
# (flags.tsv), what the instrumented test binaries saw (facts.tsv), the ids they wrote (ids-*,
# raw-*, hits-*), the overhead (overhead.tsv), every run's output (<scenario>.log), and last the
# checks of what the README says against all of that (checks.tsv). Exits 1 if any check fails.
#
#   OUT=/some/dir spikes/rs2-coverage-on-stable/run.sh
#
# Needs rustup with the toolchains in RS2_TOOLCHAINS ("1.85.0 1.100.0" by default; the flag
# matrix also tries nightly when it's installed). Builds go to RS2_TARGET ($OUT/target by
# default), each scenario in a directory of its own, as cargo doesn't see what the wrapper adds.
# RS2_TRIES_DEV and RS2_TRIES_RELEASE size the overhead loop. Nothing here pins a CPU or a
# priority: run it under `nice` or `taskset` from outside when the machine is shared.
set -u
cd "$(dirname "$0")" || exit 2
out=${OUT:?say where the facts go}
mkdir -p "$out"
toolchains=${RS2_TOOLCHAINS:-1.85.0 1.100.0}
overhead_toolchain=${RS2_OVERHEAD_TOOLCHAIN:-1.100.0}
# On Windows, paths handed to cargo and rustc are Windows paths (`pwd -W`), not the shell's.
case $(uname -s) in
  MINGW* | MSYS* | CYGWIN*) exe=.exe pwd_flag=-W ;;
  *) exe= pwd_flag= ;;
esac
out=$(cd "$out" && pwd $pwd_flag)
target=${RS2_TARGET:-$out/target}
mkdir -p "$target"
target=$(cd "$target" && pwd $pwd_flag)
for file in facts.tsv flags.tsv overhead.tsv checks.tsv versions.txt; do
  : > "$out/$file"
done
export FACTS_DIR="$out"
# Nothing nightly-only comes in by the back door: every finding is for the toolchain as shipped.
unset RUSTC_BOOTSTRAP RUSTFLAGS RUSTDOCFLAGS RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER
unset CARGO_ENCODED_RUSTFLAGS

# --- 1. The flags, with rustc alone -------------------------------------------------------------

# The sets of flags tried, one a line: a label, then the flags.
flag_sets() {
  sancov="-Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=3"
  counters="-Cllvm-args=-sanitizer-coverage-inline-8bit-counters"
  pcs="-Cllvm-args=-sanitizer-coverage-pc-table"
  cmp="-Cllvm-args=-sanitizer-coverage-trace-compares"
  pairs="$counters $pcs"
  cat << EOF
none
passes-only -Cpasses=sancov-module
level3-only $sancov
counters $sancov $counters
pcs $sancov $pcs
counters-pcs $sancov $pairs
counters-pcs-cmp $sancov $pairs $cmp
level1-counters-pcs -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=1 $pairs
level2-counters-pcs -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=2 $pairs
level4-counters-pcs -Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 $pairs
unknown-llvm-arg $sancov -Cllvm-args=-sanitizer-coverage-no-such-flag
z-sanitizer-address -Zsanitizer=address
EOF
}

# undefined LOG: the callbacks a link failed for, by name.
undefined() {
  grep -o '__sanitizer_cov_[a-z0-9_]*' "$1" | sort -u | tr '\n' ' ' | sed 's/ $//'
}

# outcome LOG STATUS BINARY: what one rustc call came to, in one line.
outcome() {
  if [ "$2" -eq 0 ]; then
    echo "ran: $("$3" 2>&1 | tail -1)"
  elif grep -q 'linking with' "$1"; then
    echo "link failed: $(undefined "$1")"
  else
    echo "refused: $(grep -m1 -i 'error' "$1" || head -1 "$1")"
  fi
}

# flag_matrix TOOLCHAIN: every flag set, on the probe with callbacks and on the bare one.
flag_matrix() {
  toolchain=$1
  dir=$target/flags-$toolchain
  mkdir -p "$dir"
  RUSTUP_TOOLCHAIN=$toolchain rustc --edition 2024 --crate-type rlib flags/callbacks.rs \
    -o "$dir/libcallbacks.rlib" > "$dir/callbacks.log" 2>&1 || {
    printf '%s\t-\t-\tno callbacks: %s\n' "$toolchain" "$(head -1 "$dir/callbacks.log")" \
      >> "$out/flags.tsv"
    return
  }
  flag_sets | while read -r label flags; do
    # shellcheck disable=SC2086 # the flags are words
    RUSTUP_TOOLCHAIN=$toolchain rustc --edition 2024 flags/probe.rs \
      --extern "callbacks=$dir/libcallbacks.rlib" -o "$dir/probe-$label$exe" $flags \
      > "$dir/probe-$label.log" 2>&1
    probe=$(outcome "$dir/probe-$label.log" $? "$dir/probe-$label$exe")
    # shellcheck disable=SC2086
    RUSTUP_TOOLCHAIN=$toolchain rustc --edition 2024 flags/bare.rs -o "$dir/bare-$label$exe" \
      $flags > "$dir/bare-$label.log" 2>&1
    bare=$(outcome "$dir/bare-$label.log" $? "$dir/bare-$label$exe")
    printf '%s\t%s\t%s\t%s\n' "$toolchain" "$label" "$probe" "$bare" >> "$out/flags.tsv"
  done
}

flag_toolchains=$toolchains
if rustup toolchain list | grep -q '^nightly'; then
  flag_toolchains="$flag_toolchains nightly"
fi
for toolchain in $flag_toolchains; do
  echo "== flags on $toolchain"
  RUSTUP_TOOLCHAIN=$toolchain rustc --version >> "$out/versions.txt"
  flag_matrix "$toolchain"
done

# --- 2. The workspace, through the wrapper --------------------------------------------------------

# run SCENARIO TOOLCHAIN COMMAND...: one run, its output kept as $out/SCENARIO.log.
run() {
  scenario=$1 toolchain=$2
  shift 2
  echo "== $scenario"
  FACTS_SCENARIO=$scenario RUSTUP_TOOLCHAIN=$toolchain "$@" > "$out/$scenario.log" 2>&1
  echo "exit=$?" >> "$out/$scenario.log"
}

for toolchain in $toolchains; do
  t=$(echo "$toolchain" | tr -d .)
  RUSTUP_TOOLCHAIN=$toolchain CARGO_TARGET_DIR=$target/wrapper-$t \
    cargo build --quiet --release -p rs2-wrapper || exit 2
  wrapper=$target/wrapper-$t/release/rs2-wrapper$exe
  wrapped="env RUSTC_WORKSPACE_WRAPPER=$wrapper RS2_WRAPPER_LOG=$out/wrapper-$t.log"
  tests="-p parser --lib --test coverage"

  # Callbacks, compares and the counters, then the same build again, a second build of the same
  # code, and the release profile.
  run "cov-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/cov-$t" cargo test $tests
  run "cov-rerun-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/cov-$t" cargo test $tests
  run "cov-fresh-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/cov-fresh-$t" \
    cargo test $tests
  run "cov-release-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/cov-$t" \
    cargo test --release $tests

  # Without the passes: what a library sees when it should fall back to rounds.
  run "off-$t" "$toolchain" $wrapped RS2_SANCOV=off CARGO_TARGET_DIR="$target/off-$t" \
    cargo test $tests

  # cargo's fingerprints: the wrapper's switch turned off in the instrumented directory, and the
  # wrapper added to a directory a plain build used.
  run "stale-$t" "$toolchain" $wrapped RS2_SANCOV=off CARGO_TARGET_DIR="$target/cov-$t" \
    cargo test $tests
  run "plain-$t" "$toolchain" env CARGO_TARGET_DIR="$target/plain-$t" cargo test $tests
  run "wrapped-after-plain-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/plain-$t" \
    cargo test $tests

  # What else the workspace builds: a binary that doesn't depend on the probes, a doctest, and a
  # build script; then the binary and the doctest handed the probes' rlib.
  run "bin-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/cov-$t" cargo build -p parser-cli
  run "doc-$t" "$toolchain" $wrapped CARGO_TARGET_DIR="$target/cov-$t" cargo test -p parser --doc
  run "build-script-$t" "$toolchain" $wrapped RS2_INSTRUMENT_BUILD_SCRIPTS=1 \
    CARGO_TARGET_DIR="$target/build-script-$t" cargo build -p parser
  rlib=$(find "$target/cov-$t" -name 'libprobes-*.rlib' -path '*debug*' | head -1)
  run "bin-linked-$t" "$toolchain" $wrapped RS2_LINK_PROBES="$rlib" \
    CARGO_TARGET_DIR="$target/cov-$t" cargo run -p parser-cli -- "PT$(printf '\003\001')PING"
  run "doc-linked-$t" "$toolchain" $wrapped RUSTDOCFLAGS="-Clink-arg=$rlib" \
    CARGO_TARGET_DIR="$target/cov-$t" cargo test -p parser --doc
done

# --- 3. Overhead ----------------------------------------------------------------------------------

tries_dev=${RS2_TRIES_DEV:-200000}
tries_release=${RS2_TRIES_RELEASE:-2000000}
t=$(echo "$overhead_toolchain" | tr -d .)
wrapper=$target/wrapper-$t/release/rs2-wrapper$exe
for profile in dev release; do
  if [ "$profile" = release ]; then tries=$tries_release; else tries=$tries_dev; fi
  for config in off counters,pcs counters,pcs,cmp counters,pcs,cmp+read; do
    sancov=${config%+read}
    read=0
    [ "$sancov" != "$config" ] && read=1
    name=$(echo "$profile-$config" | tr ',+' '--')
    for repeat in 1 2 3; do
      run "overhead-$name-$repeat" "$overhead_toolchain" env RUSTC_WORKSPACE_WRAPPER="$wrapper" \
        RS2_SANCOV="$sancov" RS2_READ=$read RS2_TRIES="$tries" FACTS_SCENARIO="$name" \
        CARGO_TARGET_DIR="$target/overhead-$name" \
        cargo test --profile "$profile" -p parser --test overhead
    done
  done
done

# --- 4. Checks ------------------------------------------------------------------------------------

# fact SCENARIO NAME: the last value a test recorded.
fact() {
  awk -F '\t' -v s="$1" -v f="$2" '$1 == s && $2 == f { v = $3 } END { print v }' \
    "$out/facts.tsv"
}

# flag TOOLCHAIN LABEL COLUMN: the probe's (3) or the bare one's (4) outcome.
flag() {
  awk -F '\t' -v t="$1" -v l="$2" -v c="$3" '$1 == t && $2 == l { print $c }' "$out/flags.tsv"
}

# exit_of SCENARIO: the exit status of its run.
exit_of() {
  sed -n 's/^exit=//p' "$out/$1.log" | tail -1
}

# same A B: whether two files say the same.
same() {
  if cmp -s "$out/$1" "$out/$2"; then echo same; else echo differ; fi
}

failed=0
# expect WHAT PATTERN ACTUAL: a check, the pattern a shell glob.
expect() {
  # shellcheck disable=SC2254 # the pattern is a glob on purpose
  case $3 in
    $2) verdict=ok ;;
    *)
      verdict=MISMATCH
      failed=1
      ;;
  esac
  printf '%s\t%s\t%s\t%s\n' "$verdict" "$1" "$2" "$3" >> "$out/checks.tsv"
}

for toolchain in $toolchains; do
  for label in counters-pcs counters-pcs-cmp level1-counters-pcs level2-counters-pcs; do
    expect "$toolchain $label with callbacks" 'ran: counters=[1-9]*' \
      "$(flag "$toolchain" "$label" 3)"
    expect "$toolchain $label without callbacks" 'link failed: __sanitizer_cov_*' \
      "$(flag "$toolchain" "$label" 4)"
  done
  expect "$toolchain -Zsanitizer" 'refused:*' "$(flag "$toolchain" z-sanitizer-address 3)"
  expect "$toolchain unknown llvm arg" 'refused:*' "$(flag "$toolchain" unknown-llvm-arg 3)"
  expect "$toolchain level 4 also traces indirect calls" 'link failed: __sanitizer_cov_trace_pc_indir' \
    "$(flag "$toolchain" level4-counters-pcs 3)"
  expect "$toolchain pc table alone" 'link failed:*trace_pc_guard*' \
    "$(flag "$toolchain" pcs 3)"

  t=$(echo "$toolchain" | tr -d .)
  for scenario in cov-$t cov-release-$t; do
    expect "$scenario edges" '[1-9]*' "$(fact "$scenario" edges)"
    # link.exe may pad between the parts of a section, so on Windows there can be a few more
    # counters than PC-table entries: a fact there, a check elsewhere.
    if [ -n "$exe" ]; then
      printf 'fact\t%s\t-\t%s\n' "$scenario pcs match counters" \
        "$(fact "$scenario" pcs_match_counters) ($(fact "$scenario" edges) counters, $(fact "$scenario" pcs) pcs)" \
        >> "$out/checks.tsv"
    else
      expect "$scenario pcs match counters" true "$(fact "$scenario" pcs_match_counters)"
    fi
    expect "$scenario unit test edges" '[1-9]*' "$(fact "$scenario" unit_test_edges)"
    expect "$scenario distinct inputs" '9 of 9' "$(fact "$scenario" distinct_inputs_reached)"
    expect "$scenario other threads count" true "$(fact "$scenario" another_thread_moves_counters)"
    expect "$scenario counters wrap" wraps "$(fact "$scenario" loop_counter_past_255)"
    for compare in cmp_byte_P cmp_version_3 cmp_match_cases_1_2_16_127 cmp_slice_length_15; do
      expect "$scenario $compare" true "$(fact "$scenario" "$compare")"
    done
    expect "$scenario 15-byte slice" false "$(fact "$scenario" cmp_15_byte_slice_topic)"
  done
  for compare in cmp_u32_unchecked cmp_u64_shutdown; do
    expect "cov-$t $compare" 'as written' "$(fact "cov-$t" "$compare")"
    expect "cov-release-$t $compare" byte-swapped "$(fact "cov-release-$t" "$compare")"
  done
  expect "cov-release-$t same input same edges" 1 \
    "$(fact "cov-release-$t" same_input_32_tries_distinct_edge_sets)"
  expect "off-$t edges" 0 "$(fact "off-$t" edges)"
  expect "off-$t unit test edges" 0 "$(fact "off-$t" unit_test_edges)"
  expect "stale-$t still instrumented" '[1-9]*' "$(fact "stale-$t" edges)"
  expect "plain-$t edges" 0 "$(fact "plain-$t" edges)"
  expect "wrapped-after-plain-$t edges" '[1-9]*' "$(fact "wrapped-after-plain-$t" edges)"
  expect "bin-$t fails" '[1-9]*' "$(exit_of "bin-$t")"
  expect "bin-$t names callbacks" '*__sanitizer_cov_8bit_counters_init*' \
    "$(undefined "$out/bin-$t.log")"
  expect "doc-$t fails" '[1-9]*' "$(exit_of "doc-$t")"
  expect "build-script-$t fails" '[1-9]*' "$(exit_of "build-script-$t")"
  expect "bin-linked-$t runs" 0 "$(exit_of "bin-linked-$t")"
  expect "doc-linked-$t passes" 0 "$(exit_of "doc-linked-$t")"
  expect "ids-$t pc offsets across runs" same "$(same "ids-cov-$t.txt" "ids-cov-rerun-$t.txt")"
  expect "ids-$t pc offsets across builds" same "$(same "ids-cov-$t.txt" "ids-cov-fresh-$t.txt")"
  expect "ids-$t counter count across builds" "$(fact "cov-$t" edges)" "$(fact "cov-fresh-$t" edges)"
  printf 'fact\t%s\t%s\t%s\n' "ids-$t raw addresses across runs" - \
    "$(same "raw-cov-$t.txt" "raw-cov-rerun-$t.txt")" >> "$out/checks.tsv"
  printf 'fact\t%s\t%s\t%s\n' "ids-$t hits across runs" - \
    "$(same "hits-cov-$t.txt" "hits-cov-rerun-$t.txt")" >> "$out/checks.tsv"
  printf 'fact\t%s\t%s\t%s\n' "ids-$t hits across builds" - \
    "$(same "hits-cov-$t.txt" "hits-cov-fresh-$t.txt")" >> "$out/checks.tsv"
done

# The overhead: the fastest of each configuration's three runs, in nanoseconds a try, and its
# ratio to the build without the passes.
awk -F '\t' '
  { if (!($1 in best) || $2 < best[$1]) best[$1] = $2 }
  END {
    for (name in best) {
      base = name; sub(/-.*/, "-off", base)
      printf "overhead\t%s\t%d ns\t%.2fx\n", name, best[name], best[name] / best[base]
    }
  }' "$out/overhead.tsv" | sort >> "$out/checks.tsv"

echo
column -t -s "$(printf '\t')" "$out/checks.tsv" 2> /dev/null || cat "$out/checks.tsv"
echo
cat "$out/flags.tsv"
exit $failed
