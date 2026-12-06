- **`explain` no longer shows a renamed property's old pass.** The manifest keeps a property's line
  until it's deleted, so after a test was renamed at the same line, `explain` listed the old name
  as passing at the new one's place, from an event written before the rename. A property whose
  test is named nowhere in its file, while another at its line has run since, is now said not to
  have run, `didn't run: <new name> is at its line now`, as `run` says it.
