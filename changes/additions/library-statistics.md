- **A Rust property counts what it tried, asks for shares and checks its draws.**
  `classify(condition, label)` counts each try under its labels, printed as a table under a
  failure, or on a pass with `PROPTASTIC_STATISTICS=on`, and recorded in the events.
  `require(percent, condition, label)` asks for a share of tries: the run draws more, up to 64
  times its tries, while it can't tell; fails, with no counterexample, once a label is surely too
  rare; and says when its coverage is incomplete, or fails on it with
  `PROPTASTIC_INCOMPLETE=fail`, sure to `PROPTASTIC_CERTAINTY`. Health checks over the first
  random draws fail a run that discards most of them (`filter`) or draws over 10,000 choices for
  more than 1 in 4 (`large`), and warn when drawing is slow; `.allow(name, reason)` says one is
  fine.
