- **A C# property file edited since the last run runs again on xUnit v3 before 4.0.** On the
  Microsoft Testing Platform, `run` selected the properties and a changed file's class together by
  one `--filter` expression, which xUnit v3 refuses before 4.0, so the build stopped with exit 5
  and `run` said it failed before any property ran. It now names the class's methods,
  `--filter-method 'Bank.NewTests.*'`, which every xUnit v3 takes.
