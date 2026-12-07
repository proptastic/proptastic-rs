- **The Rust library draws times, date-times and offsets, behind the `jiff` feature.**
  `times::<jiff::civil::Time>()`, `date_times::<jiff::civil::DateTime>()` and
  `offsets::<jiff::tz::Offset>()`, and each by type, `any::<Time>()`, draw on proptastic's own
  calendar, so the same choices draw the same value as the Java edition. A time is its second of
  the day, then one try in 8 a fraction, shrinking toward midnight; a date-time is a date as
  `dates()` draws it, with its edges, then a time on it, shrinking toward `2001-01-01T00:00`, a
  bound holding the time only on its own date; an offset is whole minutes from -18:00 to +18:00,
  about one try in five an edge such as +05:45 or -09:30, shrinking toward UTC. `.every(step)`
  keeps times and date-times on a grid of whole steps from midnight, taking a `Duration`, and
  refuses a step that doesn't divide a day. Each is pinned as source that compiles:
  `Time::constant(9, 30, 0, 0)`, `DateTime::constant(2001, 1, 1, 9, 30, 0, 0)`,
  `Offset::constant(5)` or `Offset::from_seconds(19800).unwrap()`.
