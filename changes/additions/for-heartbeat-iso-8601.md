- **`fuzz --for` and `PROPTASTIC_HEARTBEAT` take ISO-8601's durations, as the budget does.**
  `--for=PT30M` and `PROPTASTIC_HEARTBEAT=PT30S` read as `30m` and `30s` do, in any case, as Java
  reads them, so one duration works for every edition and every setting that takes one. A duration
  of no time or below zero is refused, as `0m` was; `PROPTASTIC_HEARTBEAT=0` is still none.
