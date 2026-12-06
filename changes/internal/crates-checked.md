- **The library's crates are checked as crates.io and docs.rs take them.** `proptastic`,
  `proptastic-macros`, `proptastic-files` and `proptastic-probes` carry their crates.io metadata, a
  README each and the licence, and name each other's exact version. Every pull request packages
  the four and builds each from its package alone (`cargo publish --dry-run`), builds their docs
  as docs.rs does, and checks their API with cargo-semver-checks against the last release, which
  starts with 1.1.0. `just crates` runs the three.
