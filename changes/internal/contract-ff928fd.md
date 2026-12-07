- **The contract is pinned at proptastic ff928fd, RC15.** It marks E18, E30, E31 and R9, with
  `spec(("Reserve", "specs/Reserve.dot"), …)`, implemented by RL18 (#80), and R17 records
  `steps_of` refused under `.follows(spec(…))`. It brings decisions 134 to 141: `jiff` before
  `time` and never `chrono`, `zones` on `jiff`, portable choices, async checks on no runtime, and
  `.named`; R33 to R41, of which R35 (`any::<Vec<u8>>()` draws a list of `u8`s) is implemented,
  R33's refusal is held since #120, and the rest are pending; and E8 pending again, for the
  attribute's names and `.named` (RL33).
