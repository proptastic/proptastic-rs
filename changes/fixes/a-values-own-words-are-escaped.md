- **A value's own `Debug` can't hide anything in a report.** A line feed or an invisible character
  in a `Debug` written by hand, such as U+202E, which reorders the text after it, was printed as it
  is, in a value and in a stateful test's state. It's now escaped, as a string's text already was.
