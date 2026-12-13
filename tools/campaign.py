"""The campaign, map by map: what a chapter run meets in each map (HM-83).

Reads every campaign map's entity lumps (as tools/entlump.py does) and
prints, per map, what a route through it needs and what HLA-MP shares:

    MAP <map> chapter <n> <title>
    START <x y z> [disabled] [name]               an info_player_start
    CHANGE <trigger> -> <map> landmark=<name> ... a trigger_changelevel: its
          box (the brush's bounds in the world), the landmark's place, whether
          the landmark stands inside the box (`change MAP X Y Z` from the
          landmark works) or not (fire the trigger: `change MAP X Y Z TRIGGER`),
          whether the target map has the landmark, and what enables a trigger
          that starts disabled
    SAVE trigger <x y z> | logic <name> fired-by=<n> | distance <name> ...
    DOORS / PUZZLES / ENEMIES / MAKERS / SCENES / HANDS / SPECIAL   counts
    NEW <classes>        gameplay classes no chapter 2 map has
    UNSHARED <classes>   gameplay classes the addon's SHARED prefixes miss,
                         and enemy classes with no puppet kind (KINDS)
    UNTRIED <classes>    enemy classes a puppet kind takes only by prefix

    python tools/campaign.py "<game>/game/hlvr/maps" [map ...]
    python tools/campaign.py "<game>/game/hlvr/maps" --chapter 3
    python tools/campaign.py "<game>/game/hlvr/maps" --summary

--summary prints one row per map (the counts docs/research/campaign.md
quotes). The chapters are the game's own: server.dll's chapter table
(rgChapters, named in panorama/localization/hlvr_english.txt) gives each
map its chapter and marks the map each chapter starts in. Counts are of
entities in the map's lumps, templates included (a template an npc_maker
spawns many times counts once). Only entity names, classes and places are
printed, never game files.
"""
import math, os, re, sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402

for k in ('map', 'landmark', 'wait', 'squadname', 'additionalequipment',
          'npctype', 'templatename', 'maxnpccount', 'maxlivechildren',
          'minimumhitpoints', 'hacking_plug'):
    entlump.HASHES[entlump.murmur2(k.encode())] = k

# server.dll's chapter table: (chapter, maps), the first map starts it.
CHAPTERS = [
    (1, 'Entanglement', ['a1_intro_world', 'a1_intro_world_2']),
    (2, 'The Quarantine Zone', ['a2_quarantine_entrance', 'a2_pistol', 'a2_hideout']),
    (3, 'Is or Will Be', ['a2_headcrabs_tunnel', 'a2_drainage', 'a2_train_yard']),
    (4, 'Superweapon', ['a3_station_street']),
    (5, 'The Northern Star', ['a3_hotel_lobby_basement', 'a3_hotel_underground_pit',
                              'a3_hotel_interior_rooftop', 'a3_hotel_street']),
    (6, 'Arms Race', ['a3_c17_processing_plant']),
    (7, 'Jeff', ['a3_distillery']),
    (8, 'Captivity', ['a4_c17_zoo']),
    (9, 'Revelations', ['a4_c17_tanker_yard']),
    (10, 'Breaking and Entering', ['a4_c17_water_tower', 'a4_c17_parking_garage']),
    (11, 'Point Extraction', ['a5_vault', 'a5_ending']),
]
CHAPTER_OF = {m: (n, t) for n, t, ms in CHAPTERS for m in ms}

# info_hlvr_holo_hacking_plug's puzzletype: names from the game's hack
# difficulty file (scripts/holo_hacking_difficulty.txt) matched with the
# plugs that use them; 5 starts no puzzle (the plug succeeds at once).
HACKS = {0: 'sphere-trace', 1: 'point-search', 4: 'point-match', 5: 'instant'}

NOT_ENEMY = ('npc_furniture', 'npc_bullseye', 'npc_enemyfinder', 'npc_maker',
             'npc_template_maker', 'npc_vr_citizen_male', 'npc_vr_citizen_female',
             'npc_crow')
