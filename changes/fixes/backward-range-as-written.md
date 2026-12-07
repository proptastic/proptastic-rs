- **A range with no values is refused as it was written.** `for_all(10..=1_i32)` said
  `integers::<i32>().at_least(10).at_most(1)` has no values and offered the fluent form with its
  bounds swapped, words the test never used; `of_size(5..5)` said 5 is above 4. A range now names
  itself, `10..=1`, and offers the range that holds values: `1..=10` for a backward one, `1..10`
  for `10..1`, `5..=5` for `5..5` and `..=0` for `..0_u8`, as a domain, a step's argument, a size
  or a length.
