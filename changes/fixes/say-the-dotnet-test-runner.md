- **A .NET build that fails for want of a test runner says how to fix it.** From the .NET 10 SDK,
  xUnit v3 4.0's tests don't build for VSTest, so `run` and `fuzz` stopped with the build's own
  error, or nothing after it. They now say what to put in `global.json`:
  `{ "test": { "runner": "Microsoft.Testing.Platform" } }`.
