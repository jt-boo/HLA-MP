"""The campaign inventory: every entity class, where it first appears, and a
check for the requirements page (HM-272).

Reads every campaign map's entity lumps (templates included) in campaign
order and prints, per map, every class with its count, its kind and whether
the map is where it first appears; then the map's one-off scripted entities.

    MAP <map> chapter <n> <title>
    CLASS <class> <count> <kind> [first]      one per class in the map;
                                              `first`: it first appears here
    SCRIPTED <class> <name> [<name> ...]      named trains, movers, scenes,
                                              scripted sequences, actors,
                                              timers, timed relays, animated
                                              props the map's logic drives

    python tools/inventory.py "<game>/game/hlvr/maps" [--chapters 1-3] [--new]
    python tools/inventory.py "<game>/game/hlvr/maps" --classes [--chapters 1-3] [--new]
    python tools/inventory.py "<game>/game/hlvr/maps" --variants [--chapters 4-6] [--new]
    python tools/inventory.py "<game>/game/hlvr/maps" --check docs/research/coop-requirements.md --chapters 1-3

--chapters A-B (or A) limits the maps printed to those chapters; first
appearance is still counted from chapter 1. --new keeps only classes first
seen in the range. --classes prints one row per class instead of per map:
class, kind, first chapter, first map, total count, maps it is in.

--check reads the requirements page and names (MISSING) every class first
seen in the range that the page has no entry for, and exits 1 if any is.
An entry is a heading that starts with the class in backticks (several
classes may share one: "### `prop_physics`, `prop_physics_override`"), or a
list item that starts with it ("- `logic_relay` (a1_intro_world): ...").
Names on the page that are no campaign class are printed as UNKNOWN (a
typo, or a system that isn't a class) but don't fail the check.

--variants (HM-285) prints one row per variant: a value of a key in
VARIANT_KEYS, the keys that make an old class a different thing in play
(`npc_combine_s model=combine_captain`). With --new, only the variants first
seen in the range of classes first seen before it. --check needs an entry
for each of those too: the class and the variant in backticks
("- `npc_combine_s` `model=combine_captain` ...").

The kinds (KINDS) sort each class by what the research asks of it; a class
no rule knows is `unsorted`, never dropped. Only entity names, classes and
counts are printed, never game files.
"""
import os, re, struct, sys
from collections import Counter, OrderedDict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402
from campaign import CHAPTERS, CHAPTER_OF, campaign_maps  # noqa: E402

DEFAULT_MAPS = r'C:/Program Files (x86)/Steam/steamapps/common/Half-Life Alyx/game/hlvr/maps'

# kind id -> what the requirements page calls it, in the page's order.
KINDS = OrderedDict([
    ('npc', 'enemies and NPCs'),
    ('touch', 'things a player touches'),
    ('logic', 'map logic and scripted machinery'),
    ('effects', 'sound and effects'),
    ('triggers', 'triggers and player checks'),
    ('player', "the player's own systems"),
    ('editor', 'editor-only, never changes in play'),
    ('unsorted', 'unsorted'),
])

