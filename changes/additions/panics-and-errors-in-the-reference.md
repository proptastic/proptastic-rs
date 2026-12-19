- **The API reference says when a function panics, and what its errors mean.** Each public
  function of `proptastic` and `proptastic-files` that can panic has a `# Panics` section, and each
  that returns a `Result` an `# Errors` section, as docs.rs readers look for them: a bound that
  leaves nothing to draw, an id that isn't one, a lock a panicking thread poisoned, a file that
  can't be read. Clippy's `missing_panics_doc` and `missing_errors_doc` hold every new one to it.
