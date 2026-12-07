- **`#[step_builder]` builds in a crate that denies clippy's pedantic and nursery lints.** The
  enum it writes beside the trait for the pins, `BankingStep`, has no variants, and clippy's
  `empty_enums` (and `exhaustive_enums`, for a public trait) refused it under `-D warnings`. It now
  allows those groups on that enum alone.
