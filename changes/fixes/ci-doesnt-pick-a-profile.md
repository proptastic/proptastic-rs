- **The help no longer says `CI` picks the `pr` profile.** `proptastic run --help` said a run in CI
  uses `pr` when no profile is given. It never did: the profile is `local` unless you set
  `--profile` or `PROPTASTIC_PROFILE`. The help now says so.
