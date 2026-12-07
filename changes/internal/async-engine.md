- **A property's run is one engine written `async`.** The tries, the saved counterexample, the
  corpus, the search, shrinking and the redraws that name what fails for any value are futures
  over a check that returns one, and `.check` drives them with a single poll under a waker that
  does nothing: no runtime and no thread. A stateful test's steps are played as such a check.
  Nothing a property does or prints changes; this is what `.check_async` will be built on.
