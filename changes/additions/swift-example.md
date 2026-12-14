- **`example` pins a Swift counterexample in its chain.** The pin line goes after the chain's last
  `.example(…)`, else after its `forAll(…)` line, as in Java's; a chain `swift format` kept on one
  line is broken before its next call, the rest two spaces in. SwiftPM builds the tests first,
  `swift build --build-tests`, so a line that doesn't compile is taken out again.
