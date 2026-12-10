"""Compare entity dumps from the addon's `hlamp_entdump` (HM-26).

The dumps are the `.ent` files the `entdump` example writes
(`cargo run -p hlamp-check --example entdump`): one
`HLAMP 2 ENT i=... class=... name=... model=... origin=... angles=...
parent=... sg=...` line per entity, then an `ENTDONE` line.

    python tools/entcompare.py same A.ent B.ent
        Are two dumps of the same map the same entity for entity? Matches
        by entity index, then says how many indices hold the same class,
        name, model and parent, and how far origins and angles differ.

    python tools/entcompare.py change A.ent B.ent
        What changed from A to B in one game (entities spawned, removed,
        moved): for a dump at load against one taken later.

    python tools/entcompare.py spawned LOAD_A SPAWNED_A LOAD_B SPAWNED_B
        Entities that appeared between LOAD and SPAWNED in each run: do the
        two runs give them the same indices, classes and places?

    python tools/entcompare.py order A.ent B.ent
        Matches entities by (class, name, k), k counting entities of the same
        class and name in index order and in the game's walk order (n=):
        an id that survives different indices. Says how many keys match and
        whether matched entities stand in the same place.

    python tools/entcompare.py match A.ent B.ent
        The id scheme chapter.md proposes: B's entities matched to A's by
        class and name, nearest place within 16 units. Counts matches, close
        calls and leftovers (and, for two fresh loads, wrong matches).

    python tools/entcompare.py keys A.ent
        How unique other id candidates are in one dump (name, class+name,
        class+model+origin).

    python tools/entcompare.py counts A.ent
        Entities per class, and per kind (physics props, doors, ...).

Exit code 0 unless a file can't be read. Only the standard library.
"""

import collections
import math
import re
import sys

FIELD = re.compile(r"(\w+)=(\S*)")


def load(path):
    ents = {}
    done = None
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            if " ENTDONE " in line:
                done = dict(FIELD.findall(line))
                continue
            if " ENT " not in line:
                continue
            d = dict(FIELD.findall(line))
            d["i"] = int(d["i"])
            d["o"] = vec(d.get("origin"))
            d["a"] = vec(d.get("angles"))
            ents[d["i"]] = d
    if done is not None and int(done["count"]) != len(ents):
        print(f"WARNING: {path}: ENTDONE says {done['count']}, read {len(ents)}")
    return ents


def vec(text):
    if not text or text == "none":
        return None
    return tuple(float(x) for x in text.split(","))


def dist(a, b):
    if a is None or b is None:
        return 0.0 if a == b else math.inf
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def angdist(a, b):
    if a is None or b is None:
        return 0.0 if a == b else math.inf
    return max(abs((x - y + 180) % 360 - 180) for x, y in zip(a, b))


def ident(e):
    # Not the model: some items pick a random model at spawn (resin).
    return (e["class"], e["name"])


def band(i):
    return "server-only (index >= 16384)" if i >= 16384 else "networked (index < 16384)"


def ours(e):
    return e["class"] == "logic_script" and e["name"].startswith("hlamp")


