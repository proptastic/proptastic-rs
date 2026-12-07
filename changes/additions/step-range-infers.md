- **A step's range takes its number type from the step.** `.deposit(1..=100)` for
  `fn deposit(&mut self, cents: i64)`, and `.step("pay", 1..=100, |purse, cents: i64| …)`, draw
  `i64`s: the range needs no `_i64` suffix. Before, an unsuffixed range was an `i32` and didn't
  compile there. A range nothing types, as in `for_all(1..=100)` with an untyped check, is still an
  `i32`, as Rust's literals are.
