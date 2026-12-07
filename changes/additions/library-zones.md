- **The Rust library draws date-times in zones, and region zones behind the `zones` feature.**
  `date_times::<DateTime>().in_zones(offsets::<Offset>())` places each date-time in a fixed offset,
  a `jiff::ZonedDateTime`, the same on every machine. The `zones` feature adds the
  `proptastic::zones` module: `zones()` draws `jiff::tz::TimeZone`s from the contract's list, UTC
  first, so a failure shrinks to UTC, and `.in_zones(zones())` draws about one try in five as an
  edge of a zone's transitions, a second, an hour or a day either side of one, found from its rules
  as the run draws it, nearest 2001 first. A wall time a zone skips moves later by the gap; one it
  repeats takes the earlier offset, or the later as a choice, which the pin's RFC 9557 text keeps:
  `proptastic::zones::zoned("2026-10-25T01:30:00+00:00[Europe/London]")`, and a zone is pinned as
  `proptastic::zones::zone("Europe/London")`, both read through the copy the value was drawn from,
  so a pin replays the same value whatever the system's copy says. Every zone's rules come from
  jiff's bundled tz database, never the system's, and a failure in a region zone names its version
  in a `tzdb` fact and its counterexample file's `tzdb=` line; a counterexample saved under another
  version says so when it fails again. The same choices draw what the Java edition draws. `in_zones`
  is provisional.
