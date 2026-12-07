- **`proptastic fuzz` searches a Cargo workspace's properties coverage-guided.** cargo builds the
  test targets that hold them with sanitizer coverage on stable, `cargo test --no-run` in a target
  directory of its own, `target/proptastic/fuzz`, with proptastic as its `RUSTC_WORKSPACE_WRAPPER`
  instrumenting the workspace's own crates, but never proptastic's; a binary built beside the tests
  that doesn't depend on the library is handed the probes to link. Each property is then searched in
  a process of its own, armed through its environment, `--workers` at once, and the line counts
  branches reached over branches loaded in the workspace's crates, never proptastic's own: its
  engine, compiled into your test crate as it's generic, and std's code compiled for its types are
  told apart by the test binary's symbols, `searched 31s · 191,323 tries · 95 of 629 branches in
  magic · found cda19b609`, however soon it finds. Where a binary's symbols can't be read, as on
  Windows, the count is every probe's, and says so: `branches in magic's test binary`. What it finds
  is saved and shrunk as any counterexample, and what each search reached is kept in
  `.proptastic/fuzz/` for the next. Where the build with the counters fails, a
  `RUSTC_WORKSPACE_WRAPPER` of your own is set, or a binary says it has no counters, it runs rounds
  of the plain test binaries instead, and its first line says why.
