- **`proptastic run` runs a Cargo workspace's properties.** The first run is `cargo test
  --no-fail-fast` on the members in scope, `--workspace` from the workspace's root or `-p` for a
  member's directory, and registers the properties from `target/proptastic/properties.json`. Later
  runs build the test binaries first, with `cargo test --no-run
  --message-format=json-render-diagnostics`, then run the properties chosen in one call: `-p
  <package>` and `--lib`, `--test <stem>`, `--bin`, `--example` or `--bench` as each one's binary
  is, and `-- --exact` with each test's path. `--only` takes a property's id, `bank::transfers
  a_transfer_keeps_the_total`, its test's path, the name its failure prints, or its function's
  name. The settings go as `PROPTASTIC_*` variables, `--replay` as `PROPTASTIC_TRIES=0`, and the
  answer, its exit and `--format=jsonl` and `agent` come from the events, as on Gradle and Maven. A
  build that fails is `host-failed`, with its last lines. `fuzz`, `explain`, `example` and `corpus`
  on a Rust project say they don't run on cargo yet, and that `run` does.
