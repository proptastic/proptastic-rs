- **The Rust library runs a property.** `for_all(domain)` in a `#[test]`, then `.tries(n)`,
  `.seed(0x…)`, `.id("…")`, `.example(…)`, `.examples(…)` and `.via(…)`, and `.check(|x| …)`, whose
  closure returns `()` or a `Result`, so `?` works in it. Examples run first, uncounted; the random
  tries are drawn from a stream keyed on the seed and the test function's name, and `assume(…)`
  discards a try quietly. A failure panics with the assertion's message, then
  `<test> failed after N tries (seed 0x…)`. Every `PROPTASTIC_*` variable is read and checked as
  each property starts, a blank one counting as not set: `PROPTASTIC_SEED` (`0x` and hex only, a
  `.seed(…)` winning over it), `PROPTASTIC_TRIES` and `PROPTASTIC_PROFILE` set the tries. A
  doctest, or any test whose name the library can't see, names its property with `.id(…)`.
