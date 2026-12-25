- **`fuzz` counts the branches a C# search reaches.** After the build it copies each test app's
  folder to `bin/proptastic-cover` and rewrites the code under test there with probes, by the
  `proptastic-cover` tool in the Proptastic package, so the project's own build is left as it was.
  The search then runs in the copies, and the first line and the summary name the assemblies it
  counts branches in. Where the restore found no Proptastic with the tool, or the tool refuses,
  fuzz searches the apps as built, unguided, and the first line says why.
