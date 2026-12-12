- **Setup points git blame at .git-blame-ignore-revs.** git skips the commits listed there only
  when told to, and fails when the config names a missing file; `just setup` now sets
  blame.ignoreRevsFile where the file exists, so local blame looks past any reformat listed.