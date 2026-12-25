- **`proptastic` runs C# properties.** In a folder with a `.slnx`, `.sln` or `.csproj`, or below
  one, the commands run the C# edition's properties through `dotnet test`: every test on a first
  run, then each property by its test's full name, `--filter-method` where every test project is
  xUnit v3's on the Microsoft Testing Platform and a `--filter` expression elsewhere, with the
  settings as variables. The files are read from each test project's `bin/proptastic`, so `explain`
  and `corpus` read a C# project as any other, `explain`'s advice naming `.Edges(…)` and
  `.Example(…)`, and `example` pins a counterexample as `.Example(…).Via("proptastic: <id>")`, built
  first with `dotnet build`. `--edition=csharp` and `--host=dotnet` choose it.
