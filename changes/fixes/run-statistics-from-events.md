- **`run --statistics` shows what `Classify` counted.** It only set `PROPTASTIC_STATISTICS=on`,
  and the library printed the counts in the test's own output, which `dotnet test`, and most
  builds, hide on a pass, so nothing was shown. The summary now has a `Classified` section, each
  property's counts read from its event, pass or fail.
