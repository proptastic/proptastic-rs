- **The Rust library draws exact decimals, behind the `rust_decimal` feature.** `decimals()` and
  `any::<Decimal>()` draw the `rust_decimal` crate's `Decimal`: its places after the point, up to
  `.places(n)`'s most, 10 unless said and refused past the 28 a `Decimal` holds (R33), then its
  unscaled value in one 64-bit choice, so a failure shrinks toward fewer places, then toward zero,
  or the bound nearest it. `.at_least`, `.at_most`, `.greater_than` and `.less_than` bound it;
  bounds that need an unscaled value past 64 bits are refused, naming the limit. About one try in
  five is an edge: zero at the most places, a tie ending in 5, the value's digits at the most
  places, or the value at one place more, `1.0` beside `1.00`. A failure pins it as
  `"1.50".parse::<Decimal>().unwrap()`, keeping its places. Each draws from its choices what the
  Java edition draws, and the shares of each kind are the domains catalogue's.
