- **A double prints as every edition prints it.** A failure wrote a finite `f64` or `f32` as Rust's
  `Debug` does, `1e-5`, `0.0001`, `10000000.0`, `5e-324`, where Java and the contract write
  `1.0E-5`, `1.0E-4`, `1.0E7` and `4.9E-324`, and rounded a tie up, `0.00024414063` for the `f32`
  2^-12, where Java takes the even digit, `2.4414062E-4`. The counterexample, `fails for any` and
  an event's `text` now write it as JDK 19's `Double.toString` does (decision 195); the pin line
  keeps Rust's literal, `1e-5_f64`. What a seed draws doesn't change, nor do counterexample ids,
  which come from the choices.
