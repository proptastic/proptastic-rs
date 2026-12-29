- **A passing property takes a fraction of the time.** In a debug build, as `cargo test` makes, 100
  tries of a list of integers take 1.3 ms in place of 15.9, a filtered integer 0.8 ms in place of 22
  and a string 1.7 ms in place of 9.9. A pass counted its draws' values one by one to see whether
  `.exhaustively()` could check them all; now the first few say when there are too many. A test
  binary's other properties no longer slow each one down, either: 300 of one try each take 0.2 s in
  place of 1.5 s. The same seed draws the same values.
