#!/usr/bin/env bash
# Live test against the local WordPress test bed inside the finnos VM.
# Logs in through the real UI (QMP keyboard events), checks the article list
# and creates + uploads a draft.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
domain="${FINNOS_DOMAIN:-finnos}"
share="${PICA_VM_SHARE:-$HOME/VMs/shared/pica-rust}"
guest=/tmp/pica-rust
gx="$repo/scripts/guest-exec.py"
type="$repo/scripts/vm-type.py"
pwfile="${PICA_APP_PW_FILE:-/tmp/pica-app-pw.txt}"
[ -s "$pwfile" ] || { echo "missing app password file $pwfile" >&2; exit 1; }

mkdir -p "$share"
cp "$repo/target/release/finn-pica" "$share/finn-pica"
rm -rf "$share/assets" && cp -a "$repo/assets" "$share/assets"
cp "$repo/scripts/guest-proxy.py" "$share/guest-proxy.py"
cp "$pwfile" "$share/pw.txt"

"$gx" "$domain" "
set -e
for p in \$(pgrep -x finn-pica); do kill -9 \$p 2>/dev/null || true; done
if [ ! -f /run/finn/login-user ]; then printf 'finn\n1000\n' > /run/finn/login-user; chmod 644 /run/finn/login-user; fi
systemctl stop finn-greeter.service 2>/dev/null || true
if ! systemctl is-active --quiet finn-shell.service; then
  /usr/local/libexec/finn-login-auth --clear-lock-state 2>/dev/null || true
  systemctl start finn-session.service 2>/dev/null || true
  systemctl start finn-shell.service 2>/dev/null || true
  sleep 10
fi
su -s /bin/sh finn -c 'XDG_RUNTIME_DIR=/run/user/1000 systemctl --user reset-failed pica-live 2>/dev/null || true; XDG_RUNTIME_DIR=/run/user/1000 systemctl --user stop pica-live 2>/dev/null || true' || true
sleep 0.5
rm -rf $guest && mkdir -p $guest
cp -a /mnt/hostshare/pica-rust/. $guest/
chmod 600 $guest/pw.txt
chown -R finn:finn $guest
if [ -f /tmp/gp.pid ]; then kill \$(cat /tmp/gp.pid) 2>/dev/null || true; fi
setsid nohup /usr/bin/python3 $guest/guest-proxy.py >/tmp/pica-proxy.log 2>&1 </dev/null &
echo \$! > /tmp/gp.pid
sleep 1
curl -sS -m 5 -o /dev/null -w 'proxy http %{http_code}\n' http://127.0.0.1:8088/wp-json/
su -s /bin/sh finn -c 'XDG_RUNTIME_DIR=/run/user/1000 systemd-run --user --unit=pica-live --collect \
  --setenv=XDG_RUNTIME_DIR=/run/user/1000 --setenv=WAYLAND_DISPLAY=/run/finn/wayland-0 \
  --setenv=GDK_BACKEND=wayland --working-directory=$guest /tmp/pica-rust/finn-pica'
sleep 5
pgrep -a finn-pica
" 40

shot() {
    local out="$1"
    tmp=$(mktemp --suffix=.png)
    virsh -c qemu:///session screenshot "$domain" "$tmp" >/dev/null
    python3 - "$tmp" "$repo/$out" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
im.crop((150, 4, 1770, 1024)).save(sys.argv[2])
print("shot", sys.argv[2])
PY
    rm -f "$tmp"
}

shot docs/screenshots/pica-live-login.png
"$type" --key ctrl+a --key backspace >/dev/null
"$type" --layout de 'http://127.0.0.1:8088' >/dev/null
"$type" --key Tab >/dev/null
"$type" --layout de 'pica_admin' >/dev/null
"$type" --key Tab >/dev/null
"$type" --secret-file "$pwfile" >/dev/null
sleep 1
"$type" --key Return >/dev/null
sleep 1
# Enter can land before the async sign-in handler attaches on a fresh build;
# click the primary button as the deterministic path.
"$repo/scripts/vm-click.py" 960 720 >/dev/null
sleep 6
"$gx" finnos 'pgrep -a finn-pica; cat /run/finn/state/windows.tsv | tail -2' 15 || true
shot docs/screenshots/pica-live-main.png
"$type" --key ctrl+n >/dev/null
sleep 1
"$type" --layout de 'VM Live Test' >/dev/null
sleep 1
"$type" --key ctrl+s >/dev/null
sleep 5
shot docs/screenshots/pica-live-saved.png
echo "live test UI steps done"
