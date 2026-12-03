- **The CLI finds each property's files by the library's one naming rule.** A counterexample's
  file, an event's and a corpus's folder are named from the property's id, made safe on every
  system, then `-` and a hash of the id exactly, as the library names them now:
  `events/bank.BankAccountTest_aTransferWithAFeeKeepsTheTotal__-64373114.json`. The CLI looked for
  the old names, so `explain`, `example` and `corpus` missed what the library saved, and two tests
  whose names differ only in case or punctuation could share a file.
