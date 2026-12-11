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

    python tools/mapkeys.py "<game>/game/hlvr/maps" [map ...]
    python tools/mapkeys.py "<game>/game/hlvr/maps" --lua

--lua prints both as the addon keeps them (S.MAP_KEYS.looks and
S.MAP_KEYS.crates in hlamp_main.lua). Only
entity names, model names and numbers are printed, never game files.
"""
import os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import entlump  # noqa: E402
from randomlogic import clean, maps  # noqa: E402

for k in ('fieldofview', 'looktime', 'timeout', 'test_occlusion', 'itemclass',
          'itemcount', 'crateappearance', 'ammobalancing_removable'):
    entlump.HASHES[entlump.murmur2(k.encode())] = k

LOOK_ONCE = 128  # trigger_look's "Fire Once" spawnflag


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
    return sorted(set(looks)), {n: k for n, k in crates.items() if k}, skipped


def fmt(x):
    return ('%.3f' % x).rstrip('0').rstrip('.')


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
        def block(lines):
            return '[[\n' + '\n'.join('            ' + l for l in lines) + '\n        ]]'
        # Not a local: the addon's main chunk is at Lua's 200.
        print('S.MAP_KEYS = {')
        print('looks = {')
        for m, looks, _, _ in rows:
            if looks:
                print('    %s = %s,' % (m, block(
                    '%s %s %s %s %d %s' % (mo, t, fmt(fov), fmt(lt), once, fmt(to))
                    for mo, t, fov, lt, once, to in looks)))
        print('},')
        print('crates = {')
        for m, _, crates, _ in rows:
            if crates:
                print('    %s = %s,' % (m, block(
                    '%s %s %d %d %d' % ((n,) + crates[n]) for n in sorted(crates))))
        print('},')
        print('}')
        return
    for m, looks, crates, skipped in rows:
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
