- **The Rust library leaves the files the CLI reads.** Each property records its line in
  `properties.json`, test processes taking turns under a lock as nextest runs them, and writes its
  last event, stamped with the run and when it started, in `target/proptastic` in the workspace's
  target directory, or `PROPTASTIC_DIR`. A failing input is saved with its id, replayed first next
  time and deleted once it passes; the corpus in `.proptastic/corpus/` runs before the random
  tries, `PROPTASTIC_CORPUS_RECORD` adds each failing input to it, `PROPTASTIC_CORPUS_REKEY`
  re-keys stale entries that still decode, and a mutant's run with `PROPTASTIC_CORPUS_MATRIX`
  records what each entry caught. `PROPTASTIC_EVENTS=false` writes no event or manifest line.
