- **`fuzz` searches a Swift package's properties, coverage-guided on Linux.** SwiftPM builds the
  tests with sanitizer coverage in `.build/proptastic-coverage`, and each property is searched in
  the package's test binary, inside `check`, as Rust's are; `--cover` names the modules whose
  branches count. Where the build fails or the system isn't Linux, `fuzz` says why and runs
  rounds of `swift test` instead.
