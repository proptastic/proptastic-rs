- **proptastic-files reads the C# edition's files, and `Edition` is `#[non_exhaustive]`.** The
  manifest and events the C# edition writes name it `csharp`, which `Edition::Csharp` now reads. A
  `match` on `Edition` that lists every edition no longer compiles: give it a `_` arm. This breaks
  a 1.x API on purpose: an exhaustive `Edition` could never gain an edition without a major
  release, the family gains editions, and the enum is how the CLI reads them, not an API anyone
  else is known to match on. Marking it non-exhaustive now means the next edition is no break.