def same(a_path, b_path):
    a, b = load(a_path), load(b_path)
    print(f"A: {a_path}: {len(a)} entities\nB: {b_path}: {len(b)} entities")
    both = sorted(set(a) & set(b))
    only_a = sorted(set(a) - set(b))
    only_b = sorted(set(b) - set(a))
    print(f"indices in both: {len(both)}; only in A: {len(only_a)}; only in B: {len(only_b)}")
    for label, idx, src in (("only in A", only_a, a), ("only in B", only_b, b)):
        for i in idx[:15]:
            e = src[i]
            print(f"  {label}: i={i} {e['class']} {e['name']} {e['model']}")
    stats = collections.Counter()
    worst = collections.defaultdict(float)
    for i in both:
        x, y = a[i], b[i]
        k = band(i)
        stats[k, "total"] += 1
        if ident(x) != ident(y):
            stats[k, "different class or name"] += 1
            if stats[k, "different class or name"] <= 10:
                print(f"  DIFFERENT at i={i}: A {ident(x)} / B {ident(y)}")
            continue
        stats[k, "same class and name"] += 1
        if x["model"] != y["model"]:
            stats[k, "  of those, a different model"] += 1
        if x["parent"] == y["parent"]:
            stats[k, "same parent"] += 1
        d = dist(x["o"], y["o"])
        ad = angdist(x["a"], y["a"])
        if d <= 0.01 and ad <= 0.01:
            stats[k, "same place (0.01)"] += 1
        elif d <= 1.0 and ad <= 1.0:
            stats[k, "within 1 unit / 1 degree"] += 1
        else:
            stats[k, "moved more than 1 unit or 1 degree"] += 1
            key = x["class"]
            worst[key] = max(worst[key], d)
            if stats[k, "moved more than 1 unit or 1 degree"] <= 10:
                print(f"  MOVED at i={i}: {x['class']} {x['name']} by {d:.2f} units, {ad:.2f} degrees")
    for k in sorted({k for k, _ in stats}):
        print(f"{k}:")
        for what in ("total", "same class and name", "  of those, a different model", "same parent", "same place (0.01)",
                     "within 1 unit / 1 degree", "moved more than 1 unit or 1 degree",
                     "different class or name"):
            print(f"  {what}: {stats[k, what]}")
    if worst:
        print("largest moves by class: " + ", ".join(f"{c} {d:.1f}" for c, d in sorted(worst.items())))


def change(a_path, b_path):
    a, b = load(a_path), load(b_path)
    print(f"from {a_path} ({len(a)}) to {b_path} ({len(b)})")
    gone = sorted(set(a) - set(b))
    new = sorted(set(b) - set(a))
    reused = [i for i in sorted(set(a) & set(b)) if ident(a[i]) != ident(b[i])]
    moved = [i for i in sorted(set(a) & set(b))
             if ident(a[i]) == ident(b[i]) and (dist(a[i]["o"], b[i]["o"]) > 1.0 or angdist(a[i]["a"], b[i]["a"]) > 1.0)]
    print(f"removed: {len(gone)}; new: {len(new)}; index reused by another entity: {len(reused)}; moved > 1 unit/degree: {len(moved)}")
    for label, idx, src in (("removed", gone, a), ("new", new, b), ("reused", reused, b)):
        c = collections.Counter(src[i]["class"] for i in idx)
        if c:
            print(f"  {label} by class: " + ", ".join(f"{k} {v}" for k, v in c.most_common()))
    if new:
        print("  new indices: " + ", ".join(str(i) for i in new[:40]))
    c = collections.Counter(b[i]["class"] for i in moved)
    if c:
        print("  moved by class: " + ", ".join(f"{k} {v}" for k, v in c.most_common()))


def spawned(la, sa, lb, sb):
    la, sa, lb, sb = load(la), load(sa), load(lb), load(sb)
    new_a = {i: sa[i] for i in set(sa) - set(la)}
    new_b = {i: sb[i] for i in set(sb) - set(lb)}
    print(f"run A: {len(new_a)} new entities; run B: {len(new_b)} new entities")
    same_i = set(new_a) & set(new_b)
    ok = [i for i in same_i if ident(new_a[i]) == ident(new_b[i])]
    print(f"same index in both runs: {len(same_i)}; of those same class and name: {len(ok)}")
    if ok:
        far = max(dist(new_a[i]["o"], new_b[i]["o"]) for i in ok)
        print(f"  largest origin difference among them: {far:.2f}")
    for i in sorted(set(new_a) ^ set(new_b))[:20]:
        e = new_a.get(i) or new_b.get(i)
        print(f"  only in {'A' if i in new_a else 'B'}: i={i} {e['class']} {e['name']}")
    for i in sorted(new_a)[:20]:
        e = new_a[i]
        print(f"  A new: i={i} {e['class']} {e['name']} {e['model']} parent={e['parent']}")


