- **More failures shrink to the smallest, in fewer runs.** Numbers that only have to stay in order,
  such as a search tree's keys, drop to `1`, `2`, `3` in one step, where each went down a notch at a
  time. A number can also go down as a later one goes up, so a failure that needs `b = a + 1` ends at
  `a = 0`, not `a = -1`. A failure near a clock change ends at the same date from almost every
  seed. Such a failure's counterexample changes, and so does its id (decision 203).
