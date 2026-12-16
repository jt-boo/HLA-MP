"""Drive a desktop game through a running launch's command port (HM-346).

Start the launch with `--command-port N` (127.0.0.1 only), then:

    python tools/game_cmd.py --port N send "getpos" [--wait 1] [--match TEXT]
                                                                any console line; prints what the game says
    python tools/game_cmd.py --port N where                      this player's position and view
    python tools/game_cmd.py --port N others                     where the other players' avatars are drawn
    python tools/game_cmd.py --port N goto [SLOT] [--dist 80]    stand in front of another player, facing them
    python tools/game_cmd.py --port N face [SLOT]                turn to look at another player
    python tools/game_cmd.py --port N move FWD [RIGHT [UP]]      move by game units, along the view
    python tools/game_cmd.py --port N turn YAW [PITCH]           turn by degrees (left is positive)

goto, move and turn use setpos and setang, which need sv_cheats: they turn it
on in the game they drive. Use them on a desktop test player's game only,
never on a game someone is playing in VR. No window focus is needed or taken.
"""
import argparse
import math
import re
import socket
import sys
import time

EYE = 64.0  # standing eye height above the feet, in game units
# getpos answers with the eyes; setpos takes the feet (measured in HM-346).

SETPOS = re.compile(
    r"setpos(?:_exact)?\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)"
    r"\s*;\s*setang(?:_exact)?\s+(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)")
AVATAR = re.compile(r"\bAVATAR\b.*?\bslot=(\d+)\b.*?\bhead=(\S+)")


def parse_getpos(lines):
    """(x, y, z, pitch, yaw, roll) from getpos's answer, or None."""
    for line in lines:
        m = SETPOS.search(line)
        if m:
            return tuple(float(v) for v in m.groups())
    return None


def parse_avatars(lines):
    """{slot: (x, y, z, pitch, yaw, roll)} of each avatar's head from hlamp_dump."""
    out = {}
    for line in lines:
        m = AVATAR.search(line)
        if m and m.group(2) != "none":
            vals = [float(v) for v in m.group(2).split(",")]
            if len(vals) == 6:
                out[int(m.group(1))] = tuple(vals)
    return out


def in_front_of(head, dist):
    """Feet position `dist` in front of a head pose, and the view that faces it."""
    x, y, z, _, yaw, _ = head
    r = math.radians(yaw)
    fx, fy = x + dist * math.cos(r), y + dist * math.sin(r)
    fz = z - EYE
    return (fx, fy, fz), look_at((fx, fy, fz + EYE), (x, y, z))


def look_at(eye, target):
    """(pitch, yaw) that look from `eye` to `target` (Source: pitch down is positive)."""
    dx, dy, dz = (target[i] - eye[i] for i in range(3))
    yaw = math.degrees(math.atan2(dy, dx))
    pitch = -math.degrees(math.atan2(dz, math.hypot(dx, dy)))
    return pitch, yaw


def moved(pos, view, fwd, right, up):
    """Feet position moved along the view's yaw."""
    r = math.radians(view[1])
    x = pos[0] + fwd * math.cos(r) + right * math.sin(r)
    y = pos[1] + fwd * math.sin(r) - right * math.cos(r)
    return (x, y, pos[2] + up)


class Port:
    def __init__(self, port):
        self.s = socket.create_connection(("127.0.0.1", port), timeout=5)
        self.buf = b""

    def ask(self, line, wait=0.6):
        """Send one console line; return the game's console lines for `wait` seconds."""
        self.s.sendall((line.strip() + "\n").encode())
        end, lines = time.time() + wait, []
        while time.time() < end:
            self.s.settimeout(max(0.01, end - time.time()))
            try:
                data = self.s.recv(65536)
            except socket.timeout:
                break
            if not data:
                break
            self.buf += data
            *done, self.buf = self.buf.split(b"\n")
            lines += [d.decode("utf-8", "replace").rstrip("\r") for d in done]
        return lines


def setpos_line(pos, view):
    return ("sv_cheats 1;setpos %.1f %.1f %.1f;setang %.1f %.1f 0"
            % (pos[0], pos[1], pos[2], view[0], view[1]))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--port", type=int, required=True, help="the launch's --command-port")
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("send")
    s.add_argument("line")
    s.add_argument("--wait", type=float, default=1.0)
    s.add_argument("--match", help="print only lines holding this text")
    sub.add_parser("where")
    sub.add_parser("others")
    g = sub.add_parser("goto")
    g.add_argument("slot", nargs="?", type=int)
    g.add_argument("--dist", type=float, default=80.0)
    f = sub.add_parser("face")
    f.add_argument("slot", nargs="?", type=int)
    m = sub.add_parser("move")
    m.add_argument("fwd", type=float)
    m.add_argument("right", type=float, nargs="?", default=0.0)
    m.add_argument("up", type=float, nargs="?", default=0.0)
    t = sub.add_parser("turn")
    t.add_argument("yaw", type=float)
    t.add_argument("pitch", type=float, nargs="?", default=0.0)
    a = ap.parse_args()

    p = Port(a.port)

    def me():
        """(eyes, (pitch, yaw)) from getpos."""
        got = parse_getpos(p.ask("getpos"))
        if got is None:
            sys.exit("no answer to getpos (is the game in a map?)")
        return got[:3], got[3:5]

    def other(slot):
        avs = parse_avatars(p.ask("hlamp_dump"))
        if not avs:
            sys.exit("no other player drawn in this game")
        if slot is None:
            slot = min(avs)
        if slot not in avs:
            sys.exit("no avatar in slot %d (have %s)" % (slot, sorted(avs)))
        return avs[slot]

    if a.cmd == "send":
        for line in p.ask(a.line, a.wait):
            if a.match is None or a.match in line:
                print(line)
    elif a.cmd == "where":
        eyes, view = me()
        print("eyes %.1f %.1f %.1f  view pitch %.1f yaw %.1f" % (*eyes, *view))
    elif a.cmd == "others":
        for slot, h in sorted(parse_avatars(p.ask("hlamp_dump")).items()):
            print("slot %d head %.1f %.1f %.1f  yaw %.1f" % (slot, h[0], h[1], h[2], h[4]))
    elif a.cmd == "goto":
        pos, view = in_front_of(other(a.slot), a.dist)
        p.ask(setpos_line(pos, view), 0.3)
        print("at %.1f %.1f %.1f facing yaw %.1f" % (*pos, view[1]))
    elif a.cmd == "face":
        head = other(a.slot)
        eyes, _ = me()
        view = look_at(eyes, head[:3])
        p.ask("setang %.1f %.1f 0" % view, 0.3)
        print("facing pitch %.1f yaw %.1f" % view)
    elif a.cmd == "move":
        eyes, view = me()
        to = moved((eyes[0], eyes[1], eyes[2] - EYE), view, a.fwd, a.right, a.up)
        p.ask(setpos_line(to, view), 0.3)
        print("at %.1f %.1f %.1f" % to)
    elif a.cmd == "turn":
        _, view = me()
        to = (max(-89.0, min(89.0, view[0] + a.pitch)), (view[1] + a.yaw + 180) % 360 - 180)
        p.ask("setang %.1f %.1f 0" % to, 0.3)
        print("facing pitch %.1f yaw %.1f" % to)


if __name__ == "__main__":
    main()
