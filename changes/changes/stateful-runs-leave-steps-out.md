- **Stateful tests find bugs that need one step many times over.** Each try picked its steps from
  all of them, so a run of nothing but `put`, long enough to fill a buffer, hardly ever came up. Now
  a quarter of the runs leave some steps out, each kept or not as a coin falls. A buffer that breaks
  at its ninth item, seldom found before, is found from every seed tried; a bug that needs every
  step takes at most a third more tries. A stateful seed draws other runs than it did; saved
  failures, corpus entries and pins replay as before (decision 222).
