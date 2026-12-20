#!/usr/bin/env bash
# Release build of finn-pica. Needs GTK 3 development files and a Rust toolchain.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo"
cargo build --release --locked
printf 'built %s\n' "$repo/target/release/finn-pica"
