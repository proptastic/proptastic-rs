- **A thread failure whose steps never overlapped says why it can still fail.** It ended with `no two
  of the threads' steps overlapped`, which reads as no race at all. It now goes on to say that the
  steps ended otherwise when run again in that order, so they use something outside their state,
  such as what every run shares, a clock, a random number or the thread they run on (decision 219).
