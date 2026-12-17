- **The commands show the name a test is shown by.** Where a Java test has JUnit's `@DisplayName`
  or a TestNG `@Test`'s `description`, or a Swift test `@Test("…")`, `explain`, `example`, `corpus`
  and the reports show it after the property's name, quoted as a string of the test's language:
  `SortTest#keepsSizeNamed ("sorting keeps every element")`. `--only` and `explain` take it as a
  property's name. The manifest and the events carry it as `displayName`, a field added within
  v1; libtest gives a Rust test none (decision 180). proptastic-files reads it with
  `manifest::read_display_names` and `events::read_display_name`, rather than as a field of
  `manifest::Property` or `events::Stamp`: code using the crate may build those structs whole,
  and a new field would break that build within 1.x.
