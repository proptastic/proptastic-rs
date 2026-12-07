- **The Rust library draws instants, and signed lengths behind `jiff`.**
  `instants::<SystemTime>()` and `any::<SystemTime>()` draw std's instants with no feature, and
  `instants::<jiff::Timestamp>()` jiff's: a date and a time on it in UTC, as `date_times()` draws
  them, with the calendar's edges, in 1900 to 2100 unless bounded, shrinking toward
  `2001-01-01T00:00:00Z`, and `.every(step)` keeps them on a grid from midnight UTC. A
  `SystemTime` is shown in UTC and pinned as `SystemTime::UNIX_EPOCH +
  Duration::from_secs(978307200)`, a `Timestamp` as its text parsed. `durations::<SignedDuration>()`
  draws jiff's signed lengths either way, as the Java edition's `durations()` does, with the
  domains catalogue's shares, pinned as `SignedDuration::from_secs(-5)`; `.every` takes one as a
  step too.
