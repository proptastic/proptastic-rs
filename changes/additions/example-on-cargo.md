- **`proptastic example` pins a counterexample in a Rust property's chain.** On a Cargo
  workspace, `example ID` puts the failure's pin line, `.example(0_i64).via("proptastic: ID")`, on
  a line of its own after `for_all(…)` or the chain's last `.example(…)`, in the file the manifest
  names. It refuses, with the line to paste, a `for_all(…)` across lines, a chain inside a macro,
  and one built outside the test function. It compiles the property's own test binary with `cargo
  test --no-run -p <package>` and its target, takes the line out again when that fails
  (`pin-not-compiling`), then runs the property alone to say whether the example still fails or
  passes. Listing, `--propose`, `--accept`, `--remove`, `--prune` and the `CI` refusal work as on
  Java.
