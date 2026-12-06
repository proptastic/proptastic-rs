# The fluent spike, side by side

The same three properties in each edition, as they compile and pass today (24 Nov 2026). Each test is a normal test in its language: JUnit's `@Test`, Rust's `#[test]`, Swift Testing's `@Test`.

## Sort keeps size, with a pinned example

```java
@Test void sortKeepsSize() {
    forAll(lists(integers()))
        .example(List.of(0, 0))
        .check(xs -> assertEquals(xs.size(), sort(xs).size()));
}
```
```rust
#[test]
fn sort_keeps_size() {
    for_all(lists(integers::<i32>()))
        .example(vec![0, 0])
        .check(|xs| assert_eq!(xs.len(), sorted(&xs).len()));
}
```
```swift
@Test func sortKeepsSize() {
    forAll(lists(integers()))
        .example([0, 0])
        .check { xs in #expect(xs.sorted().count == xs.count) }
}
```

## Trades round trip

```java
@Test void tradesRoundTrip() {
    forAll(trades())
        .check(t -> assertEquals(t, Codec.decode(Codec.encode(t))));
}
```
```rust
#[test]
fn trades_round_trip() {
    for_all(trades()).check(|t| assert_eq!(decode(&encode(&t)), Some(t)));
}
```
```swift
@Test func tradesRoundTrip() {
    forAll(trades())
        .check { t in try #expect(decode(encode(t)) == t) }
}
```

rustfmt joins a short chain onto one line. It splits again once there's an `.example`.

## Money is conserved (operations as data)

```java
@Test void moneyIsConserved() {
    forAll(lists(operations()).ofSizeAtMost(50))
        .check(ops -> {
            var bank = new Bank(100, 100);
            long expected = 200;
            for (var op : ops) {
                if (bank.apply(op)) expected += op.change();
                assertEquals(expected, bank.total());
            }
        });
}
```
```rust
#[test]
fn money_is_conserved() {
    for_all(lists(operations()).of_size(0..=50)).check(|ops| {
        let mut bank = Bank::new(100, 100);
        let mut expected = 200;
        for op in &ops {
            if bank.apply(op) {
                expected += op.change();
            }
            assert_eq!(bank.total(), expected);
        }
    });
}
```
```swift
@Test func moneyIsConserved() {
    forAll(lists(operations()).ofSize(0...50))
        .check { ops in
            var bank = Bank(100, 100)
            var expected = 200
            for op in ops {
                if bank.apply(op) { expected += op.change }
                #expect(bank.total == expected)
            }
        }
}
```

The size forms still differ (`ofSizeAtMost(50)`, `of_size(0..=50)`, `ofSize(0...50)`). Settling them is the open bounds decision; see [the decision](#open-decisions) below.

## A failure, in every edition

```text
sortBySetKeepsSize failed after 2 tries (seed 0x1ba2e4772f7cf8cc)
  shrunk counterexample: xs = [0, 0]
  pin it: .example(List.of(0, 0))        // Rust: .example(vec![0, 0])   Swift: .example([0, 0])
```

The pin line compiles when pasted back, in all three. It fails first as a pinned example. mutastic's card names the same input: `caught by ListsProperties#reversesTwice with xs = [0, 1]`.

## Numbers

| | Java | Rust | Swift |
|---|---|---|---|
| tests | 49 pass | 63 pass | 42 pass (+17 known issues, on purpose) |
| clean build | ~1 s test run | 1.2 s (macro spike: 2.4 s) | 7.8 s (old spike: 25 s) |
| names in failures | from the lambda's debug info | from the test's source | from the test's source |
| macros needed | none | a small derive only | none |

## Open decisions

1. **Bounds** ([[Proptastic bound naming]]): `atLeast`/`atMost`, `greaterThan`/`lessThan` (not `above`/`below`); no `between` in 1.0; range literals as sugar in Rust and Swift.
2. **Sizes:** the choice is between:
   - chained `sizeAtLeast`/`sizeAtMost` and `lengthAtLeast`/`lengthAtMost`, which can't clash with Mockito's static `atLeast`/`atMost`;
   - `ofSize(atLeast(…), atMost(…))`, which Java preferred but which clashes with a Mockito star import;
   - Swift's labelled `.ofSize(atLeast:atMost:)`.
3. **Swift-only spellings:** `try assume(…)`, and `try #expect(…)` when the expression throws.
4. **Contract rules** proposed by all three:
   - the failure wording when shrinking is off, when a pinned example fails, and when a value has no source form;
   - "1 try";
   - `.seed(n)` in code beats the environment;
   - the random stream is keyed on the test's signature, never its class.
