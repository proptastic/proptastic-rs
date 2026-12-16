- **`run --only` on a property whose test the runner didn't select says so.** When the build passed
  and the host's filter matched no test, as a nested test the runner names otherwise can, the
  error advised deleting the manifest, though the property is there. It now says the test runner
  selected no test for it, with the command that ran, so the filter made from its id is the one
  to suspect; deleting the manifest stays the advice only if the test is gone or renamed.
