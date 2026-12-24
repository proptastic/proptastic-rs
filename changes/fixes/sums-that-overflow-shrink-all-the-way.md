- **Large numbers that overflow when added shrink to the smallest pair.** Two `u64`s whose sum goes
  past `u64::MAX`, or a list of `i64`s past `i64::MAX`, could stop at two huge numbers, as shrinking
  ran out of tries on small gains. It now ends at `1, u64::MAX`, whichever seed found it. Such a
  failure's counterexample changes, and so does its id (decision 212).
