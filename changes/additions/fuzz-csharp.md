- **`fuzz` searches C# properties in their test apps.** On the Microsoft Testing Platform, fuzz
  builds the tests with `dotnet build` and searches each property in a process of its own, its
  test project's app started for that test alone and armed through `PROPTASTIC_FUZZ`, answering as
  the Swift and Rust test binaries do. The C# edition counts no branches yet, so the search is
  unguided, each input drawn at random, and the first line says so. On VSTest, whose test projects
  aren't apps fuzz can start, it runs host rounds of `dotnet test` and says why.
