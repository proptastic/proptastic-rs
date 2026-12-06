- **The Rust library draws identifiers with a check digit.** `luhn_numbers()`, `ibans()`,
  `isins()` and `isbns()` draw each identifier's body, then the check it makes, so every value
  passes its check, as does every value a failure shrinks to: `"000000000000"`,
  `"NL54AAAA0000000000"` and `"9780000000002"`. `.mistyped()` on any of them changes one character
  to another of its kind, a digit for a digit and a letter for a letter, so its check catches it:
  the value a validator must refuse. Each draws the choices the Java edition draws.
