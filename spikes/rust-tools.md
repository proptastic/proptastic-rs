# Rust tools with proptastic (RV3)

Which common Rust build and test tools work with proptastic's Rust edition, what each costs or
saves, and where not supporting one is the right choice. Run on 6 and 7 December 2026 against
`main` at d75ab1b (#129), with the CLI built from that checkout. The same soak for mutastic-rs is
`spikes/rust-tools.md` there.

## Machine and versions

- AMD Ryzen 9 9950X3D, 32 threads, 31 GB, Linux 6.18 under WSL2, ext4 home, `/tmp` a 16 GB tmpfs.
- Every measured command ran under `taskset -c 0-15` with `CARGO_BUILD_JOBS=16`: logical CPUs
  0–15 are physical cores 0–7 with both threads. Other agents built on CPUs 16–31 throughout, so
  the 1-minute load average ran from 8 to 36; each table gives it, and rows taken above 25 are
  marked noisy. Pass/fail checks that needed no timing ran on 16–31 at `nice 19`.
- Each timing is the median of three runs with the lowest and highest beside it, unless a row says
  `n=1`. Peak memory is `/usr/bin/time -v`'s maximum resident set: the largest single process
  (a rustc or a linker), not the sum.
- Rust 1.100.0 (the workspace's pin) for the docs crate; the default stable, 1.99.1, for the
  scratch crates the CLI drives; nightly 1.102.0 (3ef0c22cd, 11 Nov) for Cranelift and miri.
- cargo-nextest 0.9.152, cargo-llvm-cov 0.9.1, sccache 0.19.0, mold 3.0.0, system lld 21.1.8
  (rustc's own rust-lld is LLD 23.1.5), cargo-hack 0.6.46, cross 0.2.5 with Docker 29.9.2
  (Rancher Desktop), rust-analyzer 1.100.0 (0ef1bc3), miri 0.1.0 (nightly), Nix 2.35.3 with crane
  5b11710 and rust-overlay 3634862, gcc 15.2, GNU ld 2.46.

## What ran

- **Docs examples**: `cargo test -p docs`, split into the build (`--no-run`) and the run. Cold is
  after `rm -rf target`; warm-edit is after touching `crates/proptastic/src/lib.rs`, which
  rebuilds the library and relinks every docs test binary.
- **Pin replay**: the quickstart's `sort` crate as a crate of its own, with `sort_keeps_size`
  not ignored: `proptastic run` (finds `[0, 0]`), `proptastic example <id>` (pins it), then
  `proptastic run` on cargo and on nextest, each failing on the pinned example.
- **Guided search**: `crates/proptastic-cli/tests/fixtures/cargo-magic` copied out, `proptastic
  run`, then `proptastic fuzz --only=a_header_never_breaks_the_reader --for=60s`, which rebuilds
  with the coverage counters (sancov) in `target/proptastic/fuzz` and should find `CA FE BA BE 00`.

## Pass or fail

| Tool | Docs examples | Pin replay (cargo, nextest) | Guided search | Notes |
|---|---|---|---|---|
| sccache (`RUSTC_WRAPPER`) | pass | pass | pass, guided | proptastic's `RUSTC_WORKSPACE_WRAPPER` and sccache's wrapper stack |
| mold (`-fuse-ld=mold`) | pass | pass | pass, guided | |
| system lld (`-Clinker-features=-lld -fuse-ld=lld`) | pass | not run | not run | rustc's own rust-lld is already the default on x86_64 Linux |
| GNU ld (`-Clinker-features=-lld`) | pass | not run | not run | the slowest link |
| Cranelift, everything | **fail** | **fail** | falls back to rounds, finds nothing | see Breakages 4 |
| Cranelift, dependencies on LLVM | **fail** | **fail** | falls back to rounds | same |
| `CARGO_TARGET_DIR` shared by three projects | pass | pass | pass, guided | |
| `--target` / `CARGO_BUILD_TARGET` | pass | **fail** on main, pass with #154 | **fail** (nothing registered) on main | Breakages 2 |
| cross, aarch64 under QEMU | quickstart: pass | pass (pin on the host, replay in cross) | not tried | see Unsupported |
| cargo-llvm-cov (`cargo llvm-cov test`) | pass | finds, but `example` can't see it | n/a | Breakages 3 |
| cargo-llvm-cov `show-env`, then `proptastic run` and `fuzz` | n/a | pass | pass, guided | coverage report written |
| cargo-hack `--feature-powerset` (check, clippy `-D warnings`) and `--each-feature` (unit tests) | pass | n/a | n/a | 8 and 5 combinations |
| miri, isolation on | **fail** | n/a | n/a | see Unsupported |
| miri, `-Zmiri-disable-isolation` | quickstart: pass | finds and shrinks | n/a | 11.6 s for what takes 2 ms |
| `-D warnings` and strict workspace lints over the macros | **fail** on main (`#[step_builder]`), pass with #149 | n/a | n/a | Breakages 1 |
| rust-analyzer | expansion and completion work | n/a | n/a | see below |
| Nix crane | pass (dev profile) | the property finds and shrinks in the sandbox | n/a | release profile changes the captures |
| no cargo at run time (`env -i`, another directory) | n/a | finds and shrinks | n/a | stands in for Bazel and Buck2 |
| Bazel rules_rust, Buck2 | not tried | | | set-up past an hour; see Unsupported |
| profile: `debug=0`, `line-tables-only`, `codegen-units=16`, no incremental, deps at `opt-level` 1 or 3 | pass | pass (`debug=0`) | pass, guided (`debug=0`) | `failed at:` lines need no debug info |

## Timings

### The docs crate, side by side

Each configuration once a round, three rounds, so the load fell on all alike (load 15–21).
The run is `cargo nextest run -p docs` on the built tests.

| Configuration | Cold build s | Warm-edit build s | Test run s (nextest) | Peak MB (cold) |
|---|---|---|---|---|
| default (rust-lld, debug info, incremental) | 12.73 (12.63–12.88) | 2.61 (2.57–2.63) | 7.96 (7.70–8.06) | 553 |
| `debug = "line-tables-only"` (dev and test) | 10.53 (10.32–10.62) | 2.03 (2.03–2.05) | 7.89 | 493 |
| `debug = 0` (dev and test) | **9.49** (9.48–10.49) | **1.97** (1.79–2.26) | 7.80 | 484 |
| `CARGO_INCREMENTAL=0` | 11.17 (10.54–13.77) | 8.02 (7.41–9.11) | 7.66 | 561 |
| `codegen-units = 16` | 11.82 (11.69–12.45) | 2.34 (2.31–2.52) | 8.18 | 574 |
| mold | 14.32 (14.09–15.09) | 3.46 (3.39–3.61) | 7.69 | 567 |
| GNU ld (`-Clinker-features=-lld`) | 15.18 (14.59–15.95) | 4.47 (4.39–4.97) | 8.02 | 545 |
| mold and `line-tables-only` | 13.45 (11.58–13.55) | 3.38 (2.87–3.63) | 7.75 | 501 |

From the first pass, each configuration three times in a row (load in brackets; above 25 is
noisy):

| Configuration | Cold build s | Test run s (cargo test) | Warm-edit build s | Peak MB |
|---|---|---|---|---|
| default | 13.09 (12.44–14.54) [16] | 19.77 (19.11–20.07) | 2.61 (2.35–3.15) | 557 |
| sccache, empty cache | 13.60 (13.07–14.43) [14] | 18.88 | 2.75 (2.53–9.33) | 555 |
| sccache, warm cache, incremental (the default) | 13.36 (11.50–14.08) [23] | 19.50 | 2.77 | 556 |
| sccache, warm cache, `CARGO_INCREMENTAL=0` (rerun at load 9) | **6.63** (6.17–6.84) | | 6.11 (5.71–6.42) [17] | 485 |
| system lld 21 | 15.84 (15.48–16.73) [25] | 21.54 | 3.46 | 550 |
| nightly, LLVM | 16.84 (15.18–17.80) [19] | 20.89 | 2.70 | 580 |
| nightly, Cranelift | 11.60 (10.50–12.16) [15] | aborts | 2.38 | 497 |
| nightly, Cranelift, deps on LLVM | 10.49 (10.19–10.63) [17] | no output | 2.25 | 498 |
| `CARGO_TARGET_DIR` | 14.12 (12.76–15.97) [20] | 20.53 | 2.75 | 553 |
| `CARGO_BUILD_TARGET` (host) | 12.95 (12.80–13.19) [12] | 18.58 | 2.78 | 554 |
| deps at `opt-level = 1` | 16.44 (15.51–16.70) [14] | 19.38 | 2.92 | 564 |
| deps at `opt-level = 3` | 16.14 (15.86–17.37) [21] | 19.54 | 2.57 | 563 |

sccache's hit rate: 0 of 33 cacheable compiles on an empty cache, every dependency on a warm one;
67 of the 100 requests aren't cacheable with incremental on (the workspace's own crates, build
scripts, proc macros, links), which is why a warm cache saves nothing until incremental is off.

Coverage and runners, build and run together (load 10–12):

| Command | Cold s | Warm-edit s |
|---|---|---|
| `cargo test -p docs` | 30.85 (29.90–32.50) | 21.34 (20.66–21.39) |
| `cargo llvm-cov test -p docs --no-report` | 31.21 (30.81–35.21) | 21.25 (20.91–22.75) |
| `cargo test -p docs`, the run alone | 19.8 (cargo test) | |
| `cargo nextest run -p docs`, the run alone | 7.96 (nextest) | |

### The flows, once each (seconds)

| Configuration | Run, finds `[0, 0]` | `example`, pins | Replay, cargo | Replay, nextest | Search: build and search | Search found after |
|---|---|---|---|---|---|---|
| default | 7.76 | 0.53 | 0.08 | 0.14 | 9.77 | 10,694 tries, 1.8 s |
| sccache, warm cache | 6.39 | 0.55 | 0.08 | 0.14 | 7.99 | 6,878 tries, 1.2 s |
| mold | 8.85 | 0.65 | 0.08 | 0.49 | 10.86 | 6,940 tries, 1.4 s |
| `CARGO_TARGET_DIR`, shared | 6.79 | 0.51 | 0.07 | 0.15 | 8.41 | 6,562 tries, 1.0 s |
| `debug = 0` | 6.66 | 0.46 | 0.07 | 0.14 | 7.25 | 5,501 tries, 0.8 s |
| mold and `line-tables-only` | 7.46 | 0.54 | 0.07 | 0.15 | 9.79 | 7,336 tries, 1.4 s |
| `CARGO_BUILD_TARGET` (main) | exit 3 | nothing to pin | | | refused | |
| Cranelift | exit 3 | nothing to pin | | | rounds, 0 tries | |

The search's time is mostly its rebuild with coverage counters (6–9 s); the search itself finds
the magic header in 1–2 s every time.

## Breakages

1. **`#[step_builder]` under strict lints** (#148, fixed by #149). The pins' namespace,
   `BankingStep`, is an enum with no variants: a crate that denies clippy's nursery group (or
   pedantic on older clippy, where the lint was `empty_enum`), or the restriction lint
   `exhaustive_enums` on a public trait, can't build any step builder. #149 allows those groups on
   that enum alone and adds `crates/proptastic/tests/lints.rs`, which CI's clippy holds. Everything
   else passed: `derive(Arbitrary)` and `derive(SourceForm)` on unit enums, weighted variants,
   struct and tuple variants and tuple structs, and the step builder's other items with handles,
   under clippy's pedantic, nursery and cargo groups, about 30 restriction lints
   (`missing_docs_in_private_items`, `absolute_paths`, `allow_attributes`, `exhaustive_structs`,
   `std_instead_of_core`, …), rustc's `missing_docs`, `unreachable_pub`, `unused_qualifications`,
   `unused_results`, `rust_2018_idioms` and others, and rustdoc with `-D rustdoc::all`.
   `#[proptastic::property]` hasn't merged (#140); on its head, 4b980b1, it passed the same set.
2. **A target triple saves where the CLI doesn't read** (#153, fixed by #154). cargo 1.100 marks
   `target/<triple>` with `CACHEDIR.TAG` as well as `target`, and the library took the nearest
   marked directory, so with `--target`, `CARGO_BUILD_TARGET` or `build.target` a failure went to
   `target/<triple>/proptastic`: `proptastic run` said "the build failed before any property ran"
   and exited 3 where a property failed, `example` found nothing to pin, and on a passing crate
   nothing was registered, so `fuzz` refused. #154 counts a marked directory without cargo's
   `.rustc_info.json` as a part of the marked one holding it.
3. **cargo-llvm-cov's own target directory** (#152, open). `cargo llvm-cov` builds in
   `target/llvm-cov-target`, a target directory of its own, so a failure there is saved in
   `target/llvm-cov-target/proptastic` and `proptastic example` says nothing is waiting. Replay
   inside `cargo llvm-cov` works. Workaround: `PROPTASTIC_DIR=$PWD/target/proptastic cargo
   llvm-cov test`; or `cargo llvm-cov show-env`, under which `run`, `fuzz` and the report all work.
   Whether the library should follow it is the files binding's choice, so it's an issue, not a PR.
4. **Cranelift** (not ours; see Unsupported). With every crate on Cranelift, the docs tests
   abort: `serde_json` formats floats with `zmij`, whose SSE2 path uses `llvm.x86.sse2.pmulhu.w`,
   which Cranelift doesn't implement (rustc_codegen_cranelift#171), and the abort is a
   non-unwinding panic, so proptastic reports "none ran". With the dependencies on LLVM
   (`[profile.dev.package."*"] codegen-backend = "llvm"`), the build works, but a failing property
   prints nothing at all: on Cranelift a panic after a panic that `catch_unwind` caught loses its
   message (a four-line test with no proptastic in it shows it), and every failing property
   catches its tries' panics, so the report never reaches the terminal and `run` can't read it.
   The guided search falls back to rounds, correctly: its coverage counters are an LLVM pass.

## rust-analyzer

rust-analyzer 1.100.0, over the LSP from a small client (`initialize`, `didOpen`, then
`textDocument/completion` at marked places), and `analysis-stats` and `diagnostics` over the whole
workspace.

- The proc-macro server expands all three macros: no `unresolved-proc-macro` or `macro-error`
  diagnostic anywhere in the workspace, and `analysis-stats` leaves 22 of 496,270 expressions
  untyped (none in code a macro wrote).
- Completion after `BankingStep::` offers the pins (`deposit`, `withdraw`), after
  `BankingSteps::` the typed steps and the builder's own methods, and after `accounts_step::` the
  pins and the handle's reference `account`. After `Trade::` it offers the derive's field
  constants (`SYMBOL`, `SIDE`, `QUANTITY`); after `<Trade as Arbitrary>::`, `arbitrary` and `holds`.
- Inside `for_all(any::<Trade>()).check(|trade| …)` the closure's argument is typed: `trade.`
  completes the fields and `Trade`'s traits. Inside a `#[proptastic::property]` function (#140 at
  4b980b1) the same, and in a tuple pattern `|(trade, byte)|` too.
- One trap, not ours: without `rust-src` for the toolchain rust-analyzer runs, it loads no
  sysroot and a third of all expressions go untyped, completion included. The toolchain file
  doesn't list `rust-src`; `rustup component add rust-src` fixes it. The docs could say so.
- `rust-analyzer diagnostics` reports `unresolved import` for `use support::…` in the docs tests,
  because the command runs with `cfg(test)` off; an editor doesn't.

## Unsupported, by choice

- **Cranelift.** Not ours to fix: one dependency's SIMD intrinsic and, deeper, a lost panic
  message after a caught panic, which every failing property makes. Building only the workspace
  with Cranelift saves about a fifth of a cold docs build (10.5 s against 13.1 s) and nothing on
  a warm one, so the docs can say: build with LLVM, as the default does.
- **miri with isolation.** The library reads the binary's path (to place its files and name the
  test binary) and the wall clock (for a seed), and writes the counterexample, corpus and events:
  isolation refuses `readlink` first, then `clock_gettime(REALTIME)`. Under
  `MIRIFLAGS=-Zmiri-disable-isolation` the quickstart's property finds and shrinks `[0, 0]` in
  11.6 s. Say so in the docs; turning the file I/O off under `cfg(miri)` would hide the pins and
  saved failures a user runs miri to replay.
