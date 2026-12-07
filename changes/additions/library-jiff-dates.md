- **The Rust library draws dates, behind the `jiff` feature.** `dates::<jiff::civil::Date>()` and
  `any::<Date>()` draw on proptastic's own calendar, so the same choices draw the same date as the
  Java edition: from 1900 to 2100 unless bounded, any bound a `Date` holds taken, and about one try
  in five a calendar edge, a leap day, a month end, the ISO week-year's seam or a quarter end.
  `.excluding(…)` takes jiff's `Weekday`s, a test's own dates as an array, a slice, a `Vec` or a
  set, or a closure, and `.on([Weekday::Monday])` keeps only the days of the week given: each is
  drawn by construction, so no try is discarded and no shrink lands on a day left out, and three
  more edges turn up, the days a business calendar turns on. A failure shrinks toward Monday 1
  January 2001, or the allowed day nearest it, and is pinned as `Date::constant(2000, 2, 29)`.
  `IntoExcluding` takes a rule as well as values, so a closure or days of the week work wherever a
  domain rejects the values it leaves out, as `any::<Date>().excluding(…)` does.
