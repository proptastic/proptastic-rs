- **The fuzz page's header reader is proptastic's own.** Its captures came from a reader no one
  could read; recaptured from real searches of `codec.HeaderReader` in proptastic's test kit,
  the one its fuzzing page searches, the stand-in worker now says what that reader's worker
  said, line for line: the counterexample is found after 3,112 tries from its seed, the same
  count proptastic's own docs get from that seed.
