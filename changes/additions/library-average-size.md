- **A Rust collection takes an average size, and a run says how big its values came out.**
  `lists`, `sets`, `maps` and `bytes()` take `.average_size(n)`, about `n` elements on average
  within their bounds, as `strings()` takes `.average_length(n)`. A run's statistics now have a
  `sizes` table under the `classify` table: the 50th, 90th and 99th percentiles of each sized
  draw's sizes, and of the sized values inside it, `strings in value 1`, over the tries that ran.
  It prints on a failure with labels, on a coverage failure, and on a pass with
  `PROPTASTIC_STATISTICS=on`, and the events record it under `sizes`.
