- **The library is held to proptastic's contract, as the Java edition is.** Its contract test
  checks every word Rust has is a public name in snake case and every public name is the
  contract's or registered, holds each binding and difference the contract marks implemented,
  runs the conformance scenarios and compares their reports, and sends the golden ids, corpus
  names and file names through the library's own store. `just contract` prints what the contract
  still marks pending for Rust that the library already holds.
