- **`proptastic run` answers a tool or an agent in mutastic's shapes.** `--format=jsonl` writes
  `run-started`, each property's event, then `run-finished` with the counts, what didn't run, the
  warnings and each setting the build beat. `--format=agent` (or `PROPTASTIC_AGENT=1`) writes the
  verdict first, `note:` lines, then each failure fenced as data with what to run and
  `or propose:`.
