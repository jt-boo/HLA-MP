"""Draft a chapter route from the maps' entity lumps (HM-84).

    python tools/routedraft.py MAP [MAP ...]
    python tools/routedraft.py MAP [MAP ...] --maps "<game>/game/hlvr/maps"
    python tools/routedraft.py MAP [MAP ...] --against crates/bot/routes/chapter2.route

Prints a DRAFT route in the format of crates/bot/src/route.rs, to be edited
by hand into a real one (it has never been run):

- `map` with the first map;
- per map, a `step` and a `go` at every trigger_once and trigger_autosave
  volume, in the order a player meets them: from the player start (first
  map) or the landmark the player arrives at (later maps), nearest next,
  then shortened by swapping (2-opt), ending at the level change. A trigger
  another trigger enables (its output `Enable`) always comes after it.
  The point is the volume's middle (x, y) on the floor where the lump shows
  one (the lowest thing that stands on a floor inside the volume: a prop,
  item, enemy or path corner); otherwise the volume's middle height;
- a `change` line at the level change to the next map (the next map given,
  or for the last one the next map in the campaign): the trigger's middle on
  its floor, or, when the lump shows no floor there within LANDMARK_Z units
  of the trigger's landmark (its middle may be in the air), the landmark
  with the trigger's name, so the run fires it from there (as
  chapter2.route's last line); a trigger with no name is stood in, on its
  landmark when the landmark is inside it;
- doors, buttons, puzzles and enemies near each step as `#` comments with
  their names, to be turned into fire/solve/press lines where they matter.

Volumes wider than BIG units are left out (their middle says little about
where a player walks) and listed in the map's header. --against ROUTE
prints, for each go and change point of an existing route, the nearest
draft point and how far it is, to check the draft. --maps defaults to the
game's usual Steam folder. Only entity names, classes and places are
printed, never game files.
"""
import math, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import campaign  # noqa: E402

DEFAULT_MAPS = r'C:/Program Files (x86)/Steam/steamapps/common/Half-Life Alyx/game/hlvr/maps'
POINTS = ('trigger_once', 'trigger_autosave')
BIG = 1536    # a volume wider than this is no walking point
NEAR = 512    # things this close to a step are noted under it
LANDMARK_Z = 64  # a level change's floor this far from its landmark: in the air?
NOT_FLOOR = ('npc_barnacle', 'npc_bullseye', 'npc_enemyfinder', 'npc_maker',
             'npc_template_maker', 'npc_crow')
FLOOR = ('prop_physics', 'prop_ragdoll', 'item_', 'npc_', 'path_corner',
         'info_player_start', 'info_teleport_destination', 'point_teleport')


def fmt(v):
    return ' '.join('%d' % round(x) for x in v)


def dist(a, b):
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def name_of(p):
    return p.get('targetname') or ''


def floor_in(b, ents):
    """The lowest floor-standing thing inside box b, or None."""
    lo, hi = b
    zs = []
    for p, _ in ents:
        c = str(p.get('classname', ''))
        if not c.startswith(FLOOR) or c in NOT_FLOOR:
            continue
        o = campaign.vec(p.get('origin'))
        if o and lo[0] <= o[0] <= hi[0] and lo[1] <= o[1] <= hi[1] and lo[2] - 16 <= o[2] <= hi[2]:
            zs.append(o[2])
    return min(zs) if zs else None


def stand(b, ents):
    """Where a player stands in box b: (point, on_floor)."""
    mid = [(b[0][i] + b[1][i]) / 2 for i in range(3)]
    f = floor_in(b, ents)
    return ([mid[0], mid[1], f], True) if f is not None else (mid, False)


def walk_points(ents, boxof):
    """The map's trigger_once and trigger_autosave volumes as points, and
    the ones left out as too big."""
    pts, big = [], []
    for i, (p, conns) in enumerate(ents):
        c = p.get('classname')
        if c not in POINTS:
            continue
        b = boxof(p)
        if not b:
            continue
        if max(b[1][0] - b[0][0], b[1][1] - b[0][1]) > BIG:
            big.append('%s %s' % (c, name_of(p) or fmt(campaign.vec(p.get('origin')) or [0, 0, 0])))
            continue
        at, on_floor = stand(b, ents)
        pts.append(dict(i=i, cls=c, name=name_of(p), at=at, floor=on_floor, conns=conns,
                        disabled=campaign.truthy(p.get('startdisabled'))))
    return pts, big


