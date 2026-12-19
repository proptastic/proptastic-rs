- **Each word is held to an example.** The contract test fails on a word of the contract's that
  has no example under `# Examples` in the doc comment of a public declaration spelling it, in a
  block rustdoc runs, and the doctests deny warnings but dead code (D9).
