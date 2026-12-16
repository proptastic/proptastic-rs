- **`run --only` on properties of which the runner selected only some says why the rest didn't
  run.** The summary's `! didn't run` line, in the full and concise formats, and the agent's
  `note:`, advised deleting the manifest for a property named that the host's filter selected no
  test for, though the manifest has it. With `--only` or `--at` they now say the test runner
  selected no test for it, as the error does when none ran, so the filter made from its id is the
  one to suspect; deleting the manifest stays the advice only if the test is gone or renamed. A
  bare run says what it did.
