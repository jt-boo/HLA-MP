# Map tools

covers: tools/entlump.py, tools/mapkeys.py, tools/test_mapkeys.py, tools/routedraft.py, tools/test_routedraft.py, tools/storycues.py, tools/test_storycues.py, tools/randomlogic.py, tools/campaign.py, tools/modelseqs.py, tools/inventory.py, tools/test_inventory.py

## What it does

VScript can't read most of what a map says about its entities: key values,
output wiring, which triggers a player can set off. These Python tools read
the game's own map and model files on the developer's PC and print what
HLA-MP needs from them, either as text to read or as Lua tables the addon
keeps. They never copy game files: only entity names, classes, places,
model names and numbers come out.

| Tool | What it prints | Used for |
|---|---|---|
| `entlump.py` | one map's entities (class, name, origin, named key values) and every output connection | finding which outputs a puzzle or scene fires; the reader the other tools share |
| `mapkeys.py` | per map: looks, crates, damage, ties, triggers, fences, wires and (HM-328) the physics props a template makes (`made`, which the host never lists at load: they go out as spawns) | `--lua`: the addon's `S.MAP_KEYS` table in `hlamp_world.lua` |
| `randomlogic.py` | per map, with its 3D skybox: random choosers, what feeds them, random timers, map scripts | `--lua`: the addon's `RANDOM_LOGIC` table in `hlamp_world.lua` |
| `storycues.py` | per map, with its 3D skybox: every output wired to a story cue (scene, sound, music, speech, fade, mover, teleport) or, since HM-355, a background event (anim, particle, light, brush, shake) | `--lua`: the whole of `hlamp_storycues.lua` |
| `campaign.py` | per map: starts, level changes, saves, counts of doors, puzzles, enemies, and classes the addon doesn't share yet | the tables in [docs/research/campaign.md](../research/campaign.md) |
| `inventory.py` | every entity class in every campaign map: its count per map, the map and chapter it first appears in, its kind; each map's one-off scripted entities; `--variants`: old classes' new models and kinds; `--check` names the classes and variants the requirements page has no entry for | "everything" being a finite list for [What co-op needs to replicate](../research/coop-requirements.md) (P-7) |
| `routedraft.py` | a draft chapter route in the bots' route format | a starting point for a route in `crates/bot/routes/` |
| `modelseqs.py` | one model's animgraph, attachments and sequences, or its graph's parameters | finding the sequence names an enemy puppet can play |

Usage, with `<game>` the Half-Life: Alyx install folder:

```
python tools/entlump.py "<game>/game/hlvr/maps/a2_hideout.vpk" > out.txt
python tools/mapkeys.py "<game>/game/hlvr/maps" [map ...] [--lua | --damage]
python tools/randomlogic.py "<game>/game/hlvr/maps" [map ...] [--lua]
python tools/storycues.py "<game>/game/hlvr/maps" [map ...] [--lua | --counts]
python tools/campaign.py "<game>/game/hlvr/maps" [map ...] [--chapter N | --summary]
python tools/inventory.py "<game>/game/hlvr/maps" [--chapters 1-3] [--new] [--classes | --variants]
python tools/inventory.py "<game>/game/hlvr/maps" --check docs/research/coop-requirements.md --chapters 1-3
python tools/routedraft.py MAP [MAP ...] [--maps "<game>/game/hlvr/maps"] [--against ROUTE]
python tools/modelseqs.py models/creatures/headcrab_black/headcrab_black.vmdl [--game DIR]
python tools/modelseqs.py --graph animgraphs/headcrab_black.vanmgrph
python tools/test_mapkeys.py
python tools/test_routedraft.py
python tools/test_inventory.py
```

With no map names, the map tools read every campaign map, so their tables
also cover maps no chapter run has visited yet. `routedraft.py`,
`inventory.py` and `modelseqs.py` default to Steam's usual install folder.

**Making the addon's tables again.** After a change to one of the three
table makers, run it with `--lua` and paste or write the output where the
addon keeps it:

- `mapkeys.py --lua` prints the `S.MAP_KEYS = { ... }` block in
  `addon/hlamp/scripts/vscripts/hlamp_world.lua`;
