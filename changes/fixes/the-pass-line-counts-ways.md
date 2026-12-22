- **A pass of every value counts ways, as the hint does.** `.exhaustively()` printed
  `passed every value, all 258` for `one_of` a byte or one of its ends, though a byte has 256
  values: it counts the choice sequences it ran, and two can draw one value. It now says
  `passed all 258 ways it draws`, `the 1 way it draws` for one (decision 198).
