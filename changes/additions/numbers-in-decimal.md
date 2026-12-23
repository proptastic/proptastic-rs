- **`PROPTASTIC_NUMBERS=decimal` writes every number in decimal.** A failure names a number at its
  type's bound, `u64::MAX`, and writes one near a power of two in hex. To compare a failure with
  another tool's, or with numbers you've written down, ask for decimal: the counterexample reads
  `18446744073709551615` and the pin `18446744073709551615_u64`. The default is `named`, as before
  (decision 206).
