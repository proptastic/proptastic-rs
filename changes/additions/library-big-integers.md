- **The Rust library draws integers of any size, behind the `num-bigint` feature.**
  `big_integers()` draws `num_bigint::BigInt`s, -2^127 to 2^127-1 unless bounded, so it draws the
  same values from the same choices as `integers::<i128>()` and the Java edition's
  `bigIntegers()`; `.at_least(…)`, `.at_most(…)`, `.greater_than(…)` and `.less_than(…)` take any
  integer, past `i128`'s ends too. A number takes one choice for each 64 bits of its range and
  shrinks toward 0, or the bound nearest it: a failure past 2^100 shrinks to exactly 2^100.
  `any::<BigInt>()` draws the same, and a counterexample's pin line is `BigInt::from(…)`.
