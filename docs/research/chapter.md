# Chapter 2 and entity ids every game agrees on

history: see docs/systems/shared-world.md

Research for P-1 m3 (see `docs/projects/P-1-history.md`, "m3 plan"), ticket HM-26.
It answers two questions before the world is shared:

1. Does chapter 2, The Quarantine Zone, have everything m3's doneWhen names
   (physics objects, doors, triggers, enemies, puzzles, checkpoints, level
   changes)? **Yes.** m3 stays on chapter 2.
2. Which id can every player's game give the same entity? **Not the entity
   index on its own.** It is the same in two games only when both have
   loaded exactly the same maps since they started. The scheme below matches
   entities by class, name and place at map load, with the host's game as
   the reference, and gives entities spawned later ids the host hands out.

Every number here comes from a dump run on 2026-12-10, in games started
without VR the quiet way (`hlamp_check::game`; the saved watch mode with
input blocked, as `hlamp-check` uses it). Comparisons were made by
`tools/entcompare.py`, never by eye. Raw dumps and console logs stay out of
the repo.

## How it was measured

- **`hlamp_entdump`** (new addon command, `addon/README.md`): one `ENT` line
  per entity the script can see: entity index, its place in the game's own
  walk (`Entities:First`/`Next`, `n`), class, name, model, origin, angles,
  parent and spawn group, then `ENTDONE count=<n>`. Every dump's line count
  matched its `ENTDONE` count.
- **`entdump`** (`cargo run -p hlamp-check --example entdump`,
  `crates/README.md`): starts the game, runs a short script of steps (load a
  map, start the addon, dump, wait, send a console command) and saves each
  dump and the whole console log.
- **`tools/entcompare.py`**: `same` (index by index), `change` (what changed
  in one game), `spawned` (what appeared after a command, in two runs),
  `order` and `match` (id schemes), `counts` (per class and kind).

The runs:

| Run | What | Dumps |
| --- | --- | --- |
| fresh 1, fresh 2 | A new game per map, the map loaded once from the menu (`addon_play`); dumped 3 s after the addon started, again 30 s later, again after one spawn command, then the same map loaded again in the same game | 3 maps x 4 dumps x 2 |
| two copies | Two games running at the same time, the second started while the first was in the map | 3 maps x 2 |
| reload | One game: chapter 2's first map, the same map again, then `a2_pistol` (twice) | 3 x 2 |
| spawn | `a2_pistol`, then `ent_fire template_maker Spawn` and `ent_fire template_room_headcrab ForceSpawn` (twice) | 2 x 2 |
| level change | One game: `a2_quarantine_entrance`, then `ent_fire <trigger> ChangeLevel` on each forward level change in turn to `a2_headcrabs_tunnel`; a save fired by hand first | 3 |

## The chapter