- **cross.** proptastic needs nothing of its own: on aarch64 under QEMU the property found and
  shrank, wrote `target/proptastic` through cross's `CARGO_TARGET_DIR=/target` (a whole path,
  which the library takes first), `proptastic example` on the host pinned it, and the next `cross
  test` failed on the pin. Two set-up notes, neither ours: with a `path` dependency on a
  workspace member that inherits `edition` from its workspace, cross mounts the member and not the
  workspace root, so the manifest doesn't parse (a crates.io dependency doesn't have this); and
  with Nix's rustup, whose toolchains use Nix's loader, the container needs `/nix/store` mounted.
  `proptastic run` and `fuzz` drive `cargo`, not `cross`: run cross by hand.
- **Bazel (rules_rust) and Buck2: not tried.** Neither is installed, and the workspace needs
  crate_universe (or reindeer) over about 80 crates.io dependencies, a git dependency on
  mutastic-rs's `tastic-*` crates, two build scripts and a proc macro, which is past the hour the
  card allows. In their place: a test binary built by cargo and run with `env -i` from another
  directory, as Bazel runs one, found and shrank its counterexample. Without cargo's variables
  the property's binary id drops its package (`sort_keeps_size-a00534c9` against
  `sort__sort_sort_keeps_size-c0ec26e2`, as decision 125 and `binary.rs` say), the
  counterexample still goes to the `target` marked above the binary, and the corpus to
  `.proptastic` in the directory it runs in, which Bazel's sandbox throws away: set
  `PROPTASTIC_CORPUS` and `PROPTASTIC_DIR` to kept paths. `run`, `fuzz` and `example` are cargo's
  and stay so.