SPECIAL = ('item_combine_tank_locker', 'item_hlvr_combine_console_tank',
           'item_hlvr_prop_battery', 'func_combine_barrier', 'func_electrified_volume',
           'hlvr_piano', 'hlvr_vault_tractor_beam_console', 'prop_reviver_heart',
           'xen_foliage_bloater', 'xen_foliage_grenade_spawner', 'func_dry_erase_board',
           'point_training_gravity_gloves', 'prop_russell_headset',
           'logic_handsup_listener', 'func_tracktrain', 'trigger_teleport',
           'point_teleport', 'point_hlvr_strip_player', 'info_hlvr_equip_player',
           'logic_distance_autosave', 'point_grabbable', 'func_monitor',
           'prop_hlvr_crafting_station', 'item_healthcharger', 'npc_turret_floor',
           'hlvr_weapon_energygun', 'combine_attached_armor_prop', 'env_explosion',
           'func_breakable', 'func_rotating', 'func_movelinear')
GAMEPLAY = ('npc_', 'prop_hlvr', 'item_', 'func_', 'info_hlvr', 'hlvr_', 'xen_',
            'point_hlvr', 'point_training', 'prop_animinteractable', 'prop_door',
            'prop_reviver', 'prop_russell', 'logic_handsup', 'logic_distance',
            'trigger_teleport', 'point_teleport', 'combine_')
# Classes that are scenery or per player whatever HLA-MP does (not counted
# as unshared gameplay).
SCENERY = {'func_brush', 'func_clip_interaction_layer', 'func_hlvr_nav_markup',
           'func_nav_blocker', 'func_nav_markup', 'func_precipitation',
           'func_monitor', 'xen_foliage', 'xen_flora_animatedmover',
           'xen_hearing_flower', 'item_healthcharger', 'item_hlvr_health_station_vial',
           'info_hlvr_offscreen_particle_texture', 'info_hlvr_holo_hacking_spawn_target',
           'info_hlvr_toner_junction', 'info_hlvr_toner_path_node', 'npc_furniture',
           'npc_bullseye', 'npc_enemyfinder', 'npc_crow', 'func_dry_erase_board'}

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORLD_LUA = os.path.join(ROOT, 'addon', 'hlamp', 'scripts', 'vscripts', 'hlamp_world.lua')
NPCS_LUA = os.path.join(ROOT, 'addon', 'hlamp', 'scripts', 'vscripts', 'hlamp_npcs.lua')


def addon_tables():
    """The addon's SHARED class prefixes (hlamp_world.lua) and its enemy
    puppet KINDS (hlamp_npcs.lua)."""
    try:
        src = open(WORLD_LUA, encoding='utf-8').read()
        npcs = open(NPCS_LUA, encoding='utf-8').read()
    except OSError:
        return (), ()
    m = re.search(r'local SHARED = \{(.*?)\n\}', src, re.S)
    shared = tuple(re.findall(r'"([a-z_0-9]+)"', m.group(1))) if m else ()
    kinds = tuple(re.findall(r'prefix = "([a-z_0-9]+)"', npcs))
    return shared, kinds


def campaign_maps(folder, names):
    want = names or [m for _, _, ms in CHAPTERS for m in ms]
    return [(m, os.path.join(folder, m + '.vpk')) for m in want]


def read(path):
    """Every entity (props, connections) and every brush model's hulls."""
    entries, start = entlump.read_dir(path)
    ents, phys = [], {}
    with open(path, 'rb') as f:
        for name, arch, off, ln, pre in entries:
            if arch != 0x7fff:
                continue
            if name.endswith('.vents_c'):
                f.seek(start + off)
                root = entlump.resource_data(pre + f.read(ln))
                for ent in root.get('m_entityKeyValues', []):
                    try:
                        props = entlump.entity_props(ent['m_keyValuesData'])
                    except Exception:
                        continue
                    for k in ('targetname', 'landmark', 'templatename', 'hacking_plug'):
                        if k in props:
                            props[k] = str(props[k]).replace('[PR#]', '')
                    conns = [dict(c, m_targetName=str(c.get('m_targetName') or '').replace('[PR#]', ''))
                             for c in ent.get('m_connections') or []]
                    ents.append((props, conns))
            elif name.endswith('.vphys_c') and '/entities/' in name:
                phys[name.lower()] = (start + off, ln, pre)
    return ents, phys


