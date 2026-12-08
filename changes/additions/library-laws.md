- **`order_laws` and `equality_laws` check a comparison's laws, and equality's and hashing's.**
  `order_laws(versions(), Version::cmp).check()` draws three values and fails naming the law an
  order breaks: `reflexive`, `antisymmetric` or `transitive`, which since Rust 1.81 can make
  `sort` panic. An order that says `Equal` where `==` doesn't, or the reverse, only warns.
  `equality_laws(any::<Order>()).check()` checks `reflexive`, `symmetric`, `transitive` and
  `hash`, that equal values hash the same, so a `HashMap` finds a key again.
  Each try draws `b` again from `a`'s choices, near `a`, or on its own, and `c` from `b` the same
  way: near is a string with one letter's case swapped, a double or float the next one along or a
  power of two away, or else one of the value's choices moved.