def precedence(pts):
    """{point index: set of point indexes that must come first}: a trigger
    that enables another comes before it."""
    by_name = {}
    for k, q in enumerate(pts):
        if q['name']:
            by_name.setdefault(q['name'], []).append(k)
    before = {k: set() for k in range(len(pts))}
    for k, q in enumerate(pts):
        for c in q['conns']:
            if c.get('m_inputName') == 'Enable':
                for t in by_name.get(c.get('m_targetName'), []):
                    if t != k:
                        before[t].add(k)
    return before


def path_len(start, order, pts, end):
    seq = [start] + [pts[k]['at'] for k in order] + ([end] if end else [])
    return sum(dist(a, b) for a, b in zip(seq, seq[1:]))


def keeps(order, before):
    seen = set()
    for k in order:
        if before[k] - seen:
            return False
        seen.add(k)
    return True


def order_points(start, pts, end=None):
    """Point indexes in walking order: nearest next (a trigger only once
    what enables it is behind), then 2-opt with start and end fixed."""
    before = precedence(pts)
    left, order, here = set(range(len(pts))), [], start
    while left:
        ready = [k for k in left if not (before[k] - set(order))] or list(left)
        k = min(ready, key=lambda k: (dist(here, pts[k]['at']), k))
        order.append(k)
        left.discard(k)
        here = pts[k]['at']
    best, better = path_len(start, order, pts, end), True
    while better:
        better = False
        for cand in moves(order):
            n = path_len(start, cand, pts, end)
            if n < best - 1e-6 and keeps(cand, before):
                order, best, better = cand, n, True
                break
    return order


def moves(order):
    """Every order one 2-opt move (reverse a run) or or-opt move (lift a
    run out and put it back elsewhere, either way round) away."""
    n = len(order)
    for i in range(n - 1):
        for j in range(i + 1, n):
            yield order[:i] + order[i:j + 1][::-1] + order[j + 1:]
    for i in range(n):
        for j in range(i + 1, n + 1):
            run, rest = order[i:j], order[:i] + order[j:]
            for k in range(len(rest) + 1):
                if k == i:
                    continue
                yield rest[:k] + run + rest[k:]
                yield rest[:k] + run[::-1] + rest[k:]


def level_change(ents, boxof, to):
    """The trigger_changelevel to map `to` as (props, box, landmark origin),
    an enabled one first, or None."""
    lms = {p.get('targetname'): campaign.vec(p.get('origin'))
           for p, _ in ents if p.get('classname') == 'info_landmark'}
    found = [(campaign.truthy(p.get('startdisabled')), k, p) for k, (p, _) in enumerate(ents)
             if p.get('classname') == 'trigger_changelevel' and p.get('map') == to]
    if not found:
        return None
    _, _, p = min(found, key=lambda t: (t[0], t[1]))
    return p, boxof(p), lms.get(p.get('landmark'))


def map_command(ents, to):
    """HM-90: the entity whose output sends `map <to>` to a
    point_clientcommand (a map the map's own logic loads, with no level
    change), as (its props, the output's delay), or None."""
    cmds = {p.get('targetname') for p, _ in ents
            if p.get('classname') == 'point_clientcommand' and p.get('targetname')}
    for p, conns in ents:
        for c in conns:
            param = ' '.join(str(c.get('m_overrideParam') or '').split())
            if (c.get('m_targetName') in cmds and c.get('m_inputName') == 'Command'
                    and param == 'map %s' % to):
                return p, float(c.get('m_flDelay') or 0)
    return None


def load_lines(ents, to):
    """The route lines for a map the map's own logic loads (`fire` and
    `load`), or None."""
    found = map_command(ents, to)
    if not found:
        return None
    p, delay = found
    name = p.get('targetname')
    note = '%s sends `map %s` %gs after it fires' % (p.get('classname'), to, delay)
    if name and p.get('classname') == 'logic_relay':
        return ['# %s' % note, 'fire host %s Trigger' % name, 'load %s' % to]
    return ['# CHECK: %s; set it off from the route' % note, '# fire host %s INPUT' % (name or '?'),
            'load %s' % to]