# Whole class names first (they beat the prefixes below).
EXACT = {
    'editor': ('info_notepad', 'env_cubemap', 'env_cubemap_box',
               'env_combined_light_probe_volume', 'env_light_probe_volume',
               'light_importance_volume', 'info_visibility_box',
               'save_photogrammetry_anchor'),
    'player': ('info_player_start', 'info_hlvr_equip_player', 'point_hlvr_strip_player',
               'point_hlvr_player_input_modifier', 'logic_playerproxy', 'point_clientcommand',
               'hl_vr_accessibility', 'point_training_gravity_gloves', 'point_player_speak',
               'point_instructor_event', 'logic_achievement', 'haptic_relay'),
    'logic': ('npc_furniture', 'generic_actor', 'ghost_actor', 'ghost_speaker',
              'scripted_sequence', 'aiscripted_schedule', 'point_template', 'env_entity_maker',
              'func_tracktrain', 'func_movelinear', 'func_rotating', 'func_brush',
              'path_track', 'path_corner', 'point_aimat', 'info_target', 'prop_dynamic',
              'prop_dynamic_override', 'phys_thruster', 'phys_ragdollmagnet',
              'env_physexplosion', 'worldspawn', 'logic_npc_counter_aabb'),
    'npc': ('info_hint', 'info_npc_spawn_destination', 'func_hlvr_nav_markup',
            'logic_navigation', 'combine_attached_armor_prop', 'point_zombie_noise_generator',
            'xen_hearing_flower'),
    'touch': ('prop_ragdoll', 'prop_animinteractable', 'func_physical_button', 'func_button',
              'point_grabbable', 'prop_handpose', 'prop_dry_erase_marker',
              'func_dry_erase_board', 'func_physbox', 'func_breakable', 'func_shatterglass',
              'prop_animating_breakable', 'hlvr_piano', 'hlvr_vault_tractor_beam_console',
              'prop_reviver_heart', 'prop_russell_headset', 'func_combine_barrier',
              'info_constraint_anchor'),
    'effects': ('point_soundevent', 'post_processing_volume', 'point_render_attr_curve',
                'point_lightmodifier', 'point_entity_fader', 'point_camera',
                'point_clientui_world_panel', 'point_worldtext', 'func_monitor',
                'func_precipitation', 'hl_vr_texture_based_animatable',
                'xen_flora_animatedmover', 'path_particle_rope', 'point_vort_energy',
                'game_text', 'skybox_reference', 'hl_vr_environmental_interaction_volume'),
    'triggers': ('func_clip_interaction_layer', 'func_electrified_volume', 'point_teleport',
                 'info_teleport_magnet', 'info_landmark', 'logic_autosave',
                 'logic_distance_autosave', 'logic_handsup_listener'),
}
# Then prefixes, the first match wins (the narrower ones come first).
PREFIXES = (
    ('trigger_blind_zombie_', 'npc'),
    ('trigger_', 'triggers'),
    ('filter_', 'triggers'),
    ('npc_', 'npc'),
    ('ai_', 'npc'),
    ('info_node', 'npc'),
    ('func_nav_', 'npc'),
    ('logic_', 'logic'),
    ('math_', 'logic'),
    ('prop_physics', 'touch'),
    ('prop_door', 'touch'),
    ('func_door', 'touch'),
    ('prop_welded_physics', 'touch'),
    ('prop_hlvr_', 'touch'),
    ('item_', 'touch'),
    ('hlvr_weapon_', 'touch'),
    ('info_hlvr_holo_hacking_', 'touch'),
    ('info_hlvr_toner_', 'touch'),
    ('xen_foliage', 'touch'),
    ('phys_', 'touch'),
    ('env_', 'effects'),
    ('light_', 'effects'),
    ('snd_', 'effects'),
    ('info_particle_', 'effects'),
    ('info_offscreen_', 'effects'),
    ('info_hlvr_offscreen_', 'effects'),
    ('info_dynamic_shadow_hint', 'effects'),
)
_EXACT = {c: k for k, cs in EXACT.items() for c in cs}

# One-off scripted entities: named ones of these classes, per map.
SCRIPTED = ('func_tracktrain', 'func_movelinear', 'func_rotating', 'logic_choreographed_scene',
            'scripted_sequence', 'aiscripted_schedule', 'npc_furniture', 'generic_actor',
            'ghost_actor', 'ghost_speaker', 'phys_thruster', 'point_aimat', 'logic_timer')
# ...a logic_relay with a delayed output, and an animated prop an output
# tells which animation to play.
ANIM_INPUTS = ('setanimation', 'setdefaultanimation', 'setanimationnoreset')


def kind(cls):
    if cls in _EXACT:
        return _EXACT[cls]
    for pre, k in PREFIXES:
        if cls.startswith(pre):
            return k
    return 'unsorted'


