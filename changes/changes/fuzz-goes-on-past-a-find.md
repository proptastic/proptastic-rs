- **A night of fuzzing no longer ends at its first bug, and a bug it finds fails every run until
  it's fixed.** With `--for` or `--tries`, a find ends its own property's search and the others
  go on, sharing the time it left; the exit is still 1. Each find goes into the property's corpus,
  which every run replays, so a pull request with that corpus fails on it too;
  `PROPTASTIC_CORPUS_RECORD=false` keeps finds out. A property that already fails, on a pinned
  example, its saved counterexample or an input in its corpus, is said and not searched: with
  nothing new found, `fuzz` exits 3. `report.json` lists both, as `fuzz.found` and
  `fuzz.alreadyFailing`. With neither `--for` nor `--tries`, the first find still ends the search.
