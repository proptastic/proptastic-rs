- **The contract is pinned at proptastic 89a47c1.** It brings decision 119, Rust's runtime
  bindings: a lock poisoned as std's is (D5), and switch points from `proptastic::sync` by
  `cfg(proptastic)`, which the library now has, with R18 to R23, E30 and E31.
