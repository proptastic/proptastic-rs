- **`explain --format=jsonl` has a [schema](https://docs.proptastic.io/reference/schemas/#explain).**
  Each line says `proptastic.explain/v1`. For a test renamed since its last run, `event` is `null`
  and `replacedBy` names the test at its line now, so a tool never reads an old pass as a last run.
