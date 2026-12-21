- **A failure leaves out what didn't matter, and says how its draws relate.** A shrunk
  counterexample is small, but small isn't relevant: `Trade { symbol: "", side: Side::Buy,
  quantity: 2, price_in_cents: 0x4000_0000 }` doesn't say the symbol and side played no part. The
  explain phase now draws each field of a struct or tuple and each element of a list afresh, as it
  draws each value, and leaves out those the failure holds for any of: `Trade { quantity: 2,
  price_in_cents: 0x4000_0000, .. }`, `[_, _, 0]` (decision 192). A named draw that follows an
  earlier one of its type, equal, one more, one less or negated, is said by it where the failure
  holds whatever the earlier one is: `a = 0, b = a + 1` (decision 193). Shrinking brings two draws
  drawn alike together where that still fails and is smaller, so `a = i32::MAX, b = i32::MIN`
  shrinks on to `a = 0, b = 1`. The pin line keeps every value, and `PROPTASTIC_REDRAWS=0` turns
  both checks off.
