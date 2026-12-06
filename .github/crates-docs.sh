#!/bin/sh
# Builds the library's crates' docs as docs.rs builds them: on nightly, with `--cfg docsrs` from
# each crate's `[package.metadata.docs.rs]`, so `doc_cfg` is on, every rustdoc warning (a broken
# link, a bad code block) an error. Each crate also for Windows, as `proptastic-probes` has code
# only Windows builds, and docs.rs builds for it too. With every feature, as docs.rs builds
# `proptastic` (its `all-features`), so an item behind one says which.
#
#   sh .github/crates-docs.sh                  # on `nightly`
#   PROPTASTIC_NIGHTLY=nightly-YYYY-MM-DD sh .github/crates-docs.sh
#
# CI pins the nightly in ci.yml's docs job, moved forward on purpose, so a new nightly's lint never
# turns a pull request red unasked.
set -eu

nightly=${PROPTASTIC_NIGHTLY:-nightly}
cargo +"$nightly" --version > /dev/null 2>&1 || {
  echo "crates-docs: $nightly isn't installed: rustup toolchain install $nightly --profile minimal --target x86_64-pc-windows-msvc" >&2
  exit 2
}
# The flags docs.rs adds for every crate, then the crates' own.
export RUSTDOCFLAGS="--cfg docsrs -D warnings"
for target in "" x86_64-pc-windows-msvc; do
  cargo +"$nightly" doc --locked --no-deps --all-features ${target:+--target "$target"} \
    -p proptastic -p proptastic-macros -p proptastic-files -p proptastic-probes
done
