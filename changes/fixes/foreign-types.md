- **A property over another crate's type compiles.** `check` and `.written_as(…)` asked every
  drawn type to be a `SourceForm`, which the orphan rule lets a test crate give only its own types,
  so a property over `semver::Version` or `time::Date` didn't compile, and only a newtype got
  through. Now the domain says how its values are written (decision 127): `.written_as(…)` asks
  nothing of the type, a list, set, map, option or tuple writes through its parts' domains, and
  `check` asks only that the input is `Debug`. A function that makes such a domain returns
  `impl Writes<Version>`. Properties over `SourceForm` values print as before.
