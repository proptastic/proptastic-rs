# proptastic-probes

A coverage-guided search needs to know which branches an input reached. The compiler's sanitizer
coverage can count them, but it reports through C callbacks that only `unsafe` code can define.
This crate defines them, and offers a safe interface over what they count, so
[proptastic](https://crates.io/crates/proptastic) and its search stay free of `unsafe`.

Depend on `proptastic`, not on this crate: it depends on this one, and its search builds your
tests with the right flags. The crate declares `links = "proptastic-probes"`, so Cargo refuses a
build with two versions of it, rather than failing at the link.

Every `unsafe` block here says beside it why it's sound.

- [Documentation](https://docs.proptastic.io/)
- [API reference](https://docs.rs/proptastic-probes)
- [Source](https://github.com/proptastic/proptastic-rs)

Builds on Rust 1.85 and later. Licensed under the [Apache License 2.0](LICENSE).
