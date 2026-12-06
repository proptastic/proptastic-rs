# Proptastic vocabulary (fluent spike)

One vocabulary for Java, Rust and Swift. Casing follows each language: `forAll` / `for_all`, `atLeast` / `at_least`. Those count as the same word. Any other difference must be listed under "Allowed differences" below, with the reason.

Design source: `~/Documents/Brain/Library/03 Resources/reports/Proptastic glanceable DSL across languages.md` (shape A). Brian's rules:
- one vocabulary across all three languages;
- no `gen` / `Gen` anywhere;
- keep generic words (Size, Example, tries…); no renames made just to avoid other libraries;
- glanceable: what's drawn, what's pinned and what's checked, read top to bottom.

## The shape

The chain runs inside each language's own test marker: `@Test`, `#[test]`, or Swift Testing's `@Test`.

```java
@Test void sortKeepsSize() {
    forAll(lists(integers()))
        .example(List.of(0, 0))
        .check(xs -> assertEquals(xs.size(), sort(xs).size()));
}
```
```rust
#[test] fn sort_keeps_size() {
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

## Words

| Concept | Word | Notes |
|---|---|---|
| start a property | `forAll(d1, d2, …)` | Java: overloads up to 6 draws. Rust: one draw, or a tuple `for_all((a, b))`. Swift: parameter packs. |
| run it | `.check(closure)` | Runs now. Throws or panics with the shrunk counterexample. |
| pin one example | `.example(v)`, or `.example(a, b)` with several draws | Rust: a tuple `.example((a, b))`. Examples run first, don't count toward tries, never shrink. |
| pin many | `.examples(collection)` | The same typed list can feed `@FieldSource`. |
| number of tries | `.tries(n)` | |
| seed | `.seed(n)` | Also read from outside: Java `proptastic.seed`, env `PROPTASTIC_SEED`. |
| skip an input | `assume(condition)` inside the closure | Discards the try. |
| label a try | `classify(condition, "label")` inside the closure | Distribution report. |
| provenance of an example | `.via("text")` after `.example(…)` | `mutastic:` prefix reserved. |
| producer type | `Domain<T>` | |
| custom domain, combined | `domain(d1, d2, …, constructor)` | e.g. `domain(symbols(), quantities(), sides(), Trade::new)`. Rust: `domain_of((d1, d2, d3), \|(a, b, c)\| Trade { … })`; Swift: `domain(d1, d2, d3) { a, b, c in Trade(…) }` or `domain(d1, d2, d3, into: Trade.init)`. Docs lead with this in Java. |
| custom domain, named | `domain(source -> …)` with `source.draw(domain)` | The handle's type is `Source` (Brian, 24 Nov; not `Draws`). e.g. Rust `domain(\|d\| Trade { quantity: d.draw(1..=1_000_000), … })`. Docs lead with this in Rust and Swift, where field names sit beside their domains. Both forms exist in every edition. |
| dependent values | `.flatMap(v -> domain)` | Only when one value decides another's domain, e.g. a size then a list of that size. |
| by type | `any(T.class)` / `any::<T>()` / `any(T.self)` | Rust/Swift: `Arbitrary` trait/protocol behind it. |
| integers | `integers()` | Java adds `longs()` (allowed difference). Rust `integers::<i64>()`, Swift `integers(Int64.self)`. |
| others | `doubles()`, `booleans()`, `strings()` | |
| collections | `lists(d)`, `sets(d)`, `maps(k, v)`, `optionals(d)` | Each returns the language's native type. |
| pick | `elements(a, b, …)`, `oneOf(d1, d2, …)` | Rust: `elements([..])`, `one_of((d1, d2))`. |
| transform | `.map(f)`, `.filter(p)` | |

## Bounds (decided by Brian, 24 Nov 2026)

| Bound | Word | Meaning |
|---|---|---|
| lower, inclusive | `.atLeast(n)` | n or more |
| upper, inclusive | `.atMost(n)` | n or less |
| lower, exclusive | `.greaterThan(n)` | more than n |
| upper, exclusive | `.lessThan(n)` | less than n |
| size | `.ofSize(atLeast(1), atMost(50))`, `.ofSize(atMost(50))`, `.ofSize(n)` exact, `.nonEmpty()` | the same bound words, as arguments |
| string length | `.ofLength(…)` | same pattern as size |

- **Not in 1.0:** `between`, `above`/`below`, `ofSizeAtMost`, `min`/`max` as builders.
- **Range sugar:** range literals are accepted wherever a domain or a size goes, with their own language's meaning: Rust `1..=100` (closed) and `0..n` (half-open); Swift `1...100` and `0..<n`. Docs show the words first.
- **Java helpers:** the static `atLeast`/`atMost`/`greaterThan`/`lessThan` helpers for sizes live in their own small sub-package, named so a static star import reads well (Brian's idea: a name like `thats`; to settle). Mockito's static `atLeast`/`atMost` clash with a star import of both, which is accepted.
- **Rust:** `of_size((at_least(1), at_most(50)))` (one tuple, as with several draws), `of_size(at_most(50))`, or `of_size(1..=50)`.
- **Swift:** `.ofSize(atLeast: 1, atMost: 50)`, labelled with the same words, or `.ofSize(1...50)`.

## Failure output (decided by Brian, 24 Nov 2026)

Design: `~/Documents/Brain/Library/03 Resources/reports/Proptastic output design.md`.

The user's assertion message comes first, untouched. Then a blank line, the header, and right-aligned facts. The counterexample key is always the longest, so its line keeps the two-space indent mutastic parses.

```text
expected: <2> but was: <1>

