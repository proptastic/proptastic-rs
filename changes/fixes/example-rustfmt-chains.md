- **`example` pins into Rust chains as rustfmt writes them.** rustfmt keeps a short chain on one
  line, `for_all(…).check(|x| {`, and `example` refused every such chain. It now breaks the chain
  before the call the pin goes in front of, each call on a line of its own four spaces in from the
  statement, as rustfmt breaks a chain. The pin is laid out as rustfmt lays it, within 100 columns,
  so `cargo fmt` leaves it be, and `--remove` finds it by its `.via("proptastic: ID")` wherever
  `cargo fmt` has moved it, comparing tokens, not layout. A pin of steps writes proptastic's own
  functions by their path, `proptastic::step(…)`, `proptastic::thread([…])`,
  `proptastic::first([…])` and `proptastic::handle(…)`, so it compiles in a test that has no `use`
  for them.