def vec(s):
    try:
        v = [float(x) for x in str(s).split()]
        return v if len(v) == 3 else None
    except ValueError:
        return None


def rotate(v, ang):
    p, y, r = (math.radians(a) for a in ang)
    sp, cp, sy, cy, sr, cr = math.sin(p), math.cos(p), math.sin(y), math.cos(y), math.sin(r), math.cos(r)
    fwd = (cp * cy, cp * sy, -sp)
    left = (sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, sr * cp)
    up = (cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp)
    return [v[0] * fwd[i] + v[1] * left[i] + v[2] * up[i] for i in range(3)]


def box(path, phys, props):
    """A brush entity's bounds in the world, or None."""
    model = str(props.get('model', '')).replace('\\', '/').lower()
    org, ang = vec(props.get('origin')), vec(props.get('angles')) or [0, 0, 0]
    hit = phys.get(model[:-5] + '.vphys_c') if model.endswith('.vmdl') else None
    if not hit or org is None:
        return None
    off, ln, pre = hit
    with open(path, 'rb') as f:
        f.seek(off)
        root = entlump.resource_data(pre + f.read(ln))
    pts = []
    for part in root.get('m_parts', []):
        shape = part.get('m_rnShape', {})
        for h in shape.get('m_hulls', []):
            pts += h.get('m_Hull', {}).get('m_Vertices', [])
        for m in shape.get('m_meshes', []):
            mesh = m.get('m_Mesh', {})
            if 'm_vMin' in mesh:
                pts += [mesh['m_vMin'], mesh['m_vMax']]
    if not pts:
        return None
    w = [[a + b for a, b in zip(rotate(p, ang), org)] for p in pts]
    return [min(p[i] for p in w) for i in range(3)], [max(p[i] for p in w) for i in range(3)]


def fmt(v):
    return ' '.join('%d' % round(x) for x in v) if v else '-'


def truthy(v):
    return str(v).lower() in ('true', '1')


