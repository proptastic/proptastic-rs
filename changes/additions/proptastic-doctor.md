- **`proptastic doctor` says what's wrong with how a project uses proptastic, and how to fix it.**
  It finds settings no property can read, proposals that don't read, a project with no properties,
  test files no run has had and why, seeds left in the code, too few tries, properties that throw
  away half or more of what they draw, the few that take most of the time, and saved inputs no
  property uses. Where no property has run, it names what keeps them out: a file no `mod` names, a
  feature that's off, a test that's ignored, skipped or not marked as one, a tag the build leaves
  out, or a chain with no check; and a run that passes with no property in it points there. It reads Java, Rust, Swift, C# and F# projects, builds and runs nothing, and
  exits 1 only when something is broken. `--format=agent` has each finding with its evidence and
  when it's done.
