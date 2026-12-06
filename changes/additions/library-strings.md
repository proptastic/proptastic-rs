- **The Rust library draws strings.** `strings()` draws `String`s, sized by `.of_length(…)` in
  characters, as `chars().count()` counts them, with `.non_empty()` and `.average_length(n)`;
  `.from("ACGT")` or `.from([alphabets::LETTERS, alphabets::DIGITS])` draws an alphabet's
  characters evenly, the first the simplest, with eight alphabets named; `.non_blank()` and
  `.single_line()` are built so, never filtered. Each character is one choice in the order the
  Java edition draws, `a` first, leaning at random to the characters where text handling breaks.
  A failure shrinks to everyday characters first: `len() > 5` to `"aaaaaa"`, never `"aa😀"`.
  Values, pin lines and events escape what a reader can't see, `\u{202e}`, by Unicode 16.0.0's
  table, whatever the toolchain.