- **crane in release.** crane builds in the release profile unless told, and a docs test's
  capture then differs (a product that overflows panics in dev and wraps in release). That's the
  captures' contract, not a bug: `CARGO_PROFILE = "dev"` and they pass. In the sandbox, saved
  counterexamples are thrown away with it; pins in the source replay.

## Faster runs

1. **Run the tests with nextest.** The docs crate's run took 19.8 s under `cargo test` and 7.96 s
   under `cargo nextest run` (−60%): cargo runs the test binaries one after another, and a few
   (deadlock, concurrency) take seconds each. `proptastic run` already picks nextest where it's
   installed.
2. **Less debug info in dev and test.** `debug = "line-tables-only"` took a cold docs build from
   12.73 s to 10.53 s (−17%) and a warm one from 2.61 s to 2.03 s (−22%); `debug = 0` to 9.49 s
   (−25%) and 1.97 s (−25%), and peak memory from 553 to 484 MB. Nothing proptastic prints needs
   debug info: `failed at:` comes from the panic's location, and pins and replays worked with
   `debug = 0`. `line-tables-only` keeps backtraces readable, so it's the one to suggest.
3. **Keep incremental on for edit-and-rerun.** `CARGO_INCREMENTAL=0` made a cold build a little
   faster (11.17 s) and a warm one three times slower (8.02 s against 2.61 s). Turn it off only
   for CI with a cache (next).
