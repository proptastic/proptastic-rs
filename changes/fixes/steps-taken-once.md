- **A stateful try takes each step once.** Steps drawn as the run goes, with handles or
  `from_state`, were drawn on a state of their own and then taken again on the try's, so a service,
  a server or a global that outlives `start` saw each step twice, and a try could fail on what the
  drawing left. They're now drawn in the try's own play, on the one state `start` made, and on
  threads and tasks in the try's first schedule (decision 167). Seeds and saved counterexamples
  draw the same steps as before.
