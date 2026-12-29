- **A property spends less time on what it never shows.** The choices each try drew were written out
  as text, though only a saved failure needs them, and `.in_every_state(…)` wrote out each run's
  steps as well. Both now wait until something reads them. A model of 2,701 states that took 17.2 s
  in a debug build takes 12.9 s, and 2.6 s in place of 3.7 s in a release build.