def keyed(ents, order):
    """Gives every entity the key (class, name, k): k counts entities with
    the same class and name, in `order` ("index" or "walk", the game's own
    Entities:Next order). The player, the world and our own script are left
    out: they are not part of the map."""
    pool = [e for e in ents.values()
            if e["class"] not in ("player", "worldent", "viewmodel") and not ours(e)]
    pool.sort(key=lambda e: e["i"] if order == "index" else int(e.get("n", e["i"])))
    seen = collections.Counter()
    out = {}
    for e in pool:
        seen[ident(e)] += 1
        out[ident(e) + (seen[ident(e)],)] = e
    return out


def order(a_path, b_path):
    a, b = load(a_path), load(b_path)
    print(f"A: {a_path} ({len(a)})\nB: {b_path} ({len(b)})")
    for how in ("index", "walk"):
        if how == "walk" and not all("n" in e for e in list(a.values()) + list(b.values())):
            print("walk: no walk order (n=) in these dumps")
            continue
        ka, kb = keyed(a, how), keyed(b, how)
        both = set(ka) & set(kb)
        places = collections.Counter()
        wrong = []
        for k in both:
            d = dist(ka[k]["o"], kb[k]["o"])
            if d <= 0.01:
                places["same place (0.01)"] += 1
            elif d <= 16:
                places["within 16 units"] += 1
            else:
                places["far apart (> 16 units)"] += 1
                wrong.append((k, d))
        print(f"key (class, name, k-th in {how} order): {len(both)} keys in both, "
              f"{len(set(ka) - set(kb))} only in A, {len(set(kb) - set(ka))} only in B; "
              + ", ".join(f"{w} {n}" for w, n in sorted(places.items())))
        for k, d in sorted(wrong, key=lambda x: -x[1])[:8]:
            print(f"  far apart: {k[0]} {k[1]} #{k[2]}: {d:.1f} units "
                  f"(A i={ka[k]['i']}, B i={kb[k]['i']})")


def match(a_path, b_path, radius=16.0):
    """The proposed scheme: B's entities are matched to A's (the host's) by
    class and name, each to the nearest unmatched one within `radius` units,
    closest pairs first. Says how many match, how many are close calls (a
    second candidate within `radius` of the best), and, when both dumps come
    from fresh loads of the same history, how many matches have the same
    index (which is then the truth)."""
    a, b = load(a_path), load(b_path)
    skip = lambda e: e["class"] in ("player", "worldent", "viewmodel") or ours(e)
    groups = collections.defaultdict(lambda: ([], []))
    for e in a.values():
        if not skip(e):
            groups[ident(e)][0].append(e)
    for e in b.values():
        if not skip(e):
            groups[ident(e)][1].append(e)
    matched, same_index, close, unmatched_a, unmatched_b = 0, 0, 0, [], []
    by_walk, walk_same_index = 0, 0
    for key, (xs, ys) in groups.items():
        pairs = sorted((dist(x["o"], y["o"]), x["i"], y["i"]) for x in xs for y in ys)
        used_x, used_y = set(), set()
        for d, xi, yi in pairs:
            if d > radius:
                break
            if xi in used_x or yi in used_y:
                continue
            used_x.add(xi)
            used_y.add(yi)
            matched += 1
            same_index += xi == yi
            others = [p for p in pairs if p[1] == xi and p[2] != yi and p[0] <= radius]
            if others:
                close += 1
        # Then what is left, in the game's walk order (things that move
        # while the map loads: a train, floating plants).
        left_x = sorted((x for x in xs if x["i"] not in used_x), key=lambda e: int(e.get("n", e["i"])))
        left_y = sorted((y for y in ys if y["i"] not in used_y), key=lambda e: int(e.get("n", e["i"])))
        k = min(len(left_x), len(left_y))
        by_walk += k
        walk_same_index += sum(1 for x, y in zip(left_x, left_y) if x["i"] == y["i"])
        unmatched_a += left_x[k:]
        unmatched_b += left_y[k:]
    print(f"A: {a_path}\nB: {b_path}")
    print(f"match by class+name, nearest within {radius:g} units: {matched} matched "
          f"({same_index} with the same index), {close} with a second candidate in range, "
          f"then {by_walk} of the rest by walk order ({walk_same_index} with the same index); "
          f"{len(unmatched_a)} of A unmatched, {len(unmatched_b)} of B unmatched")
    for label, rest in (("A", unmatched_a), ("B", unmatched_b)):
        c = collections.Counter(f"{e['class']} {e['name']}" for e in rest)
        if c:
            print(f"  unmatched in {label}: " + ", ".join(f"{k} {v}" for k, v in c.most_common(12)))


