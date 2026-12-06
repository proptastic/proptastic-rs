- **A scheduled thread is found stuck only once its whole wait has passed.** Steps on threads
  counted each wake of the condition the schedule waits on as a tenth of the 10-second wait, but a
  condition variable can wake with no notify, and on Windows a thread was called stuck seconds
  into the wait. Only a tenth that times out counts now.
