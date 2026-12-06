- **A Rust property's id names its test binary,** `bank::transfers a_transfer_keeps_the_total`:
  the binary id as nextest names it, a space and the test's path, so a unit test and an integration
  test with the same path, or two packages' `tests/integration.rs`, never share a counterexample,
  an event, a corpus or a manifest line. It's `NEXTEST_BINARY_ID` under nextest, and worked out
  from the package and the test's file under cargo. The random stream and the failure's header go
  by the test function's name. `floats()` draws an `f32`, as `doubles::<f32>()` does, and a failure
  shows an infinite double as `Infinity`, as every edition prints it.
