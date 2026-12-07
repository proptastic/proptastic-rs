#!/bin/sh
# Runs AS0's prototypes: their tests and lints on the pinned toolchain, then the prototypes in
# `src` built on 1.85, the library's MSRV. The tests need 1.89, as actix-web's fixed releases do.
#
#   sh spikes/as0-async/run.sh
set -eu
cd "$(dirname "$0")"
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
RUSTUP_TOOLCHAIN=1.85.0 cargo check --lib
