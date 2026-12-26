- **Steps written as an enum get tries for each variant.** A stateful test makes 500 tries for each
  step it can take, but the values of `steps_of(…)` counted as one step however many variants there
  are, so such a test made 1,000 tries where the same steps by name made 500 each. Each case its
  domain picks between now counts: a derived enum's variants, `one_of`'s parts, the variants among
  `elements`. A test of three or more makes more tries, so takes longer and can find a failure it
  missed; `.tries(…)` still wins. An enum with an `Arbitrary` written by hand still counts as one.