sortBySetKeepsSize failed after 2 tries (seed 0x1ba2e4772f7cf8cc)
  shrunk counterexample: xs = [0, 0]
                 pin it: .example(List.of(0, 0))
                  rerun: PROPTASTIC_SEED=0x1ba2e4772f7cf8cc ./gradlew test --tests 'SortTest.sortBySetKeepsSize'
```

- **Header:** `<test> failed after N tries (seed 0x…)`. No glyph or pill inside a host's message, since the host has already marked the failure. Glyphs and pills belong to `proptastic fuzz`.
- **Facts, in order:**
  - `shrunk counterexample` (or `counterexample` when shrinking is off, for a pinned example, or flaky);
  - `pin it`;
  - `failed at` (Rust only);
  - `rerun`, printed only when proptastic knows the host's command, using the environment variable;
  - `saved` (Rust only: a JSON file under `target/proptastic/`).
- **Stacked layout:** when any value spans lines, or the counterexample or pin line passes the width (`COLUMNS`, else 100), every fact goes key-on-one-line, value indented four spaces below (Truth's rule). `rerun`, `saved` and `failed at` don't count toward the width: they're for copying, and a rerun line alone usually passes 100.
- **A rerun selects exactly one test,** as typed: quote it, and anchor a regex filter (Swift: `--filter 'Suite/test\('`). Run the printed command once in each edition's tests.
- **Escaping:** every edition escapes control, format and bidi characters itself (e.g. U+202E prints as `\u202E`) in values, pin lines and events. A language's default printing isn't trusted.
- **Flaky:** a failing input is replayed once before shrinking. If it passes, the report says `counterexample:` with a `! flaky:` line and doesn't shrink.
- **Rust:** a failing pinned example also prints `failed at` and `saved`.
- **Mutant runs:** mutastic passes `0x`-hex seeds and `proptastic.events=false`, so a mutant's run doesn't overwrite the person's event files.
- **Java:** `PropertyFailure extends org.opentest4j.AssertionFailedError`. Message = original + blank line + report; expected/actual copied from the original; cause = the original; the stack trace copied from the original.
- **Colour:** plain text by default. Only an explicit proptastic setting colours a failure message; `FORCE_COLOR` doesn't apply there. It does apply to the heartbeat and the fuzz runner.
- **`classify`:** prints on failure and on request, never on a pass. A missed coverage target prints one `!` warning.
- **Later, behind a verbose setting:** values printed beside source lines, Hedgehog-style.
- **Fuzz runner exits:** 130 on Ctrl-C, 0 when the budget is reached with nothing found, 1 on a counterexample.
- **Seeds:** a bare number such as `12345` is refused, with a message saying seeds are `0x` and hex digits.
- **mutastic:** its parser reads the stacked form, and mutastic-rs reads proptastic's lines. That's one contract PR, then its Rust PR.

## Contract rules (decided 24 Nov 2026)

- **Failure wording:**
  - with shrinking off: `counterexample:` (no "shrunk");
  - when a pinned example fails: `<test> failed on example N of M (via "…")`, then `counterexample: …`, with no pin line;
  - when a value has no source form: `pin it: .seed(0x…)  // no source form for this input`.
- **Counts:** "1 try" / "N tries".
- **Seed:** `.seed(n)` in code beats the environment (`proptastic.seed`, `PROPTASTIC_SEED`). Seeds print and parse as `0x` hex.
- **Random stream:** keyed on the test's signature or name only, never its class, so mutastic's renamed test copies draw the same inputs.

## Allowed differences

- Java `longs()`, `doubles()`: Java has no generic numeric `integers<T>`.
- Rust tuples for several draws, several-draw examples, and two size bounds (`of_size((at_least(1), at_most(50)))`): Rust has no variadics or overloads.
- Rust `integers::<i32>()` turbofish: Rust can't default a function's type parameter.
- Rust `IntoDomain`, `SourceForm`: helper traits for range/tuple domains and pin lines.
- Rust `domain_of` for the combined form: Rust has no overloads, so `domain(|d| …)` keeps the name and the combined form takes a second one (Brian, 24 Nov).
- Swift `into:` before a constructor in `domain(d1, d2, into: Trade.init)`: Swift requires a label on a parameter that follows a parameter pack. The trailing-closure form needs none.
- Swift `try assume(…)`: Swift can only leave a closure by throwing. Write `try #expect(…)` when the checked expression throws (a Swift rule).
