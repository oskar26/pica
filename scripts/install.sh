#!/usr/bin/env bash
# Installs a signed Pica .finnapp into the current user's home directory.
# No root, no system files. Writes only under
#   ~/.local/share/finn/apps/pica.finnapp/    (binary, icon, manifest.conf)
#   ~/.local/share/finn/apps/pica.manifest    (registry line for finn-session)
#   ~/.local/share/applications/finn-app-pica.desktop
#
# Usage:
#   scripts/install.sh [path/to/pica-<version>-<arch>.finnapp]
#   scripts/install.sh --uninstall
set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd -- "$script_dir/.." && pwd)
pubkey="$repo/keys/vox-icari.pub.pem"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
apps_root="$data_home/finn/apps"
bundle="$apps_root/pica.finnapp"
manifest_line="$apps_root/pica.manifest"
desktop_dir="$data_home/applications"
desktop_file="$desktop_dir/finn-app-pica.desktop"

if [ "${1:-}" = "--uninstall" ]; then
    rm -rf -- "$bundle"
    rm -f -- "$manifest_line" "$desktop_file"
    printf 'uninstalled Pica from %s\n' "$apps_root"
    exit 0
fi

archive="${1:-}"
[ -n "$archive" ] || { echo "usage: $0 <pica-*.finnapp> | --uninstall" >&2; exit 1; }
[ -f "$archive" ] || { echo "archive not found: $archive" >&2; exit 1; }
command -v python3 >/dev/null || { echo "python3 is required" >&2; exit 1; }
command -v zstd >/dev/null || { echo "zstd is required" >&2; exit 1; }

if [ -f "$pubkey" ]; then
    python3 "$repo/tools/finn-sdk" verify "$archive" --pubkey "$pubkey"
else
    echo "publisher key not found at $pubkey; refusing to install" >&2
    exit 1
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/pica-install.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT

tar -xf "$archive" -C "$tmp"
manifest_json="$tmp/manifest.json"
payload="$tmp/payload.tar.zst"
[ -f "$manifest_json" ] && [ -f "$payload" ] || { echo "unexpected archive layout" >&2; exit 1; }
zstd -q -d -c "$payload" >"$tmp/payload.tar"
mkdir -p "$tmp/payload"
tar -xf "$tmp/payload.tar" -C "$tmp/payload"
[ -x "$tmp/payload/bin/finn-pica" ] || { echo "archive has no finn-pica binary" >&2; exit 1; }

read_field() {
    python3 - "$manifest_json" "$1" <<'PY'
import json, sys
data = json.load(open(sys.argv[1], encoding="utf-8"))
print(data.get(sys.argv[2], ""))
PY
}
version=$(read_field version)
summary=$(read_field summary)

mkdir -p "$apps_root" "$desktop_dir"
rm -rf -- "$bundle"
mkdir -p "$bundle"
cp -- "$tmp/payload/bin/finn-pica" "$bundle/finn-pica"
chmod 0755 "$bundle/finn-pica"
cp -- "$tmp/payload/share/icons/pica.svg" "$bundle/pica.svg"
if [ -f "$tmp/payload/share/finn/apps/pica/LICENSE" ]; then
    cp -- "$tmp/payload/share/finn/apps/pica/LICENSE" "$bundle/LICENSE"
fi

cat >"$bundle/manifest.conf" <<EOF
id=pica
name=Pica
version=$version
exec=finn-pica
icon=pica.svg
category=Productivity
note=$summary
EOF

printf 'pica|Pica|%s|%s|%s|native|Productivity\n' \
    "$bundle/pica.svg" "$bundle/finn-pica" "$summary" >"$manifest_line"

cat >"$desktop_file" <<EOF
[Desktop Entry]
Type=Application
Name=Pica
Comment=$summary
Exec=$bundle/finn-pica
Icon=$bundle/pica.svg
Categories=Productivity;
EOF

printf 'installed Pica %s to %s\n' "$version" "$bundle"
printf 'next sign-in or app scan shows Pica in the launcher and Store\n'
