- **A stateful property makes 500 tries for each step it can take, and at least 1,000.** A bug in
  a stateful test needs a few steps in an order, and 100 tries seldom drew them: the guides' race
  of three orders comes up about once in 300 tries, and 100 tries found it from 84 of seeds 1 to
  300; at the 2,000 its four steps now make, from every one (decision 185). Steps of an enum,
  `steps_of(…)`, are one step, so they make 1,000. A property that says `.tries(n)`,
  `PROPTASTIC_TRIES` and the `pr` profile win as before, the `nightly` profile makes ten times the
  new default, steps on threads or tasks keep 100, and a property of values keeps 100. What a seed
  draws is unchanged: a stateful property's first 100 tries are the ones it drew before, so every
  printed rerun line still reproduces its failure; the tries after them are new, and a property
  that calls `target()` begins its targeted tries later, a quarter of the way into its new count. A
  `.follows(spec(…))` pass now says it followed the spec on its new count of runs.
