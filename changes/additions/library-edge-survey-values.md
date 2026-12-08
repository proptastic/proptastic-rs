- **Domains lean to the values the edge survey found breaking real code.** `strings()` draws
  letters whose case mapping changes their length or script (`ß`, `İ`, `ı`, the Kelvin sign), the
  characters regexes and templates read as syntax (`$`, `{`, `.`), digits other than ASCII's
  (`٣`, `１`, `²`), look-alikes (`Ａ`, Cyrillic `а`) and whole grapheme clusters (👨‍👩‍👧, 🇺🇸, 👍🏽,
  1️⃣), and leans a first character to a spreadsheet's formula triggers (`=`, `+`, `-`, `@`).
  `doubles()` and `floats()` draw the amounts of money binary can't hold (0.1, 1.15, 4.35),
  rounding ties and the values printing turns on; `times()` draws the times of day where 12- and
  24-hour clocks and rounding break; `bytes()` draws invalid UTF-8; whole numbers draw the widths
  where narrowing overflows (127/128, 2^31, 2^53 + 1); `decimals()` draws ties at every place;
  `zones()` gains America/Sao_Paulo, where some days had no midnight; dates lean to the GPS and NTP
  rollovers; and a `Vec<u16>` drawn by type leans to UTF-16 with a surrogate unpaired, for
  `String::from_utf16`. A seed draws other values than it did, and a counterexample saved from
  `times()` or `doubles()` before may replay as another value, as each gains a choice.
