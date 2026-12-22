- **The `.exhaustively()` hint counts ways, not values.** A random pass over few enough draws
  hinted `this draws 258 values: .exhaustively() checks them all` for `one_of` a byte or one of
  its ends, though a byte has 256 values: it counts the choice sequences `.exhaustively()` would
  run, and two can draw one value. It now says `this draws 258 ways`, `1 way` for one (decision
  196).
