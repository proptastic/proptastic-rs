- **A spec with no graph is followed by TLC traces (decision 110).** Where a spec has more states
  than a graph holds, `BigCounter.tla` beside its config and no `BigCounter.dot`, `.follows(spec)`
  keeps each run's steps, and once the runs are done sends each distinct step to TLC in one job.
  If TLC doesn't allow one, the runs are run again, each step judged as it's taken, so the first
  run that took it fails there and shrinks as any failure does, saying what the spec allowed,
  what the code did and which invariants its state keeps, as a graph's failure does. A pass says
  `followed spec BigCounter sha256:685ac333 on 1,000 runs (TLC traces: 7,228 steps, 19 distinct)`,
  then the actions and the share that left the model. The state must give every variable the
  spec declares, and a number past TLC's 32-bit integers leaves the model. Without
  `PROPTASTIC_TLC` the steps are counted but not judged, and the pass says so.
