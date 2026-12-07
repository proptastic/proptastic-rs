- **The Rust library draws spreadsheet serial dates, behind the `serials` feature.**
  `dates::<Date>().in_serials(Serial::Excel1900)` and `date_times::<DateTime>().in_serials(…)`
  draw each value's serial in Excel 1900, Excel 1904 or OLE Automation as an `f64`, so
  `.excluding`, `.every`, the calendar's edges and the anchor all carry over, and a counterexample
  shrinks with its date, to 36,892.0 in Excel 1900 and OLE Automation and 35,430.0 in Excel 1904.
  About as often as one calendar class, it draws a serial no real date gives, or one where the
  systems meet, Excel 1900's fictitious 60 first, and for date-times the fractions 0, 0.5, a
  millisecond and under half a millisecond before 1. Each serial is the contract's
  `calendar.serials.golden`'s, and draws what the Java edition draws from the same choices. The
  feature has no dependency; the dates come from a date type's feature, such as `jiff`.
