- **The Rust library draws lengths of time.** `durations::<Duration>()` and `any::<Duration>()`
  draw std's `Duration`, with no feature: whole seconds most tries, a fraction of a second one try
  in 8, and about one try in five an edge, zero, a nanosecond, a second, 23 hours, a day or 25
  hours. Unbounded, a length is at most the dates' window, 73,414 days, and `.at_least`,
  `.at_most`, `.greater_than` and `.less_than` take any bound a `Duration` holds. A failure shrinks
  toward zero, or the bound nearest it, and from an edge on to the true minimum, pinned as
  `Duration::from_secs(7201)`. std's `Duration` is unsigned, so where the Java edition draws a
  length either way, Rust draws from zero up: the domains catalogue's shares for it are Java's for
  `durations().atLeast(Duration.ZERO)`, zero 9.2%, 23 hours, a day or 25 hours 10.1%, another under
  a minute 32.0% and any other 48.8%, not those of Java's signed `durations()`.
