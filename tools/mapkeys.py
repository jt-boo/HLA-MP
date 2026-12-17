"""Key values the addon needs that VScript can't read, map by map (HM-48).

VScript can't read an entity's key values, so what the addon needs to
know about a map's entities is read here from the maps' entity lumps (as
tools/entlump.py does) and kept in the addon as tables:

- looks: every trigger_look, by its brush model (the one thing VScript
  can read that tells them apart; many have no name): the entity it must be
  looked at, how straight (FieldOfView, a dot product), for how long
  (LookTime, seconds), whether it fires once, and after how long inside it
  fires OnTimeout instead (Timeout, seconds; 0 never). A client's trigger_looks
  are disabled (rule 4); its addon tests its own player's look with these
  and asks the host's game to fire the trigger.
- crates: every named item_item_crate's contents (ItemClass, ItemCount,
  CrateAppearance, ammobalancing_removable). A crate a client makes for the
  host's spawn (a template's crate) or for the desync repair needs them: a
  crate without an ItemClass deletes itself.
- damage (HM-72): every prop_* or func_* whose damage or break
  outputs (OnTakeDamage, OnDamaged, OnHealthChanged, OnBreak, OnHitByPlayer)
  drive map logic other than its own removal: which of those outputs it
  has, whether the map gives it a damage filter of its own, and its class
  (an unnamed one is keyed by its place, @x,y,z). A client's
  copy takes damage only from its own player; its player's hit is sent to
  the host, whose game runs the logic.
- ties (HM-72): every named constraint whose OnBreak drives map logic: its
  class, what it holds (attach1, attach2) and, for a phys_genericconstraint,
  how each axis may move (linear x y z, angular x y z: L locked or limited,
  F free). A client holds what it holds with an unbreakable stand-in and
  turns the map's own off, so only a Break input (the host's state, its
  player's own doing) runs that logic there.
- triggers (HM-110): every trigger_once, trigger_multiple and trigger_look,
  by its brush model as looks are, that a player can never set off (its
  spawnflags take neither clients nor everything, or its filter refuses a
  player: a class, name, model or grenade filter, or a filter_multi of
  them), marked `no`; and every one a player does set off whose outputs
  are aimed at !activator, with those outputs. A client's player is inside
  a trigger only in its own game, so the host's game fires the trigger for
  it; a `no` trigger it refuses (a2_headcrabs_tunnel's shotgun triggers,
  which take only the shotgun's cable and `!activator Kill` it), and an
  output aimed at !activator is sent to that client's game, for its own
  player. HM-366: an output that fires a point_teleport aimed at !player
  that moves only the player who set it off (PER_TOUCHER_TELEPORTS: the
  zombie clips) is listed too, as out,HLAMP_Teleport,<teleport>,delay: the
  host holds its own teleport and that client's game fires its own.
- fences (HM-92): every func_combine_barrier (an unnamed one by its place,
  @x,y,z): whether it starts on (not StartDisabled), and every output of a
  named entity that turns it on, off or over (Enable, Disable, Toggle),
  with its delay. VScript can't read whether a fence is on, nor see an
  input it gets, so the addon keeps each fence's state from these: the
  start, then each of these outputs as it fires (hooked on its source, a
  logic_relay in every campaign map).
- wires (HM-116): every named puzzle or button a template makes (a crank
  wheel, a hacking plug, a button, a Combine console: prop_animinteractable,
  prop_hlvr_*, info_hlvr_*, item_combine_console (HM-117),
  func_physical_button, func_button, in any entity lump but
  the map's own), with all its outputs: output, target, input, param and
  delay. A client's game makes its own copy of one the host's template
  made (its templates are removed), and a copy has none of the map's
  wiring, so when the addon replays a copy's output (a wheel's Position) it
  fires these inputs itself (a2_drainage's interactive_wheel2 raising
  its door).
- made (HM-328): every named physics prop (prop_physics*) a template makes
  (in any entity lump but the map's own) whose name no entity of the map's
  own lump has, with its class. A template may run just before or just
  after the host's world listing (a2_headcrabs_tunnel's shotgun bar, made
  about a second after load), and a client's templates are removed, so
  the host never lists one as a map entity: it goes out as a spawn (with
  its model), which a client makes or binds its own copy to.

    python tools/mapkeys.py "<game>/game/hlvr/maps" [map ...]
    python tools/mapkeys.py "<game>/game/hlvr/maps" --lua
    python tools/mapkeys.py "<game>/game/hlvr/maps" --damage

--lua prints them as the addon keeps them (S.MAP_KEYS.looks,
S.MAP_KEYS.crates, S.MAP_KEYS.damage, S.MAP_KEYS.ties,
S.MAP_KEYS.triggers, S.MAP_KEYS.fences, S.MAP_KEYS.wires and S.MAP_KEYS.made in
hlamp_world.lua). --damage prints, map by map, how many entities' damage or
break outputs drive map logic, and how a client treats each kind
(docs/research/chapter.md, "Damage and constraint breaks"). Only
entity names, model names and numbers are printed, never game files.
"""
import fnmatch, os, re, sys, urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402
from randomlogic import clean, maps  # noqa: E402

