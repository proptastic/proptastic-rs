- **`numerals()` draws text that looks like a number, for code that parses one.** Plainly a whole
  number, sometimes with a point and up to three digits, shrinking toward `"0"`; one try in 8 the
  text parsers disagree on: a sign or a point alone, `1.`, `.5`, `-0`, `00`, `1e5`, `0x1F`,
  `0X80000000`, `1L`, `NaN`, `Infinity`, ` 1 `, `1_000` and digits other than ASCII's.
