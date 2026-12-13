- **A bound after `.excluding(…)` keeps what it left out.** A domain such as
  `integers::<i32>().excluding([0]).at_least(-5)` could draw 0, and shrink to it: a bound written
  after `.excluding(…)` built the range again and dropped the values it left out, without a word.
  It now keeps them, one outside the range before as well, so it draws what
  `integers::<i32>().at_least(-5).excluding([0])` draws, and a bound that leaves no value is
  refused, naming the domain as written. *Draws change* for integers bounded after
  `.excluding(…)`: the same seed draws other values. Bounds written first draw as before.