- `randomlogic.py --lua` prints the `RANDOM_LOGIC` table in the same file;
- `storycues.py --lua` prints all of
  `addon/hlamp/scripts/vscripts/hlamp_storycues.lua`, which says at its top
  that it is generated and never edited by hand.

How the addon uses each table is on [The addon](../../addon/README.md) page
("The shared world in the game") and the [Shared world](shared-world.md)
page.

## How it works

### Reading a map (`entlump.py`)

A map is a VPK (`game/hlvr/maps/<map>.vpk`). `read_dir` reads its directory,
and every entity lump in it (`.vents_c`: the map's own and its templates')
is taken out, LZ4 blocks unpacked (`lz4_block`) and the binary KV3 inside
read (`KV3`). Each entity's key values are stored under MurmurHash2 hashes
of their names (`murmur2`, seed `0x31415926`), so the reader names only the
keys in its `KEYS` list (`HASHES`); the rest are left out (HM-320 added
an `ai_relationship`'s `subject`, `disposition`, `rank` and `reciprocal`,
from which `hlamp_standins.lua`'s table of the maps' relationships at
`!player` was taken). A tool that needs
another key adds its hash to `entlump.HASHES` at import (as `randomlogic.py`
and `campaign.py` do). Output connections come out as source output, target,
input, parameter, delay and times. `lump_entities` gives each entity as
(key values, connections); an entity whose field type the reader doesn't
know gets `error` in its key values instead of failing the map.

The other tools import this reader rather than repeat it. The
[In-game check](check.md) has the same reader written again in Rust
(`crates/check/src/maps.rs`), checked against the hashes this one gives.

### The addon's tables (`mapkeys.py`, `randomlogic.py`, `storycues.py`)

All three walk the campaign maps (`randomlogic.maps`), read each map's
entities, and print one block per map. Names are cleaned of the `[PR#]`
prefix templates add (`randomlogic.clean`).

- **`mapkeys.py`** finds, per map:
  - *looks*: every `trigger_look`, keyed by its brush model (the one thing
    VScript can read that tells them apart), with its target, field of
    view, look time, once flag and timeout;
  - *crates*: every named `item_item_crate`'s contents, since a crate a
    client makes without an `ItemClass` deletes itself;
  - *damage*: every `prop_*` or `func_*` whose damage or break outputs drive
    map logic other than its own removal (`logic_outputs`), with whether it
    has its own damage filter; an unnamed one is keyed by its place
    (`@x,y,z`);
  - *ties*: every named constraint whose `OnBreak` drives map logic, what it
    holds, and for a `phys_genericconstraint` how each axis may move;
  - *triggers*: every `trigger_once`, `trigger_multiple` and `trigger_look`
    a player can never set off (`no`: its spawnflags or its filter refuse a
    player, followed through `filter_multi`, in `passes_player`), and every
    one a player does set off whose outputs aim at `!activator`, with those
    outputs (`trigger_rows`). HM-366: an output that fires a
    `point_teleport` aimed at `!player` and named in
    `PER_TOUCHER_TELEPORTS` (the zombie clips'
    `teleport_player_away_from_zombie`) is listed as
    `out,HLAMP_Teleport,<teleport>,delay`: the host holds its own teleport
    and the touching client's game fires its own copy. A scene's teleports
    (`elevator_teleport`) aren't listed: they wait on design question 9;
  - *fences*: every `func_combine_barrier`, whether it starts on, and every
    output of a named entity that turns it on, off or over (`fence_rows`);
  - *wires* (HM-116): every named puzzle or button a template makes (in an
    entity lump other than the map's `default_ents`: `prop_animinteractable`,
    `prop_hlvr_*`, `info_hlvr_*`, `item_combine_console` (HM-117),
    `func_physical_button`, `func_button`),
    with all its outputs (`out,target,input,param,delay`, the param
    %-quoted; `wire_rows`). A client's copy of one has none of the map's
    wiring, so the addon fires these itself (a crank wheel's `Position`
    to its door's `SetPosition`; `a2_train_yard`'s console's `OnCompleted`
    to the relay that deploys its lever and handle).

  `--damage` prints instead how many entities per map have damage or break
  outputs that drive logic, and how a client treats each kind.
