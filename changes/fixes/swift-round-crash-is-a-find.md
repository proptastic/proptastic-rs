- **A crash in a round of a Swift search is a find.** Where `proptastic fuzz` searches a Swift
  package by rounds of `swift test`, as on macOS, a try that trapped ended the round with no event,
  and fuzz said the build failed in a round, and no property did. fuzz now runs the crashed test
  once more, so the library replays the try in child processes, shrinks it and saves it, and
  reports it as the search's find, exit 1, with a line saying it crashed in a round.