for k in ('fieldofview', 'looktime', 'timeout', 'test_occlusion', 'itemclass',
          'itemcount', 'crateappearance', 'ammobalancing_removable', 'damagefilter',
          'attach1', 'attach2', 'linear_motion_x', 'linear_motion_y', 'linear_motion_z',
          'angular_motion_x', 'angular_motion_y', 'angular_motion_z',
          'filterclass', 'negated', 'filter_type', 'filter1', 'filter2', 'filter3',
          'filter4', 'filter5', 'startdisabled'):
    entlump.HASHES[entlump.murmur2(k.encode())] = k

LOOK_ONCE = 128  # trigger_look's "Fire Once" spawnflag
# HM-110: the trigger spawnflags a player sets off: Clients, Everything.
PLAYER_FLAGS = 1 | 64
TRIGGERS = ('trigger_once', 'trigger_multiple', 'trigger_look')
# HM-366: point_teleports aimed at !player that a trigger fires to move
# only the player who walked into it (by the end of their name): the zombie
# clips that put a player back out of a bursting zombie's way. A scene's
# teleports (the elevator's) wait on the user's design question 9 (HM-284).
PER_TOUCHER_TELEPORTS = ('teleport_player_away_from_zombie',)
# HM-366: the act a trigger row gives such an output (the addon's
# S.TELEPORT_ACT): the host's teleport is held, the client's fired.
TELEPORT_ACT = 'HLAMP_Teleport'
HAND = 'hl_prop_vr_hand'
FENCE = 'func_combine_barrier'
# HM-92: a fence's inputs that turn it on or off, as the addon names them.
FENCE_INPUTS = {'Enable': 'on', 'Disable': 'off', 'Toggle': 'toggle'}
# HM-116: the map's own entity lump; every other .vents_c in a map is a
# template's, made later.
MAIN_LUMP = 'default_ents.vents_c'
# HM-116: the classes of a template's entities whose outputs the addon
# replays (puzzles, buttons): a client's copy of one has none of the map's
# wiring, so the addon fires these rows' inputs itself.
# HM-117: and the Combine console (a2_train_yard's console, from the control
# station's template: its OnCompleted deploys the lever and its handle).
WIRED = ('prop_animinteractable', 'func_physical_button', 'func_button',
         'item_combine_console')
WIRED_PREFIXES = ('prop_hlvr_', 'info_hlvr_')

# HM-72: outputs that a hit or a break fires.
DAMAGE_OUTS = ('OnTakeDamage', 'OnDamaged', 'OnHealthChanged', 'OnBreak', 'OnHitByPlayer')
# Constraints a client can hold with a stand-in it makes: a weld, a generic
# constraint (its axes copied), a ball socket. Other constraint classes are
# counted, not held.
HELD_TIES = ('phys_constraint', 'phys_genericconstraint', 'phys_ballsocket')
AXES = ('linear_motion_x', 'linear_motion_y', 'linear_motion_z',
        'angular_motion_x', 'angular_motion_y', 'angular_motion_z')


