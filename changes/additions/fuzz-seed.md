- **`proptastic fuzz --seed=0x…` searches the same way again.** Every search's seed comes from one
  seed, `--seed`'s or one drawn at random, which the first line and the summary now say; each
  worker draws its searches' seeds from a stream of its own, split from it as Java's edition splits
  it. With `--tries` and the same `--workers`, on the same build, from the same corpus and
  `.proptastic/fuzz/`, the same seed makes the same tries and finds the same counterexample. A
  find's `Next:` line says how to search the same way again, and the report's `fuzz` has `seed`.
