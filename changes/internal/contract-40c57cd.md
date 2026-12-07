- **The contract is pinned at proptastic 40c57cd.** It marks E3 (the rerun line keeps the run's
  settings), R44 (pins read the bundled tz database) and R52 (no `ambient` in Rust) implemented,
  and registers R53, Rust's substitutes for Java's lone surrogates, pending until this edition's
  invalid UTF-8 in `bytes()` and unpaired surrogates in a `Vec<u16>`, which hold it here.
