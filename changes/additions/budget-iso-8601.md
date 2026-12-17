- **`PROPTASTIC_BUDGET` takes ISO-8601's durations, as Java's does.** `PT2S`, `PT1M30S`, `P1DT2H`
  and `PT0.5S` are budgets now, in any case, beside `500ms`, `2s`, `1m` and `1h`, so a budget set
  for a Java build works on a Rust one. A duration below zero is refused, as no budget can be.