def change_line(ents, to, trig, b, lm):
    """The `change` line (and a comment) for trigger trig with box b."""
    name = name_of(trig)
    if b:
        at, on_floor = stand(b, ents)
        # The landmark stands where players cross in both maps; a middle with
        # no floor found, or far above or below the landmark, may be in the air.
        grounded = on_floor and (not lm or abs(at[2] - lm[2]) <= LANDMARK_Z)
        inside = lm and all(b[0][i] - 8 <= lm[i] <= b[1][i] + 8 for i in range(3))
        if not grounded and not name and inside:
            return ('# No name to fire, and no floor found in the trigger near its landmark:\n'
                    '# standing on the landmark (inside the trigger) starts it.\n'
                    'change %s %s' % (to, fmt(lm)))
        if grounded or not (name and lm):
            note = '' if grounded else '   # CHECK: no floor found near the landmark: the middle'
            return 'change %s %s%s' % (to, fmt(at), note)
    if lm and name:
        return ('# The trigger\'s middle may be in the air (no floor found there within\n'
                '# %d units of its landmark), so the run fires it from its landmark (the\n'
                '# same place in both maps).\n'
                'change %s %s %s' % (LANDMARK_Z, to, fmt(lm), name))
    return '# CHECK: no box and no landmark found for the level change to %s\n# change %s X Y Z' % (to, to)


def things(ents):
    """Doors, buttons, puzzles and enemies: (origin, label)."""
    out = []
    for p, _ in ents:
        c = str(p.get('classname', ''))
        o = campaign.vec(p.get('origin'))
        if not o:
            continue
        nm = name_of(p) or '(no name)'
        lab = None
        if c == 'prop_door_rotating_physics':
            locked = campaign.truthy(p.get('locked')) or campaign.truthy(p.get('startlocked'))
            lab = 'door %s%s' % (nm, ' (locked)' if locked else '')
        elif c in ('func_door', 'func_door_rotating'):
            lab = 'door %s (%s)' % (nm, c)
        elif c in ('func_button', 'func_physical_button'):
            lab = 'button %s' % nm
        elif c == 'info_hlvr_holo_hacking_plug':
            t = str(p.get('puzzletype', ''))
            kind = campaign.HACKS.get(int(t), 'type' + t) if t.lstrip('-').isdigit() else '?'
            lab = 'hack %s (%s)' % (nm, kind)
        elif c == 'info_hlvr_toner_port':
            lab = 'wire port %s' % nm
        elif c == 'item_combine_console':
            lab = 'console %s' % nm
        elif c in ('item_combine_tank_locker', 'item_hlvr_combine_console_tank'):
            lab = '%s %s' % (c, nm)
        elif c == 'prop_animinteractable':
            mdl = str(p.get('model', '')).replace('\\', '/').split('/')[-1].replace('.vmdl', '')
            lab = 'handle %s (%s)' % (nm, mdl or 'animinteractable')
        elif c.startswith('npc_') and c not in campaign.NOT_ENEMY:
            lab = 'enemy %s %s' % (c, nm)
        elif c in ('npc_maker', 'npc_template_maker'):
            lab = 'maker %s %s' % (nm, p.get('npctype') or p.get('templatename') or '')
        if lab:
            out.append((o, lab.rstrip()))
    return out


def draft_map(m, ents, boxof, start, start_note, to):
    """The lines for map m, and where the next map's player arrives (the
    level change's landmark), or None."""
    pts, big = walk_points(ents, boxof)
    ch = level_change(ents, boxof, to) if to else None
    end = None
    if ch and ch[1]:
        end = stand(ch[1], ents)[0]
    order = order_points(start, pts, end)
    lines = ['', '# --- %s %s' % (m, '-' * max(3, 72 - len(m))), '# from %s at %s' % (start_note, fmt(start))]
    if big:
        lines.append('# left out (wider than %d units): %s' % (BIG, ', '.join(big)))
    # Things go under the nearest step (the start counts as step 0).
    anchors = [start] + [pts[k]['at'] for k in order] + ([end] if end else [])
    near = {}
    for o, lab in things(ents):
        d, a = min((dist(o, x), n) for n, x in enumerate(anchors))
        if d <= NEAR:
            near.setdefault(a, []).append(lab)
    if near.get(0):
        lines.append('#   near the start: ' + '; '.join(sorted(set(near[0]))))
    for n, k in enumerate(order, 1):
        q = pts[k]
        label = q['cls'] + (' ' + q['name'] if q['name'] else '')
        lines.append('')
        lines.append('step %d: %s' % (n, label))
        lines.append('go %s%s%s' % (fmt(q['at']), '' if q['floor'] else '   # no floor found: middle height',
                                    '' if not q['disabled'] else '   # starts disabled'))
        for lab in sorted(set(near.get(n, []))):
            lines.append('#   near: ' + lab)
    arrive = None
    if to:
        lines.append('')
        lines.append('step level change to %s' % to)
        if ch:
            trig, b, lm = ch
            for lab in sorted(set(near.get(len(anchors) - 1, []))) if end else []:
                lines.append('#   near: ' + lab)
            lines.append(change_line(ents, to, trig, b, lm))
            arrive = (lm, trig.get('landmark'))
        elif load_lines(ents, to):
            lines.extend(load_lines(ents, to))
        else:
            lines.append('# CHECK: %s has no trigger_changelevel to %s (a `map` command or a'
                         ' script loads it?)' % (m, to))
            lines.append('# change %s X Y Z' % to)
    return lines, arrive


