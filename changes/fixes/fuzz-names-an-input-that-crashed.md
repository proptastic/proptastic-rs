- **`fuzz` names the input that crashed a C# test process.** Where one ended the process, `fuzz` said
  that the test binary failed, with its last lines, and not on what. It now says which file the
  input is in too. Java's worker already had its crashes said.
