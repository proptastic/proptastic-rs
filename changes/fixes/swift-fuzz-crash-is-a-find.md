- **A crash in a Swift search is a find.** A guided search of a Swift package whose try trapped,
  as a division by zero does, ended its test binary with no answer, and `proptastic fuzz` said
  only that the binary failed, with no counterexample and nothing kept. fuzz now runs the binary
  once more for that test, unarmed, so the library replays the try its running file names in
  child processes, shrinks it and saves it, and reports it as the search's find, exit 1, with a
  line saying the signal that killed the binary, on which try, and what the runtime said.
