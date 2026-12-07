- **A Rust property draws a `char` by its type: `any::<char>()`.** One Unicode scalar value, drawn
  as `strings()` draws each of its characters: one choice, its place in strings' order, so `a` is
  the simplest and a counterexample shrinks toward it, and at random an edge character one time in
  four. A struct's `char` field draws the same way under `#[derive(Arbitrary)]`.
