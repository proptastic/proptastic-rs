- **`example` pins two counterexamples in one file without a run between.** A pin moves every
  property below it down a line, and `example` looked for the next one on the line its last run
  recorded, so it refused with "that line has no forAll( now". It now allows for the lines its own
  pins added, and `--accept` and `--prune` do the same for a proposal. Code moved by hand is still
  refused.
