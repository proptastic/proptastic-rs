- **`check_eq`, `check_ord` and `check_ord_by` check equality's laws and an order's.** They end a
  `for_all` chain, as `.check(…)` does, and draw three values, `a`, `b` and `c`, from its domain
  under its settings. `for_all(versions()).check_ord_by(Version::cmp)` fails naming the law an
  order breaks: `reflexive`, `antisymmetric` or `transitive`, which since Rust 1.81 can make
  `sort` panic; `.check_ord()` checks the type's own `Ord`. An order that says `Equal` where `==`
  doesn't, or the reverse, only warns. `for_all(any::<Order>()).check_eq()` checks `reflexive`,
  `symmetric`, `transitive` and `hash`, that equal values hash the same, so a `HashMap` finds a
  key again. Each try draws `b` again from `a`'s choices, near `a`, or on its own, and `c` from
  `b` the same way: near is a string with one letter's case swapped, a double or float the next
  one along or a power of two away, or else one of the value's choices moved. A failure is pinned
  as `.laws_example(a, b, c)`, which only these checks take.
