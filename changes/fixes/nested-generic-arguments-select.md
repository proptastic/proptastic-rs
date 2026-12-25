- **A C# property of a fixture whose type argument is generic itself runs.** For NUnit's
  `Deep<Int32,List<String>>`, or a fixture of an array, `Box<Int32[]>`, the CLI's `--filter` named
  the class as no test is named, so it selected none of its tests; it now names it as NUnit does.
