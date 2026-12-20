#!/usr/bin/env python3
"""Inject an absolute pointer click into the finnos VM (QEMU usb-tablet).

    apps/pica/tests/vm/vm-click.py X Y            # physical output pixels
    apps/pica/tests/vm/vm-click.py X Y --right
    apps/pica/tests/vm/vm-click.py X Y --move-only

Coordinates are physical pixels of the 1920x1080 output (multiply logical
Wayland coordinates by QT_SCALE_FACTOR 1.25). QEMU takes 0..0x7FFF, so the
values are scaled here. The click goes through the same libinput seat path as
a physical mouse button, so it reaches the compositor and the focused app.
"""
import json
import subprocess
import sys
import time


def qmp(domain, payload):
    out = subprocess.run(["virsh", "qemu-monitor-command", domain, json.dumps(payload)],
                         capture_output=True, text=True, timeout=30)
    if out.returncode != 0:
        raise SystemExit(out.stderr.strip() or out.stdout.strip())
    return out.stdout


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    flags = {a for a in sys.argv[1:] if a.startswith("--")}
    if len(args) != 2:
        raise SystemExit(__doc__)
    x, y = float(args[0]), float(args[1])
    domain = "finnos"
    ax = max(0, min(0x7FFF, round(x / 1920.0 * 0x7FFF)))
    ay = max(0, min(0x7FFF, round(y / 1080.0 * 0x7FFF)))

    # Clear a button that a previous dropped release left logically down: the
    # compositor then ignores every later press (observed under llvmpipe).
    qmp(domain, {"execute": "input-send-event",
                 "arguments": {"events": [{"type": "btn",
                                           "data": {"down": False, "button": "left"}}]}})
    time.sleep(0.05)
    move = [{"type": "abs", "data": {"axis": "x", "value": ax}},
            {"type": "abs", "data": {"axis": "y", "value": ay}}]
    qmp(domain, {"execute": "input-send-event", "arguments": {"events": move}})
    # Let the compositor process motion/enter in its own frame before pressing;
    # a press batched with the move is sometimes dropped (no pointer enter yet).
    time.sleep(0.20)
    if "--move-only" not in flags:
        button = "right" if "--right" in flags else "left"
        # Press and release must be separate QMP calls. Sending both in one
        # batch delivers the press (focus changes) but the client never sees a
        # MouseArea click, because the release lands in the same event batch.
        qmp(domain, {"execute": "input-send-event",
                     "arguments": {"events": [{"type": "btn",
                                               "data": {"down": True, "button": button}}]}})
        time.sleep(0.20)
        qmp(domain, {"execute": "input-send-event",
                     "arguments": {"events": [{"type": "btn",
                                               "data": {"down": False, "button": button}}]}})
    print(f"pointer {x},{y} -> {ax},{ay}{'' if '--move-only' in flags else ' click'}")


if __name__ == "__main__":
    main()
