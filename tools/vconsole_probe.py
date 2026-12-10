"""A small VConsole client for checking Half-Life: Alyx without a headset.

Connects to the game's VConsole port (default 127.0.0.1:29000; the game must be
started with -vconsole), prints every console line it receives, can send
console commands, and can wait for a line matching a pattern.

    python tools/vconsole_probe.py [--port 29000] [--connect-timeout 120]
        [--send "cmd"]... [--wait REGEX] [--timeout 180] [--log FILE] [--dump]

Exit code: 0 when --wait matched (or no --wait and the time ran out normally),
1 when --wait never matched, 2 when it could not connect.

See docs/research/testing-without-vr.md for what the game sends.
"""
import argparse
import re
import socket
import struct
import sys
import time

HEADER = 12  # type(4) version(4) length(2, whole packet) handle(2), big-endian


def cmnd(text, version=0x00D30000):
    payload = text.encode("utf-8") + b"\0"
    return b"CMND" + struct.pack(">IHH", version, HEADER + len(payload), 0) + payload


def prnt_text(payload):
    # PRNT: 28 bytes of fields (channel id, colour, ...) then NUL-terminated text.
    return payload[28:].split(b"\0", 1)[0].decode("utf-8", "replace")


def connect(port, timeout):
    end = time.time() + timeout
    while True:
        try:
            s = socket.create_connection(("127.0.0.1", port), timeout=5)
            s.settimeout(1.0)
            return s
        except OSError:
            if time.time() > end:
                return None
            time.sleep(1)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=29000)
    ap.add_argument("--connect-timeout", type=float, default=120)
    ap.add_argument("--send", action="append", default=[])
    ap.add_argument("--send-delay", type=float, default=0.5)
    ap.add_argument("--wait", help="regex; stop with exit 0 once a console line matches")
    ap.add_argument("--timeout", type=float, default=60)
    ap.add_argument("--log", help="also append every line to this file")
    ap.add_argument("--dump", action="store_true", help="print non-PRNT packets too")
    a = ap.parse_args()

    s = connect(a.port, a.connect_timeout)
    if s is None:
        print(f"could not connect to 127.0.0.1:{a.port}", file=sys.stderr)
        return 2
    print(f"connected to 127.0.0.1:{a.port}", flush=True)
    log = open(a.log, "a", encoding="utf-8") if a.log else None
    pat = re.compile(a.wait) if a.wait else None
    pending = list(a.send)
    next_send = time.time() + 1.0
    end = time.time() + a.timeout

    buf_sock = _Reader(s)
    while time.time() < end:
        if pending and time.time() >= next_send:
            cmd = pending.pop(0)
            s.sendall(cmnd(cmd))
            print(f">>> {cmd}", flush=True)
            next_send = time.time() + a.send_delay
        pkt = buf_sock.poll()
        if pkt is False:
            print("connection closed by the game", flush=True)
            break
        if pkt is None:
            continue
        ptype, version, payload = pkt
        if ptype == "PRNT":
            text = prnt_text(payload)
            for line in text.splitlines() or [""]:
                print(line, flush=True)
                if log:
                    log.write(line + "\n")
                    log.flush()
                if pat and pat.search(line):
                    print(f"=== matched {a.wait!r}", flush=True)
                    return 0
        elif a.dump:
            print(f"[{ptype} v={version:#010x} {len(payload)}B] {payload[:80]!r}", flush=True)
    return 1 if pat else 0


class _Reader:
    """Non-blocking-ish packet reader: poll() gives a packet, None (nothing yet) or False (closed)."""

    def __init__(self, sock):
        self.sock = sock
        self.buf = b""

    def poll(self):
        pkt = self._take()
        if pkt:
            return pkt
        try:
            chunk = self.sock.recv(65536)
        except socket.timeout:
            return None
        if not chunk:
            return False
        self.buf += chunk
        return self._take()

    def _take(self):
        if len(self.buf) < HEADER:
            return None
        ptype = self.buf[0:4].decode("ascii", "replace")
        version, length, _h = struct.unpack(">IHH", self.buf[4:12])
        if length < HEADER:
            raise ValueError(f"bad packet length {length} for {ptype}")
        if len(self.buf) < length:
            return None
        payload = self.buf[HEADER:length]
        self.buf = self.buf[length:]
        return ptype, version, payload


if __name__ == "__main__":
    sys.exit(main())
