- **`explain` says when a failure came from its saved counterexample.** A saved counterexample runs
  before any try, so one that failed again read "after 0 tries". It now reads "on its saved
  counterexample", as the failure itself does.
