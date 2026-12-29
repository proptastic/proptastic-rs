- **A long search of every state is about 14 times faster, and holds far less.** Past 100,000 runs,
  `.in_every_state(…)` has a run walk on to the next step not yet taken, in place of starting
  another: a shop of up to 100 gold, 80,601 states, takes 16 seconds and 106 MB, from 3 minutes 35
  seconds and 2.3 GB. It visits the same states, and a failure still takes the fewest steps
  (decision 225).
