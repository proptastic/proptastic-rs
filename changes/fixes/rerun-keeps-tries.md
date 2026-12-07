- **A Rust failure's `rerun:` line keeps the tries it was found in.** A seed draws the same tries
  only under the same tries asked, so a failure at try 6,840 of `PROPTASTIC_TRIES=20000` never
  came back from a line that gave only the seed. The line, and a bad seed's suggested one, now
  keep `PROPTASTIC_TRIES`, `PROPTASTIC_PROFILE`, `PROPTASTIC_CERTAINTY` and
  `PROPTASTIC_INCOMPLETE` when the run was given them: as variables after the seed on cargo's
  line, and `--tries` and `--profile` after the seed on the CLI's and a build plugin's, with
  the other two as variables before the command (decision 142).
