- **A Rust stateful test runs its steps on threads.** `shared_steps(Account::new)` takes steps over
  a state the threads share, each `Fn(&S, …) + Send + Sync`, and `for_all(steps).threads(2)` draws
  each try's steps for two threads, and some to take first, then runs them on every schedule with up
  to 2 preemptions, fewest first, up to 1,000 a try. proptastic's own scheduler runs one thread at a
  time, on real threads kept from one schedule to the next, and switches only before each step and
  each `lock("account")`, a lock that reads as `std::sync::Mutex` and is a plain one off a schedule.
  A schedule fails on a deadlock, named lock by lock; on a thread that doesn't come back in 10
  seconds, left running and said so; on a step's own failure, `step 1 of thread 2 failed:
  withdraw(60)`; and on an invariant broken after the threads' steps. A failure shows the
  interleaving, a column for each thread, and pins it as `.example([proptastic::first([…]),
  proptastic::thread([…]), proptastic::thread([…])])`; a pass says what it searched, `passed on 2
  threads, 100 runs (every schedule with up to 2 preemptions: 2,811) · no deadlock · held "never
  overdrawn"`, and how sure it is.