def scan(m, path, shared, kinds):
    ents, phys = read(path)
    cls = Counter(str(p.get('classname', '?')) for p, _ in ents)
    by = {}
    for p, c in ents:
        by.setdefault(str(p.get('classname', '?')), []).append((p, c))
    fed = Counter()  # who fires each named entity, by input
    for p, cs in ents:
        for c in cs:
            fed[(c.get('m_targetName'), c.get('m_inputName'))] += 1
    out, row = [], {}
    n, title = CHAPTER_OF.get(m, ('?', '?'))
    out.append('MAP %s chapter %s %s' % (m, n, title))

    starts = by.get('info_player_start', [])
    for p, _ in starts:
        out.append('START %s%s%s' % (fmt(vec(p.get('origin'))),
                                     ' disabled' if truthy(p.get('startdisabled')) else '',
                                     (' ' + p['targetname']) if p.get('targetname') else ''))
    landmarks = {p.get('targetname'): vec(p.get('origin')) for p, _ in by.get('info_landmark', [])}
    folder = os.path.dirname(path)
    changes = []
    for p, cs in by.get('trigger_changelevel', []):
        name, to, lm = p.get('targetname') or '-', p.get('map', '?'), p.get('landmark', '-')
        b = box(path, phys, p)
        at = landmarks.get(lm)
        inside = b and at and all(b[0][i] - 8 <= at[i] <= b[1][i] + 8 for i in range(3))
        there = '?'
        tp = os.path.join(folder, to + '.vpk')
        if os.path.exists(tp):
            tents, _ = read(tp)
            tl = [vec(q.get('origin')) for q, _ in tents
                  if q.get('classname') == 'info_landmark' and q.get('targetname') == lm]
            there = ('same-place' if at and tl and all(abs(a - b2) < 1 for a, b2 in zip(at, tl[0]))
                     else 'yes' if tl else 'NO')
        enable = fed[(name, 'Enable')] if name != '-' else 0
        line = 'CHANGE %s -> %s landmark=%s at=%s box=%s..%s landmark-inside=%s target-landmark=%s%s' % (
            name, to, lm, fmt(at), fmt(b[0]) if b else '-', fmt(b[1]) if b else '-',
            'yes' if inside else 'no', there,
            (' disabled enabled-by=%d' % enable) if truthy(p.get('startdisabled')) else '')
        out.append(line)
        changes.append((to, 'stand' if inside else 'fire', truthy(p.get('startdisabled'))))
    for p, _ in by.get('trigger_autosave', []):
        b = box(path, phys, p)
        out.append('SAVE trigger at=%s box=%s..%s' % (fmt(vec(p.get('origin'))),
                                                      fmt(b[0]) if b else '-', fmt(b[1]) if b else '-'))
    for c in ('logic_autosave', 'logic_distance_autosave'):
        for p, _ in by.get(c, []):
            nm = p.get('targetname') or '-'
            out.append('SAVE %s %s fired-by=%d' % ('logic' if c == 'logic_autosave' else 'distance',
                                                   nm, sum(v for (t, _), v in fed.items() if t == nm)))

    doors = Counter()
    for p, _ in by.get('prop_door_rotating_physics', []):
        doors['locked' if truthy(p.get('locked')) or truthy(p.get('startlocked')) else 'door'] += 1
    for c in ('func_door', 'func_door_rotating'):
        doors[c] += cls[c]
    anim = by.get('prop_animinteractable', [])
    isdoor = lambda p: 'door' in (str(p.get('model', '')) + str(p.get('targetname', ''))).lower()
    doors['animinteractable-door'] = sum(1 for p, _ in anim if isdoor(p))
    out.append('DOORS ' + ' '.join('%s=%d' % kv for kv in sorted(doors.items()) if kv[1]))

    station_plugs = {p.get('hacking_plug') for p, _ in by.get('prop_hlvr_crafting_station', [])}
    hacks = Counter()
    for p, _ in by.get('info_hlvr_holo_hacking_plug', []):
        t = int(str(p.get('puzzletype', '-1')) or -1) if str(p.get('puzzletype', '')).lstrip('-').isdigit() else -1
        nm = HACKS.get(t, 'type%d' % t)
        if p.get('targetname') in station_plugs or 'crafting' in str(p.get('targetname', '')):
            nm += '(station)'
        hacks[nm] += 1
    wheel = sum(1 for p, _ in anim if not isdoor(p) and 'wheel' in (str(p.get('model', '')) + str(p.get('targetname', ''))).lower())
    puz = {'hack:' + k: v for k, v in hacks.items()}
    puz.update({'wire-ports': cls['info_hlvr_toner_port'], 'wire-paths': cls['info_hlvr_toner_path'],
                'wheels': wheel, 'handles': len(anim) - doors['animinteractable-door'] - wheel,
                'physical-buttons': cls['func_physical_button'], 'buttons': cls['func_button'],
                'consoles': cls['item_combine_console']})
    out.append('PUZZLES ' + ' '.join('%s=%d' % kv for kv in sorted(puz.items()) if kv[1]))

    en = Counter()
    for c, lst in by.items():
        if c.startswith('npc_') and c not in NOT_ENEMY:
            for p, _ in lst:
                mdl = str(p.get('model', '')).replace('\\', '/').split('/')[-1].replace('.vmdl', '')
                en[c + ('(' + mdl.replace('combine_', '') + ')' if c == 'npc_combine_s' and mdl else '')] += 1
    out.append('ENEMIES ' + (' '.join('%s=%d' % kv for kv in sorted(en.items())) or '-'))
    makers = Counter()
    for c in ('npc_maker', 'npc_template_maker'):
        for p, _ in by.get(c, []):
            makers[('npc_maker:' + str(p['npctype'])) if p.get('npctype') else 'template_makers'] += 1
    out.append('MAKERS ' + (' '.join('%s=%d' % kv for kv in sorted(makers.items())) or '-'))
    cit = cls['npc_vr_citizen_male'] + cls['npc_vr_citizen_female']
    out.append('SCENES choreo=%d scripted=%d looks=%d citizens=%d' % (
        cls['logic_choreographed_scene'], cls['scripted_sequence'], cls['trigger_look'], cit))
    weapons = sorted(c[len('item_hlvr_weapon_'):] for c in cls if c.startswith('item_hlvr_weapon_'))
    out.append('HANDS traversal=%d handposes=%d grabbables=%d weapons=%s' % (
        cls['trigger_traversal_modifier'] + cls['trigger_traversal_modifier_to_line'],
        cls['prop_handpose'], cls['point_grabbable'], ','.join(weapons) or '-'))
    out.append('SPECIAL ' + (' '.join('%s=%d' % (c, cls[c]) for c in SPECIAL if cls[c]) or '-'))
    row.update(m=m, ch=n, starts=len(starts), changes=changes,
               saves=cls['trigger_autosave'] + cls['logic_autosave'] + cls['logic_distance_autosave'],
               doors=sum(doors.values()), hacks=sum(hacks.values()), wire=cls['info_hlvr_toner_port'],
               wheels=wheel, buttons=cls['func_physical_button'] + cls['func_button'],
               enemies=sum(en.values()), scenes=cls['logic_choreographed_scene'] + cls['scripted_sequence'],
               classes=set(cls), en=en)
    unshared = sorted(c for c in cls if c.startswith(GAMEPLAY) and c not in SCENERY
                      and not c.startswith(shared))
    unshared += sorted(c for c in {k.split('(')[0] for k in en}
                       if not c.startswith(kinds) and c != 'npc_barnacle')
    row['unshared'] = unshared
    out.append('UNSHARED ' + (' '.join(unshared) or '-'))
    # Enemy classes a puppet kind takes only by its prefix: never run.
    untried = sorted(c for c in {k.split('(')[0] for k in en}
                     if c.startswith(kinds) and c not in kinds)
    row['untried'] = untried
    out.append('UNTRIED ' + (' '.join(untried) or '-'))
    return out, row