def logic_outputs(name, conns, outs):
    """Which of outs drive something other than the entity's own removal."""
    found = set()
    for cn in conns:
        o = cn.get('m_outputName')
        if o not in outs:
            continue
        t = clean(cn.get('m_targetName'))
        if t in (name, '!self') and cn.get('m_inputName') in ('Kill', 'KillHierarchy'):
            continue
        found.add(o)
    return found


def motions(p):
    return ''.join('F' if str(p.get(k) or '').endswith('FREE') else 'L' for k in AXES)


def flags(v):
    """spawnflags as entlump reads them: an int, or 't37:<hex bytes>'."""
    if isinstance(v, int):
        return v
    m = re.match(r't\d+:([0-9a-f]+)$', str(v or ''))
    return int.from_bytes(bytes.fromhex(m.group(1)), 'little') if m else 0


def num(v, default):
    try:
        return float(v)
    except (TypeError, ValueError):
        return default


def negated(f):
    return str(f.get('negated') or '0').strip().lower() in ('1', 'true')


def passes_player(fname, names, depth=0):
    """Whether filter fname lets a player in: True, False, 'hand' (it
    takes a VR hand, which a client's body touch stands in for), or None
    when this can't tell (left to the game, as before)."""
    f = names.get(fname)
    if f is None or depth > 4:
        return None
    cls = f.get('classname')
    if cls == 'filter_activator_class':
        pat = str(f.get('filterclass') or '').lower()
        if pat == HAND and not negated(f):
            return 'hand'
        ok = fnmatch.fnmatchcase('player', pat)
    elif cls == 'filter_activator_name':
        ok = clean(f.get('filtername')) in ('!player', '*')
    elif cls in ('filter_activator_model', 'filter_vr_grenade'):
        ok = False
    elif cls == 'filter_multi':
        parts = [passes_player(clean(f.get(k)), names, depth + 1)
                 for k in ('filter1', 'filter2', 'filter3', 'filter4', 'filter5') if clean(f.get(k))]
        if not parts or any(p is None or p == 'hand' for p in parts):
            return None
        either = str(f.get('filter_type') or '0').strip() in ('1', 'OR', 'or')
        ok = any(parts) if either else all(parts)
    else:
        return None
    return ok != negated(f)


def per_toucher_teleport(target, inp, names):
    """HM-366: whether a trigger's output to target (with input inp) fires a
    point_teleport aimed at !player that moves only the player who set it
    off (its name ends with one of PER_TOUCHER_TELEPORTS)."""
    p = names.get(target)
    return (inp == 'Teleport' and p is not None and p.get('classname') == 'point_teleport'
            and clean(p.get('target')) == '!player'
            and any(target.endswith(s) for s in PER_TOUCHER_TELEPORTS))


def trigger_rows(found, names):
    """HM-110: model -> 'no', or the outputs aimed at !activator
    ('out,input,param,delay' each) of a trigger a player sets off. HM-366:
    and its outputs that fire a per-toucher teleport aimed at !player, as
    'out,HLAMP_Teleport,teleport name,delay'. A model two triggers share
    with different rows is left out."""
    rows = {}
    for model, sf, fname, conns in found:
        verdict = passes_player(fname, names) if fname else True
        if not sf & PLAYER_FLAGS or verdict is False:
            row = 'no'
        else:
            acts = []
            if verdict != 'hand':
                for cn in conns:
                    target = clean(cn.get('m_targetName'))
                    if per_toucher_teleport(target, cn.get('m_inputName'), names):
                        acts.append('%s,%s,%s,%s' % (cn.get('m_outputName'), TELEPORT_ACT, target,
                                                     fmt(num(cn.get('m_flDelay'), 0))))
                        continue
                    if target != '!activator':
                        continue
                    param = urllib.parse.quote(clean(str(cn.get('m_overrideParam') or '')).strip(),
                                               safe='._-@!') or '-'
                    acts.append('%s,%s,%s,%s' % (cn.get('m_outputName'), cn.get('m_inputName'),
                                                 param, fmt(num(cn.get('m_flDelay'), 0))))
            if not acts:
                row = None
            else:
                row = 'act ' + ' '.join(acts)
        if model in rows and rows[model] != row:
            rows[model] = None
        else:
            rows[model] = row
    return {m: r for m, r in rows.items() if r}


