- **A pull request's mutation jobs run one crate each, side by side.** One job ran every crate in
  turn within its 30 minutes, and #182's took 29. `armed.rs`'s fuzz searches are now bounded at 30
  seconds, so a mutant that keeps one from ending fails the test in half a minute.