def draft(maps, load):
    """The whole draft for maps (in order). load(map) gives (ents, boxof)."""
    order = [m for _, _, ms in campaign.CHAPTERS for m in ms]
    out = ['# DRAFT route for %s, made by tools/routedraft.py from the maps\'' % ', '.join(maps),
           '# entity lumps. It has never been run: check every point, merge steps,',
           '# and turn the doors, puzzles and enemies noted under the steps into',
           '# fire/solve/press lines. The format is in crates/bot/src/route.rs.',
           '', 'map %s' % maps[0]]
    arrive = None
    for n, m in enumerate(maps):
        ents, boxof = load(m)
        if n + 1 < len(maps):
            to = maps[n + 1]
        else:
            i = order.index(m) if m in order else -1
            to = order[i + 1] if 0 <= i < len(order) - 1 else None
        if arrive and arrive[0]:
            start, note = arrive[0], 'landmark %s' % arrive[1]
        else:
            starts = [p for p, _ in ents if p.get('classname') == 'info_player_start']
            on = [p for p in starts if not campaign.truthy(p.get('startdisabled'))] or starts
            o = campaign.vec(on[0].get('origin')) if on else None
            start, note = (o, 'info_player_start') if o else ([0, 0, 0], 'nowhere (no player start found)')
        lines, arrive = draft_map(m, ents, boxof, start, note, to)
        if arrive and arrive[0] and n + 1 < len(maps):
            # The landmark has the same name in the next map; its place there.
            nents, _ = load(maps[n + 1])
            there = [campaign.vec(p.get('origin')) for p, _ in nents
                     if p.get('classname') == 'info_landmark' and p.get('targetname') == arrive[1]]
            arrive = (there[0], arrive[1]) if there and there[0] else arrive
        out += lines
    return '\n'.join(out) + '\n'


def route_points(text):
    """(line number, verb, point) for each go and change line of a route."""
    out = []
    for n, raw in enumerate(text.splitlines(), 1):
        w = raw.split('#')[0].split()
        if len(w) >= 4 and w[0] == 'go':
            out.append((n, 'go', [float(x) for x in w[1:4]]))
        elif len(w) >= 5 and w[0] == 'change':
            out.append((n, 'change ' + w[1], [float(x) for x in w[2:5]]))
    return out


def compare(route_text, draft_text):
    """For each of the route's go/change points, the nearest draft point."""
    mine = route_points(draft_text)
    rows = []
    for n, verb, p in route_points(route_text):
        d, ln, q = min((dist(p, q), ln, q) for ln, _, q in mine) if mine else (float('inf'), 0, p)
        rows.append('%-5s %-30s %-18s nearest draft line %-4d %-18s %6.0f units' % (
            n, verb, fmt(p), ln, fmt(q), d))
    return rows


def main():
    args = sys.argv[1:]
    folder, against = DEFAULT_MAPS, None
    for flag in ('--maps', '--against'):
        if flag in args:
            i = args.index(flag)
            if flag == '--maps':
                folder = args[i + 1]
            else:
                against = args[i + 1]
            del args[i:i + 2]
    if not args:
        print(__doc__)
        return 2
    cache = {}

    def load(m):
        if m not in cache:
            path = os.path.join(folder, m + '.vpk')
            ents, phys = campaign.read(path)
            cache[m] = (ents, lambda p, path=path, phys=phys: campaign.box(path, phys, p))
        return cache[m]

    text = draft(args, load)
    if against:
        rows = compare(open(against, encoding='utf-8').read(), text)
        print('\n'.join(rows))
        close = sum(1 for r in rows if float(r.split()[-2]) <= 64)
        print('%d of %d route points within 64 units of a draft point' % (close, len(rows)))
    else:
        sys.stdout.write(text)
    return 0


if __name__ == '__main__':
    sys.exit(main())