def keys(path):
    a = load(path)
    ents = [e for e in a.values() if e["class"] not in ("player", "worldent") and not ours(e)]
    n = len(ents)
    named = [e for e in ents if e["name"] != "-"]
    print(f"{path}: {n} entities, {len(named)} with a name")

    def uniq(label, key, pool):
        c = collections.Counter(key(e) for e in pool)
        u = sum(1 for e in pool if c[key(e)] == 1)
        print(f"  {label}: {u} of {len(pool)} unique")

    uniq("name (named ones)", lambda e: e["name"], named)
    uniq("class+name (all)", lambda e: (e["class"], e["name"]), ents)
    uniq("class+model+origin to 1 unit (all)",
         lambda e: (e["class"], e["model"], tuple(round(x) for x in (e["o"] or ()))), ents)
    uniq("class+model+origin to 0.01 (all)",
         lambda e: (e["class"], e["model"], e["o"]), ents)


KINDS = [
    ("physics props", lambda c: c in ("prop_physics", "prop_physics_override", "prop_physics_multiplayer",
                                     "prop_ragdoll", "func_physbox") or c.startswith("item_hlvr_prop")),
    ("doors", lambda c: "door" in c),
    ("buttons and handles", lambda c: c in ("func_button", "prop_animinteractable", "prop_hlvr_crafting_station_console")
     or "button" in c),
    ("triggers", lambda c: c.startswith("trigger_")),
    ("logic", lambda c: c.startswith("logic_") or c.startswith("math_") or c.startswith("filter_")
     or c in ("point_template", "env_entity_maker")),
    ("NPCs", lambda c: c.startswith("npc_") and c not in ("npc_barnacle_tongue_tip",)),
    ("puzzles (multitool and hacking)", lambda c: "holo_hacking" in c or "hacking" in c or "toner" in c
     or c.startswith("info_hlvr_toner")),
    ("items and pickups", lambda c: c.startswith("item_")),
    ("autosaves", lambda c: "autosave" in c),
    ("level changes", lambda c: c in ("trigger_changelevel", "trigger_transition", "info_landmark")),
]


def counts(path):
    a = {i: e for i, e in load(path).items() if not ours(e)}
    c = collections.Counter(e["class"] for e in a.values())
    print(f"{path}: {len(a)} entities (not counting our own script), {len(c)} classes")
    for kind, test in KINDS:
        inkind = {k: v for k, v in c.items() if test(k)}
        total = sum(inkind.values())
        print(f"  {kind}: {total}: " + ", ".join(f"{k} {v}" for k, v in sorted(inkind.items(), key=lambda x: -x[1])))
    print("  all classes: " + ", ".join(f"{k} {v}" for k, v in c.most_common()))


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    mode, files = argv[1], argv[2:]
    want = {"same": 2, "change": 2, "spawned": 4, "order": 2, "match": 2, "keys": 1, "counts": 1}
    if want.get(mode) != len(files):
        print(__doc__)
        return 2
    {"same": same, "change": change, "spawned": spawned, "order": order, "match": match, "keys": keys,
     "counts": counts}[mode](*files)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
