- **`just bench` times a property's run.** It runs the scenarios every edition of proptastic times by
  the same names, each in a process of its own, and prints its first check and the median of those
  after it. `just bench list` picks some, `--release` builds optimised and `--slow` adds those that
  take minutes.
