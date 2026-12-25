- **A C# pin of steps on threads goes after `.Threads(…)`.** An example of steps on threads is
  `Thread(…)`s, which only the chain after `.Threads(n)` takes, and the pin went in after the
  `ForAll(…)` line, before it, where it didn't compile. It now goes after `.Threads(…)`, as Rust's
  does, and a line that goes on past it, `.Threads(2).Tries(50).Check();`, is broken after it to
  take the pin.
