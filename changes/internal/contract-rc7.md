- **The contract is pinned at proptastic 9e8199b, RC7.** The events and report schemas' `host`
  takes `cargo` and `nextest`, so the CLI's tests now hold each event a Rust run writes with
  `--format=jsonl` or `--format=agent` to the events schema. E19's nextest form is
  `binary_id(…) & test(=…)`, and R29 registers how a `.written_as(…)` value is followed into the
  pin line, by its type and its shown text. Rust's E6, E15, E19, R12, R15, R26, R27 and R29 are
  now implemented, and the library's ledger names the tests that hold E19, R15, R26 and R29.
