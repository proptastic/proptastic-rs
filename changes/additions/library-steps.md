- **A Rust stateful test takes steps on a state.** `steps(Bank::default)` with `.step("deposit",
  (people(), amounts()), |bank, (to, amount)| …)`, `.when(…)` for the step before it and
  `.invariant("money is conserved", …)`, or `steps_of(start, domain, take)` for an enum's values,
  runs with `for_all(steps).check()`: each try draws up to 50 steps and takes them on a new state,
  skipping a step whose precondition doesn't hold or that calls `assume`, and checks every invariant
  at the start and after each step. A failure leads with the broken invariant, or the step's own
  message and `step 3 failed: withdraw("alice", 1)` (`threw` for a returned `Err`), shows the steps
  taken, shrunk to the fewest and simplest, the state after the last with `.show()` for a `Debug`
  state, and pins them as `.example([proptastic::step("deposit", ("alice".to_string(), 1_i64)),
  …])`, each argument typed exactly, or as the enum's values.
