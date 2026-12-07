- **A Rust step can use what an earlier step made, and draw from the state: `handles` and
  `from_state`.** `let accounts = handles::<AccountId>("account")` names them; a step keeps one with
  `accounts.keep(bank.open())`, and is done with one with `accounts.drop(&account)`; in a step's
  arguments, `.step("deposit", (accounts, amounts()), …)` draws one the run kept and hasn't dropped,
  and a step with none live is skipped. `from_state(|purse: &Purse| …)` draws from the domain the
  state gives as the run reaches the step, after its precondition. A failure shows `let account1 =
  open()` then `deposit(account1, 1)`, and pins `proptastic::handle("account", 1)`, which replays on
  its own run's values; shrinking keeps every run it tries valid. In `#[step_builder]`,
  `#[handle("account")]` on a method keeps what it returns, and on an argument draws it, and the
  trait gets `account(1)`: its pins read as the steps do, `.example([open(), deposit(account(1),
  1_i64)])`, noted with the `use` they need. On threads, the first steps keep handles that the
  threads' steps draw.