def main():
    args = sys.argv[1:]
    summary = '--summary' in args
    args = [a for a in args if a != '--summary']
    chapter = None
    if '--chapter' in args:
        i = args.index('--chapter')
        chapter = int(args[i + 1])
        del args[i:i + 2]
    folder, names = args[0], args[1:]
    if chapter:
        names = [ms for c, _, ms in CHAPTERS if c == chapter][0]
    shared, kinds = addon_tables()
    ch2 = set()
    rows = []
    for m, path in campaign_maps(folder, []):
        if CHAPTER_OF[m][0] == 2:
            ents, _ = read(path)
            ch2 |= {str(p.get('classname')) for p, _ in ents}
    for m, path in campaign_maps(folder, names):
        try:
            out, row = scan(m, path, shared, kinds)
        except Exception as e:
            print('-- %s: %s' % (m, e), file=sys.stderr)
            continue
        new = sorted(c for c in row['classes'] - ch2 if c.startswith(GAMEPLAY) and c not in SCENERY)
        out.append('NEW ' + (' '.join(new) or '-'))
        rows.append(row)
        if not summary:
            print('\n'.join(out) + '\n')
    if summary:
        order = [m for _, _, ms in CHAPTERS for m in ms]
        print('| Ch | Map | Starts | Next map | Other changes | Saves | Doors | Hacks | Wire | Wheels | Buttons | Enemies | Scenes |')
        print('| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |')
        for r in rows:
            i = order.index(r['m'])
            nxt = order[i + 1] if i + 1 < len(order) else None
            fwd = [c for c in r['changes'] if c[0] == nxt]
            if fwd:
                to = '`%s` (%s)' % (nxt, ', '.join(sorted({c[1] for c in fwd})))
            else:
                to = 'no trigger' if nxt else '-'
            print('| %s | `%s` | %d | %s | %d | %d | %d | %d | %d | %d | %d | %d | %d |' % (
                r['ch'], r['m'], r['starts'], to, len(r['changes']) - len(fwd),
                r['saves'], r['doors'], r['hacks'], r['wire'], r['wheels'], r['buttons'],
                r['enemies'], r['scenes']))


if __name__ == '__main__':
    main()