Three maps, played in this order. Every level change saves the map being
left (`ExecuteSave( <map> )`), loads the next map at a landmark, carries the
player (and whatever stands in the landmark's transition volume) across, and
then the game makes an autosave of its own (`ExecuteSave( autosave )`) about
half a second after the player is in.

| Map | Arrives at | Forward level change | Leads to | Way back |
| --- | --- | --- | --- | --- |
| `a2_quarantine_entrance` | the train car (from chapter 1) | `to_tunnels` (`trigger_changelevel`) | `a2_pistol`, landmark `@tunnels_intro_landmark` (seen: `Changelevel a2_pistol @tunnels_intro_landmark`) | none |
| `a2_pistol` | `@tunnels_intro_landmark` | `to_hideout` | `a2_hideout`, landmark `@tunnels_landmark` | `to_entrance` (not fired) |
| `a2_hideout` | `@tunnels_landmark` | `change_level_to_headcrabs_tunnel` | `a2_headcrabs_tunnel` (the next chapter), landmark `@tunnels_2_landmark` | `to_pistol` (not fired) |

Each map has two or three `trigger_changelevel`s. The others:
`a2_quarantine_entrance` has two in the arriving train car's prefab,
`@transition_trigger` and an unnamed one. Fired by hand, `@transition_trigger`
changes level to `a2_quarantine_entrance` itself (landmark
`@landmark_traincar`), and the player was not back in the map 90 s later; it
belongs to the arrival from chapter 1 and is not on the chapter's route.
`a2_pistol` also has a `to_tunnels` at the same spot as `to_entrance`, one
level higher (not fired).

**Autosave points** (the checkpoints m3 shares):

| Map | `logic_autosave` (fired by the map's logic) | `trigger_autosave` (saves when the player walks in) |
| --- | --- | --- |
| `a2_quarantine_entrance` | `new_intro_autosave`, `save_player_removed_battery`, `@autosave` | `save_entered_track_level`, 2 unnamed |
| `a2_pistol` | `@autosave` | `save_top_of_train` |
| `a2_hideout` | `autove_save_puzzle` | 3 unnamed |

Plus the automatic autosave after every level change. `ent_fire @autosave
Save` saved at once (`SaveGame_Start`, `ExecuteSave( autosave )`). What
loading a save does to the addon was not tried; HM-34 avoids loading saves
altogether (below).

## What each map holds

Entities at map load, our own script left out (it counts one more in every
dump). "Server-only" are entities with an index of 16384 or more: logic the
game never sends to the client side.

| | `a2_quarantine_entrance` | `a2_pistol` | `a2_hideout` |
| --- | --- | --- | --- |
| Entities (networked + server-only) | 983 (846 + 137) | 1230 (978 + 252) | 1393 (1239 + 154) |
| Physics props | 141: `prop_physics` 125, `prop_ragdoll` 12, `func_physbox` 2, `item_hlvr_prop_battery` 2 | 242: `prop_physics` 232, `func_physbox` 5, `prop_physics_override` 5 | 240: `prop_physics` 206, `prop_ragdoll` 31, `func_physbox` 2, `item_hlvr_prop_discovery` 1 |
| Breakable glass | 0 | `func_shatterglass` 85 | `func_shatterglass` 1 |
| Doors | 5 `prop_door_rotating_physics` (`@intro_door`, 2 padlock doors, a portaloo door, one more) | 4 `prop_door_rotating_physics` (`headcrab_door`, a padlock door, `@intro_door`, one more) | `prop_door_rotating_physics` `coup_gate`, `func_door_rotating` `rotator_door` |
| Buttons, handles, wheels | 5 `prop_animinteractable` | 9 `prop_animinteractable` (a wheel, 4 sliding train doors), the crafting station's console | 16 `func_physical_button` (the winch buttons), 2 `prop_animinteractable` (a wheel, a bell) |
| Triggers | 97: `trigger_multiple` 26, `trigger_once` 26, `trigger_look` 14, others | 67: `trigger_once` 31, `trigger_multiple` 13, others | 86: `trigger_multiple` 28, `trigger_xen_flora_intercept` 21, `trigger_once` 16, others |
| Logic | 99: `logic_relay` 44, `point_template` 23, others | 172: `logic_relay` 71, `point_template` 41, `logic_collision_pair` 35, others | 87: `logic_relay` 49, others |
| Enemies at load | 9 barnacles | 6 zombies, 9 barnacles (headcrabs come from templates) | 1 zombie, 1 headcrab |
| Other NPC entities | | 3 `npc_bullseye`, `npc_enemyfinder`, `npc_template_maker`, `npc_furniture` | 5 `npc_furniture` (doors, a cage, a table) |
| Puzzles | Multitool wire puzzle (`info_hlvr_toner_port`, 7 paths, 41 path nodes, 4 junctions); 3 holo hacking plugs (a combine console, a locker, the toner port); `item_combine_console` with its tanks and racks | 1 holo hacking plug (the crafting station) | none of the multitool kinds; the winch button panel |
| Items | 48 (18 resin, 13 energy gun clips, health station parts) | 38 (15 clips, 12 resin, 4 item crates, 2 health vials) | 23 (7 headcrab glands, 6 resin, 4 clips) |
| Autosaves | 3 `logic_autosave`, 3 `trigger_autosave` | 1 + 1 | 1 + 3 |
| Level changes | 3 `trigger_changelevel`, 2 `trigger_transition`, 2 `info_landmark` | 3, 2, 2 | 2, 2, 2 |

**Does the chapter have what the doneWhen names?**

| doneWhen item | In chapter 2 |
| --- | --- |
| Physics objects | Yes: 125 to 232 `prop_physics` per map, ragdolls, 85 breakable glass panes in `a2_pistol` |
| Doors | Yes: 11 doors over the three maps, padlocked ones among them |
| Triggers | Yes: 67 to 97 per map, buttons, wheels and the winch panel |
| Enemies | Yes: barnacles, zombies and headcrabs (more spawned by templates and an `npc_template_maker`) |
| Puzzles | Yes: the multitool wire puzzle and three holo hacking plugs in the first map, one in the second |
| Checkpoints | Yes: 12 autosave entities, plus the save after each level change |
| Level changes | Yes: two inside the chapter and one out of it |

So chapter 2 stays m3's chapter.

## Entity ids: what the dumps showed

Comparing dumps index by index (`entcompare.py same`):

| Compared | Same index holds the same class and name | Notes |
| --- | --- | --- |
| Two new games, each loading the map once (fresh 1 against fresh 2, all 3 maps) | **All** (984, 1231 and 1394 entities, also server-only ones) | Positions equal to 0.01 units except things that move while loading (the arriving train, barnacle tongues, floating plants) |
| Two copies running at the same time (all 3 maps) | **All** | Same |
| The same map loaded a second time in the same game | **No.** In `a2_quarantine_entrance` only 13 of 847 networked indices hold the same entity; server-only indices all moved up by 138 | The reload in fresh 1 and fresh 2 agree with each other: indices follow what the game loaded before |
| `a2_pistol` after `a2_quarantine_entrance` in the same game, against a new game | No: only 17 of 1231 indices hold the same entity | |
| `a2_pistol` reached by level change, against a new game | No: 1070 indices in both, 183 new; 22 more entities (carried across) | |

Other findings:

- **Models are not part of an id.** Resin (`item_hlvr_crafting_currency_small`)
  picks one of three models at random: 13 of 18 differed between two new
  games. A random choice can also make an entity itself differ: one load of
  `a2_quarantine_entrance` had `baseanimating Console1` where another had
  `Console2`.
- **Names alone are not enough.** In `a2_quarantine_entrance` 557 of 981 map
  entities have a name and 455 of those names are unique; class and name
  together are unique for 485 of 981.
- **Class, model and place are nearly unique.** Class, model and origin
  rounded to 1 unit are unique for 975 of 981 entities.
- **The game's walk order is the order entities were made**, not index
  order: on a reload it keeps the map's order while indices are reused out
  of order.
- **A level change carries entities across.** `a2_pistol` reached from
  `a2_quarantine_entrance` had 22 entities a new game doesn't have (13
  unnamed `prop_physics`, 2 clips, 2 `xen_foliage`, a hazmat crate lid,
  particle systems, rain): what stood in the transition volume. Some sit
  early in the walk order, so they shift any "k-th of its kind" count.
  `a2_hideout` reached from `a2_pistol` had 1 extra.
- **Entities spawned later** get the next free index. In two new games the
  same spawn command gave the same indices (`template_porta_ammo`: one clip
  at index 855 in both; `template_maker` and `template_room_headcrab`: 2
  headcrabs and a scripted schedule at 991-993 in both, within 1.01 units of
  each other), but only because both games had done exactly the same
  before. Our own script entity takes an index too (854 in
  `a2_quarantine_entrance`), so anything that differs between the games
  shifts every later index. `ent_fire template_spawn_zombies_2 ForceSpawn`
  made only an `ai_relationship` (the zombies come from elsewhere), and
  `template_verticaldoor_wheel2` nothing, fired by hand.

How each id candidate did (`entcompare.py order` and `match`; "right" is
known only between two new games, where the same index is the truth):

| Candidate | Two new games | Reload in one game | After a level change |
| --- | --- | --- | --- |
| Entity index | All right | 13 of 847 networked | 2 of 1226 in `a2_pistol` |
| Class, name and k-th in index order | All right | 302 of 979 matched far apart | 542 of 1227 far apart in `a2_pistol` after another map |
| Class, name and k-th in walk order | All right | 945 same place, 9 within 16 units, 25 far (the moving train) | 193 far apart in `a2_pistol` (the carried props shift the count) |
| **Class and name, nearest place within 16 units, then walk order for what is left** | **All right** (980, 1227 and 1389 matched, every one with the same index; 72 to 187 had a second candidate in range and still went right) | 954 by place, 25 by walk order; only the random `Console1`/`Console2` left over | 1226 of 1227 by place, 1 by walk order; the 22 carried entities left over, nothing of the new game's left over |

## The id scheme (for HM-29)

1. **Map entities get the host's id, matched by class, name and place.** When
   a map has loaded, each game's addon lists its entities (class, name,
   origin; its own index as the local handle). The host's list is the
   reference: its ids are what goes on the wire. Every other game matches
   its entities to the host's by class and name, each to the nearest one
   within 16 units, closest pairs first; whatever is left (things moving
   while the map loads: the train, floating plants) is matched by class,
   name and the game's walk order. In every comparison above this matched
   every entity correctly where the truth is known, and left over only what
   really differs.
