- **`proptastic fuzz` searches a Cargo workspace's properties coverage-guided.** cargo builds the
  test targets that hold them with sanitizer coverage on stable, `cargo test --no-run` in a target
  directory of its own, `target/proptastic/fuzz`, with proptastic as its `RUSTC_WORKSPACE_WRAPPER`
  instrumenting the workspace's own crates, but never proptastic's; a binary built beside the tests that doesn't depend on
  the library is handed the probes to link. Each property is then searched in a process of its
  own, armed through its environment, `--workers` at once, and the line counts branches reached
  over branches loaded in the workspace's crates: `searched 1.6s · 40,904 tries · 89 of 4,902
  branches in magic · found cda19b609`, however soon it finds. What it finds is saved and shrunk
  as any counterexample, and what each search reached is kept in `.proptastic/fuzz/` for the next.
  Where the build with the counters fails, a `RUSTC_WORKSPACE_WRAPPER` of your own is set, or a
  binary says it has no counters, it runs rounds of the plain test binaries instead, and its first
  line says why.
