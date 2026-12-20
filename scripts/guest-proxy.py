#!/usr/bin/env python3
"""Guest-side TCP proxy: 127.0.0.1:8088 -> host WordPress bed at 10.0.2.2:8088.

Pica accepts an http:// site URL only for 127.0.0.1/localhost/[::1]. QEMU
user-mode networking reaches the host at 10.0.2.2, which that rule rejects, so
this proxy gives the guest a localhost listener that forwards to the host.
The test bed's siteurl is http://127.0.0.1:8088, so absolute media, avatar and
site-icon URLs in REST responses also resolve through it.

Runs inside the VM; needs no packages beyond python3. Start it detached, e.g.

    setsid nohup python3 /tmp/pica-run/guest-proxy.py >/tmp/proxy.log 2>&1 &

This is test scaffolding, never part of the OS image.
"""
import socket
import threading

LISTEN = ("127.0.0.1", 8088)
TARGET = ("192.168.178.1", 8089)


def pipe(src, dst):
    try:
        while True:
            data = src.recv(65536)
            if not data:
                break
            dst.sendall(data)
    except OSError:
        pass
    finally:
        try:
            dst.shutdown(socket.SHUT_WR)
        except OSError:
            pass


def handle(client):
    try:
        upstream = socket.create_connection(TARGET, 10)
    except OSError:
        client.close()
        return
    threading.Thread(target=pipe, args=(client, upstream), daemon=True).start()
    pipe(upstream, client)
    client.close()
    upstream.close()


def main():
    server = socket.socket()
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(LISTEN)
    server.listen(64)
    print(f"pica test-bed proxy {LISTEN} -> {TARGET}", flush=True)
    while True:
        client, _ = server.accept()
        threading.Thread(target=handle, args=(client,), daemon=True).start()


if __name__ == "__main__":
    main()
