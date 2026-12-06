- **A property written after the first run runs on cargo and nextest.** Once the manifest existed,
  `run` ran only the properties it named, and looked for changed sources that call `forAll` in
  Java's directories alone, so a Rust property added later never ran, and cargo said only `1
  filtered out`. A changed `.rs` file that calls `for_all(` now has its test binary run whole
  beside the properties, and what it adds is registered.
