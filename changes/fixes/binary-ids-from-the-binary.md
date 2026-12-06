- **A Rust property's binary id is its test binary's under cargo too.** It was worked out from the
  file `for_all(…)` was called in, so an integration test at a path of its own, as `time`'s
  `[[test]] name = "tests"` at `tests/integration/main.rs`, was `time::integration` where nextest
  says `time::tests`, and a module of `src/main.rs` in a package with a library of the same name,
  as `hexyl`'s, was taken for the library's; `run` then chose a target that held no such test, and
  those properties never ran again. The id now comes from the test binary's own name, matched with
  the package's targets, and the `mod` lines of a binary's root tell it from a library of its name,
  so cargo and nextest give a property one id. `.id(…)` names a property, never its binary. When
  the manifest names a test binary the build didn't make, `run` says so and names those it made,
  rather than that the property is gone or renamed.
