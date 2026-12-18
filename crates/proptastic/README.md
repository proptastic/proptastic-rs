# proptastic

*Say what must hold for every input, and proptastic finds the input where it doesn't.*

An example-based test checks the inputs you thought of. A property says what must hold for every
input, and proptastic draws input after input, shrinks a failure to the smallest input that still
fails, prints the line that pins it as an example, and gives you the seed that replays it.

```sh
cargo add --dev proptastic
```

A property is a chain inside a plain `#[test]`, so `cargo test` and nextest run it as they run
any other test:

<!-- snippet: readme-use readme-sorting -->
```rust
use proptastic::{for_all, integers, lists};

#[test]
fn sorting_keeps_every_element() {
    for_all(lists(integers::<i32>())).check(|list| {
        let mut sorted = list.clone();
        sorted.sort();
        assert_eq!(sorted.len(), list.len());
    });
}
```

When it fails, you get the check's own message, the smallest input that fails, the `.example(…)`
that pins it, and the command that runs the test again from its seed.

A check that awaits is an async closure, given to `.check_async(…)` and awaited in the test's own
runtime. proptastic depends on none, so Tokio's timers, tasks and paused clock work in the check as
they do in the test:

<!-- snippet: readme-use readme-async -->
```rust
use proptastic::{for_all, integers, lists};

#[tokio::test]
async fn totals_add_up() {
    let app = start().await;
    for_all(lists(integers::<u32>().at_most(99)))
        .check_async(async |prices| {
            assert_eq!(app.total(&prices).await, prices.iter().sum::<u32>());
        })
        .await;
}
```

This is the Rust edition of proptastic. Every edition is built to one contract: the same words,
the same files and the same `proptastic` command to run, search and explain your properties.
[Editions](https://docs.proptastic.io/editions/) lists them.

Another crate's types are drawn behind a feature named after that crate, so you build only what
you use, and the `paths` module behind a feature of its own:

| Feature        | Draws                                                                          |
| -------------- | ------------------------------------------------------------------------------ |
| `num-bigint`   | `big_integers()` and `any::<BigInt>()`: integers of any size                   |
| `rust_decimal` | `decimals()` and `any::<Decimal>()`: exact decimals, `.places(n)`              |
| `uuid`         | `uuids()` and `any::<Uuid>()`: UUIDs of version 4 and 7                        |
| `paths`        | `paths::paths()`: path text with `..`, `.Git`, `CON.txt` and more; provisional |

```sh
cargo add --dev proptastic --features uuid,rust_decimal
```

Steps raced on tasks, `.tasks(n)`, see inside your code's own `tokio::sync` and `tokio::spawn`
when it takes `proptastic::tokio`'s in their place under `cfg(proptastic)`, as it takes
`proptastic::sync` for std's: each lock, send or receive that awaits is a point where another task
may go on, and a task it spawns is played beside the steps'. That's the `tokio` feature, which
starts no runtime of its own:

```toml
[target.'cfg(proptastic)'.dependencies]
proptastic = { version = "1.1", features = ["tokio"] }
```

- [Documentation](https://docs.proptastic.io/)
- [API reference](https://docs.rs/proptastic)
- [The command line and the other crates](https://github.com/proptastic/proptastic-rs)

Builds on Rust 1.85 and later. Licensed under the [Apache License 2.0](LICENSE).
