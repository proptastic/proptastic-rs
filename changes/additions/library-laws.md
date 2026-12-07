- **`order_laws` and `equality_laws` check a comparison's laws, and equality's and hashing's.**
  `order_laws(versions(), Version::cmp).check()` draws three values, the second and third often
  drawn again from the one before's choices, so equal values come up, and fails naming the law an
  order breaks: `reflexive`, `antisymmetric` or `transitive`, which since Rust 1.81 can make `sort`
  panic. An order that says `Equal` where `==` doesn't, or the reverse, only warns.
  `equality_laws(any::<Order>()).check()` checks `reflexive`, `symmetric`, `transitive` and `hash`,
  that equal values hash the same, so a `HashMap` finds a key again.