def place(p):
    """An unnamed entity's key: where it stands, @x,y,z."""
    return '@' + ','.join('%d' % round(float(v)) for v in str(p.get('origin') or '0 0 0').split())


def fence_rows(fences, feeds):
    """HM-92: key -> 'on|off feed ...' for each fence. fences: (name, key,
    starts on); feeds: (source, output, target, input, delay) of every
    connection in the map. A feed is 'source,output,on|off|toggle,delay'
    ('-' when none); a feed from an unnamed source can't be hooked and is
    left out. A key two fences share with different rows is left out."""
    rows = {}
    for name, key, on in fences:
        got = []
        if name:
            for src, out, target, inp, delay in feeds:
                if target == name and inp in FENCE_INPUTS and src:
                    got.append('%s,%s,%s,%s' % (src, out, FENCE_INPUTS[inp], fmt(num(delay, 0))))
        row = '%s %s' % ('on' if on else 'off', ' '.join(sorted(set(got))) or '-')
        rows[key] = row if rows.get(key, row) == row else None
    return {k: r for k, r in rows.items() if r}


def wired(cls):
    """HM-116: whether a template's entity of class cls gets wire rows."""
    return cls in WIRED or any(cls.startswith(p) for p in WIRED_PREFIXES)


def wire_rows(made):
    """HM-116: name -> 'out,target,input,param,delay ...' for each named
    entity a template makes (made: (name, connections)). A param is
    %-quoted ('-' when none). A name two templates give different wiring is
    left out."""
    rows = {}
    for name, conns in made:
        got = []
        for cn in conns:
            target = clean(cn.get('m_targetName'))
            if not target or not cn.get('m_outputName') or not cn.get('m_inputName'):
                continue
            param = urllib.parse.quote(clean(str(cn.get('m_overrideParam') or '')).strip(),
                                       safe='._-@!') or '-'
            got.append('%s,%s,%s,%s,%s' % (cn.get('m_outputName'), target, cn.get('m_inputName'),
                                           param, fmt(num(cn.get('m_flDelay'), 0))))
        if not got:
            continue
        row = ' '.join(got)
        rows[name] = row if rows.get(name, row) == row else None
    return {n: r for n, r in rows.items() if r}


def made_rows(props, main_names):
    """HM-328: name -> class of each named physics prop a template makes
    (props: (name, class)), unless the map's own lump has an entity of that
    name (it could be listed at load in both games) or the name has a space
    (the addon's rows are split at spaces). A name two templates give
    different classes is left out."""
    rows = {}
    for name, cls in props:
        if not name or name in main_names or any(c.isspace() for c in name):
            continue
        rows[name] = cls if rows.get(name, cls) == cls else None
    return {n: c for n, c in rows.items() if c}