- **`randomlogic.py`** finds the random choosers (a `logic_case` sent
  `PickRandom` or `PickRandomShuffle`, a `logic_random_outputs`), the
  outputs that make them pick (feeds), `logic_timer`s with a random interval,
  and map scripts, marked random when the map's VPK holds the script and it
  calls `Random*`. A client's game removes the choosers; the host's pick
  arrives as state. HM-355: it reads each map's 3D skybox too
  (`read_map_all`: the sub-map its `skybox_reference` names, under
  `maps/<map>/`), whose logic runs in the same game; `storycues.py` uses
  the same reader.
- **`storycues.py`** finds every output wired to an entity whose effect a
  player sees or hears in their own game: a choreographed scene, a sound or
  music cue, a radio or speech line, a screen fade, a `func_movelinear`
  part of a scene, or a `trigger_teleport` a scene turns on; and (HM-355,
  [background events](../research/background-events.md)) what logic does
  to an animated prop (`anim`: sequence, skin, body group, colour, on or
  off, never a parent or `Kill`), particles and sparks (`particle`), wired
  lights (`light`), `func_brush` (`brush`), `func_rotating` (`mover`) and
  `env_shake` (`shake`), and (HM-361) a graph actor's graph parameters and
  forced look (`anim`: a `generic_actor` with a `GRAPH_ACTORS` model, the
  snark). A source that
  is a `logic_auto` is marked `load` (it runs in each game at its own load).
  `--counts` prints how many of each kind per map. In the `--lua` table
  each wiring is one line, `source output target input param delay times
  kind`, with the parameter percent-encoded and `-` for none.

### The campaign overview (`campaign.py`)

`campaign.py` knows the game's chapters (`CHAPTERS`, from the game's own
chapter table) and reads every campaign map. Per map it prints the player
starts, each `trigger_changelevel` with its box in the world, its landmark,
whether the landmark stands inside the box (so a route can `change` from
the landmark, or must fire the trigger), whether the next map has that
landmark, and what enables a trigger that starts disabled; the saves; and
counts of doors, puzzles, enemies, makers, scenes, hands and special
entities. It also reads the addon's `SHARED` class prefixes and enemy
puppet `KINDS` (`hlamp_world.lua` and `hlamp_npcs.lua`, `addon_tables`) and lists the
gameplay classes the addon doesn't share yet (`UNSHARED`), those no
chapter 2 map has (`NEW`), and enemy classes a puppet kind takes only by
prefix (`UNTRIED`). `--summary` prints one row
per map, the counts [docs/research/campaign.md](../research/campaign.md)
quotes.

### The inventory (`inventory.py`)

`inventory.py` (HM-272) answers "is the research complete": it lists every
entity class the campaign has, so the requirements page
([What co-op needs to replicate](../research/coop-requirements.md)) can be
checked against it.

- **Reading.** It walks the maps in campaign order (`campaign.py`'s
  `CHAPTERS`), each map's entity lumps, templates included (`read_map`). The
  shared reader can't read a few dozen entities' key values (a field type it
  misreads; 30 in the whole campaign); rather than drop them, `recover`
  finds their class and name by the hashed `classname` and `targetname`
  keys. One class is only seen that way: chapter 3's
  `item_hlvr_prop_flashlight`.
