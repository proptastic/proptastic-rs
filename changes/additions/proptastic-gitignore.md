- **`.proptastic/` ignores a search's inputs for you.** The first time `proptastic` makes the
  project's `.proptastic/` folder, writing proposals or merging a corpus, it writes a `.gitignore`
  there listing `fuzz/`, the same file the Java library writes. A `.gitignore` already there is
  never touched (decision 97).
