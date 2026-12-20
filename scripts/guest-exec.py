#!/usr/bin/env python3
"""Run a shell command inside a running libvirt guest via qemu-guest-agent.

    apps/pica/tests/vm/guest-exec.py [DOMAIN] 'shell command' [timeout_s]

Prints the command's stdout/stderr, and the exit code on stderr. This is the
fallback access path for a guest with no reachable SSH (QEMU user-mode
networking without hostfwd), and it needs no login: the agent runs as root.

Background caveat: a command that leaves a child holding guest-exec's pipe
never reports exit; detach long-lived programs with systemd-run (see
pica-vm.sh run) or redirect every descriptor.
"""
import base64
import json
import subprocess
import sys
import time


def agent(domain, command, arguments):
    payload = json.dumps({"execute": command, "arguments": arguments})
    out = subprocess.run(["virsh", "qemu-agent-command", domain, payload],
                         capture_output=True, text=True, timeout=30)
    if out.returncode != 0:
        raise SystemExit(f"agent error: {out.stderr.strip() or out.stdout.strip()}")
    return json.loads(out.stdout)


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    if len(sys.argv) >= 3 and " " not in sys.argv[1]:
        domain, script = sys.argv[1], sys.argv[2]
        timeout = float(sys.argv[3]) if len(sys.argv) > 3 else 30.0
    else:
        domain, script = "finnos", sys.argv[1]
        timeout = float(sys.argv[2]) if len(sys.argv) > 2 else 30.0

    reply = agent(domain, "guest-exec", {
        "path": "/bin/sh",
        "arg": ["-c", script],
        "capture-output": True,
    })
    pid = reply["return"]["pid"]

    deadline = time.time() + timeout
    while time.time() < deadline:
        status = agent(domain, "guest-exec-status", {"pid": pid})["return"]
        if status.get("exited"):
            for key in ("out-data", "err-data"):
                if key in status:
                    sys.stdout.write(base64.b64decode(status[key]).decode("utf-8", "replace"))
            code = status.get("exitcode", -1)
            print(f"[exit {code}]", file=sys.stderr)
            return 0 if code == 0 else 1
        time.sleep(0.2)
    raise SystemExit("timeout waiting for command (a child may still hold the pipe)")


if __name__ == "__main__":
    sys.exit(main())
