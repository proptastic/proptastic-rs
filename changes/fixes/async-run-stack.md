- **An async property no longer overflows its test's stack in a debug build.** Each wrapper
  around a run's future, the try's scope and watch and the panic `.check_async()` ends with, held
  the future it wrapped twice, so the future doubled at every layer, and a debug build, which polls
  each layer in a frame of its own, needed over 1 MiB of libtest's 2 MiB for steps that await and
  shrink: a little more in the test, or a build that adds to every frame, aborted with a stack
  overflow. Each wrapper now keeps the future on the heap, and the same run fits in under 192 KiB.
