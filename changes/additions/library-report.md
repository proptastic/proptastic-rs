- **A failing Rust property says what failed and how to pin it.** Under the check's own message
  and the header, its facts align on the colon as Java's do: the counterexample, the pin line in
  Rust source that compiles where it's pasted, `.example(vec![0_i32, i32::MIN])`, where the check
  failed, and the event it saved. A value too wide for `COLUMNS` stacks the facts and breaks as
  rustfmt breaks a call. `#[derive(SourceForm)]` writes a struct or an enum as its literal, and a
  value with no source form pins its seed. The event and the corpus entry carry the input as
  shown, the pin line and where it failed.
