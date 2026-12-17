- **A property in a nested module is named from its outermost one.** An event's `property`, a
  report's `name` and the commands named `tests::inner::keeps_size_deep` as
  `inner::keeps_size_deep`, so two `inner` modules in different outer ones shared a name; they now
  name it by its whole path within its test binary. `--only` and `explain` take that form, and
  still take `inner::keeps_size_deep` and the function's name when one property has it. A Java
  property is named from its outermost class, `NestedTest$Inner#keepsSize`, and a Swift one from
  its outermost suite, `Outer.Inner/keepsSize()`. Only that text changes: the id, what a seed
  draws, saved counterexamples and the corpus are as they were (decision 180).
