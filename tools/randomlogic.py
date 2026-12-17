"""Lists the map logic that picks at random, map by map (HM-63).

A random pick in map logic (a logic_case sent PickRandom or
PickRandomShuffle, a logic_random_outputs, a logic_timer with a random
interval, a map script that calls RandomInt/RandomFloat) gives a different
answer in each game. HLA-MP lets only the host's game pick: a client's game
removes its random choosers at map load (rule 4), and what the host's pick
changes in shared entities arrives as state. This tool reads the maps'
entity lumps (as tools/entlump.py does) and prints, for each map:

    CHOOSER <class> <name> <inputs it is sent>   picks at random
    FEED <name> <output> -> <chooser>             what makes it pick
    TIMER <name> random=<lo>..<hi>                a random-interval timer
    SCRIPT <entity> <script> [random]             a map script (random when
                                                  the map's .vpk holds it and
                                                  it calls Random*)

    python tools/randomlogic.py "<game>/game/hlvr/maps" [map ...]
    python tools/randomlogic.py "<game>/game/hlvr/maps" --lua

--lua prints the RANDOM_LOGIC table the addon keeps (hlamp_world.lua):
the choosers a client removes, and the feeds a client reports, by map.
Only entity names are printed, never game files.
"""
import os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402

for k in ('userandomtime', 'lowerrandombound', 'upperrandombound', 'refiretime'):
    entlump.HASHES[entlump.murmur2(k.encode())] = k

PICKS = ('PickRandom', 'PickRandomShuffle')
RANDOM_CLASSES = ('logic_random_outputs',)


def clean(name):
    return (name or '').replace('[PR#]', '')


def read_map(path):
    entries, data_start = entlump.read_dir(path)
    ents, scripts = [], {}
    with open(path, 'rb') as f:
        for name, arch, off, ln, pre in entries:
            if arch != 0x7fff:
                continue
            if name.endswith('.vents_c'):
                f.seek(data_start + off)
                root = entlump.resource_data(pre + f.read(ln))
                for ent in root.get('m_entityKeyValues', []):
                    try:
                        props = entlump.entity_props(ent['m_keyValuesData'])
                    except Exception:
                        continue
                    ents.append((props, ent.get('m_connections') or []))
            elif name.endswith('.lua') or name.endswith('.vts_c'):
                f.seek(data_start + off)
                scripts[name] = pre + f.read(ln)
    return ents, scripts


def sub_maps(ents, folder):
    """The .vpk paths of the sub-maps a map loads with it (HM-355): its 3D
    skybox, named by its skybox_reference ("maps/<folder>/<name>.vmap").
    The skybox's own logic is part of the map at run time: a1_intro_world's
    skybox dropships and a1_intro_world_2's helicopter flybys are wired
    there, and the main map's relays call into it."""
    out = []
    for props, _ in ents:
        if props.get('classname') != 'skybox_reference':
            continue
        for v in props.values():
            if isinstance(v, str) and v.lower().startswith('maps/') and v.lower().endswith('.vmap'):
                p = os.path.normpath(os.path.join(folder, v[5:-5] + '.vpk'))
                if os.path.exists(p) and p not in out:
                    out.append(p)
    return out


def read_map_all(path):
    """read_map, with the entities and scripts of its sub-maps added (a
    sub-map that can't be read is left out)."""
    ents, scripts = read_map(path)
    for sub in sub_maps(ents, os.path.dirname(path)):
        try:
            more, more_scripts = read_map(sub)
        except Exception as e:
            print('-- %s: %s' % (os.path.basename(sub), e), file=sys.stderr)
            continue
        ents.extend(more)
        for k, v in more_scripts.items():
            scripts.setdefault(k, v)
    return ents, scripts


