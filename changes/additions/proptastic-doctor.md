- **`proptastic doctor` says what's wrong with how a project uses proptastic, and how to fix it.**
  It finds settings no property can read, proposals that don't read, a project with no properties,
  test files no run has had and why, seeds left in the code, too few tries, properties that throw
  away half or more of what they draw, the few that take most of the time, and saved inputs no
  property uses. It reads Java, Rust, Swift, C# and F# projects, builds and runs nothing, and
  exits 1 only when something is broken. `--format=agent` has each finding with its evidence and
  when it's done.
