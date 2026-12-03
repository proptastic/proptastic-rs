- **`proptastic explain` says what a run knows of a property.** Bare, it lists every property and
  how its last run went. With a property, a card in mutastic's shape: where its `forAll` is, the
  last run, how sure a pass is in full (the long form the library prints under
  `PROPTASTIC_EXPLAIN`), the model it followed and each outcome's share, what `classify` counted,
  the counterexample saved, the corpus and the proposals. With an outcome too, where it sits in the
  model, its share of the last run and the smallest input that reached it. It runs the property
  only when there's no last run of it, and exits 0 whatever it finds; `--format=jsonl` gives a
  line of JSON a property.
