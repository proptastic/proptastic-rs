- **`run` runs an F# project.** It looked only for a `.slnx`, `.sln` or `.csproj` depending on
  `Proptastic`, so from an F# project's folder it walked up to a solution above it and ran what
  that held, and an F# project's own solution had "no project in it" that depended on proptastic.
  It now runs a `.fsproj` as a `.csproj`, the nearest first, and takes a reference to
  `Proptastic.FSharp`, its package or its project, as depending on proptastic. An F# test named
  with spaces, `splitting a bill keeps every cent`, which its id writes with a `_` for each, is
  selected by its own name, so its rerun line runs it.
