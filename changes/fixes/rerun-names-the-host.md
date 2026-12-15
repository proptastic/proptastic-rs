- **A run's rerun lines name the host `--host` chose.** `proptastic run --host=maven` beside a
  Gradle build printed `rerun: proptastic run --only=… --seed=…`, which ran on Gradle, as the
  build files choose. Each line that runs a property again, in the summary, the agent and jsonl
  formats and the reports, now carries the `--host` typed, as `fuzz`'s `search again` line does.
