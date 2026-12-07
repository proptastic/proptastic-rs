- **`proptastic-probes` reads coverage from a test binary built on stable Rust.** It defines the
  callbacks of the compiler's sanitizer coverage, so a test binary built with
  `-Cpasses=sancov-module` at level 3, with no pruning, inline 8-bit counters, the PC table and
  trace-compares links and runs on Linux, macOS and Windows, with no nightly. A search reads each
  edge's counter, the comparisons with constants, and the branches loaded and reached of code you
  can act on: less those the linker dropped, and less proptastic's own, its engine compiled into
  your crate as it's generic and std's code compiled for its types, told apart by the test
  binary's ELF or Mach-O symbol table, read by hand; std's code compiled for your types still
  counts. Where the symbols can't be read, a Windows binary among them, every probe counts. The
  coverage is your workspace's crates', never your dependencies', proptastic's own, build scripts'
  or proc macros'. Probe ids last one build, and a count wraps at 256.
