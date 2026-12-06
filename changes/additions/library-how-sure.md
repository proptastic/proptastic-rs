- **A Rust pass says where its `how sure:` line is explained, and explains it on request.** The
  first `how sure:` line a test process prints is followed by `why:` and the docs' guide "How sure
  is a pass?", and later ones aren't, however many tests run at once. `PROPTASTIC_EXPLAIN=1` adds
  the long form under each: what was counted, how the bound is worked out, what "drawn this way"
  covers and doesn't, and why shrinking has no part in it, word for word as `proptastic explain`
  gives it. On a terminal the labels are dim and the guide's address cyan.
