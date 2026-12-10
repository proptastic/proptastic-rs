- **`.non_canonical()` draws base64 cut off part way through a group.** It set a pad bit or got the
  padding wrong, but never left one character over, as `A`, `A=` and `AAAAA` do, so a decoder that
  dropped that character passed. Now it draws that too, and such a failure shrinks to `A`. *Draws
  change* for `.non_canonical()` base64: the same seed draws other texts. Counterexamples already
  saved replay the same text.
