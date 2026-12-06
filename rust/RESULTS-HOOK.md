# mutastic-rs hook for proptastic: results

A demo on mutastic-rs's local branch `demo/proptastic-hook`, made off `origin/main` at `9eba6df`. It isn't pushed and has no upstream. The sample is in `rust/sample/`: java/sample's list library and bank, checked only by three proptastic properties.

## What was built

- **mutastic-rs, `crates/mutastic/src/properties.rs`** (and one line in `testrun.rs`):
  - **Detection:** `Framework::Proptastic`, found from the `proptastic` crate in the package's dependencies, as proptest is. `run-started` says `{"frameworks":["proptastic"],"seed":"0x0","seeded":["proptastic"]}`.
  - **The seed, on every test process (the baseline, coverage and every mutant):** `PROPTASTIC_SEED` is the person's own, inherited as it is. Without one, it's the run's seed (proptest's, `PROPTEST_RNG_SEED` or `0`) written in hex, so `0x0`.
    - A seed proptastic can't read makes proptastic itself unseeded. Then proptastic's own error fails the baseline, and mutastic says the tests fail without a mutant.
  - **Every run:** `PROPTASTIC_EVENTS=0`, so nothing is written under `target/proptastic/`. `PROPTASTIC_COLOR=never` too, so the counterexample line reads as plain text.
  - **Mutant runs:** `PROPTASTIC_SHRINK=0`, beside proptest's `PROPTEST_MAX_SHRINK_ITERS=0`.
  - **Named runs** (`--only`, `verify`, `explain`) shrink once. mutastic's existing re-run drops the mutant-run settings. `unshrunk()` now also spots proptastic's `  counterexample:` line, but only under a `… failed after N tries (seed 0x…)` header. A pinned example or a flaky failure never shrinks, so neither is re-run.
  - **The parser:** `failing_input` reads `  shrunk counterexample: …` or `  counterexample: …`.
    - The line counts only when the line before it is proptastic's header for that same test (its last `::` part). A user's own message can say `counterexample:` too.
    - In the stacked form the key has nothing after it. The 4-space-indented lines below it are joined by the same `one_line` that proptest's `{:#?}` uses, then cut at 300 characters.
  - **Unit tests:** four new ones cover detection, the single-line form (shrunk and unshrunk), the stacked form (a struct, two draws, and a wide list cut at 300), and the guard (a user's own line, another test's report, a pinned example). The 295 lib tests and `tests/properties.rs` pass, and clippy `-D warnings` and fmt are clean.
- **proptastic (Rust), `proptastic/src/property.rs`:** it had no switch for event files. `PROPTASTIC_EVENTS=0` (also `false`/`off`/`no`) now skips the write and drops the `saved` fact. This is the Rust form of Java's `proptastic.events=false`. One unit test covers it, and there are now 76 in all.

## What was proved

**The seed is pinned.** I ran the whole package twice, from a cold `target/mutastic` and then warm. The two runs agree on all 31 mutants: status, catching test and caught input. With `PROPTASTIC_SEED=0x1`, the inputs are different and the score is the same.

**Early stop: a full run's input is the first that failed, unshrunk.** Excerpts from `mutant-finished`:

```text
m41d6352b Killed lists::reverses_twice           xs = [1303137011]
m633811b4 Killed bank::transfers_conserve_money  a = 529, b = 816, amount = 137
m0762c175 Killed lists::sorts_as_std_does        xs = [-1475577793, 89898502, … 23 values]
```

The last one comes from the stacked form, which the parser reads in a real run. A 23-value list is wider than 100 columns. This is the raw output of that mutant's test with the settings mutastic passes (no `saved` line, because events are off):

```text
sorts_as_std_does failed after 1 try (seed 0x0)
  counterexample:
    xs = [
             -1475577793,
             …
         ]
  pin it:
    .example(vec![-1475577793, 89898502, …])
  failed at:
    sample/src/lists.rs:24:312
  rerun:
    PROPTASTIC_SEED=0x0 cargo test --test lists sorts_as_std_does
```

**A named run shrinks once, and the card shows the shrunk input:**

```text
$ mutastic verify m0762c175 m633811b4
mutastic: m0762c175 is caught by lists::sorts_as_std_does with `xs = [0, 0]`, through a panic: index out of bounds: the len is 1 but the index is 2
mutastic: m633811b4 is caught by bank::transfers_conserve_money with `a = 1, b = 0, amount = 1`

$ mutastic explain m0762c175
 [✓ CAUGHT] caught by lists::sorts_as_std_does with `xs = [0, 0]`
    ┌─ sample/src/lists.rs:24
 24 │         while at > 0 && out[at - 1] > x {
    │                                ^ - changed to +

$ mutastic run --only=m41d6352b
 [CAUGHT] m41d6352b is caught by lists::reverses_twice with `xs = []`
```

**Score: 67.7%, with 21 caught and 10 missed of 31.** Java scores 66.7% on the same code (20 caught, 10 missed, 32 mutants). The mutants differ by edition, so the counts don't match exactly. The misses are the same kinds in both:

- `i + 1 < j` made `false` or `<=` in `reversed`: reversing twice is the identity either way.
- `>` made `>=` in `sorted`: equal values swap places, and nobody can see that.
- `amount <= 0` made `true`/`false`/`< 0`, `self.a < amount` made `<=`/`true`, and both `return` values in `transfer`: the conservation property never looks at the result or a refused amount.

**Event files:** after the runs, `target/proptastic/` holds only the folders that were already there (`derive`, `proptastic`, `showcase`). Nothing was written for `lists` or `bank`.

## Timings

M1, rustc 1.100, release build of the CLI:

| | Time |
|---|---|
| Full run, cold `target/mutastic` (setup and build 2.2 s) | 2.40 s wall, 2331 ms reported |
| Full run, warm | 0.25 s wall, 176 ms reported |
| Each mutant's tests | about 4 ms |
| `verify` with two mutants, each shrunk once | 1.58 s |
| `explain` with one mutant | 1.15 s |
| `run --only=` with one mutant | 1.12 s (setup 594 ms, build 435 ms) |

On this sample, shrinking costs nothing measurable. One mutant's test takes under 10 ms with shrinking on or off.

## Gaps

- **Mixed seeds in `run-started`.** `seed` is proptastic's `0x…` only when proptastic is the only seeded framework. With proptest beside it, `seed` is proptest's decimal one. If the person also set their own `PROPTASTIC_SEED`, `run-started` doesn't show it.
- **A red baseline's rerun line.** It adds `PROPTEST_RNG_SEED=0` for proptest only (`flaky::seeded`). A failing proptastic property prints its own `rerun:` with the seed, but mutastic's "To run each alone" commands don't add `PROPTASTIC_SEED=0x0` yet.
- **Not done, since this is a demo:** docs and the events schema (`frameworks` lists the Rust names), a fixture in `tests/properties.rs`, and the contract PR for the Java parser's stacked join. The parity contract wants that PR before this Rust one.
- **Detection is by direct dependency,** as for proptest. A crate that reaches proptastic only through a wrapper crate isn't detected.
- **The parser needs proptastic's header on the line just above the counterexample key.** It holds for every report the edition prints today, and in the agent fence. A future fact placed above the counterexample would break it.
- **Things in proptastic's output seen along the way:**
  - inside mutastic's schemata build, `failed at` points into the mutated line (`24:312`);
  - `rerun` leaves out `-p sample` for an integration test in a workspace (already in RESULTS.md's gaps);
  - neither affects the hook.
