- **The contract is pinned at proptastic b735e86, RC9.** It adds decisions 125 to 127, from the
  Rust corpus: the binary id, `example`'s layout, and how values are written. R30 now lists
  `FromState` and `Kept`, so the ledger's own names drop them, and R31, held by the test that
  pastes a foreign type's pin line, registers `Writes`. A value `.written_as(…)` draws is now
  followed by its type and its `Debug`, which a value of any type has.
