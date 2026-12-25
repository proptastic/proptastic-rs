- **`fuzz` names an input that never returns.** A Rust check that looped for ever held its search until
  the time ran out, and without `--for` it never ended, with nothing said of the input. Now an input
  that runs for more than a second ends the search: it's written to `fuzz/hang-<hash>` in
  proptastic's directory, and `fuzz` says which property it was and goes on with the others, as on
  Java. A try that's waiting, and steps on threads, keep their own 10 seconds. The command line reads
  the same from a Swift or C# test process.
