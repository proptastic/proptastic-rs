- **`proptastic explain` and `proptastic corpus` read what a Cargo workspace's run left.** They
  read `target/proptastic` and each package's `.proptastic/corpus`, where cargo runs its tests, as
  they read Java's files. A property is named by its id, `bank::transfers
  a_transfer_keeps_the_total`, its test's path, the name its failure prints or its function's, and
  a command offered names it by its id when another property has that name too. `explain` shows
  the `for_all` line from its path in the workspace, and says what runs it, `the test binary
  bank::transfers, of package bank`; with no last run, it runs the property once by cargo or
  nextest, and says when it can't, for one named by its `.id(…)` alone. `--at` reads a path from
  where it's typed, so `src/lib.rs:18` in a package is that package's file, and says `for_all`
  when no property is on the line, on `run` too. `corpus --prune` re-keys the stale entries by
  running their properties with `PROPTASTIC_CORPUS_REKEY=true`, among every test when one is
  named by its `.id(…)` alone. A member's directory reads its own properties alone.
