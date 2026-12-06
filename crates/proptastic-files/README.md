# proptastic-files

A run of proptastic's properties leaves files behind: which properties there are, how each last
ended, the counterexamples to replay, the inputs worth trying first, and the examples waiting for
a person. This crate reads and writes them, so the Rust library that writes them and the
`proptastic` command that reads them never disagree.

| File | What it holds |
|---|---|
| `properties.json` | The manifest: which properties there are, and where |
| `events/<name>.json` | Each property's last outcome |
| `counterexamples/<name>.txt` | What a run saved to replay, each with its id |
| `.proptastic/corpus/<name>/` | Inputs worth trying first |
| `.proptastic/proposals.yaml` | Examples waiting for a person to accept |
| `.proptastic/fuzz/<name>/` | The inputs a coverage-guided search kept |

Their formats are proptastic's contract, shared by every edition, so a tool of your own can read
what the Java library writes too.

To write properties, depend on [proptastic](https://crates.io/crates/proptastic) instead.

- [Documentation](https://docs.proptastic.io/)
- [API reference](https://docs.rs/proptastic-files)
- [Source](https://github.com/proptastic/proptastic-rs)

Builds on Rust 1.85 and later. Licensed under the [Apache License 2.0](LICENSE).
