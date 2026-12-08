- **A target directory cargo didn't make gets proptastic's files again on cargo 1.100.** Cargo
  marks only a target directory it creates, so one made before it ran, such as a mounted volume,
  is found from where the test binary is. Cargo 1.100 builds a test under
  `<profile>/build/<package>/<hash>/out/`, with no `deps`, and the files went to `target/` in the
  package's directory, where the CLI doesn't look (#198).
