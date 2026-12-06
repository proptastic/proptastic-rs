- **`lean(…)` is tested against a real Lean.** `tests/lean.rs` builds a Lake project of its own
  with `lake build` and follows the program Lake built, by its path and by its name where models
  go. CI's Lean job installs the Lean its `lean-toolchain` names, pinned by checksum, and sets
  `PROPTASTIC_TEST_LEAN=required`, so there the tests never skip; elsewhere they skip without
  `lake`.