- **First appearance.** `inventory` keeps each class's count per map and the
  first map it appears in, in campaign order. `--chapters A-B` limits what
  is printed (maps after B aren't read), but first appearance always counts
  from chapter 1; `--new` keeps only classes first seen in the range.
- **Kinds.** `kind` sorts a class by what the research asks of it: `npc`
  (enemies, NPCs and the AI around them), `touch` (things a player touches),
  `logic` (map logic and scripted machinery), `effects` (sound and effects),
  `triggers` (triggers and player checks), `player` (the player's own
  systems), `editor` (never changes in play) and `unsorted`. Whole names
  (`EXACT`) win over prefixes (`PREFIXES`, first match); a class no rule
  knows is `unsorted`, never dropped. A ticket that researches an unsorted
  class adds it to its kind (HM-274: `save_photogrammetry_anchor` is
  `editor`), so chapters 1 to 3 have none left.
- **One-off scripted entities** (`scripted`): per map, the named entities
  of the classes in `SCRIPTED` (trains, movers, rotators, scenes, scripted
  sequences, schedules, furniture and actors, thrusters, aim targets,
  timers), every named `logic_relay` with a delayed output, and every named
  `prop_dynamic*` an output sends `SetAnimation` or `SetDefaultAnimation`.
  These are the per-map research's list.
- **Variants** (`--variants`, `VARIANT_KEYS`, `variants`, HM-285): an old
  class used in a new way, which counting classes can't see. For the
  classes in `VARIANT_KEYS`, each value of the listed keys is a variant
  (`class key=value`), with the map it first appears in and its count per
  map. `key_value` reads a key by its name or, when the shared reader
  can't name it, by its hash (`#` and the murmur2 of the name, the names
  found in the game's `server.dll` strings), lower-cases the value (the
  maps spell `battery_special` two ways) and shortens a model to its
  file's base name. With `--new`, `new_variants` keeps those first seen in
  the range of classes first seen before it: a class new in the range is
  its own entry. The keys, and why (each makes the entity a different
  thing in play; names, positions and tuning numbers that differ per
  entity are left out):
  - `npc_combine_s` `model`: grunt, captain, charger
    (`combine_soldier_heavy`) and suppressor are one class.
  - `npc_zombie` `revivable`, `waitforrevival` (the reviver can take it
    over), `armored_headcrab`, `spawnasragdoll`; the headcrab classes
    `spawnasragdoll`, `startburrowed`; `npc_barnacle` `holdforever`;
    `npc_maker` `npctype` (what it makes).
  - `info_hlvr_holo_hacking_plug` `puzzletype` and
    `info_hlvr_holo_hacking_spawn_target` `model`: the hack puzzle's kind
    and its target's shape.
  - `prop_physics`, `prop_physics_override`, `item_hlvr_prop_battery`
    `interactas` (the keycard, which socket a battery fits);
    `prop_physics_override` `carrytype_override` (held in one hand);
    `prop_animinteractable` and `xen_foliage` `model` (each model is a
    different handle or plant); `item_item_crate` `itemclass` (what it
    gives).
  - `info_hlvr_equip_player`'s weapon and gear keys (`rapidfire`, ...):
    what a map start gives the player.
  - `trigger_hurt` `damagetype` (256 is shock: the electrified wire
    traps from chapter 5 on);
    `logic_gameevent_listener` `gameeventitem` (which game event the map
    waits for).

  A `model` on every class was tried and left out: chapters 4 to 6 alone
  have over a thousand new ones, nearly all brush models and props that
  play the same.
- **The check** (`--check PAGE`, `page_heads`, `check`, `check_variants`):
  a class has an entry when a heading starts with it in backticks (several
  may share one heading) or a list item does. A variant has one when the
  class is followed by the variant as `key=value` in backticks
  (`` `npc_combine_s` `model=combine_captain` ``; several may follow one
  class); values compare without case, and a class line alone doesn't
  cover its variants. It prints `MISSING` for each class first seen in the
  range with none and each new variant (as `--variants --new`) with none,
  and exits 1; names on the page that are no campaign class or variant
  print as `UNKNOWN` and don't fail it.

Output: per map, `MAP` then `CLASS <class> <count> <kind> [first]` and
`SCRIPTED <class> <names>`; with `--classes`, one row per class (`class kind
first-chapter first-map count maps`) and a last `#` line counting classes
per kind; with `--variants`, one row per variant (`class key=value kind
first-chapter first-map count maps`) and a last `#` line with how many.

### Drafting a route (`routedraft.py`)

`routedraft.py` uses `campaign.py`'s reading of the maps and prints a DRAFT
route in the format the [Bots and chapter runs](bots.md) page describes
("Chapter runs"). It has never been run as is; it is edited by hand into a
real route.

- Per map, it puts a `step` and a `go` at every `trigger_once` and
  `trigger_autosave` volume (`walk_points`). The point is the volume's
  middle on the floor where the lump shows one (the lowest prop, item,
  enemy or path corner standing inside it), otherwise its middle height.
- The order starts at the player start (first map) or the landmark the
  player arrives at, takes the nearest next point, then shortens the path
  by swapping (2-opt, `order_points`), ending at the level change. A
  trigger another trigger enables always comes after it (`precedence`).
