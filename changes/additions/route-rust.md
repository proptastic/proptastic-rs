- **`proptastic` routes a Cargo project to the Rust edition.** A directory with a `Cargo.toml`,
  there or above it, is read with `cargo metadata`: the workspace's root, its target directory, and
  whether `proptastic` is in its dependency graph, the members' own dependencies first and the
  whole graph only when they can't say. A project without it is refused, `no-library`, with the
  `cargo add --dev proptastic` that adds it; `--edition=rust` chooses the Cargo project beside a
  `pom.xml`, and says when there's no `Cargo.toml` to choose. Running a Rust project's properties
  on cargo comes next; until then the error says `cargo test` runs them. A Swift project still
  waits for its edition.
