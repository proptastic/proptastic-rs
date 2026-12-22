- **Search or run some of your properties without listing them.** `--only='*RoundTrip*'` chooses
  every property with an id or a name the pattern matches, where `*` is any run of characters, and
  `--skip='*Slow*'` leaves properties out, whatever `--only` and `--at` choose. Both work on `run`,
  `fuzz` and `corpus`, on every edition. A property called exactly what you typed still wins, and a
  pattern that matches nothing, or a `--skip` that leaves nothing, is an error. Quote a pattern, as
  a shell reads `*` itself.