# Variants (HM-285): the keys that make an old class a different thing in
# play, so a later batch can see "old class, new use". Picked from the map
# data (map-tools.md, "The inventory", says why each); keys only, never a
# key whose value is a name or a number that differs per entity.
VARIANT_KEYS = {
    'npc_combine_s': ('model',),            # grunt, captain, charger, suppressor
    'npc_zombie': ('revivable', 'waitforrevival', 'armored_headcrab', 'spawnasragdoll'),
    'npc_headcrab': ('spawnasragdoll', 'startburrowed'),
    'npc_headcrab_armored': ('spawnasragdoll', 'startburrowed'),
    'npc_headcrab_black': ('spawnasragdoll', 'startburrowed'),
    'npc_headcrab_fast': ('spawnasragdoll', 'startburrowed'),
    'npc_headcrab_runner': ('spawnasragdoll', 'startburrowed'),
    'npc_barnacle': ('holdforever',),
    'npc_maker': ('npctype',),
    'info_hlvr_holo_hacking_plug': ('puzzletype',),
    'info_hlvr_holo_hacking_spawn_target': ('model',),
    'item_item_crate': ('itemclass',),
    'info_hlvr_equip_player': ('energygun', 'shotgun', 'rapidfire', 'multitool', 'flashlight',
                               'grabbitygloves', 'itemholder', 'backpack_enabled',
                               'inventory_enabled'),
    'prop_physics': ('interactas',),
    'prop_physics_override': ('interactas', 'carrytype_override'),
    'item_hlvr_prop_battery': ('interactas',),
    'prop_animinteractable': ('model',),
    'xen_foliage': ('model',),
    'trigger_hurt': ('damagetype',),
    'logic_gameevent_listener': ('gameeventitem',),
}


def key_value(props, key):
    """A key's value, by its name or (a key the shared reader can't name)
    its hash, as lower-case text (the maps spell some values both ways);
    '' when the entity doesn't have it. A model is its file's base name
    ("combine_captain")."""
    v = props.get(key)
    if v is None:
        v = props.get('#%08x' % entlump.murmur2(key.encode()))
    if v is None:
        return ''
    v = str(v).strip().lower()
    if key == 'model' and v:
        v = re.split(r'[\\/]', v)[-1]
        v = re.sub(r'\.vmdl(_c)?$', '', v)
    return v


def variants(maps):
    """maps: [(map, chapter, [props, ...])] in campaign order. Returns
    {(class, key, value): {'first': (chapter, map), 'counts': {map: n}}},
    in first-appearance order, for the classes and keys in VARIANT_KEYS."""
    out = OrderedDict()
    for m, ch, ents in maps:
        seen = Counter()
        for props in ents:
            cls = str(props.get('classname'))
            for key in VARIANT_KEYS.get(cls, ()):
                v = key_value(props, key)
                if v:
                    seen[(cls, key, v)] += 1
        for var in sorted(seen):
            row = out.get(var)
            if row is None:
                row = out[var] = {'first': (ch, m), 'counts': OrderedDict()}
            row['counts'][m] = seen[var]
    return out


def new_variants(inv, var, rng):
    """The variants first seen in the range, of classes first seen before
    it (a class first seen in the range has its own entry)."""
    if rng is None:
        return []
    return [v for v, r in var.items()
            if in_range(r['first'][0], rng) and inv[v[0]]['first'][0] < rng[0]]


def vname(v):
    return '%s=%s' % (v[1], v[2])


_CLASS_HASH = struct.pack('<I', entlump.murmur2(b'classname'))
_NAME_HASH = struct.pack('<I', entlump.murmur2(b'targetname'))


def recover(blob):
    """An entity whose key values the reader can't read all of (a few dozen
    in the campaign, a field type it misreads): find its class and name by
    their hashed keys, so the class is still counted."""
    props = {}
    for key, h in (('classname', _CLASS_HASH), ('targetname', _NAME_HASH)):
        i = blob.find(h)
        if i >= 0 and i + 8 <= len(blob):
            try:
                end = blob.index(b'\0', i + 8)
                s = blob[i + 8:end].decode('utf-8')
            except (ValueError, UnicodeDecodeError):
                continue
            if re.fullmatch(r'[\w\[\]#@!*.\-]+', s):
                props[key] = s
    props.setdefault('classname', '?')
    return props


def clean(name):
    return str(name or '').replace('[PR#]', '')


