# Chapter 2 and entity ids every game agrees on

Research for P-1 m3 (see `docs/projects/P-1.md`, "m3 plan"), ticket HM-26.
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
  `hlamp/README.md`): starts the game, runs a short script of steps (load a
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
loading a save does to the addon was not tried (HM-34).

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

## Not measured here

- What loading a save (a death, or "load checkpoint") does to the addon and
  to entity indices (HM-34).
- Which outputs fire the `logic_autosave`s and the puzzle entities' outputs
  (HM-28 for puzzles).
- Whether the matching holds for a game that loaded a save instead of the
  map: the same scheme applies, untested.
