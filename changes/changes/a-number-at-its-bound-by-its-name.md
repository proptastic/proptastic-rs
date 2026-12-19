- **A number at its type's bound reads as the bound's name.** A whole number at its type's largest
  or least value, or 99 or fewer from it, prints as Rust names it, `u64::MAX`, `i32::MIN + 2`,
  `usize::MAX`, on the counterexample line and the pin line alike, where it printed
  `18446744073709551615`. One within one of a power of two from 2^17 prints in hex, its digits in
  capitals and in fours: a `u64` of 2^32 − 1 is `0xFFFF_FFFF`, pinned as `0xFFFF_FFFF_u64`. A
  number of five digits or fewer prints as before, so an `i8`, a `u8`, an `i16` and a `u16` never
  change, and an event's `values` keep every number in decimal. The pin line still compiles to the
  value that failed. What a seed draws is unchanged (decision 188).
