- **Ctrl-C stops `fuzz` and `run` cleanly, and colour follows decision 22.** The first Ctrl-C
  tells `fuzz`'s workers to stop, and it says what it searched and exits 130, the corpus kept;
  `run` waits for the build to stop and exits 130 with the command to run again. A second ends
  either at once. `fuzz` shows its progress in the terminal's tab where the terminal draws it, or
  as `PROPTASTIC_TERM_PROGRESS` says. Colour is never on with `NO_COLOR`, a `dumb` terminal, an
  agent reading or a mutant's run, `FORCE_COLOR=0` doesn't force it, and a `PROPTASTIC_COLOR` that
  isn't `auto`, `always` or `never` is refused.
