# RS2: coverage on stable

The Rust edition's coverage-guided search (decisions 66, 69 and 71, D6) runs inside the test binary
and needs coverage from it: counters for the edges an input reached, a table that says which code
each counter counts, and the two sides of the comparisons it made. cargo-fuzz gets these from the
compiler's sanitizer coverage, but on nightly. This spike checks whether a test binary built on
**stable** gets them, through `RUSTC_WORKSPACE_WRAPPER` on the workspace's own crates only, and
what they cost.

```sh
OUT=/some/dir spikes/rs2-coverage-on-stable/run.sh   # needs rustup with 1.85.0 and 1.100.0
```

`run.sh` writes what it finds to `$OUT`:
- `flags.tsv`: each set of flags on each toolchain;
- `facts.tsv`: what each instrumented test binary saw;
- `ids-*`, `raw-*` and `hits-*`: the probe ids, for comparison across builds and runs;
- `overhead.tsv`: the timings;
- `checks.tsv`: every claim below, checked against the files above.

Each run's output is kept as `$OUT/<scenario>.log`. The script exits 1 if any check fails. The
[RS2 spike workflow](../../.github/workflows/rs2-spike.yml) runs it on Linux, macOS and Windows
whenever the spike changes, and keeps `$OUT` as an artifact.

The pieces:
- `flags/` has two one-file programs that rustc builds alone with each set of flags:
  - `probe.rs`, against `callbacks.rs` (built without the flags);
  - `bare.rs`, with no callbacks.
- `probes` is the would-be `proptastic-probes` (D13): the callbacks, and a safe API over them.
- `wrapper` is the `RUSTC_WORKSPACE_WRAPPER`. It adds the flags to each workspace crate except:
  - `probes`;
  - build scripts;
  - proc macros.
- `parser` is a user's crate: a small message parser, with `probes` as a dev-dependency only.
  Its tests are the probes:
  - `tests/coverage.rs`;
  - `tests/overhead.rs`;
  - one unit test.
- `parser-cli` is a binary in the same workspace that uses the parser but not the probes.

Checked on 5 and 6 Dec 2026, with rustc 1.85.0, rustc 1.100.0, and nightly 1.102.0 for comparison,
on three systems:
- Linux x86_64 here: GNU ld on 1.85.0, rust-lld on 1.100.0. All 106 checks passed, on two runs from
  scratch.
- macOS aarch64 (ld64), on `macos-latest` in the workflow. All 106 passed.
- Windows x86_64 MSVC (link.exe), on `windows-latest` in the workflow. All passed once the probes
  defined the section bounds (below). There the counters-against-PC-table check is a fact, not a
  check.

The numbers below are Linux's unless a system is named. The other systems' counts differ by a few
per cent.

## The flags work on stable

Every flag is a stable `-C` option: `-C passes=sancov-module` and `-C llvm-args=…`. Neither
nightly nor `RUSTC_BOOTSTRAP` is needed (`run.sh` unsets it). The three toolchains gave the same
answers on all three systems, except for `-Z`.

`-Cpasses=sancov-module` is written `sancov` below, and the `-sanitizer-coverage-…` llvm-args by
their last words.

