- **`fuzz` starts an xUnit v3 app whose runner is the testing platform.** A C# project that sets
  `UseMicrosoftTestingPlatformRunner` makes its xUnit v3 test app the platform's whatever starts
  it, so the `-method` fuzz selected a property by was refused, the app printed its help, and fuzz
  said the test binary failed. Such an app is now given `--filter-method`, read from the project
  and the `Directory.Build.props` above it.
