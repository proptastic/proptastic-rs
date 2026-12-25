- **Scenario C11, `assume` in a step.** The contract's new scenario pins a run whose first step
  assumes and doesn't hold: the step is skipped, the run goes on, and the failure lists the two
  steps taken. The conformance test's masks now take a fact stacked under its key, as a stateful
  failure prints it.
