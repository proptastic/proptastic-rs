- **`proptastic fuzz` searches a Cargo workspace's properties in rounds of its test binaries.**
  cargo builds them once, `cargo test --no-run`, and each round runs each property chosen in a
  process of its own, `<binary> <path> --exact` in its package's directory, with a fresh seed, its
  share of the round as `PROPTASTIC_BUDGET`, and its corpus first and recorded. It runs where the
  coverage-guided search can't, and the first line says why, `fuzz: rounds of the test binaries, not
  coverage-guided: the build with coverage counters failed: …`, and the answer is the same as on
  Gradle and Maven: a counterexample's card and `Next: proptastic example c…`, exit 1, or what it
  searched and `nothing found`, never a pass. A test binary still running 10s past its share, or as
  long again as its share, is stopped and said; Ctrl-C stops the one running and the search, exit
  130.
