# proptastic-macros

The derives and attributes of [proptastic](https://crates.io/crates/proptastic):
`#[derive(SourceForm)]`, `#[derive(Arbitrary)]`, `#[step_builder]` and `#[property]`.

Depend on `proptastic`, not on this crate: it re-exports every macro here, and the code they write
names `proptastic`'s own items. A procedural macro has to be a crate of its own, which is the only
reason this one exists. Each release of `proptastic` names this crate's exact version.

- [Documentation](https://docs.proptastic.io/)
- [API reference](https://docs.rs/proptastic)
- [Source](https://github.com/proptastic/proptastic-rs)

Builds on Rust 1.85 and later. Licensed under the [Apache License 2.0](LICENSE).
