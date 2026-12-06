- **The Rust library draws numbers and collections.** `integers::<T>()` for every integer type
  from `i8` to `u128`, `isize` and `usize`, and `doubles::<f64>()` and `doubles::<f32>()`, NaN and
  the infinities among them unless `.finite()`; bounded by `.at_least(n)`, `.at_most(n)`,
  `.greater_than(n)` and `.less_than(n)`, or by a range, `1..=100`, wherever a domain goes.
  `booleans()`, `elements([…])`, `one_of((…))` with `weighted(n, …)`, and `.edges([…])` of your
  own; `lists`, `sets`, `maps` and `optionals`, as `Vec`, `HashSet`, `HashMap` and `Option`, sized
  by `.of_size(…)`, which takes `3`, `at_most(50)`, `(at_least(1), at_most(50))` or `1..=50`, and
  `.non_empty()`; `.map`, `.filter` and `.flat_map`; and your own, named, `domain(|source| …)`, or
  combined, `domain_of((a, b), |(x, y)| …)`. Each draws the choices the Java edition draws for the
  same value, so a counterexample's choices are one input in both.
