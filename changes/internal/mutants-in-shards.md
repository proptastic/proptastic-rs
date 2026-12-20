- **A pull request's mutants run in shares.** A crate with many mutants on a change's lines runs
  them in up to 6 jobs side by side, each held to the crate's baseline, and one `mutants` check
  passes when they all do, so a large change fits each job's 30 minutes. The jobs' caches no
  longer mix one crate's build with another's whose name starts with it. The Lean models' tests
  take turns on the models they build, as tests run in processes of their own raced each other.
