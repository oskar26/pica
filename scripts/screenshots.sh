#!/usr/bin/env bash
# Renders the preview screens to docs/screenshots/. Works on a desktop session
# or headless through xvfb-run.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo"
bin="${PICA_BIN:-$repo/target/release/finn-pica}"
[ -x "$bin" ] || { echo "missing binary: $bin (run scripts/build.sh)" >&2; exit 1; }

screens=(editor details check offline conflict login)
runner=()
if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    command -v xvfb-run >/dev/null || { echo "headless: install xvfb for xvfb-run" >&2; exit 1; }
    runner=(xvfb-run -a -s "-screen 0 1280x800x24")
elif [ "${PICA_FORCE_X11:-0}" = "1" ]; then
    export GDK_BACKEND=x11
fi

mkdir -p docs/screenshots
for screen in "${screens[@]}"; do
    out="docs/screenshots/pica-$screen.png"
    "${runner[@]}" "$bin" --preview "$screen" --screenshot "$out" --screenshot-delay 1200 \
        >"/tmp/pica-shot-$screen.log" 2>&1 || {
            cat "/tmp/pica-shot-$screen.log" >&2
            echo "screenshot failed: $screen" >&2
            exit 1
        }
    [ -s "$out" ] || { echo "screenshot not written: $out" >&2; exit 1; }
    printf 'wrote %s\n' "$out"
done
