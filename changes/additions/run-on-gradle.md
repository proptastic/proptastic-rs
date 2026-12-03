- **`proptastic run` runs a Gradle build's properties.** The first run runs every test, through
  the build's wrapper with `--rerun`, and registers the properties it finds; later runs run only
  those, each by `--tests 'Class.method'`, or the ones `--only` (an id, the name a failure prints,
  or a method's name) and `--at` (the line a `forAll` is on) choose. The settings reach the tests
  as `PROPTASTIC_*` variables, with `PROPTASTIC_COMMANDS=proptastic`, so a failure's rerun line is
  `proptastic run --only='<id>' --seed=0x…`. The summary is made from the run's events: a line for
  each pass, a card for each counterexample with the `Next:` line, and the facts. It exits 0 when
  every property passed, 1 for a counterexample, and 3 when the build failed and no property did;
  a name or line that matches nothing is an error with the close name, never a run that passes.
