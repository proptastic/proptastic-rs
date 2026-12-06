- **`proptastic run` runs a Cargo workspace's properties on nextest where it's installed.** When
  `cargo nextest` runs, from `cargo-nextest` in cargo's home or on the PATH, the first run is
  `cargo nextest run --no-fail-fast --no-tests=warn` on the members in scope, and later runs build
  the test binaries as on cargo, then run the properties chosen in one call with a filterset,
  `-E 'binary_id(bank::transfers) & test(=a_transfer_keeps_the_total)'` for each, joined by `|`.
  The settings, `--replay`, the exits and the answer are as on cargo, and the events and reports
  name the host `nextest`.
