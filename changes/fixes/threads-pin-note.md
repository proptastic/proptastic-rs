- **A failure on threads no longer says typed pins come from `#[step_builder]`.** Steps on
  threads are built by `shared_steps`, which `#[step_builder]` doesn't type, so a pin by name is
  the only pin there, and the note pointed at one that doesn't exist.
