- **A property that fails on its saved counterexample still writes its manifest line.** The
  library wrote the line only once the saved counterexample passed, so one that failed again left
  the last run's `tries` and seed in the manifest, which `run` then reported as a build override.
