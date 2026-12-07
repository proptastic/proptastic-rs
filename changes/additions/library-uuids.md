- **The Rust library draws UUIDs, behind the `uuid` feature.** `uuids()` and `any::<Uuid>()` draw
  the `uuid` crate's `Uuid`s of version 4 and 7, their version and variant set by construction, and
  about one try in five the nil UUID or the max. A failure shrinks to
  `00000000-0000-4000-8000-000000000000`, never to the nil UUID, and pins it as
  `"…".parse::<Uuid>().unwrap()`. Each draws from its choices what the Java edition draws, and the
  shares of each kind are the domains catalogue's. CI builds, lints, tests and mutates the library
  with every feature, and tests it with none.
