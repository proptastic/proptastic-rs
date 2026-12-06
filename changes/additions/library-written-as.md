- **A Rust domain can say how to write its values: `.written_as(…)`.** For a type proptastic can't
  write, `cents.written_as(|amount| format!("Cents::parse(\"{}\")", amount.0))` makes a failure pin
  `.example(Cents::parse("7"))` rather than its seed, the counterexample line showing the value as
  before. A value keeps its form inside a list or a struct another domain builds, through a `.map`
  that returns it, and as a step's argument; a value `.map` makes anew has none unless its own
  domain says. It draws as the domain does, so no seed, shrink or corpus entry changes, and the
  form is asked only when a pin line is written; one that panics leaves the seed as the pin.
