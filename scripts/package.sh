#!/usr/bin/env bash
# Build, validate and verify the Pica .finnapp archive.
#
# Usage:
#   scripts/package.sh [--unsigned | --key <priv.pem>] [options]
#
# Options:
#   --bin <path>         Compiled finn-pica executable (default: target/release/finn-pica)
#   --output-dir <dir>   Archive directory (default: <repo>/dist)
#   --key <priv.pem>     Sign with an Ed25519 private key
#   --pubkey <pub.pem>   Public key for verify (default: keys/vox-icari.pub.pem)
#   --arch <arch>        Target architecture (default: host)
#   --unsigned           Unsigned development archive
#   --check              Resolve and print the plan, then stop
set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd -- "$script_dir/.." && pwd)
sdk="$repo/tools/finn-sdk"
manifest="$repo/finn-app.json"
icon="$repo/assets/icons/pica.svg"
license="$repo/LICENSE"

binary=""
out_dir="$repo/dist"
key=""
pubkey=""
arch=""
unsigned=0
check_only=0

die() { printf 'package.sh: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --bin) [ $# -ge 2 ] || die "--bin needs a value"; binary=$2; shift 2 ;;
        --output-dir) [ $# -ge 2 ] || die "--output-dir needs a value"; out_dir=$2; shift 2 ;;
        --key) [ $# -ge 2 ] || die "--key needs a value"; key=$2; shift 2 ;;
        --pubkey) [ $# -ge 2 ] || die "--pubkey needs a value"; pubkey=$2; shift 2 ;;
        --arch) [ $# -ge 2 ] || die "--arch needs a value"; arch=$2; shift 2 ;;
        --unsigned) unsigned=1; shift ;;
        --check) check_only=1; shift ;;
        -h|--help) sed -n '2,17p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

command -v python3 >/dev/null || die "python3 is required"
command -v zstd >/dev/null || die "zstd is required"
for f in "$sdk" "$manifest" "$icon" "$license"; do
    [ -f "$f" ] || die "missing file: $f"
done

if [ -z "$binary" ]; then
    binary="$repo/target/release/finn-pica"
    [ -f "${binary}.exe" ] || true
fi
[ -f "$binary" ] || die "no compiled finn-pica binary at $binary (run scripts/build.sh first)"
[ "$unsigned" -eq 1 ] && [ -n "$key" ] && die "pass either --unsigned or --key"

version=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["version"])' "$manifest")
app_id=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["id"])' "$manifest")
arch="${arch:-$(uname -m)}"
out="$out_dir/$app_id-$version-$arch.finnapp"

if [ -z "$key" ] && [ "$unsigned" -eq 0 ]; then
    unsigned=1
    printf 'package.sh: no --key given, building an unsigned archive\n' >&2
fi
if [ -z "$pubkey" ]; then
    for candidate in "$repo/keys/vox-icari.pub.pem" "${key%.key.pem}.pub.pem"; do
        if [ -n "$key" ] && [ -f "$candidate" ]; then pubkey=$candidate; break; fi
    done
fi

printf 'manifest:  %s (%s %s)\n' "$manifest" "$app_id" "$version"
printf 'binary:    %s\n' "$binary"
printf 'output:    %s\n' "$out"
printf 'signature: %s\n' "$([ -n "$key" ] && printf 'ed25519 (%s)' "$key" || printf 'unsigned dev archive')"
if [ "$check_only" -eq 1 ]; then
    printf 'check:     plan resolved; nothing packaged\n'
    exit 0
fi

stage=$(mktemp -d "${TMPDIR:-/tmp}/pica-finnapp.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
cp -- "$manifest" "$stage/finn-app.json"
cp -- "$icon" "$stage/pica.svg"
cp -- "$license" "$stage/LICENSE"
cp -- "$binary" "$stage/finn-pica"
chmod 0755 "$stage/finn-pica"

python3 "$sdk" validate "$stage" --strict

mkdir -p -- "$out_dir"
package_args=(package "$stage" --output "$out" --arch "$arch")
if [ -n "$key" ]; then
    package_args+=(--key "$key")
else
    package_args+=(--unsigned)
fi
python3 "$sdk" "${package_args[@]}"

verify_args=(verify "$out")
if [ -n "$key" ] && [ -n "$pubkey" ] && [ -f "$pubkey" ]; then
    verify_args+=(--pubkey "$pubkey")
else
    verify_args+=(--allow-unsigned)
fi
python3 "$sdk" "${verify_args[@]}"

python3 - "$out" "${app_id}-icon" <<'PY'
import io, json, subprocess, sys, tarfile

archive = sys.argv[1]
names = []
with tarfile.open(archive, "r:") as outer:
    names = outer.getnames()
    unexpected = [n for n in names if n not in {"manifest.json", "payload.tar.zst", "manifest.sig"}]
    if unexpected:
        sys.exit(f"payload check: unexpected outer member(s): {unexpected}")
    manifest = json.load(outer.extractfile("manifest.json"))
    payload = outer.extractfile("payload.tar.zst").read()

raw = subprocess.run(["zstd", "-q", "-d", "-c", "-"], input=payload,
                     capture_output=True, check=True).stdout
with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as inner:
    entries = inner.getnames()

forbidden = ("test", "fixtures", "credentials", ".env", "assets/fonts", "screenshots")
bad = [e for e in entries if any(word in e for word in forbidden)]
if bad:
    sys.exit(f"payload check: forbidden path(s) in payload: {bad}")
if not all(e.startswith(("bin/", "share/")) for e in entries):
    sys.exit(f"payload check: payload paths must live under bin/ or share/: {entries}")

exe = manifest["executable"].rsplit("/", 1)[-1]
expected = {
    f"bin/{exe}",
    "share/icons/pica.svg",
    "share/finn/apps/pica/LICENSE",
}
missing = sorted(expected - set(entries))
if missing:
    sys.exit(f"payload check: missing payload file(s): {missing}")

print(f"payload check: OK ({len(entries)} file(s), no tests or credentials)")
print(f"  manifest.json: {manifest['id']} {manifest['version']} "
      f"({manifest['package']['arch']}, signed={manifest['package']['signed']})")
print("  files: " + ", ".join(sorted(entries)))
PY

( cd -- "$out_dir" && sha256sum -- "$(basename -- "$out")" >"$(basename -- "$out").sha256" )
printf 'archive checksum: '
awk '{print $1}' "$out.sha256"
printf 'packaged %s\n' "$out"
