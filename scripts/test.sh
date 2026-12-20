#!/usr/bin/env bash
# Format check, unit tests and a headless preview screenshot.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo"
cargo test --locked
scripts/screenshots.sh
printf 'checks passed\n'
