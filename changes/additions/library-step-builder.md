- **A Rust trait of steps gets typed steps and pins: `#[step_builder]`.** On `trait Banking`, it
  writes `BankingSteps`, whose `BankingSteps::steps(Bank::default).deposit(people(), amounts())`
  takes a domain for each of the method's arguments and calls it on the state, with `.when(…)`,
  `.invariant(…)`, `.show()` and steps by hand among them; and `banking_step`, whose functions pin
  each step, so a failure's pin line reads `.example([deposit("alice".to_string(), 1_i64)])`,
  noted `// use crate::bank::banking_step::*`, and a renamed step breaks its test and its pins when
  they compile; `BankingStep::deposit(…)` pins it too. Each method without a body that takes
  `&mut self` or `&self` is a step, drawn and shrunk as the same step by hand; a pin by name
  replays it too. A method that can't be a step, a generic one, one past six arguments or one that
  borrows an argument, is a compile error at its own tokens, saying why.
