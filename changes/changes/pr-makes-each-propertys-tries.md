- **The `pr` profile makes each property's own tries.** It ran the corpus and then 10 random tries,
  whatever the property said, and 10 is too few: over 278 pairs of a property and a planted bug,
  10 tries found 45% and 100 found 74%. Now it runs every corpus entry and then the property's
  tries: `.tries(…)`, else 100, and 500 a step for a stateful property (decision 208). To keep a
  pull request's run as short as it was, set `PROPTASTIC_TRIES=10`; to hold back only the slow
  properties, set `PROPTASTIC_BUDGET`, `2s` say.