| Flags | 1.85.0, 1.100.0, nightly |
|---|---|
| `sancov` alone | Accepted, and it adds nothing: the level is 0 |
| `sancov` with `level=3` alone | Accepted. Needs `trace_pc_guard` and `trace_pc_guard_init`: the default kind of probe, not the one wanted |
| … with `inline-8bit-counters` | **Works**: one byte for each edge, and `__sanitizer_cov_8bit_counters_init` |
| … with `pc-table` alone | Accepted, but it pairs with the guards: the guard callbacks as well as `__sanitizer_cov_pcs_init` |
| … with `inline-8bit-counters` and `pc-table` | **Works**: as many PC-table entries as counters, and both init callbacks |
| … with both, and `trace-compares` | **Works**: the comparison callbacks too |
| `level=1` or `level=2` with both | Works: functions only (33 counters) or blocks (66), against 67 for edges |
| `level=4` with both | Also needs `__sanitizer_cov_trace_pc_indir`, for indirect calls. So use 3 |
| An unknown llvm-arg | Refused by LLVM: `Unknown command line argument '-sanitizer-coverage-no-such-flag'` |
| `-Zsanitizer=address` (cargo-fuzz's default) | Refused on 1.85.0 and 1.100.0: `the option Z is only accepted on the nightly compiler`. Works on nightly |

**When a callback isn't defined, the link fails.** The linker names each undefined
`__sanitizer_cov_*` symbol, and no binary is made. Nothing is weak, and there is no stable way to
give a weak default (`#[linkage]` is nightly). Which symbols are needed depends on the code:
- the probe needs `trace_cmp8`, `trace_const_cmp4` and `trace_const_cmp8`;
- the parser also needs `trace_cmp4`, `trace_const_cmp1` and `trace_switch`.

So the probes crate defines all of these:
- `trace_cmp1`, `trace_cmp2`, `trace_cmp4` and `trace_cmp8`;
- `trace_const_cmp1`, `trace_const_cmp2`, `trace_const_cmp4` and `trace_const_cmp8`;
- `trace_switch`.

**The callbacks must not be instrumented.** With the callbacks in the instrumented file, a debug
build aborts: `thread 'main' has overflowed its stack`. `AtomicUsize::fetch_add` is generic and
compiled into the caller. In a debug build its `match` on the ordering calls
`__sanitizer_cov_trace_switch`, which calls `fetch_add` again. An optimised build happened to run,
but only by luck. The wrapper skips the probes crate by name.

**On Windows the probes also define the sections' bounds.** At first, link.exe failed every
instrumented binary with `unresolved external symbol __start___sancov_cntrs`. It named
`__stop___sancov_cntrs` and the two `__sancov_pcs` symbols beside it. ELF linkers make those symbols for a section and
ld64 has its own. link.exe makes none. It does sort a section's parts named `.SCOV$<suffix>` by
suffix. So, as compiler-rt's runtime does, the probes put a `u64` marker in `.SCOV$CA` and
`.SCOV$CZ` around the compiler's `.SCOV$CM` counters, and in `.SCOVP$A` and `.SCOVP$Z` around the
PC table. LLVM skips the start marker's 8 bytes. With those, everything links and runs. That is a
fifth `unsafe` place, `#[cfg(all(windows, target_env = "msvc"))]`.

## Through the wrapper, on the workspace's crates only

The wrapper adds `-Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=3` and the three
flags to each workspace crate that cargo hands it. These were instrumented:
- `parser`, as a lib and as its unit-test binary;
- `coverage`, its integration test;
- `parser_cli`.

std and the dependencies are never handed to it.

| What was built | 1.85.0 | 1.100.0 |
|---|---|---|
| `parser`'s unit-test binary, with `probes` as a dev-dependency | Links, and callbacks fire: 578 counters | Links: 482 |
| `parser`'s integration test, likewise | Links, and callbacks fire: 4,332 counters, 1,044 functions | Links: 3,747 counters, 979 functions |
| The same, `--release` | 2,374 counters | 2,270 counters |
| `parser-cli`: a workspace binary without the probes | **Fails to link**, naming each callback | **Fails to link** |
| `parser`'s doctest (rustdoc links the instrumented rlib) | **Fails to link** | **Fails to link** |
| `parser`'s build script, if instrumented | **Fails to link** | **Fails to link** |
| `parser-cli`, with the probes' rlib as `-Clink-arg` | Links and runs | Links and runs |
| The doctest, with `RUSTDOCFLAGS=-Clink-arg=<rlib>` | Passes | Passes |
| The same test without the passes (`RS2_SANCOV=off`, or no wrapper) | 0 counters, 0 modules | 0 counters, 0 modules |

1. **The test binary links and the callbacks fire, on both toolchains and all three systems:**
   - `__sanitizer_cov_8bit_counters_init` and `__sanitizer_cov_pcs_init` run before `main`;
   - the PC table has one entry for each counter, except on Windows;
   - its function-entry flag marks each function's first block.

   All of a binary's instrumented code arrives as **one region**, the merged section, on every
   system, but it arrives a different number of times:
   - **Linux:** once. The modules' constructors share a COMDAT, and the linker keeps one.
   - **Windows:** once.
   - **macOS:** once for each codegen unit, 137 times in 1.85.0's debug test binary, with the
     same bounds each time. Counted naively, that made 604,718 counters out of 4,414.

   So the probes skip a region they already have. **On Windows the counters can run a few
   entries past the PC table:** 3,552 counters against 3,551 entries, and 2,088 against 2,082 in
   release. link.exe pads between a section's parts, so counter `i` and PC-table entry `i` are not
   guaranteed to describe the same block there. Counters still work; PCs as ids need care.
2. **Any instrumented binary has to link the callbacks.** A test binary does, through its
   dependency on the library. But cargo also builds the package's binaries for its integration
   tests (`CARGO_BIN_EXE_*`), and those, its doctests and any instrumented build script don't. Two
   ways round it, both tried:
   - Handing the linker the probes' rlib as `-Clink-arg=<path>` works for binaries
     (`RS2_LINK_PROBES` in the wrapper) and for doctests (`RUSTDOCFLAGS`). It worked with both GNU
     ld and lld, and with ld64 and link.exe in the workflow. The linker takes from an archive only
     what is still undefined.
   - Not instrumenting build scripts or proc macros at all.
3. **Without the passes there are no counters,** and the library can tell: `probes::counters()` is
   empty. That is the signal to fall back to rounds.
4. **cargo fingerprints the wrapper's path, not what the wrapper reads.**
   - Adding the wrapper to a directory a plain build had used rebuilt everything.
   - Switching it off with `RS2_SANCOV=off` in an instrumented directory rebuilt nothing, and the
     binary stayed instrumented: 3,747 counters.

   So an instrumented build needs a target directory of its own, as cargo-fuzz's has.

## What the callbacks see

| Fact | Debug | Release |
|---|---|---|
| Inputs of different shapes reach different edge sets | 9 of 9 | 9 of 9 |
| The same input, 32 times from one call site | 1 edge set | 1 edge set |
| The same input from another call site in the test | Differs (on macOS and Windows, sometimes) | Differs |
| Another thread running instrumented code moves the counters | Yes | Yes |
| A loop's counter after 100, 255, 256, 257, 300 and 512 turns | 99, 254, 255, 0, 43, 255 | the same |
| PC-table entries whose code the linker dropped (the address resolves to 1) | 55 (1.100.0), 78 (1.85.0) | 20, 8 |
| The edges each of 9 fixed inputs reached, across runs and builds | The same on Linux. On macOS and Windows, 2 edges differ in one or two of the inputs that copy bytes | not measured |

1. **The counters wrap; they don't saturate.** An edge taken 256 times in an input reads 0, as if
   never reached. Decision 66 says counters saturate at 255, but sanitizer coverage's inline
   counters are a plain `add 1`, and the compiled code can't be changed. So Rust's buckets come
   from the count mod 256. A loop that runs a multiple of 256 times is missed.
2. **The counters are the process's,** not the thread's. Another test's thread moves them, so a
   search needs the process to itself. E21 already runs each property in a process of its own.
3. **Edges around the call count too.** The user's test file is a workspace crate, so the code
   between the search and the property is instrumented, as well as the property. The spike's test
   reached a different set for one input when its helper was inlined into another caller. These
   are the call site's edges, not the parser's: symbolised, they were in the test's own closure.

   In the library, the loop is a dependency and isn't instrumented, so every input is run through
   one call site.
4. **A debug build's coverage isn't quite a function of the input.** std's inlined and generic
   code is compiled into the workspace's crates, so it is instrumented with them. That includes
   `core::ub_checks`' overlap check for `copy_nonoverlapping`, which branches on which of two
   addresses is higher; symbolised, that was the edge that moved while writing this. On macOS and
   Windows, the inputs that copy bytes (`to_vec`) reached 2 different edges out of 16 to 86 from
   one run or build to the next. A search keeps an input for such an edge now and then, which
   wastes a little but is never wrong.
5. **Some PC-table entries point at nothing.** Their code was dropped by `--gc-sections` or
   merged, but their counters stay. They can never be reached, so "edges loaded" must leave them
   out.

### Comparisons (`trace-compares`)

| What `parse` compares | Debug | Release |
|---|---|---|
| A byte with `b'P'`, the version with `3` | Seen | Seen |
| `match` on the kind (1, 2, 16, 127) | Seen: `trace_switch` with every case | Seen |
| A `u32` with `0xCAFEF00D`, read big-endian | Seen as written | **Seen byte-swapped**: `0x0DF0FECA` |
| A `u64` with `0x0123456789ABCDEF`, read big-endian | Seen as written | **Seen byte-swapped** |
| A 4-byte slice with `b"PING"` | Seen: one `u32` comparison | Seen |
| A 15-byte slice with `b"proptastic/fuzz"` | **Not seen**: only the length, 15 | **Not seen** |
| Comparisons an input, out of decision 71's 64 | 114 for 4 inputs (95 with a constant) | 56 (53) |

1. **Integer comparisons and `match` come back,** with the constant first, and are marked as
   constant.
2. **An optimised build compares the loaded word with the constant byte-swapped,** instead of
   swapping the word. So the dictionary has to try each value both ways round, as libFuzzer does.
3. **Byte strings longer than a word aren't traced.** Slice and `str` equality ends in `memcmp` or
   `bcmp`, in std or libc, which isn't instrumented, and sanitizer coverage hooks no calls. Only
   the length comparison is seen. Decision 71's "a string's `equals`" has no counterpart on
   stable. libFuzzer gets it by intercepting `memcmp` in its own runtime, which a Rust test binary
   doesn't have.
4. In a debug build, about half the comparisons are bounds and overflow checks. None of the 4
   inputs reached 64, but a bigger property will. Decision 71's ranking across inputs, which keeps
   what keeps coming up, is what sorts the noise out.

## Probe ids

| Across | PC offsets from `parse` | Raw PCs | Counter count | Edges each fixed input reached |
|---|---|---|---|---|
| Two runs of one build | Same | **Differ** (ASLR) on Linux and macOS; the same on Windows, which moves an image once for each boot | Same | Same on Linux; 2 edges differ on macOS (debug, above) |
| Two builds of the same code, in fresh target directories | Same | — | Same | Same on Linux; 2 edges differ on macOS and Windows |
| 1.85.0 against 1.100.0 | — | — | 4,332 against 3,747 | — |

1. **A counter's index is stable for one build, and across builds of the same code with the same
   toolchain.** That held on all three systems. The raw PCs move with each run, so an id must be
   a PC relative to the binary (here, to `parse`) or just the counter's index. On Windows only
   the index is safe, as the PC table can fall out of step with the counters.
2. **Ids are not decision 66's.** That hashes the class, the method and the place among the
   method's probes, so the ids survive an edit elsewhere. Sanitizer coverage numbers counters in
   link order, so any change to the code, the toolchain or the profile renumbers them. The
   function-entry flag gives each probe's place in its function. The function's name needs
   symbolisation, which std can't do for an arbitrary PC.
3. **This matters less than it looks.** Decision 69 runs a property's corpus entries before
   searching, so the coverage of a corpus entry is measured again in the build that reads it, not
   read from the file.

## Overhead

The loop in `tests/overhead.rs`, on 1.100.0: a property-like round trip over the parser,
200,000 tries in debug and 2,000,000 in release. The figure is the fastest of three runs, in
nanoseconds a try. The machine was shared (`nice -n 19` on 16 spare cores), so read the ratios,
not the nanoseconds.

| Build | Debug | Release |
|---|---|---|
| No passes | 361 | 75 |
| Counters and PC table | 356 (0.99x) | 74 (0.99x) |
| Also `trace-compares`, not armed | 653 (1.8x) | 91 (1.2x) |
| Also armed, with every counter reset and read each try | 8,629 (24x) | 433 (5.8x) |

The workflow's runners, as ratios to the build without the passes, debug then release:

| Build | macOS | Windows |
|---|---|---|
| Counters and PC table | 1.04x, 0.98x | 1.07x, 1.00x |
| Also `trace-compares`, not armed | 1.77x, 1.02x | 2.00x, 1.07x |
| Also armed and read | 22x, 5.2x | 21x, 3.3x |

1. **The counters cost nothing measurable.**
2. **Trace-compares costs a call for each comparison, even when it isn't armed:** 1.2x in release,
   1.8x in debug, where bounds and overflow checks are comparisons too.
3. **What dominates is the search reading the map after each input.** The spike resets and scans
   all 2,270 to 3,747 counters a byte at a time, in a probes crate built in the test's own profile.
   That is unoptimised under `cargo test`. Reading a word at a time, and only the regions an input
   can touch, is RL19's to do. libFuzzer pays the same scan.

## What the later slices take

**RL19 (coverage probes, `proptastic-probes`).**
- Build it as `probes` is here. It is the one crate with `unsafe`, in five places:
  - `#[unsafe(no_mangle)]` on each callback;
  - turning the counters' bounds into a `'static` slice;
  - the same for the PC table's;
  - reading `trace_switch`'s case table;
  - on Windows MSVC, the section markers.
- Its safe API:
  - `counters()`, `snapshot()` and `reached()`;
  - `pc_table()` and `reset()`;
  - `arm_compares()` and `take_compares()`.
- Define every comparison callback, the switch, and both init callbacks. Never instrument the crate
  itself. Skip a region already registered, as macOS hands it over once for each codegen unit.
- Give it `links = "proptastic-probes"`, so two versions can't both define the symbols. That is
  not checked here.
- Features are a counter's index and its bucket, from a count that wraps at 256. Write decision
  66's saturation into the binding as a difference.
- "Edges loaded" is the counters, less the PC-table entries the linker dropped. It includes std
  code inlined into the workspace's crates, so it is a larger denominator than the user's code
  alone. Ids are counter indexes, stable for one build. Don't pair counter `i` with PC `i` on
  Windows.
- E22's coverage binding:
  - instrument level 3, with `inline-8bit-counters`, `pc-table` and `trace-compares`;
  - do it on the workspace's own crates;
  - leave out build scripts, proc macros and the probes.

**RL20 (the guided search inside `check`, comparison hooks).**
- The loop lives in the library, a dependency, so it isn't instrumented. Each input goes through
  one call site, with `reset()` before it and `snapshot()` after.
- It runs one property in a process of its own, as E21 says, as the counters are the process's.
- The dictionary takes integer and `match` constants from `take_compares()`. It tries each one both
  as written and byte-swapped, at the comparison's width.
- Long byte-string and `str` comparisons are not available on stable. Decision 71's string half
  needs a contract difference for Rust, or the library's own comparison helpers that users call.
- A search finds out it's armed without coverage when `counters()` is empty, and says so.

**RH6 (`fuzz` coverage-guided in the CLI).**
- The CLI builds with its own `RUSTC_WORKSPACE_WRAPPER`, in its own target directory, such as
  `target/proptastic/fuzz`. cargo won't notice the flags otherwise, and would mix instrumented
  and plain artifacts.
- It builds only the test target that holds the property (`--lib` or `--test <name>`), never
  `--workspace` or the doctests.
- It hands the probes' rlib as `-Clink-arg` to any workspace binary that cargo builds beside the
  test. The rlib is found in `--message-format=json`'s artifacts.
- If the user already has a `RUSTC_WORKSPACE_WRAPPER` (`cargo clippy` uses one), the CLI's wrapper
  has to run it in turn. Not checked here.

**Where rounds must be the fallback.** Each of these falls back to rounds, which the CLI says it
ran and why ("Say what it isn't"):
- `counters()` is empty: the binary was built without the wrapper, by plain `cargo test` or
  `nextest`, or by a user's build that the CLI didn't start;
- a target where the passes or the link fail;
- a property run from a doctest or a `harness = false` binary that nothing linked the probes into.

Coverage reaches only the workspace's own crates. A path or git dependency outside the workspace
runs uninstrumented, so its branches are never counted. The search there is still guided by the
user's code, and the CLI should say that its edges are the workspace's.

## Not checked here

- **macOS and Windows by hand.** Both were checked only on the workflow's runners, `macos-latest`
  (aarch64) and `windows-latest` (x86_64 MSVC). Not checked:
  - an Intel Mac;
  - Windows on the GNU target or on ARM;
  - Linux on aarch64.

  To run it on a Mac by hand:

  ```sh
  rustup toolchain install 1.85.0 1.100.0
  OUT=$HOME/rs2 sh spikes/rs2-coverage-on-stable/run.sh
  column -t -s "$(printf '\t')" $HOME/rs2/checks.tsv
  ```

- **nextest:** one process for each test, so the counters are the test's own. It should work the
  same.
- **Instrumenting dependencies.** RL19 might offer it for path dependencies; cargo-fuzz instruments
  everything with `RUSTFLAGS`.
- **A libFuzzer bridge (D6's later step).** `libfuzzer-sys` defines the same callbacks, so it can't
  be linked beside `proptastic-probes`.
