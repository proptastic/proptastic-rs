- **The Swift tests run on proptastic-swift 1.3.0.** The three Swift packages the CLI's tests build
  were pinned before Swift named a property by its suites, `Balances/sharesAreFair()`, so the tests
  and the run page's output now expect those names, and a new test holds that a Swift property is
  still chosen by its test's name alone and its innermost suite's.