def read_map(path):
    """Every entity in the map's lumps, templates included: (props, conns)."""
    entries, start = entlump.read_dir(path)
    ents = []
    with open(path, 'rb') as f:
        for name, arch, off, ln, pre in entries:
            if arch != 0x7fff or not name.endswith('.vents_c'):
                continue
            f.seek(start + off)
            root = entlump.resource_data(pre + f.read(ln))
            for ent in root.get('m_entityKeyValues', []):
                blob = ent['m_keyValuesData']
                try:
                    props = entlump.entity_props(blob)
                except Exception:
                    props = recover(blob)
                ents.append((props, ent.get('m_connections') or []))
    return ents


def scripted(ents):
    """The map's one-off scripted entities: {class: [names]}."""
    animated = set()
    for _, conns in ents:
        for c in conns:
            if str(c.get('m_inputName') or '').lower() in ANIM_INPUTS:
                animated.add(clean(c.get('m_targetName')))
    out = {}
    for props, conns in ents:
        cls, name = str(props.get('classname')), clean(props.get('targetname'))
        if not name:
            continue
        if (cls in SCRIPTED
                or (cls == 'logic_relay' and any(float(c.get('m_flDelay') or 0) > 0 for c in conns))
                or (cls.startswith('prop_dynamic') and name in animated)):
            out.setdefault(cls, [])
            if name not in out[cls]:
                out[cls].append(name)
    return out


def inventory(maps):
    """maps: [(map, chapter, [class, ...])] in campaign order. Returns
    {class: {'first': (chapter, map), 'counts': {map: n}, 'kind': kind}},
    in first-appearance order."""
    inv = OrderedDict()
    for m, ch, classes in maps:
        for cls, n in sorted(Counter(classes).items()):
            row = inv.get(cls)
            if row is None:
                row = inv[cls] = {'first': (ch, m), 'counts': OrderedDict(), 'kind': kind(cls)}
            row['counts'][m] = n
    return inv


def parse_range(s):
    a, _, b = s.partition('-')
    return int(a), int(b or a)


def in_range(ch, rng):
    return rng is None or rng[0] <= ch <= rng[1]


_NAME = re.compile(r'`([a-z][a-z0-9_]*)`')
# A class and its variants: "`npc_combine_s` `model=combine_captain`".
_ITEM = re.compile(r'`([a-z][a-z0-9_]*)`((?:\s+`[a-z][a-z0-9_]*=[^`]+`)*)')
_VAR = re.compile(r'`([a-z][a-z0-9_]*)=([^`]+)`')


def _item(cls, rest, names, vars_):
    vs = _VAR.findall(rest or '')
    if vs:
        for k, v in vs:
            vars_.add((cls, k, v.strip().lower()))
    else:
        names.add(cls)


def page_heads(text):
    """(names, variants) the requirements page has an entry for. A class
    entry is a heading that starts with the class in backticks (several may
    share one), or a list item that starts with it. A variant entry is the
    same with the class followed by one or more `key=value` in backticks;
    values compare without case."""
    names, vars_ = set(), set()
    for line in text.splitlines():
        s = line.strip()
        m = re.match(r'#+\s+(.*)', s)
        if m:
            # Every backticked item before the first word that isn't one.
            for tok in re.split(r'\s*(?:,|\band\b)\s*', m.group(1)):
                n = _ITEM.fullmatch(tok.strip())
                if not n:
                    break
                _item(n.group(1), n.group(2), names, vars_)
            continue
        m = re.match(r'[-*]\s+' + _ITEM.pattern, s)
        if m:
            _item(m.group(1), m.group(2), names, vars_)
    return names, vars_


def page_entries(text):
    """The class names the requirements page has a class entry for."""
    return page_heads(text)[0]


def check(inv, text, rng):
    """(missing, unknown): classes first seen in the range with no entry on
    the page, and page entries that are no campaign class."""
    have = page_entries(text)
    missing = [c for c, r in inv.items() if in_range(r['first'][0], rng) and c not in have]
    unknown = sorted(have - set(inv))
    return missing, unknown


def check_variants(inv, var, text, rng):
    """(missing, unknown): new variants in the range (new_variants) with no
    entry on the page, and variant entries the campaign doesn't have."""
    have = page_heads(text)[1]
    missing = [v for v in new_variants(inv, var, rng) if v not in have]
    unknown = sorted(have - set(var))
    return missing, unknown


