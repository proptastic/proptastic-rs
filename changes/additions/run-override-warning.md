- **`proptastic run` says when the build beats an option.** A build file's own
  `proptastic.tries`, seed or profile wins over `--tries`, `--seed`, `--profile` or `--replay`; the
  run compares what each property ran with and says so: `! the build sets proptastic.tries=1000,
  which wins over --tries=50`. A chain's `.seed(…)` is named the same way. Counts have their
  thousands separated, `1,000 tries`.
