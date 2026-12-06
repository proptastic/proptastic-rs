- **A Rust property checks every value, climbs toward a score and says which values mattered.**
  `.exhaustively()` on the chain runs every value of a small domain once, simplest first, in place
  of random tries, and a pass says `passed every value, all <n>`; draws with more than 100,000
  values are refused, a `require` share over every value is judged exactly, and a random pass over
  draws with no more values than it tried says how to check them all. `target(score)`, or
  `target((score, "label"))` for one of several, inside a check makes the tries after the first
  quarter climb from each label's best-scoring try, from the Java edition's own stream, and a
  pass's event records each label's best score. After shrinking, each draw is drawn afresh
  `PROPTASTIC_REDRAWS` times, 20 unless said, and a failure names the draws that fail whatever
  their value: `fails for any: value 2`, recorded as the event's `failsForAny`.
