- **A draw with no name says which of how many it is, and how to name it.** Where a failure named
  a draw it has no name for by its place, `value 2`, under `fails for any:`, in the `sizes` table
  and in events, it now says `value 2 of 3`, so you needn't count the counterexample's values to
  find it. A failure of two or more draws, one with no name, ends with a line saying how to name
  one: the first with no name that `fails for any:` names, else the first with no name, `! value
  2 of 3 has no name: put #[proptastic::property] beside #[test] to name each by the check's
  parameters, or name its domain with .named("…")`. A stateful test, a property of one draw and
  one whose draws all have names print no such line. What a seed draws is unchanged, so every
  printed rerun line still reproduces its failure (decision 187).