- Each map ends in a `change` line at its level change: the trigger's
  middle on its floor, or the landmark and the trigger's name when the
  trigger may be in the air (`change_line`). A map the map's own logic
  loads with a `map` command, with no level change, gets `fire` and `load`
  lines instead (`load_lines`).
- Doors, buttons, puzzles and enemies within `NEAR` units of a step are
  printed as `#` comments, to be turned into `fire`, `solve` or `press`
  lines where they matter. Volumes wider than `BIG` units are left out and
  listed in the map's header.

`--against ROUTE` prints, for each `go` and `change` point of an existing
route, the nearest draft point and how far it is, to check the draft
against a route that works.

### Models (`modelseqs.py`)

`modelseqs.py` takes a model (`.vmdl_c`) or an animgraph out of the game's
`pak01` VPK (with `entlump.read_dir`), reads its KV3 blocks (`entlump.KV3`),
and prints its animgraph, attachments and sequences (name, `loop` for a
looping one, and its activities), or with `--graph` the graph's parameter
names. A puppet (a `prop_dynamic`) can only play sequence names its model
has; [docs/research/enemies.md](../research/enemies.md) found each
headcrab kind's names this way.

### Tests

`test_mapkeys.py` checks `mapkeys.trigger_rows` on made-up entities and
filters (object-only triggers refused, player filters, `filter_multi`, the
`!activator` outputs, HM-366's per-toucher teleports), and `mapkeys.wire_rows` on a template's wheel and
its door (HM-116). `test_routedraft.py` checks `routedraft.py`'s point
placing, ordering, level change and `load` lines on small made-up lumps.
`test_inventory.py` checks `inventory.py`'s kinds, first appearance and
counts, the page check (a removed entry is reported, a later chapter's
class isn't), the one-off scripted entities and `recover` (HM-272), and the
variants: values by name and by hash, in lower case, only the listed keys,
new ones only of older classes, and the variant check (a removed variant is
reported, a class line doesn't cover it, several on one line) (HM-285).
All three run with plain `python` and need no game files, and both are part of
the project's one test command, `python tools/run_tests.py` (every
`tools/test_*.py` after the Rust tests; see
[Workspace and building](../../crates/README.md)), so every change and every
review runs them (HM-226).

## Limits

- The tools read the game's files, so they need Half-Life: Alyx installed;
  only the test files run without it.
- Key values whose names aren't in `entlump.KEYS` (or added by a tool) are
  left out. A few entities use field types the reader skips (they print
  `class=?` with an error); none of the puzzle entities do.
- The tables the addon keeps are copies: a change to a tool does nothing in
  the game until its `--lua` output is written into the addon again.
- `routedraft.py`'s output is a draft: points are guesses from trigger
  volumes, and doors, puzzles and enemies are only comments.
- `campaign.py` reads `SHARED` from `hlamp_world.lua` and `KINDS` from
  `hlamp_npcs.lua` by pattern; if either file is missing it reports every gameplay class as unshared.
- `inventory.py`'s kinds are a first sort by class name; the research
  tickets move a class when its entry shows it belongs elsewhere. Its check
  sees only whether a class has an entry, not whether the entry is filled
  in.
- No tool has a `--help`; their options are in each file's opening comment
  and above.

## Where it lives

```
tools/entlump.py          the map reader: VPK directory, LZ4, KV3, key hashes,
                          entities and connections (also a tool of its own)
tools/mapkeys.py          S.MAP_KEYS: looks, crates, damage, ties, triggers,
                          fences, wires
tools/test_mapkeys.py     unit tests for mapkeys.py's trigger, fence and wire rows
tools/randomlogic.py      RANDOM_LOGIC; also the map list and name cleaning
                          the other table makers use
tools/storycues.py        hlamp_storycues.lua
tools/campaign.py         the campaign overview, map by map
tools/inventory.py        every class per map, first appearance, kinds, one-off
                          scripted entities, the requirements page check
tools/test_inventory.py   unit tests for inventory.py
tools/routedraft.py       draft chapter routes
tools/test_routedraft.py  unit tests for routedraft.py
tools/modelseqs.py        a model's sequences, attachments and animgraph
```

What the tables feed: `addon/hlamp/scripts/vscripts/hlamp_world.lua`
(`S.MAP_KEYS`, `RANDOM_LOGIC`) and
`addon/hlamp/scripts/vscripts/hlamp_storycues.lua`, on
[The addon](../../addon/README.md) page. Routes live in
`crates/bot/routes/` ([Bots and chapter runs](bots.md)).
`tools/entcompare.py` is on the [In-game check](check.md) page.

## Decisions

- **Read the maps offline, keep tables in the addon.** VScript can't read
  key values or output wiring, so what the addon needs is read here once
  and kept as Lua tables, rather than probed in the game at each load
  (HM-48).
- **Generated, never hand-edited.** The tables come only from `--lua`
  output, so making them again from the maps gives the same result and a
  hand edit can't drift from the maps.
- **Every campaign map by default.** The tables cover the whole campaign,
  not just the maps a run has reached, so a new chapter starts with its
  maps' tables already in the addon.
- **One reader, shared.** Every tool imports `entlump.py` instead of its
  own copy; the Rust copy in the in-game check is checked against it.
- **Names, places and numbers only.** No tool prints game files or their
  contents beyond what the work needs, so the output can be quoted in docs
  and committed tables.
- **The inventory is its own tool** (HM-272), not a `campaign.py` mode:
  `campaign.py` answers "what does a route meet and what does the addon
  share", `inventory.py` "what is every class and where does it first
  appear". It reuses `campaign.py`'s chapter table and the shared reader,
  and keeps its own entity loop only to recover the entities the reader
  can't read.
- **Routes are drafted, then edited.** `routedraft.py` gives a starting
  point and a way to compare (`--against`), not a route to run unread
  (HM-84).

## History

- HM-28 (2026-12-10): `entlump.py` was written to find which outputs a
  puzzle fires, for the puzzles and physics research.
- HM-55 (2026-12-10): `entlump.py` learned the scripted sequence key names.
- HM-63 (2026-12-11): `randomlogic.py` and the addon's `RANDOM_LOGIC` table.
- HM-48 (2026-12-11): `mapkeys.py` with looks and crates.
- HM-72 (2026-12-11): `mapkeys.py` added damage and ties, and `--damage`.
- HM-51 (2026-12-11): `storycues.py` and `hlamp_storycues.lua`.
- HM-83 (2026-12-11): `campaign.py` and docs/research/campaign.md.
- HM-84 (2026-12-11): `routedraft.py` and its tests.
- HM-98 (2026-12-11): the repo moved to the top level; the tools moved with
  it.
- HM-90 (2026-12-12): `routedraft.py` writes `fire` and `load` lines for a
  map the map's own logic loads.
- HM-110 (2026-12-12): `mapkeys.py` added triggers a player can't set off,
  and `test_mapkeys.py`.
- HM-92 (2026-12-12): `mapkeys.py` added fences.
- HM-94 (2026-12-12): `modelseqs.py` was added to find headcrab kinds'
  sequence names.
- HM-153 (2026-12-13): this page was written as the Map tools page of the
  living docs.
- HM-116 (2026-12-13): `mapkeys.py` added wires (a template's puzzles'
  and buttons' outputs, for a client's copy of one).
- HM-117 (2026-12-13): wires include the Combine console
  (`item_combine_console`): `a2_train_yard`'s and `a2_quarantine_entrance`'s
  come from templates.
- HM-272 (2026-12-14): `inventory.py` and its tests: every class per map,
  where it first appears, kinds, one-off scripted entities, and the check
  for [What co-op needs to replicate](../research/coop-requirements.md).
- HM-285 (2026-12-14): `inventory.py --variants` (old classes' new models
  and kinds) and the variant check, for chapters 4 to 6; tests for both.
- HM-355 (2026-12-16): `storycues.py` lists background events (animated
  props, particles, lights, `func_brush`, `func_rotating`, `env_shake`),
  and it and `randomlogic.py` read each map's 3D skybox; tests in
  `tools/test_storycues.py`.
- HM-361 (2026-12-17): `storycues.py` also lists the graph parameters and
  forced look of a scripted actor only its animgraph drives
  (`GRAPH_ACTORS`: the snark in `a1_intro_world`); a test checks the
  addon names the same models.
- HM-366 (2026-12-17): trigger rows list a zombie clip's teleport aimed at
  `!player` (`HLAMP_Teleport`), so it moves only the player who walked in.
