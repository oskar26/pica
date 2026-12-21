#!/usr/bin/env bash
# Build (release), deploy into the running finnos libvirt VM and capture a
# screenshot of a design-preview screen. All visual testing happens in the VM.
#
#   scripts/vm-test.sh <screen> [out.png]
#   PICA_NO_BUILD=1 scripts/vm-test.sh <screen> [out.png]
#
# Transport: qemu-guest-agent (scripts/guest-exec.py), virtiofs share
# (~/VMs/shared/pica-rust -> /mnt/hostshare/pica-rust) and virsh screenshot.
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
domain="${FINNOS_DOMAIN:-finnos}"
share="${PICA_VM_SHARE:-$HOME/VMs/shared/pica-rust}"
guest_dir="/tmp/pica-rust"
screen="${1:-editor}"
out="${2:-$repo/docs/screenshots/pica-$screen.png}"
gx="$repo/scripts/guest-exec.py"

if [ "${PICA_NO_BUILD:-0}" != "1" ]; then
    cargo build --release --manifest-path "$repo/Cargo.toml" --offline \
        || cargo build --release --manifest-path "$repo/Cargo.toml"
fi
[ -x "$repo/target/release/finn-pica" ] || { echo "missing release binary" >&2; exit 1; }

mkdir -p "$share" "$(dirname "$out")"
cp "$repo/target/release/finn-pica" "$share/finn-pica"
rm -rf "$share/assets"
cp -a "$repo/assets" "$share/assets"

"$gx" "$domain" "
set -e
su -s /bin/sh finn -c 'XDG_RUNTIME_DIR=/run/user/1000 systemctl --user stop pica-rust-test 2>/dev/null || true' || true
fd=0; for p in \$(pgrep -x finn-pica); do kill -9 \$p 2>/dev/null || true; fd=1; done
if [ ! -f /run/finn/login-user ]; then printf 'finn\n1000\n' > /run/finn/login-user; chmod 644 /run/finn/login-user; fi
systemctl stop finn-greeter.service 2>/dev/null || true
if ! systemctl is-active --quiet finn-shell.service; then
  /usr/local/libexec/finn-login-auth --clear-lock-state 2>/dev/null || true
  systemctl start finn-session.service 2>/dev/null || true
  systemctl start finn-shell.service 2>/dev/null || true
  sleep 10
fi
rm -rf $guest_dir && mkdir -p $guest_dir
cp -a /mnt/hostshare/pica-rust/. $guest_dir/
chown -R finn:finn $guest_dir
su -s /bin/sh finn -c 'XDG_RUNTIME_DIR=/run/user/1000 systemd-run --user --unit=pica-rust-test --collect \
  --setenv=XDG_RUNTIME_DIR=/run/user/1000 --setenv=WAYLAND_DISPLAY=/run/finn/wayland-0 \
  --setenv=GDK_BACKEND=wayland --working-directory=$guest_dir \
  -p StandardOutput=append:$guest_dir/pica.log -p StandardError=append:$guest_dir/pica.log \
  $guest_dir/finn-pica --preview $screen'
for _ in \$(seq 1 60); do pgrep -x finn-pica >/dev/null && break; sleep 0.1; done
sleep 9
pgrep -a finn-pica || { cat $guest_dir/pica.log; exit 1; }
" 40

tmp=$(mktemp --suffix=.png)
virsh -c qemu:///session screenshot "$domain" "$tmp" >/dev/null
geom=$(virsh -c qemu:///session qemu-agent-command "$domain" \
    '{"execute":"guest-exec","arguments":{"path":"/bin/sh","arg":["-c","grep finn-pica /run/finn/state/windows.tsv | tail -1"],"capture-output":true}}' \
    | python3 -c 'import base64,json,sys;print(json.load(sys.stdin)["return"]["pid"])')
python3 - "$tmp" "$out" "$geom" "$domain" <<'PY'
import base64, json, subprocess, sys, time
from PIL import Image
tmp, out, pid, domain = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
line = ""
for _ in range(50):
    res = subprocess.run(["virsh", "-c", "qemu:///session", "qemu-agent-command", domain,
                          json.dumps({"execute": "guest-exec-status", "arguments": {"pid": int(pid)}})],
                         capture_output=True, text=True, check=True)
    st = json.loads(res.stdout)["return"]
    if st.get("exited"):
        line = base64.b64decode(st.get("out-data", "")).decode().strip()
        break
    time.sleep(0.1)
parts = line.split("\t")
im = Image.open(tmp).convert("RGB")
if len(parts) >= 8:
    x, y, w, h = (int(parts[i]) for i in range(3, 7)) if False else (int(parts[3]), int(parts[4]), int(parts[5]), int(parts[6]))
    crop = im.crop((max(0, x - 10), max(0, y - 10), min(im.width, x + w + 10), min(im.height, y + h + 10)))
else:
    crop = im
crop.save(out)
print(f"wrote {out} {crop.width}x{crop.height}")
PY
rm -f "$tmp"
