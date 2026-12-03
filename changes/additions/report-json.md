- **`proptastic run` writes proptastic's own report.** Beside the build's test report,
  `build/proptastic/report/report.json` (`target/` on Maven) holds the run and, for each
  property, its verdict, its event as the library wrote it, its saved counterexample and its
  corpus, with what changed since the last report: `proptastic.report/v1`. `--report=json:PATH`
  writes it elsewhere, `--report=none` writes none, and the summary's `Reports` fact says where.
