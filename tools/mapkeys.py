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

    python tools/mapkeys.py "<game>/game/hlvr/maps" [map ...]
    python tools/mapkeys.py "<game>/game/hlvr/maps" --lua
    python tools/mapkeys.py "<game>/game/hlvr/maps" --damage

--lua prints them as the addon keeps them (S.MAP_KEYS.looks,
S.MAP_KEYS.crates, S.MAP_KEYS.damage and S.MAP_KEYS.ties in
hlamp_main.lua). --damage prints, map by map, how many entities' damage or
break outputs drive map logic, and how a client treats each kind
(docs/research/chapter.md, "Damage and constraint breaks"). Only
entity names, model names and numbers are printed, never game files.
"""
import os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402
from randomlogic import clean, maps  # noqa: E402

for k in ('fieldofview', 'looktime', 'timeout', 'test_occlusion', 'itemclass',
          'itemcount', 'crateappearance', 'ammobalancing_removable', 'damagefilter',
          'attach1', 'attach2', 'linear_motion_x', 'linear_motion_y', 'linear_motion_z',
          'angular_motion_x', 'angular_motion_y', 'angular_motion_z'):
    entlump.HASHES[entlump.murmur2(k.encode())] = k

LOOK_ONCE = 128  # trigger_look's "Fire Once" spawnflag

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


def scan(path):
    entries, data_start = entlump.read_dir(path)
    looks, crates, skipped = [], {}, 0
    # HM-72: name -> (outputs, own filter); name -> set of tie lines; and
    # what isn't treated, by kind.
    damage, ties, other = {}, {}, {}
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
                        key = n or '@' + ','.join(
                            '%d' % round(float(v)) for v in str(p.get('origin') or '0 0 0').split())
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
            damage, held, other)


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
        for m, _, _, _, damage, _, _ in rows:
            if damage:
                print('    %s = %s,' % (m, block(
                    '%s %s %d %s' % (n, ','.join(sorted(damage[n][0])), damage[n][1], damage[n][2])
                    for n in sorted(damage))))
        print('},')
        print('ties = {')
        for m, _, _, _, _, held, _ in rows:
            if held:
                print('    %s = %s,' % (m, block(
                    '%s %s %s %s %s' % ((n,) + held[n]) for n in sorted(held))))
        print('},')
        print('}')
        return
    if dmg:
        print('| Map | Props and breakables (own filter) | Constraints held | Not treated |')
        print('| --- | --- | --- | --- |')
        tot = [0, 0, 0, 0]
        for m, _, _, _, damage, held, other in rows:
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
