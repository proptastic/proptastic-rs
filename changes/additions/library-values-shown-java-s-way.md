- **A Rust failure shows dates, times and lengths as the Java edition does.** A counterexample
  and every fact write jiff's values, and std's `Duration`, as Java's `java.time` types print
  them: a time `09:30`, `09:30:15` or `09:30:15.500`, its fraction in groups of three digits; a
  date-time `2001-01-01T09:30`; an offset `Z`, `+05:00` or `+05:30`, with its seconds where it has
  any, `+05:41:16`; an instant `2001-01-01T09:30:15.500Z`; a year before 0 `-0001`; a zoned value
  `2026-10-25T01:30Z[Europe/London]`, a fixed offset's with no zone in brackets; and a length
  `PT25H` or `PT-1.5S`. Only a pin line writes them as Rust source (decision 117). A fixed offset
  of zero still shows its zone as `[UTC]`, as jiff names it.
