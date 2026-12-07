- **The Rust library leaves values out of any domain.** `.excluding([0])` takes the values as an
  array, a slice, a `Vec` or a set, through `IntoExcluding`, and tells them apart by `PartialEq`.
  `integers()` and `elements(…)` step over them by their index, so none is ever drawn and a shrink
  never lands on one, an end left out passing its edge to the next number in; any other domain
  rejects one as a filter does, and the discard health check counts it. A domain left with no value
  is refused when it's built. Each draws from its choices what the Java edition draws.
