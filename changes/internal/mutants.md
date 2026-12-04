- **mutastic runs on proptastic-rs's own crates.** Each crate has a baseline of the mutants its
  tests miss today, in `crates/<crate>/.mutastic/baseline.yaml`. A pull request fails on a new
  miss on the lines it changed; main and every night run every mutant, with no new miss and each
  crate's score at or above its floor (`.github/workflows/mutants.yml`).
