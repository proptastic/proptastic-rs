- **Two lists or records that depend on each other shrink the same in every edition.** From `[1]` and
  `[2]`, which must stay one apart, Java reached `[0]` and `[1]` where Rust and Swift stopped; for two
  records it could be the other way round. Each now tries both ways. Such a failure's counterexample
  can change, and so its id (decision 193).
