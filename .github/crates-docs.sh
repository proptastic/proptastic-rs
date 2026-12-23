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
#
# Then the library's own pages, `proptastic` and `proptastic-macros`, are read as a person reads
# them: a decision or a difference of proptastic's contract cited by its number, `(decision 120)`,
# is an error, as no reader can look it up. Say what was decided instead; the number belongs in a
# comment on the code.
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

pages=${CARGO_TARGET_DIR:-target}/doc
# Each page's text, its tags taken out, so a citation a line or a link breaks is still seen.
cited=$(find "$pages/proptastic" "$pages/proptastic_macros" -name '*.html' -exec perl -0777 -ne '
  s/<[^>]+>//g; s/\s+/ /g;
  print "$ARGV: $1\n" while /(.{0,60}(?:\bdecisions? \d+|\([EJRS]\d{1,2}[,)]|, [EJRS]\d{1,2}\)).{0,20})/g;
' {} +)
if [ -n "$cited" ]; then
  echo "crates-docs: these pages cite proptastic's contract by number, which no reader can look up:" >&2
  echo "$cited" >&2
  exit 1
fi
