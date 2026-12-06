- **`example` pins a counterexample of steps on threads where it compiles.** The pin went straight
  after the `for_all(…)` line, but `.example([thread(…), …])` is a method of the property that
  `.threads(n)` makes, so the line never compiled and `example` took it out again. It now goes
  after the chain's `.threads(…)` line, or after its last `.example(…)` if that comes later.