def scan(path):
    entries, data_start = entlump.read_dir(path)
    # HM-116: (name, connections) of each wired entity a template makes.
    made = []
    # HM-328: (name, class) of each physics prop a template makes; the
    # names in the map's own lump.
    props, main_names = [], set()
    looks, crates, skipped = [], {}, 0
    # HM-72: name -> (outputs, own filter); name -> set of tie lines; and
    # what isn't treated, by kind.
    damage, ties, other = {}, {}, {}
    # HM-110: (model, spawnflags, filter, connections) of each trigger, and
    # every named entity's key values (its filter may come after it).
    found, names = [], {}
    # HM-92: (name, key, starts on) of each fence; every connection.
    fences, feeds = [], []
    with open(path, 'rb') as f:
        for name, arch, off, ln, pre in entries:
            if arch != 0x7fff or not name.endswith('.vents_c'):
                continue
            f.seek(data_start + off)
            root = entlump.resource_data(pre + f.read(ln))
            for ent in root.get('m_entityKeyValues', []):
                try:
                    p = entlump.entity_props(ent['m_keyValuesData'])
                except Exception:
                    skipped += 1
                    continue
                cls = p.get('classname')
                n = clean(p.get('targetname'))
                if n:
                    names.setdefault(n, p)
                    if not name.endswith(MAIN_LUMP) and wired(cls):
                        made.append((n, ent.get('m_connections') or []))
                    if name.endswith(MAIN_LUMP):
                        main_names.add(n)
                    elif str(cls or '').startswith('prop_physics'):
                        props.append((n, cls))
                for cn in ent.get('m_connections') or []:
                    feeds.append((n, cn.get('m_outputName'), clean(cn.get('m_targetName')),
                                  cn.get('m_inputName'), cn.get('m_flDelay')))
                if cls == FENCE:
                    fences.append((n, n or place(p), not truthy(p.get('startdisabled'))))
                if cls in TRIGGERS:
                    model = os.path.basename(str(p.get('model') or '').replace('\\', '/'))
                    if model.endswith('.vmdl'):
                        found.append((model[:-5], flags(p.get('spawnflags')),
                                      clean(p.get('filtername')), ent.get('m_connections') or []))
                if cls.startswith('phys_'):
                    outs = logic_outputs(n, ent.get('m_connections') or [], ('OnBreak',))
                    if outs:
                        if not n or cls not in HELD_TIES:
                            other[cls] = other.get(cls, 0) + 1
                        else:
                            ties.setdefault(n, set()).add((cls, clean(p.get('attach1')) or '-',
                                clean(p.get('attach2')) or '-',
                                motions(p) if cls == 'phys_genericconstraint' else '-'))
                    continue
                outs = logic_outputs(n, ent.get('m_connections') or [], DAMAGE_OUTS)
                if outs:
                    if cls.startswith('prop_') or cls.startswith('func_'):
                        # An unnamed one by where it stands: @x,y,z.
                        key = n or place(p)
                        old = damage.get(key, (set(), False, cls))
                        damage[key] = (old[0] | outs, old[1] or bool(clean(p.get('damagefilter'))), cls)
                    else:
                        kind = 'npc_*' if cls.startswith('npc_') else cls
                        other[kind] = other.get(kind, 0) + 1
                if cls == 'trigger_look':
                    model = os.path.basename(str(p.get('model') or '').replace('\\', '/'))
                    target = clean(p.get('target'))
                    if not model.endswith('.vmdl') or not target:
                        skipped += 1
                        continue
                    looks.append((model[:-5], target, num(p.get('fieldofview'), 0.9),
                                  num(p.get('looktime'), 0.5),
                                  1 if flags(p.get('spawnflags')) & LOOK_ONCE else 0,
                                  num(p.get('timeout'), 0)))
                elif cls == 'item_item_crate':
                    n = clean(p.get('targetname'))
                    if not n:
                        continue
                    keys = (str(p.get('itemclass') or ''), int(num(p.get('itemcount'), 1)),
                            int(num(p.get('crateappearance'), 0)),
                            int(num(p.get('ammobalancing_removable'), 0)))
                    if not keys[0]:
                        continue
                    # Two crates of one name with different contents: left
                    # to the addon's default.
                    crates[n] = keys if crates.get(n, keys) == keys else None
    # A name two constraints share with different attachments can't be
    # told apart in a game: left out (counted).
    held = {}
    for n, lines in ties.items():
        if len(lines) == 1:
            held[n] = next(iter(lines))
        else:
            other['phys_* (one name, two holds)'] = other.get('phys_* (one name, two holds)', 0) + len(lines)
    return (sorted(set(looks)), {n: k for n, k in crates.items() if k}, skipped,
            damage, held, other, trigger_rows(found, names), fence_rows(fences, feeds),
            wire_rows(made), made_rows(props, main_names))


def truthy(v):
    return v is True or str(v or '').strip().lower() in ('1', 'true')