def scan(path):
    ents, scripts = read_map_all(path)
    cls = {}
    for props, _ in ents:
        n = clean(props.get('targetname'))
        if n:
            cls.setdefault(n, props.get('classname', '?'))
    choosers, feeds, timers, vs = {}, [], [], []
    for props, conns in ents:
        n = clean(props.get('targetname'))
        c = props.get('classname', '?')
        if c in RANDOM_CLASSES and n:
            choosers.setdefault(n, [c, set()])
        if c == 'logic_timer' and props.get('userandomtime') in (True, 1, '1'):
            timers.append((n or '-', props.get('lowerrandombound'), props.get('upperrandombound')))
        if props.get('vscripts'):
            for s in str(props['vscripts']).split():
                key = 'scripts/vscripts/' + s.replace('\\', '/')
                body = scripts.get(key) or scripts.get(key + '_c')
                rnd = body is not None and re.search(rb'Random(Int|Float)', body) is not None
                vs.append((n or c, s, 'random' if rnd else ('in map' if body else 'not in map')))
        for cn in conns:
            if cn.get('m_inputName') in PICKS:
                t = clean(cn.get('m_targetName'))
                choosers.setdefault(t, [cls.get(t, '?'), set()])[1].add(cn.get('m_inputName'))
    for props, conns in ents:
        n = clean(props.get('targetname'))
        for cn in conns:
            t = clean(cn.get('m_targetName'))
            if t in choosers and cn.get('m_inputName') in PICKS and n:
                feeds.append((n, props.get('classname', '?'), cn.get('m_outputName'), t))
    return choosers, sorted(set(feeds)), timers, vs


def maps(folder, names):
    if names:
        return [(m, os.path.join(folder, m + '.vpk')) for m in names]
    out = []
    for f in sorted(os.listdir(folder)):
        # The campaign's maps (not the commentary copies, nor a split
        # .vpk's numbered parts).
        if f.endswith('.vpk') and not re.search(r'(_\d{3}|_commentary)\.vpk$', f):
            out.append((f[:-4], os.path.join(folder, f)))
    return out


def main():
    args = sys.argv[1:]
    lua = '--lua' in args
    args = [a for a in args if a != '--lua']
    folder, names = args[0], args[1:]
    rows = []
    for m, path in maps(folder, names):
        try:
            rows.append((m,) + scan(path))
        except Exception as e:
            print('-- %s: %s' % (m, e), file=sys.stderr)
    if lua:
        def block(words):
            lines, cur = [], ''
            for w in words:
                if cur and len(cur) + len(w) > 90:
                    lines.append(cur); cur = ''
                cur = (cur + ' ' + w).strip()
            if cur:
                lines.append(cur)
            return '[[\n' + '\n'.join('            ' + l for l in lines) + '\n        ]]'
        print('local RANDOM_LOGIC = {')
        for m, ch, fd, tm, _ in rows:
            names = sorted(set(ch) | {n for n, _, _ in tm if n != '-'})
            if not names:
                continue
            # What a player hits that makes the host pick: props and
            # breakables a client keeps (its triggers and logic don't run,
            # rule 4).
            fl = sorted({'%s:%s' % (n, o) for n, c, o, _ in fd
                         if c.startswith(('prop_', 'func_'))})
            print('    %s = {' % m)
            print('        choose = %s,' % block(names))
            if fl:
                print('        feed = %s,' % block(fl))
            print('    },')
        print('}')
        return
    for m, ch, fd, tm, vs in rows:
        if not (ch or tm or vs):
            continue
        print('== %s' % m)
        for n, (c, ins) in sorted(ch.items()):
            print('CHOOSER %s %s %s' % (c, n, ','.join(sorted(ins)) or '(class)'))
        for n, c, o, t in fd:
            print('FEED %s %s %s -> %s' % (c, n, o, t))
        for n, lo, hi in tm:
            print('TIMER %s random=%s..%s' % (n, lo, hi))
        for n, s, r in vs:
            print('SCRIPT %s %s %s' % (n, s, r))


if __name__ == '__main__':
    main()
