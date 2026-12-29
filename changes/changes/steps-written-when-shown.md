- **A stateful test writes its steps out only when it fails.** Each step was written as text, and as
  the source that pins it, as it was drawn, though a passing run shows neither. 200,000 random runs
  of a two-step model take 1.0 s in place of 2.3 s in a release build, and `.in_every_state(…)` on a
  model of 2,701 states 0.6 s in place of 2.0 s.
