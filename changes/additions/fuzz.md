- **`proptastic fuzz` searches for longer, coverage-guided where it can.** It asks the build for
  the tests' JVM and class path, and starts proptastic's fuzz worker on them with the agent
  counting branches in `--cover`'s packages (the properties' test classes' packages by default);
  `--workers=N` runs N at once. A counterexample ends the search with the library's own report
  and `Next: proptastic example c…`, exit 1; a search that finds nothing says what it searched,
  `searched 10s · 388,375 tries · 5 of 41 branches in codec · nothing found`, never a pass. Where
  no worker can start, a test JDK below 24 say, it runs the build in rounds and its first line
  says why. A hung input exits 3 and names the file it was written to; the report gains `fuzz`.
