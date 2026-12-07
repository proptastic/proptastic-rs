- **Two specs checked at once no longer read each other's half-written modules.** TLC copies
  `TLC.tla`, `Naturals.tla` and the other standard modules out of its jar into the JVM's
  temporary directory, so two TLC runs sharing it, from tests running in parallel, could parse a
  module the other was still writing and fail with a lexical error at its end. Each TLC run now has
  its own temporary directory, the one its modules are written into.
