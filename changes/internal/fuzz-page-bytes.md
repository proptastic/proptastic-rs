- **The fuzz page's header reader draws `bytes()`.** Its search drew a list of ints, so its
  counterexample read `[202, 254, 186, 190, 0, 0]`; recaptured from a real search of a reader
  that draws `bytes()`, it reads `HexFormat.of().parseHex("cafebabe0000")`, as proptastic
  shows a byte string now (its decision 93).
