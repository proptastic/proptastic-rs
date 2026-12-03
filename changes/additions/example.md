- **`proptastic example` keeps a counterexample as an `.example(…)`.** Bare, it lists the
  counterexamples saved and the examples proposed. `example ID` puts the failure's pin line in
  the property's chain with `.via("proptastic: ID")`, then runs the property alone with `--replay`:
  a line that doesn't compile is taken out again, else it says whether the example still fails or
  passes. `--propose --reason=WHY` records it in `.proptastic/proposals.yaml`, committed, for a
  person to `--accept`; `--remove` takes back a proposal or the line pinned, and `--prune` drops
  what no property has any more. With `CI` set it pins nothing, and a chain it can't edit is
  refused with the line to paste.
