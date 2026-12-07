- **A run with a target triple saves where the CLI reads.** cargo marks `target/<triple>` as a
  target directory too, so with `--target` or `build.target` a failure was saved in
  `target/<triple>/proptastic`, and `proptastic run` said the build failed and exited 3. The
  library now takes the outermost of nested marked directories, `target`.
