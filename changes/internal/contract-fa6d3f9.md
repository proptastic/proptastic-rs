- **The contract is pinned at proptastic fa6d3f9, RC11.** Rust's E2, E21, R31 and R32 are now
  implemented: R31's `Writes` and R32's `lock_of` are held by their items, as R30's `FromState` and
  `Kept` are, and the library's ledger names the test that holds E21. R29 now says a written value
  is followed by its `Debug`, decision 131 quotes the budget's line as it's printed, and decision
  133, that a step's arguments match a spec's `last` by kind, comes with RL18 (proptastic-rs#80).
