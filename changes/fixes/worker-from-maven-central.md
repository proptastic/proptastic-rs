- **`fuzz` fetches Java's worker from Maven Central.** It looked for `proptastic-agent` and
  `proptastic-fuzz` only in `~/.m2/repository`, so on a fresh CI runner a Java project's search
  fell back to host rounds, saying the jars were found there "until it's on Maven Central". It
  now fetches them from Maven Central with curl into `~/.cache/proptastic/jars` when they aren't
  installed, and uses one only when its SHA-256 is the one pinned for its version; a jar that
  isn't, or no network, is said as why it ran host rounds. Versions 1.0.0 and 1.1.0 are pinned.
