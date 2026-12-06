- **A Rust property searches guided by coverage when `fuzz` arms it.** A test binary built with
  sanitizer coverage runs the armed property's examples, saved counterexample and corpus, then,
  in place of its random tries, changes the inputs that reached new branches, puts in the
  integers the code compared with, as written and byte-swapped, and keeps what it reached in
  `.proptastic/fuzz/` for the next search, at most `PROPTASTIC_FUZZ_KEEP` of them. A failure is
  shrunk and saved as any other, `failed after <n> tries of a search`; a search that finds nothing
  claims no pass. `PROPTASTIC_FUZZ` arms it, `PROPTASTIC_FUZZ_SEED` seeds it, `PROPTASTIC_BUDGET`
  and `PROPTASTIC_TRIES` end it, as does `STOP` on stdin, and it answers in the fuzz protocol's
  words on stdout. A binary built without coverage says `NOT-READY` and why, and runs its tries
  as a round.
