- **`fuzz --cover` names the assemblies counted on C#.** It was never given to `proptastic-cover`,
  so on C# it changed nothing. Its comma-separated names are now the assemblies rewritten with
  probes, in place of the projects the tests reference.
