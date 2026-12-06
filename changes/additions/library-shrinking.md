- **The Rust library shrinks a failure.** A failing input is replayed once, then shrunk as the
  Java edition shrinks it, pass for pass, to the smallest input that fails the same way: a list to
  its fewest and smallest elements, a number to the boundary, both parts of a tuple, through
  `.filter` and `.flat_map`, and an edge of `.edges([…])` among the edges, then to any smaller
  value. The saved counterexample is the shrunk input, and the event counts the steps.
  `PROPTASTIC_SHRINK=false` turns it off. An input that passes when it runs again isn't shrunk:
  the failure says it passed when it ran again, with a `! flaky:` line. `PROPTASTIC_TRIES=0` runs
  the pinned examples, the saved counterexample and the corpus, and draws nothing at random. A
  property that gives up names what rejected its tries: `assume`, `a filter`, `sets(…)` or
  `maps(…)`. `.edges([…])` now needs values that are `PartialEq`.
