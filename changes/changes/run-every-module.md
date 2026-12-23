- **A failure in one module no longer hides the others.** Gradle and Maven stop at the first module
  that fails, so `proptastic run` left the properties after it unrun, and on a fresh machine unknown
  to `fuzz`. Where several modules or test tasks run, it now passes Gradle `--continue` and Maven
  `--fail-at-end`. Maven still leaves out a module that depends on the one that failed. Cargo and
  Swift already ran them all.
