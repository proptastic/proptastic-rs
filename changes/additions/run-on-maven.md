- **`proptastic run` runs a Maven build's properties.** The first run is `./mvnw test` (`mvn`
  without a wrapper), or `verify` when a pom names Failsafe; later runs choose the properties with
  one `-Dtest`, each class's methods joined by `+` and the classes by commas, as Surefire reads
  them, and `-Dit.test` for Failsafe's. Each module's files are under its `target/proptastic`. A
  class that calls `forAll` and that Surefire doesn't include, as a `*Properties` class isn't by
  default, is named with the `<include>` that runs it.
