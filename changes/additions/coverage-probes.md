- **`proptastic-probes` reads coverage from a test binary built on stable Rust.** It defines the
  callbacks of the compiler's sanitizer coverage, so a test binary built with
  `-Cpasses=sancov-module` at level 3, with no pruning, inline 8-bit counters, the PC table and
  trace-compares links and runs on Linux, macOS and Windows, with no nightly. A search reads each
  edge's counter, the comparisons with constants, and the branches loaded, less those the linker
  dropped and including std's code inlined into your crates. The coverage is your workspace's
  crates', never your dependencies', proptastic's own, build scripts' or proc macros'. Probe ids
  last one build, and a count wraps at 256.
