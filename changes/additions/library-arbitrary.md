- **A Rust property draws a type by its type: `any::<Trade>()`.** The `Arbitrary` trait draws every
  number type, `bool`, `String`, `Option`, `Vec`, `HashSet`, `HashMap`, `BTreeSet` and `BTreeMap`,
  tuples, arrays, `Box`, `Rc`, `Arc`, `Result` (`Ok` first) and the `NonZero` integers, each as its
  word draws it. `#[derive(Arbitrary)]` draws a struct field by field and an enum's variants in the
  order declared, `#[proptastic(weighted = 3)]` weighing one, and a type that holds itself ends past
  4 levels. It also makes a token for each field, `Trade::QUANTITY`, so
  `any::<Order>().with(Line::QUANTITY, 1..=9)` gives that field its own domain wherever a `Line` is
  drawn, and a renamed field breaks at compile time.