def fmt(x):
    return ('%.3f' % x).rstrip('0').rstrip('.')


def main():
    args = sys.argv[1:]
    lua = '--lua' in args
    dmg = '--damage' in args
    args = [a for a in args if a not in ('--lua', '--damage')]
    folder, names = args[0], args[1:]
    rows = []
    for m, path in maps(folder, names):
        try:
            rows.append((m,) + scan(path))
        except Exception as e:
            print('-- %s: %s' % (m, e), file=sys.stderr)
    if lua:
        def block(lines):
            return '[[\n' + '\n'.join('            ' + l for l in lines) + '\n        ]]'
        # Not a local: the addon's main chunk is at Lua's 200.
        print('S.MAP_KEYS = {')
        print('looks = {')
        for m, looks, *_ in rows:
            if looks:
                print('    %s = %s,' % (m, block(
                    '%s %s %s %s %d %s' % (mo, t, fmt(fov), fmt(lt), once, fmt(to))
                    for mo, t, fov, lt, once, to in looks)))
        print('},')
        print('crates = {')
        for m, _, crates, *_ in rows:
            if crates:
                print('    %s = %s,' % (m, block(
                    '%s %s %d %d %d' % ((n,) + crates[n]) for n in sorted(crates))))
        print('},')
        print('damage = {')
        for m, _, _, _, damage, *_ in rows:
            if damage:
                print('    %s = %s,' % (m, block(
                    '%s %s %d %s' % (n, ','.join(sorted(damage[n][0])), damage[n][1], damage[n][2])
                    for n in sorted(damage))))
        print('},')
        print('ties = {')
        for m, _, _, _, _, held, *_ in rows:
            if held:
                print('    %s = %s,' % (m, block(
                    '%s %s %s %s %s' % ((n,) + held[n]) for n in sorted(held))))
        print('},')
        print('triggers = {')
        for m, *_, trig, _, _, _ in rows:
            if trig:
                print('    %s = %s,' % (m, block('%s %s' % (k, trig[k]) for k in sorted(trig))))
        print('},')
        print('fences = {')
        for m, *_, fen, _, _ in rows:
            if fen:
                print('    %s = %s,' % (m, block('%s %s' % (k, fen[k]) for k in sorted(fen))))
        print('},')
        print('wires = {')
        for m, *_, wir, _ in rows:
            if wir:
                print('    %s = %s,' % (m, block('%s %s' % (k, wir[k]) for k in sorted(wir))))
        print('},')
        print('made = {')
        for m, *_, mad in rows:
            if mad:
                print('    %s = %s,' % (m, block('%s %s' % (k, mad[k]) for k in sorted(mad))))
        print('},')
        print('}')
        return
    if dmg:
        print('| Map | Props and breakables (own filter) | Constraints held | Not treated |')
        print('| --- | --- | --- | --- |')
        tot = [0, 0, 0, 0]
        for m, _, _, _, damage, held, other, *_ in rows:
            if not (damage or held or other):
                continue
            own = sum(1 for v in damage.values() if v[1])
            rest = sum(other.values())
            tot = [tot[0] + len(damage), tot[1] + own, tot[2] + len(held), tot[3] + rest]
            print('| `%s` | %d (%d) | %d | %s |' % (m, len(damage), own, len(held), ', '.join(
                '%s %d' % (k, other[k]) for k in sorted(other)) or '0'))
        print('| All | %d (%d) | %d | %d |' % tuple(tot))
        return
    for m, looks, crates, skipped, *_ in rows:
        if not (looks or crates):
            continue
        print('== %s (%d entities not read)' % (m, skipped))
        for mo, t, fov, lt, once, to in looks:
            print('LOOK %s target=%s fov=%s time=%s once=%d timeout=%s' % (
                mo, t, fmt(fov), fmt(lt), once, fmt(to)))
        for n in sorted(crates):
            print('CRATE %s %s count=%d appearance=%d removable=%d' % ((n,) + crates[n]))


if __name__ == '__main__':
    main()
