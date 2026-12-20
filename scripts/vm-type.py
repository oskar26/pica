#!/usr/bin/env python3
"""Type text into the focused finnos VM window (QMP keyboard events).

    apps/pica/tests/vm/vm-type.py 'http://127.0.0.1:8088'
    apps/pica/tests/vm/vm-type.py --layout de 'hallo:welt'
    apps/pica/tests/vm/vm-type.py --login pica_admin
    apps/pica/tests/vm/vm-type.py --app-password pica_admin   # secret, not echoed
    apps/pica/tests/vm/vm-type.py --key ctrl+a --key backspace

Secrets: --app-password reads apps/pica/tests/wordpress/fixtures/export/
credentials.json itself and never prints the value, so a command line in a
transcript cannot leak it.

Each character is a separate QMP `input-send-event` key down/up pair, and a
shifted character presses shift first and releases it after the letter. virsh
send-key's "all codes at once" chord produced lowercase letters for uppercase
input (shift release raced the key), which silently corrupted passwords.

Layout: the guest keymap comes from `kb_layout` in /var/lib/finn/settings
(the VM ships `de`). Punctuation differs; letters/digits do not.
"""
import json
import os
import subprocess
import sys
import time

DOMAIN = "finnos"
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../../.."))
CREDENTIALS = os.path.join(REPO, "apps/pica/tests/wordpress/fixtures/export/credentials.json")

# char -> (QMP QKeyCode, needs_shift)
COMMON = {" ": ("spc", False), ".": ("dot", False), ",": ("comma", False)}
PUNCT = {
    "us": {"-": ("minus", False), "_": ("minus", True), ":": ("semicolon", True),
           "/": ("slash", False), "=": ("equal", False), "@": ("2", True),
           "?": ("slash", True), "!": ("1", True), "'": ("apostrophe", False),
           '"': ("apostrophe", True), "+": ("equal", True)},
    # de-DE: '-' is on the physical slash key, ':' is Shift+'.', '_' is Shift+'-'
    "de": {"-": ("slash", False), "_": ("slash", True), ":": ("dot", True),
           "/": ("7", True), "=": ("0", True), "?": ("minus", True),
           "!": ("1", True), "'": ("number", False), "+": ("bracket_right", False)},
}


def qmp(payload):
    out = subprocess.run(["virsh", "qemu-monitor-command", DOMAIN, json.dumps(payload)],
                         capture_output=True, text=True, timeout=30)
    if out.returncode != 0:
        raise SystemExit(out.stderr.strip() or out.stdout.strip())


def key_event(name, down):
    return {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": name}}}


def send_key(name, shift=False, delay=0.08):
    if shift:
        qmp({"execute": "input-send-event", "arguments": {"events": [key_event("shift", True)]}})
        time.sleep(delay)
    qmp({"execute": "input-send-event",
         "arguments": {"events": [key_event(name, True), key_event(name, False)]}})
    if shift:
        time.sleep(delay)
        qmp({"execute": "input-send-event", "arguments": {"events": [key_event("shift", False)]}})


def key_for(ch, layout):
    if ch.isalpha():
        # QKeyCode names are physical positions labelled for US QWERTY. On a
        # de-DE keymap Y and Z are physically swapped, so the password text
        # needs the opposite physical key to produce the same letter.
        name = ch.lower()
        if layout == "de" and name in "yz":
            name = "z" if name == "y" else "y"
        return (name, ch.isupper())
    if ch.isdigit():
        return (ch, False)
    if ch in PUNCT[layout]:
        return PUNCT[layout][ch]
    if ch in COMMON:
        return COMMON[ch]
    raise SystemExit(f"vm-type: no {layout} key mapping for {ch!r}")


def type_text(text, layout, delay=0.28):
    for ch in text:
        name, shift = key_for(ch, layout)
        send_key(name, shift)
        time.sleep(delay)


def credential(login):
    with open(CREDENTIALS) as fh:
        data = json.load(fh)
    for entry in data.get("application_passwords", []):
        if entry.get("login") == login:
            return entry["password"]
    raise SystemExit(f"vm-type: no application password for {login}")


def chord(spec):
    alias = {"ctrl": "ctrl", "shift": "shift", "alt": "alt"}
    names = []
    for part in spec.split("+"):
        names.append(alias.get(part.lower(), part.lower()))
    for name in names:
        qmp({"execute": "input-send-event", "arguments": {"events": [key_event(name, True)]}})
        time.sleep(0.02)
    for name in reversed(names):
        qmp({"execute": "input-send-event", "arguments": {"events": [key_event(name, False)]}})
        time.sleep(0.02)


def main():
    args = sys.argv[1:]
    if not args:
        raise SystemExit(__doc__)
    layout = "de"
    if "--layout" in args:
        i = args.index("--layout")
        layout = args[i + 1]
        del args[i:i + 2]
    if not args:
        raise SystemExit(__doc__)
    if args[0] == "--login":
        type_text(args[1], layout)
    elif args[0] == "--app-password":
        type_text(credential(args[1]), layout)
    elif args[0] == "--secret-file":
        with open(args[1]) as fh:
            type_text(fh.read().strip(), layout)
    elif "--key" in args:
        i = 0
        while i < len(args):
            if args[i] != "--key" or i + 1 >= len(args):
                raise SystemExit("vm-type: --key needs a chord")
            chord(args[i + 1])
            time.sleep(0.1)
            i += 2
    else:
        type_text(" ".join(args), layout)
    print("typed")


if __name__ == "__main__":
    main()
