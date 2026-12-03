- **`proptastic run` registers a property added after the first run.** A bare run also runs,
  whole, each test class whose source calls `forAll` and changed since its module's manifest, so
  a new property there runs and is registered: `registered 2 new properties: …`. A property the
  manifest has and the build didn't run is said plainly, `didn't run`.
