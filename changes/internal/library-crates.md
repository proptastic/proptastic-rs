- **The Rust library's crates have their places.** `proptastic` and `proptastic-macros` join the
  workspace, empty until the run's core lands, below the CLI's crates and used by none of them.
  They and `proptastic-files` build on Rust 1.85 (`just msrv`), and CI tests them on macOS and
  Windows as well as Linux.
