- **The release publishes the library's crates with a token.** The crates job reads
  `CARGO_REGISTRY_TOKEN` from the `release` environment, as mutastic-rs's does, in place of
  crates.io's exchange of the run's identity for one; the environment still needs its reviewer
  and deploys only from a `v*` tag.