4. **sccache only with incremental off, and only for fresh builds.** With incremental on, sccache
   can't cache the workspace's own crates, and saved nothing (13.36 s against 13.09 s). With
   `CARGO_INCREMENTAL=0` and a warm cache a cold docs build took 6.63 s (−48%), but an edit then
   rebuilds in 6.11 s, not 2.61 s. That's CI's shape: fresh checkouts, a shared cache.
5. **Keep rustc's own linker.** On x86_64 Linux it's already rust-lld; mold was slower here
   (14.32 s cold, 3.46 s warm), system lld 21 and GNU ld slower still (GNU ld 15.18 s and 4.47 s).
6. **What didn't pay:** `codegen-units = 16` (11.82 s, 2.34 s: inside the noise), dependencies at
   `opt-level` 1 or 3 (cold builds 16 s, and no faster tests: the docs tests aren't bound by the
   dependencies' speed), Cranelift (not usable), a shared `CARGO_TARGET_DIR` (no change; it does
   save disk when several projects share dependencies), cargo-llvm-cov (no slower than plain
   tests here: 31.21 s against 30.85 s cold).
7. **The guided search's cost is its rebuild.** 6–9 s of a search's wall time is the build with
   coverage counters into `target/proptastic/fuzz`; it reuses that build next time. With sccache
   warm it was 8.0 s, with `debug = 0` 7.3 s, against 9.8 s.
