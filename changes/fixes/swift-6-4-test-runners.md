- **`fuzz` searches coverage-guided on Linux with Swift 6.4.** Swift 6.4 builds a package with
  Swift Build, which makes a `<Target>-test-runner` for each test target instead of one
  `….xctest`, so fuzz found no test binary and ran host rounds. Each property now runs in its own
  test target's runner, or in the package's `….xctest` with Swift 6.3 and before.
