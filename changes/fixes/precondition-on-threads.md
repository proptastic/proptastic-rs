- **A step on a thread whose precondition doesn't hold draws no arguments.** Where the steps draw
  as the run goes, as they do when one draws handles or `from_state(…)`, a first step's
  precondition was checked once it was picked, and one that didn't hold drew nothing, but a step
  on a thread or a task drew its arguments anyway: a `from_state(…)` domain that relied on the
  precondition, such as `1..=balance` behind `.when(|account| account.balance() > 0)`, could be
  asked on a state it refuses. A thread's step is now checked as it's drawn too, on the state it's
  drawn on, and when its precondition doesn't hold it draws no arguments and isn't placed on its
  thread, so no failure, pin or step number shows it (decisions 106 and 109); a step that is
  placed is checked again when it's taken, as before. *Draws change* for steps on threads or tasks
  that draw as the run goes and have a precondition: the same seed draws other steps and values.
  Steps that draw only from domains draw as before.
