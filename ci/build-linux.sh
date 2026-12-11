#!/bin/sh
# Runs inside the rust container: test everything, then build the release binary into /out.
# Used by ci/claudebuntu.sh; also works by hand:
#   docker run --rm -v "$PWD":/src -v /tmp/out:/out -w /src rust:1-bookworm sh ci/build-linux.sh
set -eu
export CARGO_TERM_COLOR=never
rustc --version
cargo test --workspace --locked 2>&1
cargo build --release --locked 2>&1
cp target/release/kisslake /out/kisslake-x86_64-linux
cd /out && sha256sum kisslake-x86_64-linux > kisslake-x86_64-linux.sha256
./kisslake-x86_64-linux --version
