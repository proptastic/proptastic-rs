- **`--host` chooses the host.** Every command takes `--host=cargo` to run a Cargo workspace on
  cargo where nextest is installed, so its doctests run and a first run registers their
  properties, and `--host=maven` to run Maven beside a Gradle build, and to read what it wrote;
  `gradle` and `nextest` too. The host chooses the edition with it, and the project is found by
  that host's build files alone: one that isn't there says what it looked for, one at odds with
  `--edition` says to name one of them, and `--host=nextest` where nextest isn't installed gives
  the line on cargo.
