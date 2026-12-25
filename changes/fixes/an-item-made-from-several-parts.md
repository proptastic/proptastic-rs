- **A counterexample no longer says `_` for a value where part of it mattered.** A list of versions,
  each made from a major and a minor number by `domain_of`, could print `[_]` when only the minor
  didn't matter, though `["0.0"]` passes. It prints `["1.0"]` now (decision 217).
