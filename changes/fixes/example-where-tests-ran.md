- **`example`, `explain` and `corpus` find what a `cargo llvm-cov` run saved.** cargo-llvm-cov
  builds and runs the tests in a target directory of its own, `target/llvm-cov-target`, so a
  failure it found was saved there, and `proptastic example` said nothing was waiting. They now
  read where the tests last ran: the workspace's target directory, as `CARGO_TARGET_DIR` or
  `build.target-dir` says, or a target directory of its own inside it, whichever was written
  last. `PROPTASTIC_DIR`, where it's set, still says where.