2. **What doesn't match is reported, not guessed.** A client's leftover is
   something the host's world doesn't have (a random variant like
   `Console2`, props a level change carried only into that game): the host
   decides (remove it, or the host sends its own entity's state). A host
   entity no client entity matched is one the client must be told about.
3. **Entities made later get ids the host hands out.** Templates, NPC
   makers, gibs and dropped items: the host's game reports each new entity
   (class, name, place, and what made it when known), gives it the next
   host id and tells everyone; a client that made the same entity by
   replaying the same output matches it the same way as at load (class,
   name, nearest place), otherwise it is spawned or ignored as the build
   tickets decide. Indices are never sent as ids, because they depend on
   everything a game did before.
4. **The list is made once per map load, right after the addon starts**,
   before anyone moves anything; after a level change the addon is started
   again and makes a new list (see below).

Why not the alternatives: the index is right only when every game has the
same history (it fails on a reload, a different route into a map and a late
join); KCOM's rounded positions alone break when things move, and here they
are only the tie-breaker among entities of the same class and name, taken
at load, with a tolerance instead of rounding; the walk order alone breaks
when a level change carries entities in. Hammer's own ids are not readable
from Lua; brush entities do carry one in their model name
(`maps/a2_quarantine_entrance/entities/to_tunnels_1231.vmdl`), but point
entities don't. The cost: a list of about 1,000 to 1,400 entries per map
(fewer if only the classes HLA-MP shares are listed), sent once per map.

## What a level change does to the addon and the console link

Seen in the level change run, at every one of the three changes:

- **The console link stays up.** The VConsole connection never had to
  reconnect (the tool logs every new connection; none came), and console
  lines kept coming through the change.
- **The addon stays mounted** (`SwitchToLoop game requested: ... addons
  [hlamp]`, `SV: addon='hlamp'`).
- **Our script does not survive.** The game starts a new script VM
  (`Initializing script VM...`); our `logic_script` is not carried across,
  no `HELLO` comes, and our commands are gone: `hlamp_ping` and
  `hlamp_entdump` printed `Unknown command`. Running the start command again
  after `has joined the game` brought it back (`PONG ... map=a2_pistol`, and
  in `a2_headcrabs_tunnel` too).
- **What the app sees**, in order: `Changelevel <map> <landmark>`, the save
  of the map being left, `Spawn Server: <map>: [<landmark>]`, `Changelevel
  (<map>)`, the player `transitioned via saverestore file`, `has joined the
  game`, then the automatic autosave. A level change took 12 to 18 s on this
  PC without VR. So the app (HM-34) watches for `Changelevel` and `has
  joined the game` and starts the addon again, as it does after any map
  load; avatars must be added again (`addon/README.md`).

## Level changes, checkpoints and death (HM-34)

Measured on 2026-12-10 in one game at a time without VR (`entdump` runs with
the enemy probe, `hle_try`, `hle_damage`, `hle_class`), then in two games
with `hlamp-bot pair --world --levels`:

- **Where things are** in `a2_quarantine_entrance`: `to_tunnels`
  (`trigger_changelevel`) at -3413, 3196, 28, its landmark
  `@tunnels_intro_landmark` at -3477, 3200, 64 (a `trigger_transition` of
  the same name at -3295, 3184, 96); the train car's `@transition_trigger`
  and an unnamed one at its landmark `@landmark_traincar`. In `a2_pistol`:
  `to_tunnels` and `to_entrance` (one above the other at 852, 432),
  `to_hideout` at -1976, -898, 440 with `@tunnels_landmark` at -1984, -861,
  448. A new game starts the chapter with 48 health (of 100).
- **A level change, as the console shows it**: `Transitioning -- setpos X
  Y Z;setang P Y R` (where the player stands), `Changelevel <map>
  <landmark>`, the save of the map being left, then about 10 s later
  `Changelevel (<map>)`, `has joined the game` and `ExecuteSave( autosave
  )`. The player keeps its place relative to the landmark: from -3420, 3150,
  20 (57, -50, -44 from the landmark) it arrived at 835, 414, 336 in
  `a2_pistol` (on the floor under landmark + offset), with the same health
  (37 stayed 37).
- **Starting a level change by hand**: the console's `changelevel a2_pistol
  @tunnels_intro_landmark` works (it prints `Encountered malformed map
  options` and goes on) while the map's own trigger is enabled, and does
  nothing at all once that trigger is disabled (as on a client, rule 4).
  `ChangeLevel` fired on a disabled trigger (`ent_fire to_hideout Disable`,
  then `ent_fire to_hideout ChangeLevel`) still changes level, carrying the
  player the same way, but only with the player as the input's activator
  (as `ent_fire` from the console has it): fired by a script without one,
  the trigger paused the game, printed `Transitioning` and then never
  changed level. So a client follows the host by firing its own trigger,
  with its player as the activator.
- **Death**: with `buddha 1` (a server cvar: `buddha` alone only prints
  `buddha = 0`) 500 damage left the player at 1 health and no `player_hurt`
  event came; `SetHealth` works on the player. Without it, a lethal hit
  (`player_hurt health=0`, `entity_killed`) paused the game and it waited
  there (it would load the last save), so HM-34 never lets a player die.
- **Autosaves** print `SaveGame_Start`, `Saving game to save\autosave.sav`
  and `ExecuteSave( autosave ) took N msec`; the save of the map being left
  is `ExecuteSave( <map> )`.
- The console has no `script` command (`Unknown command: script`).
- **Two games on one PC** (the two-game check): a level change goes
  through files every game on the PC shares (`Directory copy (save/*.hl?)`
  in the save log, in the `save` folder whatever `save_set_subdirectory`
  says; that cvar only moves the saves themselves, to `save/<name>/`).
  When the client's game changed level about 2 s after the host's, the
  host's player arrived with the client's health (48 became 37). When the
  client's game changed level after the host's had arrived and made its
  own save, the client's game crashed while making the new map's entities,
  three runs out of three; with that save off (`sv_autosave 0`, "autosave
  game on level transition") it arrived every time. `sv_autosave 0` also
  stops `logic_autosave` (`ent_fire @autosave Save` saved nothing), but
  not the console's `autosave`. Two plain games (no HLA-MP) changing level
  one after the other into the same map worked.
- **Holding a game still (HM-46)**, in quiet games: `host_timescale 0` (a
  cheat) is taken as 0.001: `Time()` moved one frame (0.011 s) about every
  11 s, the addon's think ran with it (its `POSE` lines stopped), and the
  console and the addon's commands (`hlamp_ping`, `hlamp_wlist`) answered
  at once. In an 18 s hold in `a2_pistol` game time moved 0.011 s and a
  headcrab made at the start stayed where it was (within 2 units, the drop
  onto the floor); after `host_timescale 1` it went on. `setpause` stops
  game time the same way (one frame after it, then none) and the commands
  still answer, but it is the game's own pause and prints
  `<steam-name> paused the game`. Neither could be looked at in VR.

## Doors, buttons and triggers (HM-30)

How HLA-MP shares them, what the game showed, and which outputs are shared
how. Measured on 2026-12-10 in quiet games without VR, with the research
probes (`hlamp_enemies.lua`, `hlamp_puzzles.lua`); the run scripts are in
`docs/research/doors-runs/` (`d1` to `d3`, run with the `entdump` tool as
in `docs/research/puzzles-and-physics.md`). The wiring comes from the maps'
entity lumps (`tools/entlump.py`).

**What the chapter has.** Doors: `prop_door_rotating_physics` (the padlock
doors, `@intro_door`, the portaloo door, `headcrab_door`, `coup_gate`) and
one `func_door_rotating` (`rotator_door`, `a2_hideout`). Buttons: the 16
`func_physical_button` winch buttons of `a2_hideout` (`OnIn` wired to the
puzzle's counters); no `func_button`. Touch triggers: 16 to 31
`trigger_once` and 13 to 28 `trigger_multiple` a map (`OnTrigger`,
`OnStartTouch`, some `OnEndTouch`). The map's logic sends doors only
`Open`, `Close`, `OpenAwayFrom`, `Lock`, `Unlock` and `DisableLatch`; doors
fire hardly any wired outputs (`coup_gate`'s `_OnOpen`, once).

**What the game showed.**

| Question | Answer | Run |
| --- | --- | --- |
| Can a script read a door's state? | No. A door has only the methods every entity has (no `IsLocked`, no door state); `GetCycle` reads 0. Its state is read from where it is: the closed door stood at yaw 90, `Open` swung it to -20 in about 1.1 s | d1 |
| Outputs | `Open` fires `OnOpen` (twice, the same frame) then `OnFullyOpen` when it stops; `Close` fires `OnClose` then `OnFullyClosed`. A locked door fires `OnLockedUse` on `Use` and nothing on `Open` | d1, d2 |
| `Open` on an open door, `Close` on a closed one | Nothing at all: no output, no movement. The same with `Open` on a locked door | d1 |
| Reversing | `Close` while it opens turns it back and it ends closed (`OnFullyClosed`) | d2 |
| Setting the angle | `SetAngles` puts a door at any angle at once and it stays (even a locked one). It doesn't change the door's own idea of open or closed: `Close` on a door set to 50 degrees did nothing (it thought it was closed), while `Close` after an `Open` brought it back from wherever it had been set. `SetRotationDistance` and `MoveToRotationDistance` did nothing | d2 |
| Lock state at map start | From the map: the padlock doors and `headcrab_door` have spawnflag 2048 ("starts locked"); a script can't read spawnflags | lump |
| Trigger boxes | `GetBoundingMins`/`Maxs` give a trigger's box around its origin (`toner_trigger` 184 x 16 x 128); `TransformPointWorldToEntity` turns a point into its frame | d1 |
| A trigger_once fired | `OnStartTouch` then `OnTrigger`, activator the player; then it is gone | d1, d3 |
| Is a trigger enabled? | Not readable, but `TouchTest` tells: an enabled trigger answers `OnTouching` or `OnNotTouching`, a disabled one says nothing (`toner_trigger` answered, the start-disabled `trigger_console_backtrack` didn't until `Enable`, and `visbox_trigger` stopped answering after `Disable`) | d3 |

**How they are shared.**

- **Doors: STATE.** Every look (10 a second) the addon reads where each door
  is against where it stood closed: moving (it turned more than 0.5 degrees
  since the last look) and which way, open (settled more than 3 degrees from
  closed), and where it stopped. The host sends `{closed, open, opening,
  closing}` plus locked and the resting place, versioned like every state
  (`WDOOR`, flags `OPEN`, `MOVING`, `LOCKED`, and `rest`). A client applies
  it with inputs that end the same from any start: open or opening is
  `Unlock` then `Open`, closed or closing is `Close`, locked adds `Lock`; an
  `Open` or `Close` is fired only when the door isn't already that way (and
  the game ignores it anyway). Once both doors have settled, the client's is
  put where the host's stopped (`SetAngles`), which also fixes a door that
  swung the other way (`OpenAwayFrom`) or was pushed only part way. The
  host sends where its door stopped only once it settled somewhere other
  than where the map put it, so a closed host door with no resting place is
  at its spawn place, and the client's is put there (HM-122). That matters
  for a door the map spawns ajar (`spawnpos` 3, such as `a1_intro_world`'s
  `tv_apartment_exterior_door`, spawned at yaw -70 and closed at -100):
  `Close` takes it 30 degrees past where the host's still stands, and the
  game's `OnFullyClosed` makes that the client's new "closed", so without
  the placement both games call the door closed while it stands 30 degrees
  apart, and the desync repair (which compares open or closed) never sees
  it. Once placed, the client counts the host's place as closed. Locked
  can't be read, so the host's game counts a door as locked when a player
  found it locked (`OnLockedUse`) and unlocked once it opens; every game
  starts with the map's own locks, and what unlocks a door (a padlock shot
  off) reaches the clients as that entity's state.
- **A player's door push: a request.** In a client's game the door moves
  (its player pushed or used it); once it settles open while the host's is
  closed (or the other way), the addon reports it `by=player` when the
  player is within 128 units or the door's own output had the player as
  activator, and the app asks the host to open (or close) it. The host's
  addon does it with `Open` or `Close`: a door locked in the host's game
  stays shut, and a client whose push the host never followed puts its door
  back after 2.5 s (`WBACK`).
- **Buttons: a press count.** A press (`OnIn` of a `func_physical_button`,
  `OnPressed` of a `func_button`) is counted in the host's state, and each
  new press is replayed once in every client (`FireOutput`), so the map's
  wiring (the winch puzzle's counters and lights) runs the same steps
  everywhere, as HM-28 found. A press a client's own player made is not
  replayed on top of itself.
- **Two presses at once are one press.** A request carries the version of
  the host's state the client had; the host refuses a press or a door push
  made against an older one (its own player got there first). A client's
  press that reaches the host's game first waits 0.3 s, and is dropped if
  the host's button is pressed meanwhile.
- **Triggers: the host's only.** A client's `trigger_once` and
  `trigger_multiple` are disabled at map load (rule 4). The client's addon
  tests every look whether its player's feet or eyes are inside one of them
  and asks the host when the player walks in (and out of a
  `trigger_multiple`). The host's addon checks that player's avatar is
  inside (16 units to spare), then `TouchTest`: only if its own trigger is
  enabled does it fire `OnStartTouch` and `OnTrigger` and, for a
  `trigger_once`, remove it. The trigger's
  outputs run only in the host's game; what they change in shared entities
  comes to everyone as state, and a fired `trigger_once` is gone from every
  game.
- **HM-110: whose touch it is.** `TouchTest` says only whether a trigger is
  enabled, and firing its outputs from a script skips its spawnflags and
  its filter. So the host first refuses a trigger a player can never set
  off (`WTOUCH ok=0 why=filter`): its spawnflags take neither clients (1)
  nor everything (64), or its filter refuses a player (a class, name, model
  or grenade filter, or a `filter_multi` of them). Scripts can't read
  spawnflags or filters, so `tools/mapkeys.py` lists these triggers from the
  maps (`S.MAP_KEYS.triggers`, by brush model): 353 in the campaign, such as
  `a2_headcrabs_tunnel`'s triggers under the shotgun, which take only
  physics objects through `12712_filter_shotgun_cable_jam` and send them
  `!activator Kill`. Fired for a client's player before, they removed the
  host's own player and ended the session. A trigger whose filter takes a VR
  hand (`hl_prop_vr_hand`) still fires for a client's body, as before, and
  a filter the tool can't judge is left to fire.
- **HM-110: the activator.** Everything the host's game fires for a
  client's player (a touch, a look, a press, a puzzle, a found weapon's
  pickup, any other output it asks for) has that player's stand-in as its
  activator: an invisible `info_target` per client slot
  (`hlamp_standin_<slot>`) at its avatar's head, made when first needed and
  again if map logic removes it. An output aimed at `!activator` lands on
  the stand-in, never on the host's player. A trigger's outputs aimed at
  `!activator` (an elevator's `SetAnchorParent` and `ClearAnchorParent`, a
  room's `SetDamageFilter`; listed by the same tool) are also sent to that
  client's game alone (`WACT`, the `Act` message, `hlamp_wact`), which
  applies them to its own player; `Kill` is never sent. Map logic that
  tests its activator further on now sees the stand-in, not a player, and
  the host reports these outputs `by=world`.

**Which outputs are shared how.**

| Kind | Outputs | Shared as |
| --- | --- | --- |
| Doors | `OnOpen`, `OnFullyOpen`, `OnClose`, `OnFullyClosed`, `OnLockedUse` | **State** (open, closed, moving, locked, resting place). The outputs are read to know the door's own state, never replayed; a door's wired outputs (`coup_gate`'s `_OnOpen`) run in each game when its `Open` does |
| Buttons | `OnIn`, `OnPressed` | **State**: a press count, each new press replayed once |
| Touch triggers | `OnStartTouch`, `OnTrigger`, `OnEndTouch` | **Host-only logic.** Fired only in the host's game, by its players and by clients' requests; a `trigger_once` fired is gone everywhere |
| What triggers and buttons drive | relays, counters, `logic_*`, `math_*` | **Host-only logic**, except the outputs a client's replayed press or door input runs in its own game; their effects on shared entities come as state |
| Story cues | inputs to scenes (`logic_choreographed_scene`), sounds and music (`point_soundevent`, `snd_event_point`, `ambient_generic`), radio and speech lines (`point_player_speak`), fades (`env_fade`), a scene's moving parts (`func_movelinear`) and teleports it turns on (`trigger_teleport`) | **State** since HM-51: the host's game reports each cue its logic starts, every other game plays it on its own entity, which its own logic can no longer reach. See "Story cues" below. HM-355 added background events (animated props, particles, lights, `func_brush`, shakes) and the skyboxes' wiring: [background-events.md](background-events.md) |
| Other cosmetic effects | particles, hints, vis boxes, soundscapes | **Left local**: each game plays what its own inputs and outputs run. A hint is per player by nature |
| Changelevel and autosave triggers | `trigger_changelevel`, `trigger_autosave` | **Skipped here**: disabled on clients (rule 4); level changes and checkpoints are HM-34 |
| Random picks | `logic_case` sent `PickRandom` or `PickRandomShuffle`, `logic_timer` with a random interval, `logic_random_outputs` | **Host-only logic** since HM-63: a client's game removes them at map load, the host's pick changes shared entities as state, and a client's player's hit that makes one pick (a nailed board's `OnTakeDamage`) is a request. See "Random map logic" below |
| Look triggers | `trigger_look` (143 in the campaign) | **Host-only logic** since HM-48: disabled on clients (rule 4); a client's addon tests its own player's look and asks the host's game to fire it. See "Looks, crates and the cardboard cage" below |
| Damage and constraint breaks | `OnTakeDamage`, `OnDamaged`, `OnHealthChanged`, `OnHitByPlayer`, `OnBreak` of a prop or breakable; `OnBreak` of a constraint (962 props and breakables, 588 constraints in the campaign whose wiring drives map logic) | **Host-only logic** since HM-72: a client's listed props take damage only from its own player, whose hit is a request the host's game fires; its listed constraints are held by unbreakable stand-ins and break only by a `Break` input (the map's wiring, or the host's prop coming loose). See "Damage and constraint breaks" below |
| Other triggers | `trigger_detect_bullet_fire`, `trigger_player_out_of_ammo`, `trigger_xen_flora_intercept`, `trigger_resource_analyzer`, `trigger_traversal_tp_interrupt` | **Left local for now**: still running in every game (a shot is per player). Their outputs that change shared entities become local drift and are put back |
| Wheels, handles, `func_movelinear` | `OnCompletionA`, `Position` | **State** since HM-33: a `prop_animinteractable`'s turn (thousandths) and done (solved), replayed with `SetCompletionValue` and its `Position` output, which moves what it drives in each game (`docs/research/puzzles-and-physics.md`, "As built (HM-33)"); `func_movelinear` itself is not shared (it also moves the train, `@traincar_movelinear`) |

**Known limits.**

- Since HM-51 a scene, sound, music cue or radio line the host's story
  starts plays in every game ("Story cues" below). A hint or particle that
  only a trigger starts still shows only in the host's game.
- A door the host's map locks or unlocks without a player trying it is
  shared only through what caused it; a door locked in one game and not
  the other is put right when a player tries it.
- A client's press whose host request is refused (too far) has already run
  its own game's wiring once, and that game's counters stay a step ahead
  until the desync repair (HM-40) puts them right.
- Physics doors pushed by hand in VR, and whether their outputs fire then,
  can't be tried without a headset: the door is read from its angle either
  way, but this is a gate check.

## Random map logic (HM-63)

Map logic that picks at random gives a different answer in each game: in
`a2_pistol` a nailed board's `OnTakeDamage` sends its
`<group>_relay_break_or_fall` (a `logic_case`) `PickRandom`, and the case
breaks the board or drops it. Hurt in one game only (a client's puppet
shoving it, the host's zombie hitting `bullseye_boards`), the board broke in
one game and fell, or hung on, in the other.

**The rule.** Only the host's game picks. A client's game removes its
random pickers at map load (rule 4, like its makers and templates; `WSTRIP
random=<n>`, `stripped=1` in `WINFO`), so a hit there makes nothing pick.
What the host's pick changes in shared entities reaches the clients as
state: a broken board is gone, a dropped one moves and rests where the
host's does. A client's copy still held by its constraints when the host's
rests elsewhere has them broken first (`Break`, which also runs their own
wiring), so it doesn't hang on in that game. When a client's player hits
something whose output makes a picker pick (`feed` below: the boards'
`OnTakeDamage`), the client reports it (`WEVENT by=player`) and the host's
game fires that output itself, so its picker picks for everyone (reach as
for a shot, 4,096 units).

**How they are found.** `python tools/randomlogic.py
"<game>/game/hlvr/maps" [map ...]` reads the maps' entity lumps and lists
the choosers (a `logic_case` sent `PickRandom` or `PickRandomShuffle`, any
`logic_random_outputs`), what makes each pick, the `logic_timer`s with a
random interval, and the map scripts (`vscripts` keys; random when the
map's `.vpk` holds the script and it calls `RandomInt` or `RandomFloat`).
`--lua` prints the addon's `RANDOM_LOGIC` table (the choosers and timers a
client removes, and the props it reports hits on), which covers the whole
campaign: 272 `logic_case`s and 170 random timers in its maps (the
commentary copies are left out). Only chapter 2's were checked in a game.

**Chapter 2.**

| Map | Random pickers | What makes them pick | What they do |
| --- | --- | --- | --- |
| `a2_quarantine_entrance` | `case_out_of_ammo_first`, `case_out_of_ammo_barnacles`, `case_out_of_ammo_barnacle` (`PickRandomShuffle`) | `trigger_player_out_of_ammo` (per player) | `ForceSpawn` a template of ammo near the player: a client's templates are removed anyway |
| | timers `timer_wire_sparks`, `timer_outlet`, `traincar_move_timer` (random intervals) | start disabled; enabled by host-only logic | sparks, the outlet, the train car's shake |
| `a2_pistol` | `2691`, `2692`, `2693`, `2695`, `5822` to `5825` `_relay_break_or_fall` (`PickRandom`) | the board's `OnTakeDamage` | break the board, or trigger `relay_removed_board` (its constraints break and it drops) |
| | `case_out_of_ammo_first` | `trigger_player_out_of_ammo` | ammo template, as above |
| `a2_hideout` | `case_entrance_nags`, `case_exit_nags`, `case_player_hurt`, `case_phys_reactions`, `case_headcrabs_scream`, `@case_player_eat_gland` (`PickRandomShuffle`) | timers, `trigger_multiple`s, the cage crabs' `OnDeath`, scripted sequences' script events | start one of a few lines (`logic_choreographed_scene`) |
| | timers `timer_cardboard_explosion`, `timer_sound_overwatch`, `timer_entrance_nags`, `timer_exit_nags` (random intervals) | start disabled; enabled by host-only logic | sounds, the nags above |

No `logic_random_outputs` in chapter 2. The only map script is
`rotator_door`'s `rotate_arbitrary.lua` in `a2_hideout`, which isn't in the
map's `.vpk` (it comes from the game's own files) and turns the door; the
door is shared as state (HM-30).

**What a player notices.** A line a random case starts (the vortigaunt's
nags and reactions in `a2_hideout`) plays only in the host's game, as for
any sound a trigger starts. A client's out-of-ammo hint spawns nothing, as
before (its templates were already removed).

**Checked** with `pair --late --map a2_pistol` (`hlamp-bot`; see
`crates/README.md`): board `5823` hurt in the client's game by the world
stays hanging in both, `5824` hurt in the host's game and `5825` shot by
the client's player end the same in both (fallen, or gone).

## Looks, crates and the cardboard cage (HM-48)

The chapter run (HM-36) found three shared entities a client's game lost by
itself while the host's kept them. Each had its own cause.

**`trigger_look` (`a2_hideout`'s `trigger_mural_far`).** A `trigger_look`
fires when a player inside it looks at its target (within `FieldOfView`, a
dot product, for `LookTime` seconds), or fires `OnTimeout` after `Timeout`
seconds inside without that look. Most fire once and then remove
themselves. They were left running in every game, so the client's player
looking at the mural fired the client's copy, which removed itself there
only. Their outputs are not only voice lines: across the campaign's 143,
87 outputs trigger a `logic_relay`, 16 begin a `scripted_sequence`, 7
`ForceSpawn` a template, and others start scenes and kill or enable other
triggers. So they are now host-only logic, like `trigger_once`:

- A client's game disables its `trigger_look`s at map load (rule 4).
- VScript can't read an entity's key values, so `tools/mapkeys.py --lua`
  reads every `trigger_look` from the maps' entity lumps into the addon's
  `MAP_KEYS.looks` table: by its brush model (many have no name), its target,
  field of view, look time, fire once and timeout.
- A client's addon checks, every look (0.1 s), whether its player is
  inside the trigger (feet or eyes) and looking at the target, from the
  headset in VR or the eyes without, for the look time. It then sends
  `WEVENT out=OnTrigger by=player`, once per visit (`OnTimeout` when the
  timeout passes first). How the player got inside doesn't matter: a look
  is the player's own doing, unlike a touch (HM-59).
- The host's game checks the player's avatar is inside and that its own
  trigger is enabled (`TouchTest`, as for touches), then fires
  `OnStartLook` and `OnTrigger` (or `OnTimeout`) and removes a fire-once
  trigger. Its removal reaches every game as state.
- Not copied: `test_occlusion` (no look test goes through walls here) and
  "use velocity". A line a look starts (the radio's "see the mural") plays
  only in the host's game, as for any trigger.

**`item_item_crate` (`a2_pistol`'s `crate_ammo_second_car`).** A template
the host's `trigger_once` spawns makes the crate in the host's game; a
client's templates are removed (rule 4), so the client makes the host's
spawn itself (`hlamp_wspawn`). It made it with class, model and name only,
and a crate with no `ItemClass` deletes itself as it spawns (the game logs
`CRATE_SPECIFIC_ITEM with NULL ItemClass string (deleted)`). The desync
repair then made it again, three times, with the same result. A client's
crate now gets its contents: from the addon's `MAP_KEYS.crates` table
(`tools/mapkeys.py --lua`: the 22 named crates of the campaign) when the
map names it, else one energy gun clip.

Whole, the crate then broke in the client's game a few seconds later (and
dropped that game's own health pen): the zombie on the bench beside it
gets up, and in a client's game that zombie is a puppet moved by setting
its place (HM-32), which knocks the crate harder than the host's real
zombie does. A crate breaks at the lightest knock. So a client's crates
(listed ones and the ones it makes) take damage only from its own player:
a damage filter (`filter_activator_class`, class `player`) set with
`SetDamageFilter`. Damage its player deals still breaks the crate there and
is sent to the host as before; anything else breaks it only as the host's
state (`Break`). No crate in the campaign has a damage filter of its own.
Checked with a route through `a2_pistol`'s train cars: the client's crate
taking 50 damage from the world stays whole, 50 from the client's player
breaks it in both games.

**`func_physbox` (`a2_hideout`'s `blocker_cardboard_cage`).** The route puts
both players at the cage after the coup gate (`go 303 1060 -130`, partly
inside it: the game prints "setpos into world" and pushes the player out).
In 2 of 3 runs that shove broke the client's cage (4 damage from the world,
a quarter second after the player arrived) and the host's survived its own;
nothing in the map's logic removes it. Every `func_physbox` in the campaign
(44) has no health in its map, so only such knocks break one. A client's
`func_physbox`es now get the same player-only damage filter as its crates
(except `a5_ending`'s `brush_target`, which has a filter of its own), and
its damage outputs are hooked although it has no health, so a break by the
client's own player is still sent to the host (`WGONE by=player`).
Checked with a route in `a2_hideout`: 1000 damage from the world leaves the
client's cage whole; 1000 from the client's player breaks it, the host's
game breaks its own, and the step has no difference.

## Damage and constraint breaks (HM-72)

The chapter run found a fourth case of one pattern. In `a2_pistol` the
train door's rebar (`prop_physics 9075_rebar`, held by `phys_constraint
9075_constraint_rebar`) sends `OnTakeDamage` to `9075_relay_shot_rebar`,
which breaks the constraint; the constraint's `OnBreak` kills
`trigger_multiple 9075_filter_hands` and unlocks the two sliding doors.
The constraint also breaks by force (`forcelimit` 900). In the client's
game something other than its player hurt or shoved the rebar, and that
game ran the logic by itself. The nailed boards (HM-44, HM-63), the crate
and the cardboard cage (HM-48) were the same thing: an entity whose damage
or break drives map logic, hurt or knocked in one game only (an enemy's
puppet, a shove, a `setpos`). Fixing the next case by hand would leave the
rest of the campaign, so the rule now covers every such entity.

**The rule.** For everything whose damage or break outputs drive map
logic other than its own removal:

- A client's copy of a prop or breakable (`prop_*`, `func_*`) takes damage
  only from its own player: the player-only damage filter of HM-48, unless
  the map gives it a filter of its own (27 do; they keep theirs). Its
  player's hit is a request: the damage outputs it causes (`OnTakeDamage`,
  `OnDamaged`, `OnHealthChanged`, `OnHitByPlayer`) are sent as `WEVENT
  by=player` and the host's game fires them, as HM-63's feeds. Its
  player's break is sent as before (`WGONE by=player`). Anything else
  reaches it as the host's state.
- A client's constraint whose `OnBreak` drives map logic is turned off at
  load (`TurnOff`), and an unbreakable stand-in of the same class and name
  (force and torque limits 0) holds what it held: a `phys_constraint` is a
  weld; a `phys_genericconstraint` gets the map's locked and free axes
  (limited ones locked); a `phys_ballsocket` the same point. A shove or a
  puppet can't break it then. A `Break` input reaches both (same name):
  the map's own wiring that the client's player runs (its shot, its
  pickup), or the host's prop coming loose (HM-63's `S.untie`, now
  reported as `WUNTIE`; since HM-79 only on the host's `LOOSE` state,
  `hlamp_wloose`, never because a copy is far from the host's rest). A
  prop's constraints are the ones in or next to its box, so a nail's
  include its board's wall constraints beside it: breaking a knocked nail
  loose on a guess dropped its board too (HM-79). A tied copy also plays
  none of the host's samples: dragged along them while locked to its
  hanging board, a nail threw the nails around it far off. A turned-off constraint still fires its `OnBreak`
  on `Break`, so that game runs the same wiring the host's did.
- While a client's player holds the prop (a pickup, `hlamp_wgrab`), the
  map's own constraint is on and the stand-in off, so a pull can tear it
  loose there as in a plain game; let go, the stand-in holds again (or is
  removed when the pull broke the map's own).

This replaces "hook a constraint's `OnBreak` and drop it": an output can't
be stopped once the constraint breaks, so the client's constraint is kept
from breaking by itself instead.

**What the engine does (a plain game, `a2_pistol`'s rebars and board
`2691`).** `ApplyAbsVelocityImpulse` of 3000 on a rebar breaks its two
constraints and kills its trigger. With a stand-in (`SpawnEntityFromTableSynchronous`
with `targetname`, `attach1`, `forcelimit 0`, `torquelimit 0`, the
original's place and angles) and the original turned off (or killed:
neither fires `OnBreak`), the same impulse moves nothing and the trigger
stays. `ent_fire <name> Break` then breaks both and the trigger is
killed: the turned-off original's wiring runs. A generic stand-in with the
board's axes held board `2691` through a kick that broke board `2692`
(unchanged) and let go when `2691_relay_removed_board` fired. `AddOutput`
only adds outputs (`AddOutput fired with bad string` for `forcelimit 0`),
so a constraint's limits can't be changed in a game.

**Not treated** (counted in the table): an enemy's damage outputs (it is
a puppet in a client's game, and its death comes from the host, HM-32);
`a3_hotel_interior_rooftop`'s `phys_hinge_local` and
`a3_hotel_underground_pit`'s `phys_ragdollconstraint` (a stand-in would
need their axes, which VScript can't read: left to each game's physics);
`a3_hotel_interior_rooftop`'s `logic_collision_pair`. A constraint with no
name, or one name on two constraints holding different things, is left
out too (none in the campaign).

**The lists.** `python tools/mapkeys.py "<game>/game/hlvr/maps" --damage`
prints the count per map; `--lua` makes the addon's `MAP_KEYS.damage`
(name, or `@x,y,z` for an unnamed prop, found within 16 units of its map
place; its outputs, whether it has its own filter, its class) and
`MAP_KEYS.ties` (name, class, `attach1`, `attach2`, axes). `a2_hideout`
has none.

| Map | Props and breakables (own filter) | Constraints held | Not treated |
| --- | --- | --- | --- |
| `a1_intro_world` | 12 (0) | 0 | 0 |
| `a1_intro_world_2` | 56 (1) | 0 | 0 |
| `a2_drainage` | 102 (5) | 20 | npc_* 2 |
| `a2_headcrabs_tunnel` | 24 (2) | 35 | npc_* 4 |
| `a2_pistol` | 27 (1) | 42 | npc_* 13 |
| `a2_quarantine_entrance` | 7 (2) | 1 | 0 |
| `a3_c17_processing_plant` | 53 (4) | 25 | npc_* 3 |
| `a3_distillery` | 3 (2) | 2 | npc_* 2 |
| `a3_hotel_interior_rooftop` | 31 (1) | 11 | logic_collision_pair 1, npc_* 7, phys_hinge_local 1 |
| `a3_hotel_lobby_basement` | 7 (0) | 0 | npc_* 1 |
| `a3_hotel_street` | 50 (0) | 0 | npc_* 1 |
| `a3_hotel_underground_pit` | 9 (0) | 0 | phys_ragdollconstraint 1 |
| `a3_station_street` | 62 (1) | 25 | 0 |
| `a4_c17_parking_garage` | 155 (0) | 30 | npc_* 6 |
| `a4_c17_tanker_yard` | 112 (0) | 96 | npc_* 11 |
| `a4_c17_water_tower` | 228 (2) | 301 | npc_* 2 |
| `a4_c17_zoo` | 15 (1) | 0 | npc_* 15 |
| `a5_ending` | 1 (1) | 0 | 0 |
| `a5_vault` | 8 (4) | 0 | 0 |
| All | 962 (27) | 588 | 70 |

**Checked** with a route in `a2_pistol` (`hlamp-bot chapter --route`):
50 damage from the world on the client's rebar, a 3000 shove of each
rebar in the client's game, and a shove of board `5823` in the client's
game change nothing in either game; the same route with the addon before
this change lost `9075_filter_hands`, `9074_filter_hands`, board `5823`'s
relays and nails in the client's game only. The host's rebar knocked loose
breaks the client's constraints too (`WUNTIE ties=3`) and both games end
the same; 50 damage from the client's player on the other rebar removes
its trigger in both games; the client's player pulling board `2692` tears
it loose in both. Two full chapter runs (plain and `--net bad`) list
nothing gone in the client's game by its own logic.

## Story cues (HM-51)

The tester's report: a map's opening scene wasn't the same in every game,
and audio must be in sync. Measured on 2026-12-11 in quiet games without
VR, with the research probe `hlamp_cues.lua` (run scripts as in "Doors,
buttons and triggers"); the wiring comes from the maps' entity lumps
(`tools/storycues.py`).

**What the maps start.** `python tools/storycues.py "<game>/game/hlvr/maps"
--counts` counts, map by map, the outputs wired to a cue entity, by kind:

| Map | Wirings | Scenes | Sounds | Music | Speech, radio | Fades | Moving parts | Teleports | At load |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `a2_quarantine_entrance` | 68 | 1 | 24 | 7 | 30 | 0 | 5 | 1 | 1 (the train's `SetPosition`) |
| `a2_pistol` | 87 | 0 | 47 | 18 | 18 | 4 | 0 | 0 | 2 |
| `a2_hideout` | 94 | 30 | 34 | 18 | 11 | 0 | 1 | 0 | 0 |
| `a1_intro_world` | 169 | 39 | 81 | 23 | 0 | 10 | 15 | 1 | 3 |
| `a1_intro_world_2` | 162 | 56 | 87 | 5 | 0 | 4 | 9 | 1 | 0 |

The whole campaign has 3,511 such wirings; only 18 are fired at map load
(a `logic_auto`), and only one of those starts a scene (`a5_vault`).
Speech in chapter 2 is the radio (`speech_radio`, a `point_player_speak`:
`SpeakConcept` with a concept such as `speech:first_dead_barnacle`);
chapter 1's lines are scenes. Music is `point_soundevent`s named
`snd_music_*`. Hints (`point_instructor_event`, 17 in
`a2_quarantine_entrance`) are per player by nature and stay local.

**Chapter 2's opening.** The player arrives in a train car. A `trigger_once`
around it (`trigger_arrival`) fires as the player spawns, about 4 s into
the map: 5 s later `traincar_tunnel_relay` (the train's mover,
`@traincar_movelinear`, `Close`; the tunnel's vignette), 5.5 s later the
scene `vcd_arrival` (Alyx and Russell, `alyx_russell_quarantine_arrival.vcd`,
about 27 s). Its event 1 (3.4 s in) runs `traincar_stop_relay` (the stop
sound, the shake, the crates' constraints broken), its event 2 (about 25 s
in) runs `relay_train_arrival`: the door opens, the music
(`@snd_music_combine_wall_intro`, which the map misnames: nothing has that
name, so it never plays, in the game alone either), the save, and
`traincar_teleport` turned on 1 s later, which puts whoever stands in the
car on the platform (`traincar_destination_target`, -865 2452 450). Before
HM-51 a client's `trigger_arrival` fired in its own game too when it loaded
(before rule 4 turned it off), so its scene started on its own, at its own
moment; after that the host's train stopped and its teleport turned on in
the host's game only.

**Chapter 1's elevator** is in `a1_intro_world` (the apartment block, at
-952 1736 54). It is a fake ride: the player stands in it
(`elevator_trigger` sets `205_8032_button_branch`) and presses its button
(`205_8032_button_center_pusher`, `OnIn`), which fires `relay_fake_elevator`:
the doors close, the autosave, the travel sounds (1.5 s and 6 s), 4 s later
the lights flicker off with a fade out (`205_2653_elevator_fade_out`), and
4.1 s later `@teleport_elevator_trigger` is turned on, which moves the
player to the other elevator at the street (`@teleport_elevator_destination`,
1192 -944 -384), where `273_3358`'s relays fade back in and flicker the
lights on. In a client's game the button press was replayed (HM-30), but its
branch, set only by the host's trigger, never let the ride start: the
client's player stayed behind.

**What the game showed** (`hlamp_cues.lua`):

| Question | Answer |
| --- | --- |
| Can a script see an input arrive (an `Input<Name>` function in the entity's scope, as in Source 1)? | **No.** It is never called, for `StartSound`, `Start`, `SpeakConcept` or a mover's `Close`, and can't block one |
| Can it hook a scene's outputs? | Yes: `OnStart`, `OnTrigger1`, `OnTrigger2`, `OnCompletion` and `OnCanceled` with `RedirectOutput`, like any output |
| Does renaming an entity stop the map's inputs reaching it? | **Yes**, even one already queued: renamed 0.2 s after `trigger_arrival` fired, `vcd_arrival` never started (its delayed `Start` was looked up by name when due). `DoEntFireByInstanceHandle` with a delay still reaches it by handle |
| Can a script read whether a scene plays, or a sound's length? | No (`IsPlayingScene`, `GetSceneDuration` and `GetSoundDuration` aren't there) |
| Can the addon load a table from another file? | Yes: `require("hlamp_storycues")` |
| A scene's class name | `logic_choreographed_scene` isn't found by `FindByClassname`; the addon picks cue entities by name from the wiring table instead |

**How they are shared** (`docs/projects/P-1-history.md`, "Story cues play from the
host's game"): the host's addon hooks the outputs wired to each cue (and a
scene's own `OnStart`) and reports it, the host's app keeps it as the
entity's state (a count, the input, the parameter, the delay), and a
client's addon, which renamed its own cue entities when it listed the map,
plays it on them after the wiring's delay. A late joiner plays only what
is still to come or still set (a mover's position, a teleport on).

**What the runs showed** (the chapter run's routes, `crates/README.md`):

| Route | Network | Cues the host started, played by the client | Latest after the host's | Scenes started (host, client) | Players from the end point |
| --- | --- | --- | --- | --- | --- |
| `arrival.route` (by the level change) | plain | 12 of 12 | 61 ms | 3, 1 | 7 and 7 units |
| `arrival.route` | `--net bad --bots 2` | 13 of 13 | 137 ms | 3, 1 | 7 and 7 units |
| `arrival-direct.route` (loaded directly) | `--net bad --bots 2` | 2 of 2 (4 from before the client was ready, not replayed) | 138 ms | 1, 0 | 38 and 38 units |
| `elevator.route` | plain | 38 of 38 | 62 ms | 3, 3 | 6 and 6 units |
| `elevator.route` | `--net bad --bots 2` | 34 of 34 | 153 ms | 3, 3 | 6 and 6 units |

In `a2_quarantine_entrance` the train's mover ended at the same place in
both games (0.0 units). By the level change the client's game started
`vcd_arrival` 0.03 s of game time after the host's (9.81 s and 9.84 s into
the map); the host's 3 scenes include chapter 1's, which the client's game,
still loading, missed. The elevator run's remaining differences (Alyx's
radio and the monitor dial turned in the host's game only, two bikers'
flags) are not story cues: they are chapter 1's, left for m4.

The whole chapter's route (`chapter2.route`, plain, through
`a2_quarantine_entrance`, `a2_pistol` and `a2_hideout` into
`a2_headcrabs_tunnel`): the host's game started 524 cues while the client's
was ready and the client's played all 524; by the games' own clocks they
took effect within about 20 ms of each other, except one radio line
(`speech_radio`'s `SpeakConcept`, played 45 times in `a2_hideout`) 240 ms
late once, which the run reports as a difference. A cue the host's game
fires in the frame it starts a level change is cut off with the map in
every game and isn't asked for. Its other difference is HM-77's bottle.

## Not measured here

- What loading a save (a death, or "load checkpoint") does to the addon and
  to entity indices: HM-34 makes sure no game loads one by itself.
- Which outputs fire the `logic_autosave`s and the puzzle entities' outputs
  (HM-28 for puzzles).
- Whether the matching holds for a game that loaded a save instead of the
  map: the same scheme applies, untested.