def main(argv):
    args = list(argv)
    flags = {a for a in args if a in ('--classes', '--new', '--variants')}
    args = [a for a in args if a not in flags]
    rng = page = None
    if '--chapters' in args:
        i = args.index('--chapters')
        rng = parse_range(args[i + 1])
        del args[i:i + 2]
    if '--check' in args:
        i = args.index('--check')
        page = args[i + 1]
        del args[i:i + 2]
    folder = args[0] if args else DEFAULT_MAPS
    last = rng[1] if rng else max(c for c, _, _ in CHAPTERS)
    maps, per_map = [], []
    for m, path in campaign_maps(folder, []):
        ch = CHAPTER_OF[m][0]
        if ch > last:
            break
        ents = read_map(path)
        maps.append((m, ch, [str(p.get('classname')) for p, _ in ents]))
        per_map.append((m, ch, ents))
    inv = inventory(maps)
    var = variants([(m, ch, [p for p, _ in ents]) for m, ch, ents in per_map])
    span = '%d-%d' % rng if rng else 'all'

    if page:
        text = open(page, encoding='utf-8').read()
        missing, unknown = check(inv, text, rng)
        vmissing, vunknown = check_variants(inv, var, text, rng)
        for c in missing:
            r = inv[c]
            print('MISSING %s %s first=%s chapter %d' % (c, r['kind'], r['first'][1], r['first'][0]))
        for v in vmissing:
            r = var[v]
            print('MISSING %s %s %s first=%s chapter %d' % (
                v[0], vname(v), inv[v[0]]['kind'], r['first'][1], r['first'][0]))
        for c in unknown:
            print('UNKNOWN %s' % c)
        for v in vunknown:
            print('UNKNOWN %s %s' % (v[0], vname(v)))
        print('%d classes first seen in chapters %s, %d missing' % (
            sum(1 for r in inv.values() if in_range(r['first'][0], rng)), span, len(missing)))
        print('%d variants of older classes first seen in chapters %s, %d missing' % (
            len(new_variants(inv, var, rng)), span, len(vmissing)))
        return 1 if missing or vmissing else 0

    new = '--new' in flags
    if '--variants' in flags:
        keep = set(new_variants(inv, var, rng)) if new else None
        n = 0
        for v, r in var.items():
            if keep is not None and v not in keep:
                continue
            ms = [m for m in r['counts'] if in_range(CHAPTER_OF[m][0], rng)]
            if not ms:
                continue
            n += 1
            print('%s %s %s %d %s %d %s' % (v[0], vname(v), inv[v[0]]['kind'], r['first'][0],
                                            r['first'][1], sum(r['counts'][m] for m in ms),
                                            ','.join(ms)))
        print('# %d variants' % n)
        return 0
    if '--classes' in flags:
        for c, r in inv.items():
            if new and not in_range(r['first'][0], rng):
                continue
            ms = [m for m in r['counts'] if in_range(CHAPTER_OF[m][0], rng)]
            if not ms:
                continue
            print('%s %s %d %s %d %s' % (c, r['kind'], r['first'][0], r['first'][1],
                                         sum(r['counts'][m] for m in ms), ','.join(ms)))
        by_kind = Counter(r['kind'] for r in inv.values()
                          if in_range(r['first'][0], rng) or not new)
        print('# ' + ' '.join('%s=%d' % (k, by_kind[k]) for k in KINDS if by_kind[k]))
        return 0

    for m, ch, ents in per_map:
        if not in_range(ch, rng):
            continue
        print('MAP %s chapter %d %s' % (m, ch, CHAPTER_OF[m][1]))
        counts = Counter(str(p.get('classname')) for p, _ in ents)
        for c in sorted(counts, key=lambda c: (list(KINDS).index(inv[c]['kind']), c)):
            first = inv[c]['first'][1] == m
            if new and not first:
                continue
            print('CLASS %s %d %s%s' % (c, counts[c], inv[c]['kind'], ' first' if first else ''))
        for c, names in sorted(scripted(ents).items()):
            print('SCRIPTED %s %s' % (c, ' '.join(names)))
        print()
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
