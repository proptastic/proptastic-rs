- **`run` runs an Xcode project's properties with `xcodebuild`.** A directory with an
  `.xcworkspace` or `.xcodeproj` that depends on proptastic's Swift library, or a Swift package
  with `--host=xcode`, is run with `xcodebuild test` on this Mac: every test on a first run, then
  each property chosen by `-only-testing`. The settings reach the tests as
  `TEST_RUNNER_PROPTASTIC_*`, as only those reach a test under xcodebuild, and the library's files
  go to the project's `.build/proptastic`, where `explain`, `example`, `corpus` and `fuzz` read
  them. It builds in `.build/proptastic-xcode`, not Xcode's own DerivedData. A project with one
  scheme, or one named as the project, needs nothing more; otherwise name it once,
  `proptastic run -- -scheme <scheme>`, and later commands use it. Words after `--` replace the
  destination, the DerivedData folder, or what's built.
