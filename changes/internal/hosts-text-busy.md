- **The hosts' tests no longer fail with "Text file busy".** A test that wrote a stand-in
  `gradlew` or `mvn` held it open while another test's thread forked, and the child's copy of the
  descriptor made running the script fail with ETXTBSY. The tests now write their scripts through
  `sh`, so the file is never open in the test process.
