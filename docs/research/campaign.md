# The campaign, map by map: what each chapter needs from a chapter run

history: see docs/systems/map-tools.md

Research for P-2 (HM-83). P-2 runs every chapter of Half-Life: Alyx through
`hlamp-bot chapter` with a route, so it needs to know, for every campaign
map: where a route starts, where its level changes are and how to fire
them, its checkpoints, doors, puzzles, enemies and scenes, what a player
without VR can't do there, and which of these HLA-MP doesn't share yet.
Everything here comes from the game's own files; no game was run.

## How it was made, and how to check it

`tools/campaign.py` reads every campaign map's entity lumps (as
`tools/entlump.py`, `mapkeys.py`, `randomlogic.py` and `storycues.py` do)
and prints, per map, the lines this doc quotes:

    python tools/campaign.py "<game>/game/hlvr/maps"              every map
    python tools/campaign.py "<game>/game/hlvr/maps" --chapter 3  one chapter
    python tools/campaign.py "<game>/game/hlvr/maps" --summary    the table below

- `START`: an `info_player_start` (where the map begins when loaded
  directly).
- `CHANGE`: a `trigger_changelevel`: its target map and landmark, the
  trigger's box in the world (read from the brush's physics hull), the
  landmark's place, whether the landmark stands inside the box, whether the
  target map has the landmark, and, for a trigger that starts disabled, how
  many outputs enable it.
- `SAVE`: `trigger_autosave` volumes, `logic_autosave` (and how many outputs
  fire it) and `logic_distance_autosave`.
- `DOORS`, `PUZZLES`, `ENEMIES`, `MAKERS`, `SCENES`, `HANDS`, `SPECIAL`:
  counts by kind (below).
- `UNSHARED`: gameplay classes that the addon's `SHARED` class prefixes
  (`hlamp_world.lua`) don't match, and enemy classes with no puppet kind
  (`KINDS`). `UNTRIED`: enemy classes a puppet kind takes only by its
  prefix (`npc_headcrab_runner` by `npc_headcrab`), which no run has seen.
- `NEW`: gameplay classes no chapter 2 map has (chapter 2 is the chapter
  P-1 shared and ran).

Counts are of entities in the map's lumps, templates included: an enemy in
a template that an `npc_maker` spawns many times counts once. The tool
reads the addon's tables when it runs, so `UNSHARED` follows the addon as
it changes.

## The chapters

The chapter list is the game's own: `server.dll` holds the chapter table
(the localization file `panorama/localization/hlvr_english.txt` names it,
`rgChapters`, with the chapter titles), one row per map with its chapter
number and a mark on the map each chapter starts in. It differs from the
list P-2 was planned with from chapter 4 on (corrected in
`docs/projects/P-2.md`):

| # | Chapter | Maps |
| --- | --- | --- |
| 1 | Entanglement | `a1_intro_world`, `a1_intro_world_2` |
| 2 | The Quarantine Zone | `a2_quarantine_entrance`, `a2_pistol`, `a2_hideout` |
| 3 | Is or Will Be | `a2_headcrabs_tunnel`, `a2_drainage`, `a2_train_yard` |
| 4 | Superweapon | `a3_station_street` |
| 5 | The Northern Star | `a3_hotel_lobby_basement`, `a3_hotel_underground_pit`, `a3_hotel_interior_rooftop`, `a3_hotel_street` |
| 6 | Arms Race | `a3_c17_processing_plant` |
| 7 | Jeff | `a3_distillery` |
| 8 | Captivity | `a4_c17_zoo` |
| 9 | Revelations | `a4_c17_tanker_yard` |
| 10 | Breaking and Entering | `a4_c17_water_tower`, `a4_c17_parking_garage` |
| 11 | Point Extraction | `a5_vault`, `a5_ending` |

These 21 maps are every map in `game/hlvr/maps` except `startup` (the main
menu's background) and the `_commentary` copies. Each chapter starts at the
beginning of its first map, so a chapter run can load that map directly.

## Summary

From `--summary`. "Next map" is the level change into the next map in the
campaign: `stand` when the landmark is inside the trigger's box (putting
the host's player on the landmark fires it), `fire` when it isn't (put the
player on the landmark and fire the trigger by name, as `chapter2.route`'s
last line does). "Other changes" are the level changes back to the map
before (they start disabled; nothing in the campaign enables them) and a
few unused ones. "Saves" counts checkpoint entities, "Scenes" choreographed
scenes plus scripted sequences.

| Ch | Map | Starts | Next map | Other changes | Saves | Doors | Hacks | Wire | Wheels | Buttons | Enemies | Scenes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `a1_intro_world` | 2 | no trigger | 0 | 1 | 12 | 0 | 0 | 0 | 13 | 0 | 163 |
| 1 | `a1_intro_world_2` | 2 | `a2_quarantine_entrance` (stand) | 1 | 1 | 18 | 0 | 0 | 0 | 1 | 0 | 62 |
| 2 | `a2_quarantine_entrance` | 2 | `a2_pistol` (stand) | 2 | 6 | 5 | 2 | 1 | 0 | 0 | 9 | 1 |
| 2 | `a2_pistol` | 1 | `a2_hideout` (stand) | 2 | 2 | 8 | 1 | 0 | 1 | 0 | 25 | 17 |
| 2 | `a2_hideout` | 2 | `a2_headcrabs_tunnel` (stand) | 1 | 4 | 2 | 0 | 0 | 1 | 16 | 2 | 49 |
| 3 | `a2_headcrabs_tunnel` | 2 | `a2_drainage` (fire) | 2 | 9 | 3 | 1 | 1 | 1 | 0 | 46 | 17 |
| 3 | `a2_drainage` | 1 | `a2_train_yard` (fire, stand) | 1 | 5 | 6 | 1 | 0 | 4 | 0 | 40 | 1 |
| 3 | `a2_train_yard` | 2 | `a3_station_street` (stand) | 1 | 4 | 9 | 5 | 1 | 0 | 0 | 15 | 44 |
| 4 | `a3_station_street` | 3 | `a3_hotel_lobby_basement` (stand) | 2 | 9 | 20 | 5 | 1 | 0 | 4 | 38 | 43 |
| 5 | `a3_hotel_lobby_basement` | 3 | `a3_hotel_underground_pit` (fire) | 1 | 4 | 12 | 1 | 2 | 0 | 2 | 15 | 6 |
| 5 | `a3_hotel_underground_pit` | 2 | `a3_hotel_interior_rooftop` (fire) | 1 | 7 | 7 | 6 | 0 | 0 | 2 | 14 | 41 |
| 5 | `a3_hotel_interior_rooftop` | 5 | `a3_hotel_street` (stand) | 1 | 6 | 18 | 4 | 0 | 0 | 0 | 32 | 46 |
| 5 | `a3_hotel_street` | 5 | `a3_c17_processing_plant` (stand) | 1 | 8 | 24 | 4 | 1 | 0 | 1 | 21 | 50 |
| 6 | `a3_c17_processing_plant` | 7 | `a3_distillery` (fire) | 1 | 12 | 40 | 5 | 2 | 0 | 4 | 53 | 21 |
| 7 | `a3_distillery` | 1 | `a4_c17_zoo` (fire) | 1 | 5 | 29 | 0 | 3 | 1 | 5 | 11 | 53 |
| 8 | `a4_c17_zoo` | 3 | `a4_c17_tanker_yard` (fire) | 2 | 7 | 11 | 1 | 6 | 0 | 0 | 62 | 32 |
| 9 | `a4_c17_tanker_yard` | 2 | `a4_c17_water_tower` (fire) | 2 | 8 | 12 | 4 | 1 | 0 | 0 | 78 | 75 |
| 10 | `a4_c17_water_tower` | 3 | `a4_c17_parking_garage` (stand) | 1 | 1 | 21 | 2 | 0 | 0 | 2 | 39 | 6 |
| 10 | `a4_c17_parking_garage` | 2 | `a5_vault` (stand) | 1 | 1 | 26 | 1 | 3 | 0 | 2 | 17 | 39 |
| 11 | `a5_vault` | 3 | `a5_ending` (stand) | 1 | 2 | 27 | 0 | 0 | 0 | 0 | 23 | 29 |
| 11 | `a5_ending` | 3 | - | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 40 |

Doors are `prop_door_rotating_physics`, `func_door`, `func_door_rotating`
and door-shaped `prop_animinteractable`s (sliding train doors, the
greenhouse door). Hacks are `info_hlvr_holo_hacking_plug`s (crafting
stations' included), Wire the multitool wire puzzles' ports
(`info_hlvr_toner_port`), Wheels the crank wheels, Buttons
`func_physical_button` and `func_button`. Enemies leave out
`npc_furniture`, bullseyes, citizens and crows; barnacles are in.

## Level changes

Every forward level change has a landmark of the same name in its target
map (checked by the tool, `target-landmark`). Putting the host's player on
the landmark is always the safe place to start one from: the next map puts
the player at the same place relative to its landmark, which the map makers
made a place to stand. Where the trigger's middle is somewhere else, going
there can drop the arriving players out of the next map (as `a2_hideout`'s
did in P-1).

| From | Trigger | Landmark (place in the map left) | Route line |
| --- | --- | --- | --- |
| `a1_intro_world` | none: a `point_clientcommand` runs `map a1_intro_world_2` | none (the game makes up `a1_intro_world_to_a1_intro_world_2`) | `fire host relay_stun_player Trigger` then `load a1_intro_world_2` (HM-90, `intro-load.route`) |
| `a1_intro_world_2` | `@transition_trigger` (also fired by `transition_relay`, 3 s after it triggers) | `@landmark_traincar` -1936 -5112 -12 | `change a2_quarantine_entrance -1936 -5112 -12` |
| `a2_quarantine_entrance` | `to_tunnels` | `@tunnels_intro_landmark` -3477 3200 64 | as `chapter2.route` |
| `a2_pistol` | `to_hideout` | `@tunnels_landmark` -1984 -861 448 | as `chapter2.route` |
| `a2_hideout` | `change_level_to_headcrabs_tunnel` | `@tunnels_2_landmark` -424 -2112 -556 | as `chapter2.route` (it also fires the trigger) |
| `a2_headcrabs_tunnel` | `change_level_headcrab_tunnels_to_drainage` (box 872..912 x: the landmark is 16 units outside) | `@landmark_tunnels_trainyard` 928 -2408 -128 | `change a2_drainage 928 -2408 -128 change_level_headcrab_tunnels_to_drainage` |
| `a2_drainage` | `to_trainyard` | `@drainage_landmark` 1580 -1644 96 | `change a2_train_yard 1580 -1644 96 to_trainyard` |
| `a2_train_yard` | unnamed | `@landmark_a2_train_yard` -2015 3675 -516 | `change a3_station_street -2015 3675 -516` |
| `a3_station_street` | unnamed | `landmark_hotel_street_entrance` 1324 -1423 192 | stand |
| `a3_hotel_lobby_basement` | unnamed, landmark outside | `landmark_hotel_lobbybasement_pit` 1446 -1085 -72 | no name to fire: stand in its box (1376..1504, -1160..-1152, -96..32) |
| `a3_hotel_underground_pit` | two unnamed, landmark outside | `landmark_pit_hotel_interior` 1504 -1808 464 | no name to fire: stand in a box |
| `a3_hotel_interior_rooftop` | unnamed | `landmark_hotel_to_street` 2252 -1484 715 | stand |
| `a3_hotel_street` | `landmark_tenement_entrance_trigger` | `landmark_hotel_warehouse` 176 1496 248 | stand |
| `a3_c17_processing_plant` | `landmark_processing_to_distillery_trigger` | `@landmark_processing_to_distillery` -2192 -2936 396 | fire |
| `a3_distillery` | unnamed, landmark outside | `landmark_tunnel` -743 1507 -102 | no name to fire: stand in its box |
| `a4_c17_zoo` | unnamed, landmark outside | `@landmark_alley1` 6300 2280 -200 | no name to fire: stand in its box |
| `a4_c17_tanker_yard` | `changelevel_to_antlions_3` | `landmark_antlions_3` 2232 6728 112 | fire |
| `a4_c17_water_tower` | `changelevel_antlions_to_strider` | `landmark_antlions_to_strider` -208 4928 -216 | stand |
| `a4_c17_parking_garage` | unnamed | `landmark_strider_to_vault` 1472 -1920 960 | stand |
| `a5_vault` | `changelevel_trigger`, starts disabled (one output enables it) | `landmark_vault_ending` 156 -18 104 | stand, after it is enabled |
| `a5_ending` | the credits run `map startup` | | the end of the campaign |

- **A `map` command that is a level change.** `a1_intro_world` ends with a
  `point_clientcommand` sending `map a1_intro_world_2` 1.5 s after
  `relay_stun_player` (the stun at the end of the chapter's first map). The
  game makes that a level change (HM-90 runs): it pauses, saves the map
  left, and prints `Changelevel a1_intro_world_2
  a1_intro_world_to_a1_intro_world_2`, a landmark no map has ("Can't find
  landmark"), so the player arrives at the new map's start and what stood
  near the player comes along (26 entities from the Combine stop,
  210 from the refuge's balcony). The host's app follows it as any level
  change; a client's game must send the same command through the map's own
  `point_clientcommand` (`hlamp_mapcmd`): the console's `map`, or one the
  addon makes, loads the map from scratch without the addon and without
  what was carried, and the console's `changelevel` refuses that landmark.
  The route stands the players at the Combine stop, fires the relay in the
  host's game and waits with `load a1_intro_world_2`. In three runs (plain,
  `--net bad` seeds 901 and 902) both games arrived together (the host held
  about 19 s) with the same entities (1166) and map generation.
  `a5_ending` ends with `map startup` (back to the menu); nothing follows
  it.
- **A `fire` needs a name.** Four forward triggers that need firing have no
  name (chapters 5, 7 and 8); their routes must stand in the box instead.
  Their boxes are in the tool's `CHANGE` lines, and the box's middle at its
  floor (the box's bottom) is the place to try first.
- `a2_drainage` has a second, disabled trigger to `a2_train_yard` whose
  landmark the train yard doesn't have: a leftover nothing enables.

## Drafting a route (HM-84)

`tools/routedraft.py` turns the maps' lumps into a draft route in the
format of `crates/bot/src/route.rs`, so a chapter's route starts from a
draft instead of coordinates read by hand:

    python tools/routedraft.py a2_headcrabs_tunnel a2_drainage a2_train_yard > draft.route
    python tools/routedraft.py MAP ... --maps "<game>/game/hlvr/maps"
    python tools/routedraft.py MAP ... --against crates/bot/routes/chapter2.route
    python tools/test_routedraft.py                       its unit tests

- A `step` and a `go` at every `trigger_once` and `trigger_autosave`
  volume (volumes wider than 1536 units are left out and listed). The
  point is the volume's middle, on the lowest prop, item, enemy or path
  corner inside it (its floor) when there is one, else at middle height
  (the line says so).
- The order a player meets them: from the player start (first map) or the
  arriving landmark (later maps), nearest next, then shortened with the
  level change as the fixed end (2-opt and moving runs of steps). A
  trigger another trigger enables comes after it.
- One `change` per map, to the next map given (after the last map, the
  campaign's next map). The trigger's middle on its floor when that floor
  is within 64 units of the landmark's height; otherwise the landmark and
  the trigger's name, so the run fires it from there; an unnamed trigger is
  stood in, on its landmark when that is inside it. Where a map has no
  trigger to the next one the draft says so in a `# CHECK` comment, unless
  an entity's output sends `map <next>` to a `point_clientcommand`
  (`a1_intro_world`, HM-90): then it drafts `fire host <relay> Trigger` and
  `load <next>`.
- Doors, buttons, hacks, wire ports, consoles, lockers, handles and wheels,
  enemies and makers within 512 units of a step are `#` comments under it,
  with their names, for the route's `fire`, `solve` and `press` lines.

Checked against `chapter2.route` (`--against`): 72 of its 84 `go` and
`change` points are within 64 units of a draft point, and the draft's
three `change` lines are 9, 39 and 0 units from the route's. The ones
further off:

- Places a person picked that are no trigger: the padlock doors (lines 24
  and 106), the portaloo (57), the coup gate in `a2_hideout` (179).
- Places the route took from a trigger's origin, which is not always the
  middle of its volume: the zombie leg (53), under the tracks (54), the
  approach to the gate (62), the battery (84), over the boards (115), the
  pit (197).
- Heights: the upstairs door's volume is 217 units tall and no floor was
  found in it, so the draft is at its middle (45, 100 units off); in
  `a2_pistol`'s zombie corridor (112) the draft stands on a thing 75 units
  below the route's point.
- `a2_pistol`'s `to_hideout`: no floor found near its landmark, so the
  draft fires it from the landmark where the route stands in its middle;
  both work.

For chapter 3 the draft's `change` lines match the table above for
`a2_headcrabs_tunnel` and `a2_train_yard`; for `a2_drainage` it stands in
the trigger's middle (a floor was found there) where the table fires it
from the landmark. All three drafts (chapters 1 to 3) read with
`Route::parse`. A draft has never been run: merging steps, the `fire`,
`solve` and `press` lines and the waits are the route ticket's work.

## What HLA-MP shares today, and what each chapter brings

HLA-MP shares, by the host's game (`docs/guide.md`): doors, buttons,
triggers and map logic, physics objects and breakables, the enemies with a
puppet kind (`npc_zombie`, `npc_headcrab`), the puzzle kinds of chapter 2
(holo hacks, the multitool wire puzzle, the Combine console, crank wheels
and handles, the winch buttons), resin, checkpoints and level changes.
Barnacles keep their own AI in each game, but the host decides which live
(HM-353, [shared-world.md](../systems/shared-world.md), "Barnacles"). Any other `npc_` class is listed
and compared, but a client's own copy keeps thinking (only puppet kinds
are made still, `hlamp_mechanisms.lua`'s `spawnAs`), so each game fights its
own.

A route's `solve` does hacks (`OnHackSuccess`), the console
(`OnCompleted`), wire paths (`OnPowerOn`) and handles (turn, then
`OnCompletionA`); `press` does both button kinds; `fire` sends any input.
Nothing in a route fires an entity's output as a player (a pickup, the
gravity-glove training, putting on a headset, hands up): HM-93.

### Enemy kinds, by the chapter they first appear in

| Kind | Class (model) | First in | Shared? |
| --- | --- | --- | --- |
| Headcrab, zombie | `npc_headcrab`, `npc_zombie` | 2 | yes |
| Barnacle | `npc_barnacle` | 2 | its grab each game's own; whether it lives the host's (HM-353) |
| Armored, poison and fast headcrabs | `npc_headcrab_armored`, `npc_headcrab_black`, `npc_headcrab_fast` | 3 (`a2_headcrabs_tunnel`) | yes, each its own kind (HM-94; the armored one's shell isn't modelled) |
| Manhack | `npc_manhack` | 3 (`a2_drainage`, 7) | yes, flying, broken into each game's own pieces (HM-95) |
| Combine soldier (grunt) | `npc_combine_s` (`combine_grunt`) | 3 (`a2_train_yard`, 8) | yes: firing seen and heard, shots at other players (HM-96); its grenades too (HM-113) |
| Combine captain, Combine charger | `npc_combine_s` (`combine_captain`, `combine_soldier_heavy`) | 4 | shared as the grunt's kind (HM-96). HM-288 read both models: the captain's (under `combine_soldier_captain/`) has every grunt name; the charger has 2 of the grunt puppet's 6 and its own (shield, baton, shotgun), listed in [combine-sequences.txt](combine-sequences.txt); in depth in [coop-requirements.md](coop-requirements.md), chapters 4 to 6 |
| Runner headcrab | `npc_headcrab_runner` | 5 | puppet by prefix only. HM-289: this *is* the Reviver (model `headcrab_reviver.vmdl`, none of the headcrab's sequence names); in depth in [coop-requirements.md](coop-requirements.md), chapters 4 to 6 |
| Reviver | `prop_reviver_heart` (the heart it carries) | 5 | no. HM-289: the heart is what `npc_headcrab_runner` (the Reviver) drops when it dies |
| Combine suppressor | `npc_combine_s` (`combine_suppressor`) | 6 | shared as the grunt's kind (HM-96); its model has 4 of the grunt puppet's 6 animation names; its own (windup, sweep fire, run) are in [combine-sequences.txt](combine-sequences.txt) (HM-288), in depth in [coop-requirements.md](coop-requirements.md), chapters 4 to 6 |
| Jeff | `npc_zombie_blind` | 7 | a passive puppet kind of his own (HM-369; before, a zombie's by prefix). HM-307: his model has none of the zombie puppet's names (all 129 in [blind-zombie-sequences.txt](blind-zombie-sequences.txt)); he hunts by sound, kills on reaching a player, and no damage hurts him (probes s144, s145); in depth, with the hearing flowers and his wander and sound areas, in [coop-requirements.md](coop-requirements.md), chapters 7 to 11 |
| Antlion (and antlion spawners) | `npc_antlion`, many template makers | 8 | no. HM-308: two models, the ordinary antlion (95 health) and the worker that spits (spawn flag `0x40000`, 400 health, probe s147); nearly all come from 73 makers, emerging by scripted sequence or at spawn destinations; all sequence names in [antlion-turret-sequences.txt](antlion-turret-sequences.txt); in depth, with `info_npc_spawn_destination`, in [coop-requirements.md](coop-requirements.md), chapters 7 to 11 |
| Combine turret | `npc_turret_floor` | 8 | no. HM-308: every one here likes the player and shoots antlions; damage doesn't hurt it, and the maps blow it up when it is tipped (probes s148, s149); in depth in [coop-requirements.md](coop-requirements.md), chapters 7 to 11 |
| Strider | `npc_strider` | 10 (`a4_c17_parking_garage`) | no. HM-309: an AI enemy (not chapter 1's `npc_furniture` actor) whose every move is one of the map's 12 scripted scenes; 8000 health, and only the truck gun's bomb hurts it (probes s151, s152); all sequence names in [strider-sequences.txt](strider-sequences.txt); in depth, with the truck gun's shield (`combine_attached_armor_prop`) and `logic_navigation`, in [coop-requirements.md](coop-requirements.md), chapters 7 to 11 |

Xen plants that hurt (`xen_foliage_bloater` explodes, `xen_foliage_grenade_spawner`)
first appear in chapter 5 and aren't in `SHARED`.

### Puzzle and world kinds chapter 2 never had

- **Point-match hacks** (`puzzletype` 4: Combine door hacks), first in
  `a2_drainage`. Hack types, named from the game's
  `scripts/holo_hacking_difficulty.txt` and the plugs that use them: 0
  sphere trace (lockers), 1 point search (crafting stations; also
  `a2_train_yard`'s console), 4 point match (doors), 5 no puzzle (the plug
  succeeds at once). A point-search hack closes a game without VR when it
  starts (`docs/research/puzzles-and-physics.md`): routes must `solve`, never
  start one.
- **The console's tank and the tank lockers** (`item_combine_tank_locker`,
  `item_hlvr_combine_console_tank`), first in `a2_train_yard`; `solve` on the
  console fires `OnCompleted` as in chapter 2.
- **Battery slots** (`trigger_lerp_object` with an `item_hlvr_prop_battery`):
  chapter 2 has them too; `a2_headcrabs_tunnel`'s battery is made at load
  near the armored headcrabs (and again if it falls into the pit), but no
  headcrab carries it (HM-94).
- **Combine fences** (`func_combine_barrier`): in chapters 1, 2, 3 and most
  later ones. Since HM-92 each is shared as on or off (the host's state,
  compared by the run and the digest, repaired like a puzzle): VScript
  can't read a fence's state, so each game keeps it from the map's start
  and the relays wired to it (`MAP_KEYS.fences`, `tools/mapkeys.py`). In
  every campaign map a fence is turned only by relays' `OnTrigger`
  (`Enable`, `Disable`; `a3_distillery`'s ten also get `SetBarrierState`,
  not shared); 3 of `a2_train_yard`'s 5 have no name and nothing turns
  them. A route checks one with `on NAME 0|1`; firing a fence's relay turns
  it as the map would (`fences.route`).
- **Weapons found in the world** (`item_hlvr_weapon_energygun` in chapter 1,
  `_shotgun` in 3, `_rapidfire` in 5; trip mines from 5): since HM-91,
  whoever picks one up, every player is given it and the host's game runs
  its `OnPlayerPickup` once; `hlamp_wtake <id|name>` stands in for the
  pickup (trip mines stay items like grenades).
- Later: electrified traps (`func_electrified_volume`, 5; wire traps in
  chapters 5 and 6, HM-287), the piano
  (`hlvr_piano`, 5 and 11), distance autosaves (`logic_distance_autosave`,
  7: a client's game doesn't remove them as it does `logic_autosave`), the
  vault's tractor-beam console (`hlvr_vault_tractor_beam_console`, 10),
  weapon stripping (`point_hlvr_strip_player`, 10 and 11), a Combine's armor
  piece (`combine_attached_armor_prop`, 10).

### Things a player without VR can't do

| What | Where | Stand-in |
| --- | --- | --- |
| Ladders, climbs, jumps (`trigger_traversal_modifier`) | every map (`HANDS traversal=`) | `go`/`setpos` past them |
| Hand poses on handles and wheels (`prop_handpose`, `OnHandPosed`) | every map | the shared entity's own solve or `fire` |
| Gravity-glove training (`point_training_gravity_gloves`, `OnComplete` gives the pistol) | `a1_intro_world_2` | `output host\|client gg_training OnComplete` (HM-93: shared since then; a client's `OnComplete` goes to the host, whose game runs it; `training.route`) |
| Picking up the pistol (`OnPlayerPickup` stops Russell's nags, enables the equip listener) | `a1_intro_world_2` | `cmd host\|client hlamp_wtake <name>` (HM-91: the host runs its output, each player gets the weapon) |
| Putting on Russell's headset (`prop_russell_headset`, `OnPutOnHeadset`) | `a1_intro_world_2` | `output host russell_headset OnPutOnHeadset` (HM-93; not shared, so only the host's player can) |
| Hands up (`logic_handsup_listener`) | `a1_intro_world`, `a1_intro_world_2` | `fire` its targets (`logic_hands_up SetValue`), or `output host\|client NAME OnHandsUp` (HM-93: the host takes a client's) |
| Picking up the shotgun (`OnPlayerPickup`) | `a2_headcrabs_tunnel` | `cmd host\|client hlamp_wtake <name>` (HM-91: the host runs its output, each player gets the weapon) |
| Carrying a battery into its slot | `a2_headcrabs_tunnel`, `a2_train_yard` and later | move the battery into the slot's `trigger_lerp_object`, or fire the slot's relay |
| The shotgun bar that jams the wheel | `a2_headcrabs_tunnel` | `solve` the wheel (P-1's HM-82 shared the bar) |
| A point-search hack | every crafting station, `a2_train_yard`'s console | `solve` (never start it) |

## Chapter 1: Entanglement

**Maps:** `a1_intro_world` (Alyx's refuge, the rooftops, the apartment
block, the Combine stop), `a1_intro_world_2` (Russell's lab, the train).

- **Starts:** `a1_intro_world` 2 (the title sequence, -256 1985 -1898; 39 s
  in, the map's own relay puts the player on the balcony,
  `elevator.route`); `a1_intro_world_2` 2.
- **Level changes:** `a1_intro_world` has none; it ends with
  `map a1_intro_world_2`, which the game makes a level change with a
  made-up landmark (HM-90, "Level changes" above; the route's lines are in
  `crates/bot/routes/intro-load.route`). `a1_intro_world_2` to
  `a2_quarantine_entrance`: `@transition_trigger`, landmark
  `@landmark_traincar` (-1936 -5112 -12) inside its box; `transition_relay`
  also fires it, 3 s after the relay triggers.
- **Checkpoints:** one `logic_autosave` in each map (`@autosave`, fired from
  5 places in each), no trigger volumes.
- **Doors:** 11 doors and the greenhouse door (locked, a
  `prop_animinteractable`) in `a1_intro_world`; 18 doors in
  `a1_intro_world_2`.
- **Puzzles:** none of chapter 2's kinds; 13 physical buttons (the
  elevator's and others) and 3 handles in `a1_intro_world`, 1 and 1 in
  `a1_intro_world_2`.
- **Enemies:** none. **Citizens:** 26 and 8 (`npc_vr_citizen_*`).
- **Scenes:** 163 in `a1_intro_world` (35 choreographed, 128
  scripted sequences), 62 in `a1_intro_world_2`; 14 and 6 look triggers.
- **Hands:** 51 and 41 hand poses; the hands-up listeners, the
  gravity-glove training, the pistol and Russell's headset (table above);
  a `point_grabbable` camera; a train (`func_tracktrain`) in each map;
  `point_teleport`s (11 in each) that move the player in scenes.
- **Combine fences:** 4 in `a1_intro_world`.

**Not shared yet:** the pistol for every player
(HM-91). **Citizens** are the host's since
HM-97: puppets of the host's citizens, their scripted sequences only the
host's (`citizens.route`; `docs/research/enemies.md`, "Citizens (HM-97)").
So are `npc_furniture` and `generic_actor` since HM-120 (96 and 5 of
`a1_intro_world`'s scripted sequences, 1 and 17 of `a1_intro_world_2`'s):
puppets that play the host's sequences (`docs/research/enemies.md`,
"Scripted props and stand-ins (HM-120)"). **Route instructions missing:** firing a pickup's, the
training's, the headset's and the hands-up listener's outputs (HM-93).
**Found by HM-90's runs** (every run): in `a1_intro_world_2`, the
playground carousel turned differently in each game (HM-107) and the van's
two grenade handles moved only in the host's game (HM-108, fixed: they
ride the scanner's animation, and the host now sends their motion); in
`a1_intro_world`'s opening, the radio and monitor dials turned in the
host's game only, the intro train up to 20 units behind, and two bikers'
flags (as HM-85's elevator runs found; HM-86's to ticket).

**The route (HM-86, `chapter1.route`, 42 steps).** Made from the draft,
whose order for `a1_intro_world` starts at its `info_player_start`, the
Combine stop (the map's end), so the route reverses it: the refuge (the
client turns the radio and the monitor dial, the host presses the call
button and opens the balcony door), the workshop, the elevator (as in
`elevator.route`), Olga's window, the alley, the garden, the courtyard,
the TV apartment (the client opens its door from the patio), the roof
door, the rooftop's pigeons, the Combine stop (the client's player puts its
hands up with `output client listener_hands_up OnHandsUp`) and the stun
(`intro-load.route`'s lines). In `a1_intro_world_2`: a 60 s wait for the
van ride the map starts by itself, the crashed van, Russell's headset
(`output host russell_headset OnPutOnHeadset`), the tunnel's gates, the drop
down, the shed (the client opens its door), the carousel, the strider,
Russell's window (`solve host russell_entry_window`), the lab, the training
(`training.route`'s line), the pistol (`cmd client hlamp_wtake
weapon_pistol`), the ammo, the padlock door, the train car and the level
change. Run it at real time. What the draft didn't know:

- **The van ride is the map's own.** The map starts it on spawn and puts
  the player by the crashed van (`van_rescue_relay`, `teleport_van`); the
  headset exists only after that (its scanner's template), so the route
  waits before it.
- **The pistol and the headset are template entities**, so their points in
  the lump are the template's own; `hlamp_wtake` and `output` find them by
  name once made.
- `trigger_hands` and `trigger_sleeping_bench_guy` are off the way and left
  out.

What the runs found is in `docs/projects/P-2.md`'s table (HM-122 to
HM-124, HM-121, HM-120). The radio and the monitor dial, which HM-90's
runs found turned in the host's game only, were the same in both games once
the client turned them.

### What co-op needs here (HM-279)

Chapter 1's one-off scripted events, map by map, in the order a player
meets them: what each does, what starts it, whether two games stay the
same on their own (*Alone*), and its replication need (*Need*, the values
of [coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 1-1`
names for these maps (its `SCRIPTED` lines) is listed under its event, by
name or by a pattern (`ss_walkers_group*`). Found with `tools/entlump.py`
(the wiring), `tools/randomlogic.py` (what is random) and the whole-world
compare's runs (P-7.md, "m1: what the compare found"). Each class is
covered in general by its entry in coop-requirements.md; the short list
there ("Chapter 1") points back here. Design questions are marked
**Question:**.

**`a1_intro_world`: how it starts.** A new game loads the map with the
player at `info_player_start` (-256 1985 -1898), under the city in the
title space; at spawn `title_crawl_teleport` puts the player there,
`logic_auto` turns teleport off and the gloves' power to 0. Nothing kills
the player anywhere in this map: the fail states are blocks (the Combine
fences the alarm turns on, `trigger_melee` in the hallway, clip brushes
in the elevator). It ends in the hallway: the stun and `map
a1_intro_world_2` (below).

- **The title sequence.** `logic_auto` `OnNewGame` starts the fade, the
  title music, particles and the sun, and 5.3 s later `relay_start`, a
  chain of timed relays: `relay_start_intro_text` (5 s: the text panels),
  `relay_start_dossier` (13 s: the subject panels and three lines),
  `relay_start_title` (25.6 s: `logo_intro_relay` animates
  `logo_prop_face` and `logo_prop_y_face`; `logo_outro_relay` and
  `logo_alpha_relay` fade them), `relay_end` (36 s: a fade, the player's
  hands back), `relay_teleported_to_refuge` (39 s). `relay_debug_skip_title`,
  `relay_debug_skip_refuge`, `debug_elevator_relay` and
  `dev_relay_scene_heist` are the makers' skips: nothing in play fires
  them. *Starts:* a new game's load. *Alone:* yes: fixed delays from the
  load, nothing random, nothing the player does. *Need:* Per player (each
  game plays it in its own player's headset). **Question:** a client's
  game loads later than the host's: does the refuge (the next event, which
  starts shared things) begin when the host's title ends, cutting the
  client's title short, or wait for every player's?
- **Arrival at the refuge** (`relay_teleported_to_refuge`, 39 s). Moves the
  player to the refuge (`refuge_teleport`, `refuge_fade`), saves, turns
  teleport on at 15 s, starts the radio, the citizens (`relay_citizens_start`:
  `ss_citizens`), the skybox dropships, `strider_template` and two
  rooftop strider loops (`midground_strider_relay` at 5 s,
  `background_strider_relay` at 18 s: `205_6573_678_*` and `205_6573_687_*`,
  each a `strider_top_of_building` `npc_furniture` with its
  `ss_top_of_building_enter` and `_exit`), the helicopter buzz at 4 s
  (`relay_helicopter_buzz`: `205_6575_ss_hel` flies `205_6575_heli`), the
  intro train at 15 s (`relay_trainMover`: `movelinear_intro_train` opens)
  and the incoming call at 30 s. *Starts:* the title's last relay (a timer).
  *Alone:* no. Every part is a fixed delay, but the whole-world compare
  sees them apart: the helicopter hidden in the client's game for its
  whole 44.7 s flight, the skybox helicopters and dropships on their own
  clocks (`dropship_02` on `dropship_idle` in the client's game while the
  host's ascends), the rooftop striders hidden or missing (HM-184), and
  HM-90's runs saw the intro train up to 20 units behind. *Need:* Shared,
  host decides (the teleport: Per player, below).
- **The radio and the monitor dials.** `205_4130_handheld_radio` and
  `heist_monitors` (`ghost_speaker`s) play the stations and the call's
  voices; the four `button_monitor_*` props show the screen buttons
  (`branch_screen_*`). *Starts:* the player's hands on the dials and
  buttons. *Alone:* no: HM-90's runs saw the dials turned in the host's
  game only, until the client's player turned them itself. *Need:* Shared,
  a player causes it.
- **The call** (Russell and Eli on the refuge's monitors).
  `relay_start_incoming_call` (walking into the refuge,
  `trigger_enter_refuge`, or 30 s after arriving) rings on `timer_call`
  and enables `call_button_relay`; the player presses `call_button` (a
  `func_physical_button`) to answer: `relay_start_heist` starts `vcd_heist`,
  whose cues drive `relay_heist_monitors_*` (call incoming, start, glitch,
  interstitial, end) (the screen's panel and
  skins). *Starts:* a player's place, a timer, then a player's press.
  *Alone:* yes once started (fixed cues); the press is one player's.
  *Need:* Shared, a player causes it (the press); the scene: Shared, host
  decides.
- **The refuge's switches and camera.** `205_6591_switch_*` and `205_6594_switch_*` (light switches worked by a hand pose);
  `205_2724_aimcam` (a `point_aimat` that turns the tripod camera on it to
  its target by itself). *Starts:* a player's hand; the camera nothing.
  *Need:* Shared, a player causes it (the switches); the camera: Each
  game alone if its target is the same in every game, else Shared, host
  decides.
- **The balcony door.** `greenhouse_button_relay` enables
  `greenhouse_door_look_trigger`; when the player looks at the door, or
  the look times out, `greenhouse_door_relay` unlocks `greenhouse_door`
  (a `prop_animinteractable`), opens `greenhouse_door_lock` and plays the
  door's pre-open. *Starts:* the player's look (`trigger_look`) or a
  timeout. *Need:* Shared, host decides (whose look: the `trigger_look`
  Question).
- **The street strider.** `strider_start_trigger` (the player on the
  balcony; enabled at the refuge arrival) fires `foreground_strider_relay`,
  `relay_start_strider_cable_entrance`:
  `ss_strider_enters_street_to_welding_spot` walks `strider` down the
  street; its script events crack the street under each foot (the six
  `205_6573_*_vfx_footstep_animated_object` props play their impacts) and
  at event 8 `connected_electricity` and `205_6573_35_relay_power_on` light
  the building eater (`cable`, the green light, the bass). Also
  `ss_balcony_vista_brad` (`balcony_vista_brad` reacts, `trigger_balcony_strider_react`)
  and `ss_bg_strider` (a looping background strider, from spawn).
  *Starts:* the first player's step onto the balcony. *Alone:* no: the
  compare sees `strider` hidden in the client's game for the whole step,
  and the footstep props' sequences differ (98 lines a run, the gate's
  second run); both are HM-184's kind. *Need:* Shared, host decides.
  **Question:** a scene the first player to arrive starts (this strider,
  Olga's window, the strider on the bridge in `a1_intro_world_2`): start
  it for every player at once even if the other is elsewhere and misses
  it, or wait for both?
- **The vista's background life.** From the refuge arrival until the
  elevator: citizens walking and cycling (`ss_walkers_group*`,
  `ss_citizen_biker_group*`, `citizen_walker_group*`, `citizen_biker_group*`,
  `biker_bike_groupB`, `ss_citizens_right_walkers` with
  `citizen_talking_walker_*`), drones that fly past the player
  (`logic_timer_drone_player` every 5 to 20 s picks one of `ss_scanner_*`
  for `scanner_*`), a citizen who looks into the alley
  (`logic_timer_alley_looker` every 20 to 30 s, or a look:
  `ss_alley_lookieloo`, `citizen_alley_lookieloo`), the bench sleeper
  (`ss_bench_sleeper`, `bench_sleeper`), `ss_bike_walkoff_vista`
  (`female_bike_walkoff_vista`, `bike_bike_walkoff_vista`), and the
  standing groups that play from spawn (`citizen_*_cartalk`,
  `citizen_train_*`, `citizen_left_distant_*`, `citizen_bench_talker_*`,
  `citizen_alley_stand`, `citizen_mover`, `citizen_pigeon_*`,
  `metrocop_01`). `vista_cleanup_relay` (the elevator's button) removes
  them all. *Starts:* the refuge arrival, random timers, the player's
  looks. *Alone:* no: `randomlogic.py` finds the walker and biker choosers
  (`case_walkers_groupA`, `_groupB`, `logic_case_biker_group*_spawner`),
  the drone chooser and two random timers here, and the compare sees the
  walkers and drones hundreds of units apart (`citizen_talking_walker_01`
  927, `scanner_04` 1,060). *Need:* Shared, host decides (HM-120's
  puppets).
- **The elevator** (the refuge down to the basement, two cars). The player
  in the car (`elevator_trigger`) presses `205_8032_button_center_pusher`:
  `relay_fake_elevator` saves, closes the top car (`205_2653_door`,
  `205_2653_door2`), plays both cars' travel sounds
  (`205_2653_elevator_travel_relay`, `273_3358_elevator_travel_relay`),
  stops the radio and clears the vista, and 4.1 s later
  `@teleport_elevator_trigger` (a `trigger_teleport`) moves whoever stands
  in the top car to the bottom car; `basement_elevator_trigger` there
  fires `relay_elevator_bottom`, which opens `273_3358_door` and
  `273_3358_door2` and starts the pigeons and Olga's look trigger.
  *Starts:* a player's press with a player in the car. *Alone:* yes
  (fixed delays) once pressed. *Need:* Shared, a player causes it (the
  press); who rides needs a decision (the `trigger_teleport` Question).
- **Olga at the window.** `trigger_start_olga_scene` (the player near the
  basement window) starts `lcs_hi_window_olga`, then `lcs_olga_intro`
  (also from `relay_olga_convo_a`), `lcs_olga_intro_idle` (from the scene's
  own cues) and `lcs_window_olga_lookat_player`; while the player stays
  away, `timer_nag` (every 9 to 15 s) picks `lcs_olga_window_nag_01` or
  `lcs_olga_window_nag_02` at random; the scene's cue 4 flushes the window pigeons
  (`@relay_basement_window_pigeons`). `olga_window` is her actor. Walking
  on early (`trigger_cancel_olga_window`) cancels it. *Starts:* the
  player's place. *Alone:* no: the nags are random. *Need:* Shared, host
  decides (Olga's entry under "NPCs that aren't enemies").
- **The street alarm.** `relay_start_alarm` (Olga's scene cue 1, or walking
  on) sounds the city alert (`sound_city_alert_timer`), lights
  `combinescreen_alarm`, turns on two Combine fences (the block that keeps
  the player off the street), drops a dropship past the basement window
  (`ss_basement_street_dropship`, `basement_street_dropship`), sends the
  street's citizens off (`ss_bench_citizens`, `ss_car_talk_0*`,
  `ss_cit_pickup_carry_james`, `ss_brad_intro_balcony`,
  `ss_peek_intro_balcony`, `ss_bike_walkoff`, `lcs_bakery_guy_lookat_scanner`,
  `metrocop_walker`/`ss_metrocop_walker`, `bike_bike_walkoff`) and brings
  the metrocops (`template_metrocops`: `lcs_metrocop_entrance`,
  `lcs_running_cop_vo`, `ss_metrocop_patrol_*`,
  `ss_linger_metrocop`, `metrocop_patrol_*`, `metrocop_linger`, the laundry
  scanners `ss_laundry_scanner_0*` and `laundry_scanner_0*`); while they
  stand, `metrocop_vcd_timer` (every 5 to 10 s) picks one of
  `lcs_idle_cop_0*` at random; `cop_laundry_stop_0*` and
  `ss_cop_laundry_stop_0*` are the laundry cops' stop.
  The street before it: `relay_start_street_scene` (a trigger) starts
  `lcs_citizen_timing` (`ss_walk_05`, `ss_walk_06`, `ss_leaving_bakery`,
  `ss_male_bike`, `male_bike`), `relay_start_cyclists` (a look) the
  cyclists, and `lcs_bakery_loiterers` plays from spawn.
  `trigger_disable_citizen_spawners` (the player walking on) removes the
  street's people. *Starts:* a scene cue or the player's place. *Alone:*
  no (the idle chooser is random; the compare saw the metrocops' batons
  loose in the client's game). *Need:* Shared, host decides.
- **Olga's alley and the van kidnap.** `trigger_alley_olga` starts
  `lcs_olga_alley_main` and `lcs_olga_alley_events` (`olga_alley`), whose
  cues start `lcs_metrocop_alley_01` and `ss_metrocop_alley_01`
  (`metrocop_alley_01`), `ss_citizen_cautious`, `ss_alley_scanner_03`
  (`alley_scanner_03`) and `ss_combine_transport` (`combine_transport`,
  also from `relay_cancel_olga_alley`); `relay_alley_intro` (a look) turns
  on `timer_alley_scanners` (every 30 to 45 s); the alley's intro
  template plays `ss_female_bike_hill` (`female_bike_hill`) and
  `ss_alley_scanner_00` (`alley_scanner_00`); `4754_lookat_relay` (a look)
  plays the back-alley kidnap (`4754_ss_alley_van`,
  `4754_ss_alley_combine_*`, `4754_transport_alley_*`,
  `4754_lcs_back_alley_van_kidnap_cop_chatter*`); a citizen
  and a cop talk (`template_alley_cit_cop_interaction`:
  `lcs_cit_cop_interaction_01_cop`, `ss_cit_cop_interaction`,
  `cit_cop_interaction_cop`, cut short by `trigger_look_metrocop_alley`).
  *Starts:* the player's place and looks. *Alone:* no (a random timer;
  looks are each game's own player's). *Need:* Shared, host decides.
- **The courtyard, the garden and the TV apartment.**
  `trigger_spawn_garden_cits` fires `relay_spawn_garden_cits`, which turns
  on `timer_spawn_pedestrian_courtyard` (every 6 to 24 s, a random walker);
  `spawner_dropship` flies `courtyard_dropship` (`ss_courtyard_dropship`)
  over and flushes the chimney pigeons; `ss_courtyard_scanner`
  (`courtyard_scanner`, by a look) and `courtyard_scanner_bg` (from spawn);
  `ss_metrocop_back_alley_01` (`metrocop_back_alley_01`); the TV
  citizens (`relay_tv_citizens` from a look or the player's place:
  `ss_tv_citizens`, `lcs_tv_citizens`, `lcs_courtyard_apartment_lookats`,
  `fridge`, and the curtain `rigged_slat_curtain_blinds`); the patio man
  (`ss_patio_guy`, then `patio_guy_relay` from a look or trigger:
  `ss_patio_guy_pt_2`, `lcs_stair_crosser_player_lookat`); the woman who
  turns round (`ss_turn_around_woman`); the snark in its jar (`snark`,
  its entry under "NPCs that aren't enemies"); the cat
  (`cat_startle`, `anim_helper_cat_chair`, a trigger startles it off the
  chair). *Starts:* the player's place and looks, a random timer.
  *Alone:* no. *Need:* Shared, host decides.
- **Pigeons and the laundry.** Pigeon groups fly off when the player comes
  near or looks (`51_pigeon_bread_table_*`, `pigeon_rooftop_chimney_*`
  with `logic_relay_pigeon_rooftop_chimney`, `4781_pigeon_*`,
  `273_3620_*`, and `273_3620_trigger_pigeon_beer_garden_a` when a door
  opens). The laundry's washing machines turn their drums
  (`273_3640_drum_rotate`, `273_3641_*`, `273_3642_*`, `273_3825_*`) when
  the player presses a button (a hand pose: `*_isPowered`). *Starts:* the
  player's place and looks (pigeons), a player's hand (drums). *Alone:* no:
  the compare sees pigeon loops out of phase. *Need:* the pigeons Shared,
  host decides (their entry under "NPCs that aren't enemies"); the drums
  Shared, a player causes it.
- **The parked car.** `1658_car_*`, `1658_*_car_sedan_01_tire`
  (headlights, grille, bonnet, tires) dent, crack and deflate when shot (`OnTakeDamage` into cases and
  counters). *Starts:* a player's shots. *Need:* Shared, a player causes it.
- **How it ends: Eli's capture in the hallway.** The player rides the last
  elevator (`979_328_elev_base_ent`, a `func_tracktrain` that never moves:
  the car's body) and presses its button (`979_518_button_center_pusher`,
  `relay_button_press`, counted by `counter_button_press` into
  `case_button_press`). The first press fires `relay_start_hallway_scene`:
  the doors (`door`, `door2`) open on the hallway, `spawner_hallway` makes
  `eli`, `combine_captain`, `soldier_heavy`, `hallway_grunt_01`,
  `hallway_grunt_02` and `hallway_scanner`, `ss_hallway` poses them
  (`ss_dead_pose`: a dead citizen; `eli_hallway_door`: the door they
  bring Eli through), `vcd_eli_hallway` plays, `relay_scanner_logic`
  scans the player (the scanner faces `!player`), and the hands-up
  listener runs: `logic_hands_up` and `logic_hands_up_2` pick
  one of `vcd_hands_up_*` (`vcd_hands_up_true`, `vcd_hands_up_false`, `vcd_hands_up_true_2`, `vcd_hands_up_false_2`) by whether the player's hands
  are up. Touching the scanner (`trigger_hands`) or 20 s fires
  `relay_scanner_exit` (`vcd_hands_up_scan`); Eli's scene shows Alyx's
  hologram (`alyx_holo_a`). Stepping out of the elevator
  (`trigger_melee`) gets the player shoved back: a fade and
  `teleport_player_elevator`, with one of `vcd_push_back*` (three)
  picked at random. Pressing again fires `relay_elevator_door`
  (`vcd_button_a`: the doors slam) and then `relay_shoot_button`
  (`vcd_button_b`: a soldier shoots the button); `timer_button` re-arms
  the button. `ss_hallway`'s script event 2 fires `relay_stun_player`:
  `ShockForTime` on `!player`, a fade, and 1.5 s later
  `command_change_level` (a `point_clientcommand`) runs `map
  a1_intro_world_2`. *Starts:* a player's press; then the player's hands,
  place and the scene's own cues. *Alone:* no: the push-back chooser is
  random, and the hands-up test reads the game's own player. *Need:*
  Shared, host decides (the scene and the level change); the stun and the
  push-back's teleport are aimed at "the player" (the `point_teleport` and
  `logic_handsup_listener` Questions). **Question:** the button starts
  the capture with whoever is in the elevator: should it wait until
  every player is in the car?

**`a1_intro_world_2`: how it starts.** The map is loaded by
`a1_intro_world`'s `map` command, which the game turns into a level change
with a made-up landmark (HM-90); 1 s after spawn the map's own
`van_ride_start_relay` runs, so the player starts in the moving van. The
fail states: three `street_hurt_trigger`s (always on, along the street by
the drop down) and the van crash, which sets the player's health to 48;
the gate's padlock needs the pistol, and `gate_ammo_trigger` (a
`trigger_player_out_of_ammo`) gives more ammo to a player who runs out
there, so the way can't be lost. It ends in the train car (below).

- **The van ride and the crash.** `van_ride_start_relay` fades in, puts the
  player in the van (`van_start_teleport`), saves, parents
  `@skybox_reference` to `van_animation_prop` (the city moves past),
  starts `van_rear_tracktrain`, `van_intro_scene` and the effects, and
  places `ss_van_crash` (`van_driver`, `van_soldier`, `van_steering_wheel`).
  Looking at the divider (`van_start_trigger`, a `trigger_look`) or the
  scene's cue 1 fires `van_start_relay`: `van_divider` opens,
  `ss_van_crash` and `van_scanner_scene` (`van_scanner`) play, and
  `van_street_parent_relay` parents the street to the van; 9 s later
  `scanner_crash_relay` arms `van_grenade` on `scanner_grenade` (the van's
  grenade handles, HM-108). Its explosion fires `van_crash_relay`: health
  48, a fade, the van cleared, the skybox back
  (`original_skybox_teleport`), and `van_rescue_relay`, which wakes the
  player by the crashed van (`teleport_van`), makes Russell's drone
  (`spawner_scanner`), saves and plays the crash effects (`relay_crash`).
  `debug_skip_ride_relay` is a makers' skip. *Starts:* the map's load,
  then a look or a scene cue, then a timer. *Alone:* no: the compare sees
  the van scene apart (462 lines a run: `van_street_prop`,
  `van_animation_prop`, the driver and soldier) and `@skybox_reference`
  2,855 units apart, parented to the van in one game only. *Need:* Shared,
  host decides; the two teleports and the health need a decision (the
  `point_teleport` Question; health, "The player's own systems").
  **Question:** the van has one seat for Alyx: where do the other players
  ride, and do they wake by the crashed van with her?
- **The crashed van, the headset and the drone.** The drone
  (`scanner_russell`) brings the headset (`russell_headset`, a
  `prop_russell_headset`); putting it on fires `relay_put_on_headphones`:
  `vcd_headphones_put_on` (its cues open `mover_sparks` and, at cue 5,
  `relay_van_open`: `van_crashed` opens, `timer_get_moving` starts, the
  tunnel gate's weld beam `tunnel_gate_weld_relay`), the crowd
  (`ss_van_crash_lookieloo`). Until then `timer_headset_nag` (every 8 to
  10 s) and `timer_headset_nag_end` play `vcd_put_on_headphones*`; after it, `timer_get_moving` (every 10 to 15 s) plays
  `vcd_leave_van_nag_*` until the player leaves
  (`trigger_leave_van`: `vcd_scanner_dialog`; that scene's end and
  `trigger_pre_drop_down` start `vcd_scanner_dialog_2`). Two soldiers check the wreck when the player
  looks at it (`trigger_look_van_crash`: `ss_crash_combine_0*`,
  `combine_crash_0*`). `relay_debug_put_on_headphones`,
  `debug_relay_put_on_headphones` are makers' skips. *Starts:* the
  player's hands (the headset), timers, the player's place and look.
  *Alone:* no (random nag timers). *Need:* Shared, host decides; the
  headset Shared, a player causes it (its Question under "Things a player
  touches").
- **The tunnel gate.** `tunnel_gate_trigger` (the player at the gate)
  fires `tunnel_gate_relay`: the lock and its beam go, both gates unlock,
  the drone opens the way. *Starts:* the player's place. *Need:* Shared,
  host decides.
- **The street, the flybys and the drop down.** `trigger_overwatch` makes
  three soldiers walk the street (`spawner_combine`:
  `ss_street_combine_*`, `combine_1`, `combine_2`, `combine_3`);
  `trigger_heli_flyby1` and `_2` start the skybox helicopter and dropship
  flybys (`3969_heli_flyby`, `3970_heli_flyby`, `3975_dropship_flyby`);
  after the drop down (`trigger_post_drop_down`) soldiers idle at the van
  (`ss_crash_idles`, `ss_crash_van_entrance`, `combine_grunt_crash_0*`); `trigger_combine_patrol` sends `combine_patrol`
  (`ss_combine_patrol`) and the van `combine_van02` past. Pigeons start
  when the player comes near (`13948_pigeon_gunshot_relay_early_startle`)
  or at Russell's pistol gag (below): `13948_pigeon_gunshot_*`;
  `13948_pigeon_lookat_c_2.*` loop from spawn. The street's cars
  (`621_*car_*`, `621_*_tire`, `4962_*`, `car_headlight_*`,
  `car_front_grille`, `car_bonnet`) react to shots as the parked car in
  `a1_intro_world` does; the light switches `621_6492_*`, `621_6822_*`
  as the refuge's. *Starts:* the player's place, shots, hands.
  *Alone:* no: the compare sees the client's flybys never leave their
  `pre_idle` (`3969_heli_flyby` 1,115 units apart; HM-184). *Need:*
  Shared, host decides; the cars and switches Shared, a player causes it.
- **The shed, the carousel and the ladder.** Leaving the shed
  (`trigger_exit_shed`) fires `relay_hit_carousel` 3.2 s later, and
  `thruster` (a `phys_thruster`) spins the playground carousel (a
  `prop_physics` on `hinge_carousel`). It stops while the player stands
  on it (`trigger_carousel`) and breaks off its hinge
  (`relay_break_carousel`) if the player is on it while it turns
  (`carousel_branch_listener` over `player_branch` and `carousel_branch`).
  `balcony_ladder_counter` counts three things (the drone's
  `vcd_scanner_dialog_2` done, `trigger_pre_ladder`, `trigger_exit_shed`)
  and fires `balcony_ladder_relay`: the drone zaps `balcony_ladder` down
  and leaves, and `strider_template` makes the strider. *Starts:* the
  player's place, a scene's end. *Alone:* no: HM-107 found the carousel
  turning differently in each game (physics), and the gate's second run
  saw `balcony_ladder`'s sequence differ (13 lines, HM-184's kind).
  *Need:* Shared, host decides (the carousel: by P-1's physics rules).
  **Question:** the carousel stops under any player's feet and breaks off
  when one rides it while it turns: count every player's feet, as the map
  counts the one player's?
- **The strider on the bridge.** `trigger_strider_evac` starts
  `ss_strider_evac`: `strider_evac` walks over, the railing breaks
  (`prop_railing_break`), the drone is destroyed (`scanner_russell_ending`,
  its explosion), and 5 s later `vcd_strider_walk_over` plays;
  `combine_strider_enter_sound` is its sound scene; the clips across the
  bridge turn off at 3 s and 12 s. The strider scene's screens are HM-190.
  *Starts:* the first player's step. *Alone:* yes in its cues once
  started; the compare didn't record a difference in m1's runs. *Need:*
  Shared, host decides (the "scene the first player starts" Question
  above).
- **Russell's window and lab.** The player opens `russell_entry_window` (a
  `prop_animinteractable`), climbs in, and `russell_window_trigger` shuts
  and locks it; shooting at Russell's window plays `russell_shot_at`
  (`russell_window_bullet_trigger`). The locker button
  (`621_6487_button_center_pusher`) fires `locker_open_relay`:
  `locker_movelinear` and `snd_blocksound_lockers_movelinear` open, the
  cameras come (`spawner_camera`: `camera_lab`, `camera_security`,
  `camera_gloves`, turned to `!player` by triggers), the lab
  monitor shows the player's own view, and `vcd_russell_introduction`
  plays; `621_3591_locker_door_angle_relay` sets a locker door at load.
  The map hologram (`map_hologram`, `map_hologram_ui`,
  `map_hologram_ui_screen`, `holo_eli`, `holo_alyx`) waits for the player
  to touch the figure (`trigger_map_figure`: `vcd_russell_plan`), with
  `timer_figure_nag` picking `vcd_russell_map_nag_*` at random
  meanwhile; `vcd_russell_plan`'s cue 5 opens `mover_door_entry` to the
  glove room (and `russell_gg_sparks_timer`, every 1 to 4 s, sparks).
  `russell` is his actor (his entry under "NPCs that aren't enemies").
  *Starts:* a player's hands, presses and shots, scene cues. *Alone:* no
  (random nags and sparks). *Need:* Shared, host decides; the window,
  button and figure Shared, a player causes it; the monitor's view needs
  a decision (the `func_monitor` Question).
- **The gravity gloves.** `trigger_glove_prep` fires `relay_prep_gloves`
  (the dispensers `glove_dispenser_*` open, hand poses on),
  looking at them (`trigger_look_dispenser`) `relay_reveal_gloves`; both
  hands posed in the machine (`math_count_hands_in_machine` reaches 2, or
  1 in single-controller mode) fire `relay_give_gravity_gloves`: the
  gloves equipped, a haptic pulse, the exit door opens.
  `gloves_equip_nag_timer` plays `jozef_glove_nag_*` meanwhile;
  `debug_relay_gravity_gloves_equip` is a makers' skip. *Starts:* a
  player's hands. *Need:* Per player (the gloves); the machine and door
  Shared, host decides (the `info_hlvr_equip_player` Question).
- **The training, the pistol and the ammo.** Finishing the gravity-glove
  training (`gg_training`, `OnComplete`) fires `pistol_give_relay`: the
  pistol and clip crate templates, `russell_training_done` (its cue 3:
  `pistol_gag_relay`, `relay_weapon_pistol_fakefire`, the pigeons'
  gunshot; cue 4 opens `russell_window`). Until the pistol is picked up,
  `pistol_timer` plays `russell_pistol_nag_*`
  (`pistol_nag_*_relay`). The ammo lesson: `ammo_template_relay`
  (`russell_ammo_intro`; `ammo_timer` nags with `russell_ammo_nag_*`; `russell_ammo_nag`, a copy of the intro scene, is only ever
  cancelled), `lesson_retrieve_ammo_relay`
  (`alyx_ammo_done`), `pistol_clip_relay` (a look at Russell),
  `ammo_drop_relay` (a dropped clip), and the clip inserted
  (`ammo_insert_listener`, a game event) fires
  `russell_ammo_complete_relay` (`russell_ammo_complete`). *Starts:* a
  player's hands and a game event. *Need:* Shared, host decides (the
  scenes); whose action counts is the `logic_gameevent_listener`
  Question.
- **The padlock gate.** Shooting `621_5007_padlock` (`OnTakeDamage`) fires
  `621_5007_relay_break_lock`: the padlock and hasp break, the door opens
  away from the player (`621_5007_relay_open_door`), and
  `gate_opened_relay` plays `russell_gate` and equips the backpack.
  Running out of ammo here (`gate_ammo_trigger`) fires
  `russell_ammo_relay` (`alyx_out_of_ammo_3_relay`; the lines
  `alyx_out_of_ammo_*`, and `russell_out_of_ammo_*`: 1 to 3 in turn
  through `russell_out_of_ammo_3_relay`, 4 to 6 picked at random). *Starts:* a player's shot; running out of ammo.
  *Alone:* no (a random chooser). *Need:* Shared, a player causes it
  (the shot); the ammo is the `trigger_player_out_of_ammo` Question.
- **How it ends: the train car.** Stepping into the car
  (`traincar_door_trigger`, a `trigger_once`) fires `traincar_door_relay`:
  the doors close (`3291_traincar_door_close_relay`,
  `10921_219_traincar_door_close_relay`, `3291_traincar_door_prop`,
  `10921_219_traincar_door_prop`; `3291_traincar_door_open_relay` and
  `10921_219_traincar_door_open_relay` open them), and 1.9 s later
  `traincar_teleport_relay` turns on `traincar_teleport` and moves the
  skybox (`skybox_teleport`). When the gate scene is done too
  (`russell_exit_counter` reaches 2), `russell_exit` plays: at 4.5 s
  `traincar_start_moving_relay` opens `@traincar_movelinear` (the car
  rolls, the skybox parented to it), at 12 s `transition_relay` fades and
  3 s later `@transition_trigger` changes level to
  `a2_quarantine_entrance` (landmark `@landmark_traincar`). The ride's
  jolts: `traincar_timer` and `traincar_move_timer` (every 0.7 to 2 s)
  knock the crates, `timer_rumblers` (every 3 to 6 s) and
  `train_haptic_timer` rumble; `traincar_stop_relay` (nothing in this map
  fires it) stops them. *Starts:* the first player's step into the car
  and the gate scene's end. *Alone:* no (random timers; the compare sees
  `@skybox_reference` and the arriving train apart at the level change,
  RQ-28). *Need:* Shared, host decides; who rides needs a decision (the
  `trigger_teleport` Question).

## Chapter 2: The Quarantine Zone

P-1's chapter; `chapter2.route` runs it. For the record: 9 barnacles in
`a2_quarantine_entrance`; 13 zombies, 3 headcrabs (and a headcrab
template) and 9 barnacles in `a2_pistol`; 1 zombie and 1 headcrab in
`a2_hideout`. Puzzles: the locker hack (sphere trace), the console (instant
plug), the wire puzzle (7 paths), the crafting station (point search), two
crank wheels, the winch panel (16 buttons). One Combine fence in
`a2_hideout` (the boiling water's `burn_fx`, never turned; shared since
HM-92). Its level changes all have the landmark inside the
trigger. The route walked past every enemy until HM-87 added fights: the
host's player kills `5928_npc_zombie_spawning_a` (the further train cars),
`zombie_act_busy_door_pushthrough` (the headcrab room) and `room_headcrab`
(a template the trigger past the headcrab door spawns) with
`hlamp_wdamage NAME 500 player`. The crafting station's hack is per player,
so the route has no step for it. Since HM-102 the client's player fights
too: `shoot client 4522_npc_zombie_spawning_a head` (the bench zombie by the
first train cars) finds the enemy's shared id by name and shoots it with
`hlamp_wshoot` until it is dead in both games.

### What co-op needs here (HM-280)

Chapter 2's one-off scripted events, map by map, in the order a player
meets them, in the same shape as chapter 1's (*Starts*, *Alone*, *Need*;
the Need values of [coop-requirements.md](coop-requirements.md), "What each
Need means"). Every one-off scripted entity that `tools/inventory.py
--chapters 2-2` names for these maps (its `SCRIPTED` lines, 203 names) is
listed under its event, by name or by a pattern (`28677_hint_*_delay`).
Found with `tools/entlump.py` (the wiring), `tools/randomlogic.py` (what is
random), `tools/campaign.py` (starts, level changes, saves) and the
whole-world compare's runs (P-7.md, "m1: what the compare found"). Each
class is covered in general by its entry in coop-requirements.md; the
short list there ("Chapter 2") points back here. "Nothing fires it" means
no output in the map's wiring, templates included, names it: the makers'
leftovers. Design questions are marked **Question:**.

**The same in every map here.** The climbing hints (`trigger_multiple`s
that start a `*_hint_*_delay` relay, which shows a
`point_instructor_event` 4 s later unless the player leaves): Per player
(the `point_instructor_event` Question). The out-of-ammo spots
(`trigger_player_out_of_ammo` and a `logic_case` that picks where a clip
appears, `PickRandomShuffle`): the `trigger_player_out_of_ammo` Question.
Russell's lines (`speech_radio`, a `point_player_speak`, on looks and
places): the voice-line rules ("Sound and voice lines Alyx hears").

**`a2_quarantine_entrance`: how it starts.** The level change from
`a1_intro_world_2` keeps the player where they stood in that map's train
car, relative to `@landmark_traincar`: here that is a copy of the car in a
room of its own (around 3232 2453 500), not the car the player walks out
of. (`info_player_start` at 3246 2417 453 is where a map loaded directly
puts the player; the second one at -2280 2195 12 is the makers' own.) A
new game here (not a level change) sets the player's health to 48
(`logic_auto` `OnNewGame`). Fail states: the nine barnacles (they kill
whoever they lift); nothing else hurts. Blocks: the Combine shield over the
quarantine door until the console is done (`block_quarantine_tunnel`, a
`func_brush`), the battery put back where it started when it falls out of
reach, and `traincar_border_trigger` while the train rides. It ends at
`to_tunnels`.

- **The opening train ride and arrival** (RQ-28). At the map's spawn,
  `@traincar_movelinear` (speed 400) carries the city outside the car past
  it (its children `train_arrival_props`: walls, lamps, signs, trees and
  buildings) and `@skybox_reference` is parented to it; `traincar_move_relay`
  starts the ride's jolts and rumble (`traincar_timer`, and
  `traincar_move_timer` every 0.7 to 2 s, knock the crates with small
  explosions; `timer_rumblers` and `train_haptic_timer` shake and buzz the
  controllers); `19621_219_traincar_door_prop` starts shut. The player in
  the car (`trigger_arrival`, a `trigger_once`) starts, 5 s later,
  `traincar_tunnel_relay` (the mover goes back, the props show,
  `19632_relay_arrive_at_platform` clears the tunnel vignette) and, 5.5 s
  later, `vcd_arrival` (Russell over the radio). Its cue 1 fires
  `traincar_stop_relay` (the jolts stop, two crates break loose, the stop
  shake); cue 2 fires `relay_train_arrival`: a save, the music, the skybox
  unparented and put back (`skybox_teleport`), the door smoke, both cars'
  doors open (`traincar_door_open_relay`, two of that name: the real car's
  `traincar_door_prop` and, through `19621_219_traincar_door_open_relay`,
  the copy's), and `traincar_teleport` (a `trigger_teleport`) turns on and
  moves whoever is in the copy to the real car (`traincar_destination_target`,
  -865 2453 450). Until then `traincar_border_trigger` puts a player who
  steps out of the copy back in it (`traincar_border_teleport`, a
  `point_teleport` aimed at `!player`). Not part of it: `19632_mover_tunnel_lights`
  `19632_timer_moving_lights` and `19632_train_tunnel_relay` (the timer
  starts off and nothing turns it on, so its counter never fires the
  relay; nothing sends the mover its `FireUser1`), and `traincar_door_close_relay`
  and `19621_219_traincar_door_close_relay` (nothing fires them).
  *Starts:* the map's load and the player in the car, then fixed delays
  and the scene's cues. *Alone:* no: the whole-world compare sees the
  host's train world about 1,490 units ahead for the first 1.9 s
  (`@traincar_movelinear` and all 23 `train_arrival_props`, RQ-28), and
  `@skybox_reference` 2,855 units apart with different parents just before
  the level change. *Need:* Shared, host decides (the mover, the scene and
  the doors); who is moved to the real car needs a decision (the
  `trigger_teleport` Question), and so does the copy's border teleport
  (the `point_teleport` Question). **Question:** a client's player who
  loads in after the host's scene has opened the doors: where does it
  start, in the copy (now no longer moved on) or in the real car?
- **The first corpses, the drum and the stairs.** Looks at the first dead
  zombie (`trigger_first_zombie`) and the portaloo (`trigger_look_toilet`)
  play lines. The oil drum on the stairs (`stairs_drum`) is woken and let
  move by `relay_stairs_drum` when it is hit or when the stairs' padlock
  breaks; walking past (`relay_fake_barrel_sound`) plays its fall's sound
  only. *Starts:* the player's look, place, shot. *Need:* lines as above;
  the drum Shared, a player causes it (`prop_physics`).
- **The two padlocks.** Shooting `18986_padlock` (up the stairs) fires
  `18986_relay_break_lock`: the padlock and hasp break, the door opens
  away from the player (`18986_relay_open_door`), the drum falls, and
  if the player has picked up no ammo yet (`listener_ammo_pickup`, a game
  event, into `logic_player_picked_up_ammo`) Russell says to find some.
  Shooting `18981_padlock` (the barnacle room) does the same through
  `18981_relay_break_lock` and `18981_relay_open_door`, and makes two
  barnacles drop their tongues (`barnacle_intro_items` at once, `barnacle_2`
  1 s later) with Russell's warning. *Starts:* a player's shot. *Alone:*
  yes once shot (fixed delays). *Need:* Shared, a player causes it; whose
  ammo counts is the `logic_gameevent_listener` Question.
- **The rats.** Rats on fixed animations that run off when a player comes
  near, looks or shoots near them: `19551_rat_garbage_bag` and
  `19551_rigged_garbage_bag` (a look, then behind glass; breaking the
  glass sends it off), `19551_rat_staircase`,
  `19551_rat_quaratine_barnacle_room_floor`, `19551_rat_quaratine_zombie_leg`,
  `19551_rat_rafters_1` to `19551_rat_rafters_4` (looks; the fourth can be
  shot dead, `19551_relay_rat_4_die`). *Starts:* the player's place, look
  and shots (`trigger_look`, `trigger_detect_bullet_fire`). *Alone:* no:
  each waits for its own game's player. *Need:* Shared, host decides
  ("Cats and rats"; Question 6 of "NPCs that aren't enemies").
- **The multitool and the wire puzzle.** Walking up to the conduit
  (`toner_trigger`) fires `multitool_relay`: the multitool is equipped
  (`multitool_equip`, an `info_hlvr_equip_player`) and its lesson shown
  (it also sends `russell_hack_intro` and `russell_exit` inputs, names this
  map doesn't have), the port shows (`toner_port`), and `timer_wire_sparks`
  (every 2.5 to 4.5 s) fires `relay_wire_sparks`, a chain of seven spark
  effects at 0.1 s steps. Each powered path does its part: path 1 starts
  `timer_use_junction` (the junction hint), path 2 stops the sparks, path
  3 lights the cage light, path 5 opens `powered_combine_door`, marks the
  port done and enables the look at the health station, path 7 starts
  `timer_outlet` (every 2 to 4 s, sparks at the outlet). *Starts:* the
  player's place, then a player's hands on the multitool (the junctions).
  *Alone:* no: two random timers. *Need:* Shared, a player causes it (the
  puzzle, `info_hlvr_toner_*`); the equip Per player; the sparks Shared,
  host decides, or each game alone if a spark's timing doesn't matter
  (it changes nothing else). Also here: the two-handed barrels' hint
  (`math_ggpickup_count_moved_props`, filter `filter_ggpickup_barrel`) and
  the health station's lesson (`item_healthcharger`, its own entry).
- **The locker hack.** Hacking `27788_locker_hack_plug` (an
  `info_hlvr_holo_hacking_plug`) opens `27788_combine_locker`, lights it
  and makes its ammo (`template_ammo_locker`); a save that has it open
  starts it open (`27788_start_open_branch`). *Starts:* a player's hack.
  *Need:* Shared, a player causes it (the hack's own Question: should the
  other player see it played?).
- **The console and the quarantine door.** Walking up to the console
  (two `trigger_once`s) fires `relay_activate_console` (the lower
  `console_doors_lower` open, the console made: `17670_relay_console_spawn`
  `ForceSpawn`s `17670_combine_console`, as at the map's spawn) and
  `relay_activate_console_upper` (`console_doors_upper` open, then
  `console_screen_1` to `console_screen_4` open one by one 3.2 to 3.8 s
  later). The battery (`template_battery_for_puzzle`, made at spawn by
  `relay_spawn_battery`) is put back where it started whenever it falls into
  one of five `trigger_multiple`s around the room (filter
  `filter_battery_for_puzzle`: `KillHierarchy`, then made again). Placing
  it and finishing the console (`item_combine_console`, `OnCompleted`):
  the console's fingers animate (`17670_combine_console_fingers_left`,
  `17670_combine_console_fingers_right`), a save, `block_quarantine_tunnel` removed,
  `relay_deactivate_console_upper` closes the screens, and 1 s later
  `relay_shut_off_shield` opens `quarantine_door_seal` and `building_door`,
  starts the tunnel's particles and the Xen tentacle, and makes the
  floating plants (`19551_point_template_plug_floaters`).
  `relay_turn_on_shield` (shield on) is never fired. *Starts:* the
  player's place, then a player's battery and hands. *Alone:* yes once
  started (fixed delays), but the m1 compare's runs saw the console's doors
  and screens differ, and one run's client game lost
  `relay_deactivate_console_upper` (RQ-23). *Need:* Shared, a player
  causes it (`item_combine_console`; Question 10 of "Things a player
  touches"); the doors and screens Shared, host decides; the battery's
  reset Shared, host decides (whose battery is put back is the console's
  question too).
- **How it ends.** Past the opened door, the tunnel's look and music
  triggers, and `to_tunnels` (a `trigger_changelevel` the player walks
  into; its landmark `@tunnels_intro_landmark` stands inside it) loads
  `a2_pistol`. Nothing must be true first except the open door (the
  `func_brush` gone). `@transition_trigger` and an unnamed
  `trigger_changelevel` are the train's copy of `a1_intro_world_2`'s end,
  disabled with nothing enabling them. *Starts:* a player walking in (in co-op today, the host's player;
  a client's player waits). *Need:* Shared, host decides (the
  `trigger_changelevel` entry).

**`a2_pistol`: how it starts.** The level change puts the player beside
`@tunnels_intro_landmark` (`info_player_start` at 935 436 337 for a map
loaded directly); at spawn `@intro_door` is shut and locked behind the
player and 2 s later Alyx says she is locked in. The way back
(`to_tunnels`, `to_entrance`) is disabled. Fail states: zombies, headcrabs
and barnacles (the kind entries); the blocks are the teleport clips in
front of rising zombies (below), the boarded passage the zombies break,
and the rebar through the train doors. It ends at `to_hideout`, behind
the crank wheel's roller door.

- **The first health vial and the wrist pockets.** `template_first_health_vial`
  (at spawn); picking it up, or walking on past the door (a
  `trigger_once`), fires `wrist_pocket_relay` (`wrist_pocket_equip`). *Starts:* a player's pickup or
  place. *Need:* Per player (the equip; the `info_hlvr_equip_player` Question).
- **The zombie behind the fence.** `npc_zombie_spawning_a` stands at the
  locked gate on `zombie_spawn_sequence` (pounding; its script event hits
  the sign against the fence, `relay_sign_hit_fence`). Hearing it
  (`trigger_hear_zombie`) and seeing it (`trigger_look_zombie`, or the
  failsafe) play lines. Shooting the gate's padlock (`6372_padlock`:
  `6372_relay_break_lock`, `6372_relay_open_door`) fires
  `relay_first_shoot_lock`: the zombie's relationship reverts, the enemy
  finder is told about `!player`, and `logic_relay_spawning_zombie` lets
  it out (`logic_relay_kick_back_from_door`); damaged while the gate is
  still shut, it plays `zombie_spawn_sequence_damaged` instead. A barnacle
  eating it is heard through a game event (`listener_barnacle_killed_zombie`).
  *Starts:* a player's place, look and shot. *Alone:* yes once shot
  (fixed), but whom it goes for is the enemy questions'. *Need:* Shared,
  host decides (the scripted zombie, `scripted_sequence`); the padlock
  Shared, a player causes it; "the player" the finder remembers is the
  map relationship Question (Question 5 of "Headcrabs, zombies and
  barnacles").
- **The boarded passage.** `template_zombies` (walking on) and
  `template_spawn_zombies_2` make zombies that hate the boards
  (`relationship_zombies_hate_boards`, aimed at `bullseye_boards`). A
  board hit (by a zombie or a player) creaks, and each of
  `2691_wooden_board` to `2695_wooden_board` (four boards: 2691, 2692,
  2693, 2695) either breaks or is knocked loose
  (`2691_relay_break_or_fall` and the others, `PickRandom`), then
  `2691_relay_removed_board`, `2692_relay_removed_board`,
  `2693_relay_removed_board`, `2695_relay_removed_board` free it; three
  gone (`counter_break_boards`) unblock the way. A player who gets over
  the boards first (`trigger_if_player_navs_over_boards`) removes two
  zombies further on (`4517_npc_zombie_leaning_on_wall`,
  `4539_npc_zombie_spawning_a`). *Starts:* the player's place, then
  zombies and shots. *Alone:* no: each board's break or fall is random.
  *Need:* Shared, host decides (the boards as `prop_physics` and
  constraints by P-1's rules).
- **The office and the crafting station.** Walking in (a `trigger_once`)
  or coming near `7939_crafting_station` (`OnPlayerNear`) fires
  `relay_activate_prefab_zombie_examine_machine`: a zombie gets up there
  (`7942_logic_relay_spawning_zombie`, `7942_zombie_spawn_sequence`; also
  its own trigger and its damage). Upgrading saves on the way out
  (`upgrade_autosave_trigger`, `SaveDangerous`); the health station has no
  battery (a line). *Starts:* the player's place. *Need:* the zombie
  Shared, host decides; the station Per player (its own entry, Question
  12 of "Things a player touches").
- **The train cars and their zombies.** Walking along the platform
  starts each zombie's rise (`scripted_sequence`s on zombies that stand
  in place until then), each from a `trigger_once` at its place, its own
  damage, or a shot that kills a bullseye on the platform's explosive
  (`bullseye_explosion_platform_a`, `_b`): `4522_logic_relay_spawning_zombie`
  (the bench zombie; `4522_zombie_spawn_sequence`), `5432_logic_relay_spawning_zombie`
  to `5436` (`5432_zombie_spawn_sequence` to `5436_zombie_spawn_sequence`;
  `5433_logic_relay_spawning_zombie` turns its zombie to look at
  `!player`), `7836_logic_relay_spawning_zombie` (`7836_zombie_spawn_sequence`),
  `5928_logic_relay_spawning_zombie` (`5928_zombie_spawn_sequence`, the
  further cars), the leaning zombie (`4517_ss_zombie_lean_on_pillar`) and
  `4539_zombie_spawn_sequence` (made 2 s after a player walks into
  `trigger_resource_analyzer`; its script event breaks a window). While a
  zombie rises, `5432_teleport_clip_in_front_of_zombies` (and 5434, 5435,
  7836) moves a player who teleports in front of it back with a fade
  (a `point_teleport` aimed at `!player`; RQ-31). The train-top barnacles
  are removed as the player reaches the cars (`relay_remove_barnacles`).
  The music follows the player's place (`snd_opvar_set_aabb`) and how
  near the zombies are (`logic_npc_counter_aabb`). Not part of it:
  `relay_on_slide_doors_open` and the `*_relay_remove_zombie_window`
  relays (nothing fires them), `@power_out_prefab` (a name this map
  doesn't have). *Starts:* the player's place, shots, damage. *Alone:*
  yes once each rise starts (fixed), but the compare's runs see the
  client's puppets 10 to 56 units off their host zombie, clips that stay
  with a hidden copy, and ragdolls in one game only (P-7.md, HM-270).
  *Need:* Shared, host decides (`scripted_sequence`, the zombie entry);
  the clips' teleport needs a decision (the `point_teleport` Question).
- **The train doors' rebar.** A rebar holds each pair of sliding doors
  shut (`9074_rebar`, `9075_rebar`): shooting it or pulling it out (a hand
  in `9074_filter_hands` lets it be picked up) breaks its constraint and
  unlocks the doors (`prop_animinteractable`); opening 9074's fully
  (`OnCompletionD`) fires `@relay_train_door_teleport_blocker` (the
  teleport blocker off, the nav unblocked). *Starts:* a player's shot or
  hands. *Need:* Shared, a player causes it (Question 4 of "Things a
  player touches" for two hands on one door).
- **The surprise zombie.** Walking on (a `trigger_once`) makes
  `template_surprise_zombie` and 0.25 s later `relay_surprise_zombie`
  pushes it through a door (`ss_surprise_zombie`, `zombie_doors` on its
  push-through animation); damaging it first does the same. *Starts:* the
  player's place. *Need:* Shared, host decides.
- **The first headcrabs.** A save and a sound on the way in. Looking at
  the vent (`look_trigger_for_hc_intro`), or walking past without looking
  (`no_look_trigger_for_hc_intro`, 1 s later and a different line),
  fires `relay_hc_intro_sequence`: the vent panel falls, a headcrab is
  made (`spawn_vent_ragdoll`) and plays `ss_vent_headcrab` 1.5 s later;
  its script event 2 opens the headcrab door (`relay_open_headcrab_door`).
  Four more boards (`5822_wooden_board` to `5825_wooden_board`, the same
  break-or-fall chooser, `5822_relay_removed_board` to
  `5825_relay_removed_board`). Further on, `relay_start_sequences` turns
  on `template_maker`: the pipe headcrab (`headcrab_pipe_spawn`, two
  sequences of that name, on `npc_headcrab_pipe_spawn_prop`), and the
  next trigger makes `room_headcrab` with its schedule `ss_room_headcrab`
  (an `aiscripted_schedule`). Killing it fires `@snd_headcrabs_killed_relay`
  (its sound stops). *Starts:* the player's look or place. *Alone:* yes
  once started (fixed delays), but the m1 gate's `--no-tracks` run lost
  `room_headcrab`'s corpse in the client's game (P-7.md). *Need:* Shared,
  host decides (`npc_template_maker`, `aiscripted_schedule`, the
  headcrab entries).
- **How it ends: the crank wheel and the roller door.** At spawn
  `4464_135_template_interactive_wheel` makes the wheel; turning it
  (`Position`) moves `4464_139_verticaldoor_movelinear` (the roller door,
  `4464_139_verticaldoor_prop`) to match, and fully open it stays open
  (`4464_139_relay_rollerdoor_disable`). `4464_139_relay_rollerdoor_close`
  is never fired. Beyond it `to_hideout` (its landmark inside it; the host's player walking in) loads
  `a2_hideout`. Must be true first: the door open far enough to pass.
  *Starts:* a player's hands. *Alone:* yes once turned, but RQ-22 saw the
  hideout's copy of this door end differently in the two games. *Need:*
  Shared, a player causes it (`prop_animinteractable`, Question 4 of
  "Things a player touches").

**`a2_hideout`: how it starts.** The level change puts the player by
`@tunnels_landmark`, at the roller door the crank wheel opened in
`a2_pistol` (`info_player_start` at 1152 1843 0; the other at -864 -280
-264 is for a map loaded directly near the hideout). At spawn
`4910_135_template_interactive_wheel` makes a second crank wheel. Fail
states: the zombie and the two headcrabs; the boiling pot burns a hand
put in it (`trigger_burn_player`, a `trigger_hurt` filtered to hands, with
`burn_fx`, a `func_combine_barrier` used as its look, never turned). From
the bell to the pit, saving is off (`@playerproxy` `SetPreventSaving`,
then `SetEnableSaving`). It ends by dropping into the pit:
`change_level_to_headcrabs_tunnel`.

- **The roof headcrab and the roller door.** The crank wheel
  (`4910_135_interactive_wheel`) moves `4910_139_verticaldoor_movelinear`
  as in `a2_pistol`; fully open, or walking under it (a `trigger_multiple`),
  fires `@relay_intro_hc_sequence`: boxes knocked over and 0.1 s later
  the headcrab on the roof (`2663_ss_headcrab_on_roof`). Killing it turns
  off `fake_roof_hc_trigger` (which would make a headcrab from
  `template_new_headcrab_DELETE`, a name the map doesn't have).
  `4910_139_relay_rollerdoor_close` is never fired. *Starts:* a player's
  hands, the player's place. *Alone:* yes once started; the compare saw
  the roof headcrab's puppet on its spawn `pre_idle` (P-7.md). *Need:*
  Shared, a player causes it (the wheel); the headcrab Shared, host
  decides.
- **The zombie at the glass.** A look at the window (`trigger_look`), or
  3 s after walking near, fires `logic_relay_start_glass_smash`:
  `ss_zombie_smash_glass` (its script event breaks
  `zombie_shatterglass_target`, a `func_shatterglass`) on a zombie with 12
  health. *Starts:* the player's look or place. *Need:* Shared, host
  decides; the glass Shared (`func_shatterglass`).
- **The barge view puzzle** (the first floating cardboard, RQ-29). Entering
  the room (`trigger_start_barge_viewpuzzle`) turns on the welds of the 29
  `sp_vort_eye_barge*` pieces and their particles and magic sounds
  (`@snd_start_magic_sounds`, `snd_magic_timer`): they fly to their
  targets and make a picture from one spot. Walking into the middle
  (`trigger_reset_barge_viewpuzzle`) drops them, walking out pulls them up
  again; the eye room (`trigger_start_eyepuzzle_effects`) drops them for
  good. *Starts:* the player's place (`OnStartTouchAll`, `OnEndTouchAll`:
  any player). *Alone:* no: the compare sees the host's pieces fly and the
  client's stay where the map put them, 142 to 421 units apart (RQ-29,
  `cardboard.route`). *Need:* Shared, host decides
  (`prop_welded_physics_to_target`). **Question:** the pieces fall while
  any player stands in the middle: count every player, as the map counts
  the one (`trigger_multiple`'s "touch all")?
- **The winch panel and the eye door.** Sixteen buttons
  (`8271_winch_buttons_*`, `func_physical_button`); each press lights a
  progress light; two presses are tested (`8271_button_counter`): the
  right two (c and o, `8271_solution_counter`) fire
  `8271_relay_puzzle_success` (green, a save, `relay_open_eye_door`: the
  eye door rises, `eye_door_move_linear` and `eye_door_model`, the
  teleport clip off; `timer_sound_overwatch`, once 7 to 15 s later, the
  overwatch voice); any other two fire `8271_relay_puzzle_fail` (red, then
  `8271_relay_reset_buttons` 3 s later pushes them all out).
  `relay_puzzle_button_pushed` (a winch button left from an older design)
  is never fired. *Starts:* a player's presses. *Alone:* yes (fixed),
  except whose two presses count. *Need:* Shared, a player causes it.
  **Question:** two players each press one button: does the panel count
  them as one try (it counts any two presses)?
- **The coup gate and the hall of cardboard.** Opening the coup gate
  (`coup_gate`, `prop_door_rotating_physics`) or walking into it
  (`trigger_coop_door`) fires `relay_release_cardboard`: the 51
  `sp_vort_eye_hall*` pieces weld in four waves 0.1 to 0.5 s apart, the
  cardboard push stops (`relay_stop_cardboard_moving`), the hall's look
  and dismantle triggers turn on. Before it, 8 s after a player reaches
  the gate, `relay_start_cardboard_moving` sets `timer_cardboard_explosion`
  (every 1 to 3 s) knocking the loose cardboard about. In the hall,
  standing in `trigger_eye_puzzle_dismantle` drops the pieces
  (`relay_trigger_eye_puzzle_dismantle_TurnOff`), leaving pulls them up
  (`relay_trigger_eye_puzzle_dismantle_TurnOn`). Looks at the murals play
  lines; the hall's magic sounds start with the welds
  (`@snd_start_magic_sounds_puzzle`). *Starts:* a player's hands or place,
  a random timer. *Alone:* no:
  the random timer, and the compare sees the hall pieces apart as the
  barge's. *Need:* Shared, host decides. Same Question as the barge's.
- **The vortigaunt's greeting.** Ringing the bell (`bell`, a
  `prop_animinteractable`) fires `relay_start_greeting`: `lcs_greeting`
  (its cues: `ss_greeting`, the door raised by `ss_door_raise`,
  `ss_part_a_full` on `vortigaunt`, `cage_prop`, `vort_table` and
  `pickup_headcrab`, and `lcs_part_a_full`), the player's own lines
  silenced, the lights, saving off, a caged headcrab's scream (random,
  `case_headcrabs_scream`). Stepping into the kitchen
  (`trigger_player_enter_kitchen`) shuts `door` behind the player
  (`ss_door_close`). The three caged headcrabs (`cage_crab_01` to
  `cage_crab_03`) react to a player near them and scream when one dies.
  `relay_setup_vort_2019` sets the actors' graph at spawn. *Starts:* a
  player's hand on the bell, the player's place. *Alone:* no (random
  screams). *Need:* Shared, host decides (the vortigaunt's entry, its
  silencing Question); the bell Shared, a player causes it.
- **The kitchen and the boiling pot.** Looking at the vortigaunt
  (`trigger_look_at_vortigaunt`, or its timeout) starts `lcs_kitchen` and
  `ss_kitchen_end`: he boils `pickup_headcrab` (health 0), the gland
  parented to his hand, the crabs scream (`lcs_headcrab_scream_01` to
  `03`), then `lcs_vort_kitchen_to_cardshow` and `ss_kitchen_to_cardshow`
  (the roller door up: `roller_door` on `ss_roller_door_raise`; glands to
  eat). Squeezing a gland near the mouth (`*_trigger_eat_gland`) plays one
  of `lcs_player_eat_gland_02` and
  `lcs_player_eat_gland_03` at random; a hand in the pot burns
  (`trigger_player_burn_react`: one of `lcs_player_hurt_01` to `03`). The
  kitchen's `rotator_02` and `rotator_04` (`func_rotating`) don't start on
  and nothing turns them. *Starts:* a player's look or a timeout, a
  player's hands. *Alone:* no: random lines. *Need:* Shared, host decides;
  the eating and burn lines Per player (the player's own lines).
- **The cardboard show.** Walking into the big room
  (`trigger_player_in_big_room`, enabled when the kitchen scene ends)
  closes the roller door (`ss_roller_door_close`) and 6 s later starts
  `lcs_cardboard_show` (`ss_cardshow`; the pod's magic,
  `@snd_start_magic_sounds_pod`, and its card stand-in, which `ss_vort_pod`
  removes when it ends; `lcs_kitchen` moved that sequence into place): cue 2 lowers the barrier
  (`ss_exit_barrier` on `exit_barrier`) and opens the gate
  (`relay_open_gate`, the script-turned `rotator_door`); at its end the
  exit nags start (`timer_exit_nags`, every 10 to 15 s, a random one of
  `lcs_exit_nag_01` to `05`) and a thrown object makes him flinch
  (`trigger_phys_flinch`: one of `lcs_vort_phys_reaction_01` to `04` at
  random). Before the room, entrance nags (`timer_entrance_nags`, every
  6 to 10 s: `lcs_entrance_nag_01` to `04`). `relay_close_gate` is never
  fired. *Starts:* the player's place, then fixed cues; random nags.
  *Alone:* no (random nags and reactions). *Need:* Shared, host decides.
  **Question:** the show starts when the first player walks into the big
  room and the roller door closes behind them: wait for every player
  (the chapter 1 Question 2 again, with a door that shuts the other out)?
- **The Northern Star and the drop.** Jumping down at the gate
  (`trigger_player_jumpdown`) removes `vortigaunt` and makes
  `template_vortigaunt_sustenance` (`vortigaunt_sustenance`,
  `headcrab_sustenance`) at the pit's edge; reaching the pit's floor
  (`trigger_headcrab_toss`) starts the star chant (`lcs_pre_star_idle_chant`)
  and 10 s later `ss_part05`: `lcs_northernstar_crab_toss` (the star
  thrown, the headcrab's health 0). After it, the roller door rises and
  closes again. `trigger_vort_achievement` (further down) cancels the
  scene, turns saving back on and gives the achievement.
  `relay_headcrab_ragdoll`, `relay_start_headcrab_toss` and
  `relay_prep_headcrab_toss` are never fired. *Starts:* the player's
  place. *Alone:* no: HM-191 (open in P-2) finds the sustenance pair dead
  in the host's game and still there in the client's (RQ-25). *Need:*
  Shared, host decides. **Question:** the vortigaunt is removed when the
  first player jumps down: a second player still up at the gate sees him
  vanish.
- **How it ends.** `change_level_to_headcrabs_tunnel` (its landmark
  `@tunnels_2_landmark` inside it), at the bottom of the pit, loads
  `a2_headcrabs_tunnel`. Must be true first: the gate open (the card
  show's cue 2). `to_pistol` (the way back) is disabled. *Starts:* a player dropping to the bottom (the host's
  player, as above). *Need:* Shared, host decides (the
  `trigger_changelevel` entry).
- **The makers' skips.** `dev_relay_skipToScene_cardboardShow` and
  `dev_relay_skipToScene_star_toss` (with `ss_skip_helper`), and
  `dev_relay_skipToScene_greeting`: nothing in play fires them. *Starts:*
  only the makers' console. *Need:* none (never fired in play).

## Chapter 3: Is or Will Be

**Maps:** `a2_headcrabs_tunnel`, `a2_drainage`, `a2_train_yard`.

- **Starts:** `a2_headcrabs_tunnel` -473 -684 -48 (and one at its far end),
  `a2_drainage` 3991 -3153 178, `a2_train_yard` 1498 -1775 32 (and one at
  50 4050 40).
- **Level changes:** into `a2_drainage` from
  `change_level_headcrab_tunnels_to_drainage` (landmark
  `@landmark_tunnels_trainyard` 928 -2408 -128, just outside the thin
  trigger: fire it); into `a2_train_yard` from `to_trainyard` (landmark
  `@drainage_landmark` 1580 -1644 96, outside: fire it); into
  `a3_station_street` from an unnamed trigger (landmark
  `@landmark_a2_train_yard` -2015 3675 -516, inside: stand). The train
  yard's trigger back to `a2_drainage` (`to_drainage`) is enabled from the
  start: a route must not cross its box (1607..1785, -2073..-1959).
- **Checkpoints:** `a2_headcrabs_tunnel` 4 trigger volumes and 5
  `logic_autosave`s (after the darkness, the barnacles, the armored
  headcrab, the shotgun, the shotgun zombies); `a2_drainage` 4 volumes and
  `@autosave`; `a2_train_yard` 3 volumes and `@autosave` (fired from 5
  places).
- **Doors:** 3, 6, and 9 (two sliding train doors, two rolling doors,
  two `func_door_rotating`).
- **Puzzles:** `a2_headcrabs_tunnel`: a wire puzzle (10 paths), the crafting
  station (point search), the shotgun-bar wheel, a two-handed lift handle
  (`twohander`), a battery slot (its battery made at load near the armored
  headcrabs). `a2_drainage`: a point-match door hack, 4 crank wheels.
  `a2_train_yard`: a wire puzzle (15 paths), the console with its tank and
  5 tank lockers (its plug a point-search hack), a locker hack (sphere
  trace), a point-match door hack, an instant plug on a train car, the
  crafting station, the track switch lever, two batteries.
- **Enemies:** `a2_headcrabs_tunnel`: 15 zombies, 11 headcrabs, 5 armored,
  6 poison and 2 fast headcrabs, 7 barnacles, 3 headcrab templates.
  `a2_drainage`: 7 manhacks, 6 zombies, 1 headcrab, 26 barnacles.
  `a2_train_yard`: 8 Combine soldiers (grunts, from five templates:
  four fights with zombies, and the first soldier, who shoots a citizen),
  7 zombies. Each kind in depth (senses, targets, attacks,
  health, how the maps script it): [coop-requirements.md](coop-requirements.md),
  "Enemies and NPCs" (HM-276, HM-277).
- **Scenes:** 17, 1 and 44 (30 choreographed in the train yard), 7, 2 and 5
  look triggers; one citizen in the train yard.
- **Combine fences:** 3 and 5.

**The route (HM-88, `chapter3.route`, 41 steps).** Made from the draft:
the client wires both wire puzzles and does the door hacks, the console and
the train car's plug; the host turns the lift and the shotgun-bar wheel,
takes the shotgun (`hlamp_wtake 12712_intro_shotgun`) and kills the armored
headcrab by the start and the zombie by `a2_drainage`'s gas cans
(`hlamp_wdamage`); the train yard's soldiers-versus-zombies fight runs as
in `grunts.route`. What the draft didn't know:

- **A relay that kills its activator.** The battery slot's
  `9658_118_powerunit_relay_battery_inserted` sends `!activator Kill`
  (the battery); fired from the console its activator is the host's player,
  whose death reloaded the game. The route fires the door relay it sets off
  (`9658_117_combine_door_open_relay`) instead. Check a relay's outputs for
  `!activator` before a route fires it.
- **Crank wheels come from their sockets.** `a2_drainage`'s wheels are made
  when a carried wheel reaches its socket (`relay_install_wheel`,
  `relay_install_wheel2`); the route fires the relay, then turns
  `interactive_wheel2`. The exit's `interactive_wheel` is next to
  `to_trainyard`: `solve` puts the player beside it, inside the trigger, and
  the level change starts mid-step, so it is made but not turned.
- **Template points are the template's own.** Entities in a template's
  lump (the console and its tank lockers, the wheels) list points near
  0 0 0, so the draft's "near" notes for them are wrong. The console is made
  by the control station's `5325_3947_console_spawn_trigger`: the route
  hacks it after that step.
- Starting-disabled triggers do nothing when stood in; the route keeps
  their points only where they lead on.

What the runs found is in `docs/projects/P-2.md`'s table (HM-115 to HM-118).

**Not shared yet:** the grunts' grenades (HM-113; the grunts themselves
are shared since HM-96), the shotgun for every player (HM-91). **Route instructions missing:** firing the
shotgun's pickup (HM-93). The rest is `solve`, `press`, `fire` and `change`
with the trigger names above.

### What co-op needs here (HM-281)

Chapter 3's one-off scripted events, map by map, in about the order a
player meets them, in the same shape as chapters 1 and 2 (*Starts*,
*Alone*, *Need*; the Need values of
[coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 3-3`
names for these maps (its `SCRIPTED` lines, 247 names) is listed under its
event, by name or by a pattern (`5665_relay_removed_board` to
`5668_relay_removed_board`). Found with `tools/entlump.py` (the wiring),
`tools/randomlogic.py` (what is random) and `tools/campaign.py` (starts,
level changes, saves); the whole-world compare (P-7.md, "m1: what the
compare found") has no chapter 3 run yet, so *Alone* rests on the wiring
and on `chapter3.route`'s runs (HM-88; HM-115 to HM-118, all fixed). Each
class is covered in general by its entry in coop-requirements.md; the short
list there ("Chapter 3") points back here. "Nothing fires it" means no
output in the map's wiring, templates included, names it: the makers'
leftovers. Design questions are marked **Question:**.

**The same in every map here.** The climbing hints (`15493_hint_*_delay`,
`3338_3005_hint_*_delay`: a `trigger_multiple` starts a relay that shows a
`point_instructor_event` 4 s later unless the player leaves): Per player
(the `point_instructor_event` Question). The out-of-ammo spots
(`trigger_player_out_of_ammo` and a `logic_case` that picks where a clip
appears): the `trigger_player_out_of_ammo` Question. Russell's lines
(`speech_radio`, `player_speak`, `point_player_speak`s, on looks and
places): the voice-line rules ("Sound and voice lines Alyx hears"). The
muzzle-flash light switches (`player_proxy.SetMuzzleFlashEmitLightEnable`
on 8 trigger volumes in `a2_headcrabs_tunnel`) and the flashlight turned
off and on by place (`@player_proxy`): Per player (`logic_playerproxy`).
Each map's music and sound triggers (`snd_music_*`): Each game alone.
The wooden boards nailed over a passage (`<n>_wooden_board`: a shot makes
`<n>_relay_break_or_fall` pick break or fall at random, and
`<n>_relay_removed_board` breaks its nails; `5665` to `5668` and `13988` to
`13990` in `a2_headcrabs_tunnel`, `2678_5756` to `2678_5759` in
`a2_drainage`): *Starts:* a shot or a push. *Alone:* no (random). *Need:*
Shared, a player causes it (`prop_physics`, constraints; chapter 2's
boarded passage).

**`a2_headcrabs_tunnel`: how it starts.** `a2_hideout`'s
`change_level_to_headcrabs_tunnel` keeps the player where they dropped,
relative to `@tunnels_2_landmark` (2136 1719 -32): the bottom of the pit.
Two `info_player_start`s: 2196 1910 -127 beside `14937_player_equp` (an
`info_hlvr_equip_player`, what a direct start is given) and -473 -684 -48 by
the wire puzzle (where `chapter3.route` begins). The way back,
`change_level_to_hideout`, starts off and nothing turns it on. Fail states:
the headcrabs (11, 5 armored, 6 poison), the zombies (15) and the 7
barnacles (their entries); nothing in the map hurts on its own. Blocks: the
padlocked doors, the Combine door until a battery is in, the wire puzzle's
three Combine fences, the shotgun wheel's bar, the boards over the last
passage, and `darkness_exit_tp_clip` (a `func_brush`) until the flashlight
is taken. It ends at `change_level_headcrab_tunnels_to_drainage`.

- **Russell cuts back in.** `trigger_radio_dialog_1` at the pit's bottom
  and the two `trigger_radio_dialog_2`s along the way play his return
  (`russell_cuts_back_in_a` to `c`). *Starts:* the player's place.
  *Need:* lines as above.
- **The armored headcrabs behind the fence.** A trigger near the start
  (1660 1696) makes `9658_relay_headcrabs_hate_fake_player` set the
  headcrabs on two `npc_bullseye`s behind the fence (`9658_fake_player`,
  `9658_fake_player_hate`) and makes the leaper and the lock headcrab
  (`9658_template_armor_intro_fence_leaper`,
  `9658_template_armor_intro_lock_headcrab`); the next (1363 1712) makes two
  more (`9658_template_armor_intro_gameplay_headcrabs`) and starts
  `9658_ss_leap_at_fence` and `9658_ss_fence_lock` (the headcrabs throw
  themselves at the fence and its lock). Shooting the padlock
  (`9658_hcdoor_padlock_1`) fires `9658_hcdoor_relay_break_lock`: the lock
  and hasp break, a small explosion pushes the door, and
  `9658_relay_padlock_broken` cancels the leap, swaps the bullseyes
  (`9658_fake_player_2_targets`) and knocks both headcrabs limp for 2 s.
  `9658_hcdoor_relay_open_door` starts off and nothing turns it on, so the
  door only swings from the push. Running dry here
  (`9658_out_of_ammo_hc_intro`) spawns a clip at one of two spots at random
  (`9658_case_hc_intro_no_ammo`). *Starts:* the player's place, then a
  player's shot. *Alone:* yes until the shot (fixed sequences); the clip
  spot no (random). *Need:* the headcrabs and sequences Shared, host
  decides (`aiscripted_schedule`, `scripted_sequence`); the padlock Shared,
  a player causes it.
- **The battery and the Combine door.** At load `logic_auto` makes the
  battery (`9658_template_armored_hc_battery`) near the headcrabs; a battery
  that falls into the pit below is removed and made again (a trigger with
  `9658_filter_armored_hc_battery`). The power unit (`9658_118_*`) opens when
  a player comes near (`9658_118_trigger_open_power_unit` into
  `9658_118_powerunit_anim_open`) and shows its hologram 2.5 s later
  (`9658_118_powerunit_relay_start_hologram_delay`). A battery pulled in
  (`9658_118_powerunit_trigger_battery`, a `trigger_lerp_object`) fires
  `9658_118_powerunit_relay_battery_inserted`: the held battery is removed
  (`!activator Kill`), the unit's own battery shows, the game saves
  (`9658_autosave_armored_hc_intro`) and `9658_117_combine_door_open_relay`
  opens the door (`9658_117_door_prop`, `SetAnimation open`). A reviver in
  the slot does the same through `9658_118_powerunit_relay_reviver_inserted`
  (teleported onto the socket, `9658_118_powerunit_teleport_point_reviver`)
  and `9658_118_powerunit_relay_reviver_removed` takes it out again.
  `9658_117_combine_door_close_relay`,
  `9658_117_combine_door_close_stuck_relay` and
  `9658_117_combine_door_open_stuck_relay`: nothing fires them.
  *Starts:* a player's place, then a player's hands (the battery).
  *Alone:* yes once the battery is in. *Need:* Shared, a player causes it
  (`trigger_lerp_object`, `item_hlvr_prop_battery`); the door Shared, host
  decides. The route fires the door relay instead of the battery relay,
  whose `!activator Kill` killed the host's player (above, "A relay that
  kills its activator").
- **The shotgun and the hanging zombie.** From load,
  `12712_timer_foreshadow_sounds` (every 5 to 11 s) plays a zombie's noise
  from a random side (`12712_case_foreshadow_sounds`). Coming down
  (a trigger at 624 1824) plays a warning and music; a look
  (`12712_trigger_see_shotgun_zombie`) a line. A zombie hangs over the pit
  holding the shotgun, on `12712_hanging_zombie_move_linear` and
  `12712_hanging_zombie_cable_move_linear` (both raised at load); the
  wheel that lowers them (`12712_shotgun_wheel`) is locked by a bar
  (`12712_template_shotgun_bar_for_wheel`, made 1 s after load). Pulling the
  bar out (`12712_trigger_vort_wheel_removed`) fires
  `12712_relay_unlock_wheel` (the wheel turns after 5 s) and a line;
  putting one back (`12712_trigger_vort_wheel_inserted`) fires
  `12712_relay_lock_wheel` (locks it, makes a fresh bar). The wheel's
  `Position` drives both movers and `12712_vort_wheel_move_linear`; with the
  zombie down (`OnFullyClosed`) it groans and two walls start being hit
  (`12712_293_relay_zombies_hitting_wall`, `12712_301_...`). A bar or shells
  that fall into the pit are replaced (`12712_counter_shotgun_bar_for_wheel_extra`,
  `12712_counter_player_no_shotgun_ammo`). In single-controller mode
  (`hl_vr_accessibility`) both movers travel 128 units less and
  `12712_relay_accessibility` locks the wheel 5 s after the bar comes out.
  Pulling the shotgun (`OnGlovePulled`, a line) and taking it
  (`12712_intro_shotgun`, `OnPlayerPickup`) breaks the zombie's grip, stops
  the foreshadowing, plays music and raises the wall-hitting
  (`12712_293_relay_timer_level_2`, `12712_301_...`); a game event (the
  shotgun opened) raises it again (`12712_relay_player_opened_shotgun`,
  level 3); another (the player got the shotgun) fires
  `12712_relay_player_gets_shotgun` (a line, the achievement). *Starts:* the
  map's load (the foreshadowing), a player's hands (the bar, the wheel,
  the shotgun). *Alone:* no: random sounds; the movers follow the wheel
  (HM-118: the wheel fully turned in the client's game, fixed). *Need:* the
  wheel Shared, a player causes it (`prop_animinteractable`); the movers
  Shared, host decides (`func_movelinear`, Question 3 of "Map logic"); the
  shotgun as HM-91 (every player gets one, Question 14 of "Things a player
  touches"); the sounds Each game alone.
- **The zombies through the walls.** A third game event (the shotgun
  ready to fire) fires `12712_relay_player_shotgun_is_ready`: two looks
  (`12712_look_west_shotgun_zombie_smash_wall`, `..._east_...`) and two
  timers (`12712_timer_west_zomie_smash_wall`, 1 to 3 s;
  `12712_timer_east_zomie_smash_wall`, 2 to 4 s) each break a wall
  (`12712_293_relay_break_brick_wall`, `12712_301_relay_break_brick_wall`): a
  zombie is made behind it and bursts through on its sequence
  (`12712_293_ss_zombie_wallsmash_doorway`, `12712_301_ss_zombie_wallsmash_doorway`),
  the bricks fly, and its hitting timers stop. With both walls open
  (`12712_counter_shotgun_side_doors_smashed_open`), the third breaks in from
  the south (`12712_330_relay_break_brick_wall`,
  `12712_330_ss_zombie_wallsmash_doorway`). The hitting timers before the
  break: `12712_293_timer_zombie_hitting_wall`,
  `12712_293_timer_zombie_hitting_wall_level_2`,
  `12712_293_timer_zombie_hitting_wall_level_3` (4 to 7, 3 to 6, 2 to 3 s),
  the same for `12712_301_` and `12712_330_`, each picking a scratch or a
  thump at random. The `12712_330_` set never runs: nothing fires
  `12712_330_relay_zombies_hitting_wall` or its level relays. The wall
  zombies' deaths (`@counter_shotgun_zombies_killed`) play a line, save and stop the
  timers. `12712_relay_reset_wheel_bar`,
  `12712_relay_stop_timer_foreshadow_sounds` and
  `12712_relay_player_loaded_shotgun` (fires nothing): nothing fires them.
  *Starts:* a game event (whose shotgun is the
  `logic_gameevent_listener` Question), a player's look, timers. *Alone:*
  no: random timers and picks. *Need:* Shared, host decides (the zombies,
  the walls); the hitting sounds Each game alone.
- **The sewer dangler.** Walking in (a trigger at 624 379) fires
  `8765_relay_headcrab_sewer_dangler`: `8765_ss_headcrab_sewer_dangler` (a
  headcrab hanging in a sewer opening) and, 2 s later,
  `8765_ss_headcrab_sewer_dangler_exit` (it drops out). *Starts:* the
  player's place. *Alone:* yes (fixed delays). *Need:* Shared, host decides.
- **The headcrab dogfight and the hallway.** A look down the hall fires
  `logic_relay` (that is its name): `11936_ss_headcrab_dogfight_b`, then
  `11936_ss_headcrab_dogfight_a` 0.5 s later (two headcrabs posed at load
  leap at each other). Walking on makes `template_hallway_guys` (three
  zombies and their enemy finder). By the crafting station (per player,
  `prop_hlvr_crafting_station`) a trigger fires `6391_relay_start_sequence`:
  `6391_headcrab_oildrum_spawn` (a headcrab bursts out of an oil drum,
  `6391_logic_auto_barrel` knocking the drum with a small explosion);
  picking up or hitting the drum first cancels it
  (`6391_logic_auto_player_intterupt`). *Starts:* a player's look and
  place; hands or a shot. *Alone:* yes (fixed delays). *Need:* Shared,
  host decides (`scripted_sequence`; the drum Shared, a player causes it).
- **The long hall's leaning zombies.** Two zombies slumped against the
  wall (`11876_npc_zombie_leaning_on_wall`, and one made by `11924_spawner`)
  get up (`11876_headcrab_vent_pipe_spawn`,
  `11924_headcrab_vent_pipe_spawn`) when a player walks past or either is
  hurt (`relay_wake_long_hall_zombies`). *Starts:* the player's place, a
  shot. *Alone:* yes. *Need:* Shared, host decides.
- **The wire puzzle and the three fences.** The port at the corner
  (`toner_start`) feeds 10 paths; power through `toner_path_2`,
  `toner_path_5`, `toner_path_6` and `toner_path_8` turns the Combine fences
  `8999_1355_`, `8999_1357_` and `8999_1359_` on and off
  (`8999_*_cfence_relay_enable`/`_disable`; two start off), and through
  `toner_path_8` and `toner_path_9` starts the outlets' sparks
  (`timer_outlet`, `timer_outlet_2`, every 2 to 4 s). The armored headcrab
  hiding in a corner (`armored_hc`, hidden by its anim graph at load) comes
  out when hurt or when a player comes close (`relay_surprise_armored_hc`).
  *Starts:* a player's multitool; the player's place. *Alone:* no (random
  sparks); the fences follow the paths. *Need:* Shared, a player causes it
  (`info_hlvr_toner_*`); the fences Shared, host decides
  (`func_combine_barrier`); the headcrab Shared, host decides.
- **The two-handed lift.** `twohander` (a `prop_animinteractable` that
  needs both hands) raised all the way plays music and fires
  `8999_2020_logic_relay_leaning_zombie`: a zombie lying in the next room
  gets up (`8999_2020_ss_ground`); while it rises,
  `8999_2020_teleport_clip_in_front_of_zombies` moves a player who
  teleports in front of it back (`point_teleport` and a fade). *Starts:* a
  player's hands. *Alone:* yes once raised (HM-118: it was fully raised in
  the client's game, fixed). *Need:* the lift Shared, a player causes it
  (Question 4 of "Things a player touches"); the zombie Shared, host
  decides; the teleport clip as chapter 2's (RQ-31).
- **The flashlight.** Walking into the room (a trigger at -692 -541)
  makes `template_flashlight_items` and fires `flashlight_guy_relay`: the
  hanging body with the flashlight (`flashlight_guy_template`, a ragdoll
  and its light beam) is pushed back and forth by two thrusters
  (`explosion_flashlight_guy_a`, `explosion_flashlight_guy_b`), one picked
  at random by `case_phys_explosion` every 0.5 to 2.5 s
  (`flashlight_guy_timer`). Looks at it play Alyx's lines
  (`flashlight_comment_trigger`, three), and places Russell's. Taking the
  flashlight (`item_hlvr_prop_flashlight`) turns the player's flashlight
  on and, once in hand: the bottle sound, three poison headcrabs 2 s later
  (`template_black_headcrabs`; killing them changes the music),
  Russell's line, and `relay_activate_pipe_hallway_ambush`: a save
  (`save_at_flashlight`), music, `darkness_exit_tp_clip` off, and the
  ambush triggers and darkness talks on. *Starts:* the player's place, then
  a player's hands. *Alone:* no: random pushes; the body swings in each game
  alone. *Need:* the body Shared, host decides (`phys_thruster`,
  `prop_ragdoll`); the flashlight is Question 13 of "Things a player
  touches"; the light Per player. **Question:** the ambush, the darkness's
  talk and the save start when the first player takes the flashlight: one
  flashlight, so does the second player's game start them from the
  host's take, and with what light?
- **The pipe hallway ambush.** Back through the pipes: at
  `trigger_pipe_hallway_ambush` two headcrabs drop from the ceiling
  (`template_hall_falling_headcrab`, `magnet_falling_headcrab`), one falls
  from a vent (`12083_relay_hadcrab_vent`: the hatch swings, the headcrab
  goes limp 0.4 s), and `12095_relay_start_sequences` turns on
  `12095_template_maker`, whose headcrab climbs out of a pipe
  (`12095_headcrab_pipe_spawn`, past `12095_npc_headcrab_pipe_spawn_prop`, a
  bottle knocked off; its death sends Russell's "first headcrab" line
  to `12095_speech_radio`, a name this map doesn't have).
  `trigger_pipe_hallway_ambush_pillar` and `trigger_pipe_hallway_ambush_2`
  turn on two more makers (`npc_maker`: `11226_headcrab_pipe_spawn`;
  `11878_hc_pipe_npc_maker`: `11878_headcrab_pipe_spawn_b`). Shooting the
  padlock on the far door (`8999_2164_industrial_door_1_padlock`) fires
  `8999_2164_relay_break_lock` (the door unlocks, a push, the
  after-darkness save on). Not part of it: the fast headcrabs'
  rush (`template_fast_headcrab_rush`, `schedule_fast_headcrab_rush_1`,
  `schedule_fast_headcrab_rush_2`): its trigger starts off and has no name,
  so nothing turns it on; and `template_wandering_hall_zombie` (nothing
  makes it). *Starts:* the player's place, a shot. *Alone:* yes (fixed
  delays). *Need:* Shared, host decides (`npc_template_maker`,
  `npc_furniture`).
- **The barnacles in the dark and the maze.** Russell's dark talks
  (`trigger_darkness_convo_1`, `trigger_darkness_convo_2`, which also turns
  on `listener_released_barnacle`, a game event, until
  `trigger_kill_listeners`); the barnacle room's save
  (`save_darkness_area`). In the maze, `snd_music_maze_trigger` starts the
  drums and `zombie_counter` (a `logic_npc_counter_aabb`) sets their
  loudness by the nearest zombie's distance. `template_darkness_1` (three
  zombies and a poison headcrab) is made at a trigger;
  `schedule_darkness_black_headcrabs_1` sends a headcrab at another.
  `template_darkness_2_zombies` with `ai_scehdule_darkness_zombie_2a` and
  `ai_scehdule_darkness_zombie_2b`, and `relay_darkness_2_wave_1`: a zombie
  with `ai_scehdule_darkness_zombie_2c` 2 s later and one poison headcrab
  from one of two places at random (`relay_darkness_2_wave_1_random_hc`:
  `schedule_darkness_black_headcrabs_2_A` or
  `schedule_darkness_black_headcrabs_2_B`, 3 s later). The three
  `ai_scehdule_darkness_zombie_1`s: nothing starts them. The boards at the
  end (`5665_` to `5668_`, as above). *Starts:* the player's place.
  *Alone:* no: the second wave's random place; the drums' loudness follows
  each game's own player. *Need:* Shared, host decides (the enemies and
  schedules); the listener as `logic_gameevent_listener`; the drums Each
  game alone.
- **How it ends.** `change_level_headcrab_tunnels_to_drainage` (its
  landmark `@landmark_tunnels_trainyard` just outside it) loads
  `a2_drainage`; nothing has to be true first but the way through the
  boards. Its copies of the next map's start (`7738_change_level_trainyard_to_tunnels`,
  start off; `@trigger_manhack_intro`, start off; and
  `7738_relay_flashlight_out`, `7738_flashlight_failure_small`): nothing fires
  them here. *Starts:* a player walking in. *Need:* Shared, host decides
  (`trigger_changelevel`).

**`a2_drainage`: how it starts.** The level change keeps the player where
they stood, relative to `@landmark_tunnels_trainyard` (4012 -3223 258), at
the top of the stairs; `info_player_start` 3991 -3153 178 with
`6271_player_equp` is the direct start. At load the flashlight goes off and
`@transition_door_rotating` (the door behind) shuts and locks. Fail states:
the manhacks (7), the zombies (6), the headcrab and the 26 barnacles; and
the gas: 88 explosive drums and cans whose first damage sends
`!player.PerformFakeExplosiveDeath` (the player dies at once, wherever
they are; "Death and what follows it"). Blocks: the Combine door, the
hacked door, the barred door, two roller doors raised by crank wheels, two
padlocked doors, the boards. It ends at `to_trainyard`. Its copy of the
last map's way back (`change_level_headcrab_tunnels_to_trainyard`,
`4636_change_level_trainyard_to_tunnels`, both start off) and
`4636_relay_flashlight_out`, `4636_flashlight_failure_small`: nothing fires
them.

- **The first dead soldier and the manhack.** Passing the body
  (`trigger_first_dead_combine`) plays a line and turns on
  `@trigger_manhack_intro` 10 s later; standing in it (or in a trigger just
  past it) fires `@relay_manhack_intro` 5 s later: a manhack is made
  (`template_manhack_start`) and flies off on `ai_ss_manhack_start`, music
  plays and a blocker by the door goes through 3 s later. A trigger by the
  door turns on a look (`trigger_look_manhack`, a line) and opens the
  Combine door (`2678_5407_combine_door_open_relay`, `2678_5407_door_prop`);
  `2678_5407_combine_door_close_relay`,
  `2678_5407_combine_door_close_stuck_relay`,
  `2678_5407_combine_door_open_stuck_relay`: nothing fires them. *Starts:*
  the player's place, then a fixed delay. *Alone:* yes (fixed delays).
  *Need:* Shared, host decides (`npc_manhack`, `aiscripted_schedule`).
- **The closet hack.** A point-match hack on the door
  (`2678_5785_door_hack_plug`) opens it (`2678_5785_door_hack_prop`); it
  starts shut (`2678_5785_start_open_branch` false). *Starts:* a player's
  hack. *Need:* Shared, a player causes it (`info_hlvr_holo_hacking_plug`).
- **The barnacle pool and the hanging soldiers.** Three soldiers hang from
  cables over the water; an explosion's damage on the box under one
  (`func_breakable` with an explosive-only filter) breaks its cable
  (`2678_4472_`, `2678_4473_`, and one unnumbered). *Starts:* an
  explosion (a thrown or shot can). *Alone:* yes once broken. *Need:*
  Shared, host decides (`prop_ragdoll`, constraints).
- **The manhack fights.** `triggeR_manhacks` makes two manhacks
  (`template_manhacks_3`) on `ai_ss_manhacks_2c` and `ai_ss_manhacks_2d`,
  with a line and music; when they die (`manhack_killed_counter`), or 3 s
  after a later trigger, `relay_manhacks_2` makes two more
  (`template_manhacks_2`, `ai_ss_manhacks_2a`, `ai_ss_manhacks_2b`). The
  manhacks' deaths (`manhack_counter2`) stop the music and starts
  `timer_overwatch_vo_2` (Overwatch's voice once, 2 to 5 s). Not part of
  it: `relay_maker_swarm_manhacks_2` and `ai_ss_swarm_manhacks_2` (nothing
  fires the relay, and `maker_swarm_manhacks_2` and `swarm_manhacks_2`
  aren't in the map). *Starts:* the player's place, kills. *Alone:* no:
  the voice's random delay; the manhacks chase each game's own player
  (HM-277). *Need:* Shared, host decides; the voice Each game alone.
- **The gas-can rooms and their zombies.** Triggers make
  `template_zombie_third_area_zombe_a` (two zombies and an enemy finder)
  and `template_zombie_third_area_zombie_b` (walks to `!player`); a third
  (`2678_5019_zombie`) lies on the floor and gets up when a player passes or
  hurts it (`2678_5019_ss_ground`), with a teleport clip in front of it as
  in the tunnel. The zombies' deaths (`counter_overwatch_vo_1`) start
  `timer_overwatch_vo_1` (3 to 6 s). A gunshot here
  (`listener_gunshot`, on from `trigger_gunshot_listener` to
  `trigger_disable_listener`) plays Alyx's warning; any damage to a can
  kills "the player" (above). *Starts:* the player's place, shots. *Alone:*
  no: the voice's random delay; `zombie_third_area_zombie_b` walks to each
  game's own player. *Need:* Shared, host decides; the voice Each game
  alone; whose death is the "Death and what follows it" Question.
- **The barred door and the second crank wheel.** Pulling the bar out of
  the door (`electric_door_puzzle_bar`, `OnPlayerUse` breaks its hinge;
  leaving the trigger unlocks `electric_door_puzzle` and pushes it open).
  The roller door beyond (`2678_4876_verticaldoor_movelinear`) needs a
  wheel: carrying `wheel2_physics` to its socket (four side triggers all
  touched, `math_count_wheel2_installment`) fires `relay_install_wheel2`:
  the carried wheel is removed and `interactive_wheel2` made, whose turn
  raises the door; fully open fires `2678_4876_relay_rollerdoor_disable`.
  Carrying it through a teleport drops it (`relay_force_drop_wheel2_*`).
  Two manhacks guard it (`template_wheel_manhacks`).
  `2678_4876_relay_rollerdoor_close`: nothing fires it; the
  `2678_4866_` wheel template: nothing makes it. *Starts:* a player's hands.
  *Alone:* yes once turned (HM-116: the door stayed shut in the client's
  game, fixed). *Need:* Shared, a player causes it (`prop_animinteractable`,
  RQ-22); the door Shared, host decides (`func_movelinear`).
- **The dark pump room.** The flashlight comes back on
  (`@player_proxy.SetFlashlightEnable`), Alyx's lines on the dark
  (`trigger_dark_convo_new`, `trigger_dark_convo_new_2`, which turns on
  `listener_released_barnacle`) and the "three-year plan" line; barnacles
  that hold ammo (`3338_barnacle_with_ammo`). A trigger makes
  `3338_template_pumproom_zombie_on_path`, which walks its path until the
  next trigger unblocks it and wakes the drums and cans nearby
  (`3338_motion_disabled_explosive_props`). By the wheel,
  `3338_template_wheel_zombie` is made; walking past
  (`3338_trigger_wheel_gag`) wakes it toward the walker
  (`StopTemporaryRagdollAndSetEnemy !activator`) and blows a rolling tank
  (`3338_explosion_rolling_tank`). `3338_explosion_hurt_trigger_a` and
  `3338_relay_perform_explosion_fail`: nothing fires them. *Starts:* the
  player's place. *Alone:* yes. *Need:* Shared, host decides; the zombie's
  enemy is the walker (a player): "which player an enemy hunts" (Needs a
  decision).
- **The two padlocks.** Shooting `3338_2522_padlock` fires
  `3338_2522_relay_break_lock` (the gate unlocks and swings, a clip stops
  the wheel being carried back, `3338_clip_brush_for_wheel_backtrack`);
  `3338_2522_relay_open_door` opens it away from the shooter. Shooting
  `3338_3018_industrial_door_1_padlock` fires `3338_3018_relay_break_lock`
  (`door2` unlocks; the darkness achievement trigger turns on). *Starts:* a
  player's shot. *Alone:* yes once shot. *Need:* Shared, a player causes
  it.
- **The exit's crank wheel and the walkie-talkie.** As the second wheel:
  `wheel_physics` to `trigger_socket` (`math_count_wheel_installment`),
  `relay_install_wheel`, `interactive_wheel`, which raises
  `3338_2787_verticaldoor_movelinear`; `3338_2787_relay_rollerdoor_close`:
  nothing fires it; the `3338_2774_` wheel template: nothing makes it. Past
  it, a dead soldier's radio plays a call with static
  (`5635_intro_combine_walkie_talkie`) and the train's arrival sounds.
  *Starts:* a player's hands, the player's place. *Alone:* yes. *Need:*
  as the second wheel.
- **How it ends.** `to_trainyard` (its landmark `@drainage_landmark` just
  outside) loads `a2_train_yard`. Must be true first: the exit's roller
  door raised. *Starts:* a player walking in (the route's `solve` stands
  the player in it, so the level change starts mid-step). *Need:* Shared,
  host decides.

**`a2_train_yard`: how it starts.** The level change keeps the player
where they stood, relative to `@drainage_landmark` (1580 -1644 96).
`info_player_start` 1498 -1775 32 is the direct start; the second, 50 4050
40, is at the train wreck (the makers' own). The flashlight goes off 2 s
after load. `to_drainage`, the way back, is on from the start. Fail states:
the soldiers (8) and zombies (7); the train: until the switch is thrown,
`train_fail_hurt_trigger_1` to `6` turn on along the track as it passes
and kill anyone on it; the mission fail (below); after the crash
`train_success_hurt_trigger_1` to `5` along its path; the hurts parented
to the trains (`combine_train_bg_hurt`, `combine_trainset_hurt_trigger`);
and `trainwreck_basement_hurt_trigger` under the wreck's drop. Blocks: the
locked train doors behind the first fight, the train gate's force field
until the wire puzzle, the control station's force field and door, the
exit door shut behind. It ends at the unnamed `trigger_changelevel` into
`a3_station_street`.

- **Arriving at Fairview.** A soldier's radio plays a call with random
  static (`6921_relay_combine_static_pause`, then `6921_timer_combine_static`
  every 2 to 4 s picks pause or play, `6921_case_combine_static`); the
  train's arrival sound. `6921_relay_pause_static`,
  `6921_relay_unpause_static`: nothing fires them. *Starts:* the player's
  place. *Alone:* no (random static). *Need:* Each game alone (a sound).
- **The train beyond the yard.** A trigger teleports the background train
  (`combine_train_bg`, a `prop_dynamic` with its own hurt) into the yard;
  the lower-right fight (below) makes it stop (`relay_train_arrives`), and
  `relay_move_train` sends it off and removes it 30 s later. Not part of
  it: `relay_slow_train_down` (nothing fires it; it names
  `movelinear_train` and `combine_train_1`, which aren't in the map).
  *Starts:* the player's place, the fight. *Alone:* yes (fixed
  animations). *Need:* Shared, host decides (`prop_dynamic`).
- **The view from the bridge: the lower-right fight.** A trigger makes
  `template_bridge_zombie_lower_right_1` (a raging zombie that bullets
  can't hurt yet and that likes the player, and a soldier who hates it).
  Looking at the fence (`Look_target_fence_lower_right`) or walking on
  fires `relay_target_fence_lower_right`: the zombie can be shot 1 s later,
  `relay_train_arrives`, the zombie's idle sequence cancelled
  (`ss_bridge_zombie_lower_right_1_idle`), fight sounds, Russell's banter.
  The soldier hurt by a player, or the zombie dead, fires
  `relay_bridge_combine_lower_right_1_retreat`: he runs to
  `ss_bridge_combine_lower_right_1_retreat`, which removes him, and the
  lower-left group is removed (`relay_kill_bridge_left_guys`). *Starts:* a
  player's look or place; a player's shot. *Alone:* yes until a shot
  (fixed). *Need:* Shared, host decides (HM-277, "How the maps script
  it").
- **The view from the bridge: the lower-left patrol.**
  `trigger_spawn_bridge_left` makes `template_bridge_lower_left_combine`
  (two soldiers and a zombie on `ss_bridge_lower_left_combine_1`,
  `ss_bridge_lower_left_combine_2`, `ss_bridge_lower_left_zombie_1`);
  `bridge_trigger_left` or a look (`look_bridge_trigger_left`) fires
  `relay_template_bridge_lower_left_combine_start`: they patrol blind
  (`ai_ss_bridge_lower_left_combine_1`, `ai_ss_bridge_lower_left_combine_2`).
  The zombie's death fires `relay_bridge_lower_left_combine_move_to_positions`
  (`schedule_bridge_lower_left_combine_1`,
  `schedule_bridge_lower_left_combine_2`); a broken blind patrol
  fires `relay_bridge_lower_left_combine_blindpatrol_broken`, whose timer
  (`timer_bridge_lower_left_combine_move_to_positions`, 5 to 10 s) fires
  `relay_bridge_lower_left_combine_move_to_positions_run`
  (`schedule_bridge_lower_left_combine_1_nointerrupt`,
  `schedule_bridge_lower_left_combine_2_nointerrupt`);
  each is removed where it arrives. *Starts:* a player's place or look;
  shots. *Alone:* no: a random timer; the patrol sees each game's own
  player. *Need:* Shared, host decides.
- **The first soldier and the citizen.** `first_combine_enemy_spawn` makes
  `template_combine_ss` 0.5 s later (a soldier and `citizen_shot`); the
  next trigger (`first_combine_enemy_finder`) removes the bridge groups,
  makes the locked train doors (`template_train_locked_doors`), plays
  Russell's line and fires `logic_relay_combine_turn_around_alerted`: the
  soldier turns (`ss_combine_turn_around`) and shoots the citizen
  (`ss_citizen_shot`); hurting the soldier first does the same. A radio
  with static (`6589_relay_combine_static_pause`, `6589_timer_combine_static`,
  `6589_case_combine_static`; `6589_relay_pause_static`,
  `6589_relay_unpause_static`: nothing fires them). The soldiers' training
  schedules (`soldier_training_1_sched_1`, `soldier_training_1_sched_2`):
  nothing starts them; a trigger stops them. *Starts:* the player's place;
  a shot. *Alone:* yes (fixed delays); the static no. *Need:* Shared, host
  decides (`npc_vr_citizen_male`, `scripted_sequence`). **Question:** the
  first player through shuts the train doors behind (the locked doors) and
  starts the scene: the HM-274 Question 6 again.
- **The soldiers fight the zombie, and the train leaves.** A trigger fires
  `relay_soldier_vs_zombies` (`template_soldier_vs_zombies`: two soldiers
  and a raging zombie, `ss_soldier_vs_zombie_enemy_1_idle`); another fires
  `relay_move_train`: the train leaves with its alarm, the zombie drops to 2
  health after 7 s and can be shot after 10 s, the clip by the track goes
  (`train_teleport_clip`), `train_track_physics_trigger` removes props on
  the track for 2 s, music and Russell's line after 10 s.
  `ai_ss_soldier_vs_zombie_combine_1`, `ai_ss_soldier_vs_zombie_combine_2`:
  nothing starts them. *Starts:* the player's place, then fixed delays.
  *Alone:* yes (fixed delays; `grunts.route`). *Need:* Shared, host decides.
- **The train cars and the second fight.** Sliding doors
  (`slide_train_door_left`, `slide_train_door_right`, locked once open). A
  trigger makes `template_second_combine_battle` (two soldiers, two zombies
  that like the player until a player hurts them, `ai_ss_second_combine_zombie_1`,
  `ai_ss_second_combine_zombie_2`); while a player stands in the car, the
  soldiers shoot at bullseyes instead. The soldiers' deaths (`combine_counter`)
  start Russell's first track-switch scene. *Starts:* the player's place,
  kills. *Alone:* yes (fixed). *Need:* Shared, host decides; the
  relationships "like the player" are the map-relationship question
  (HM-277).
- **The track switch: Russell's plan.** `train_switch_control_station_1`
  (after the second fight) and a trigger each count once
  (`train_switch_combine_counter`); at two, `train_switch_control_station_2`.
  A trigger past it cancels both and starts
  `train_switch_control_override_2`. *Starts:* kills and the player's place.
  *Alone:* yes. *Need:* Shared, host decides (`logic_choreographed_scene`).
- **The train gate's wire puzzle.** Two paths to the end
  (`5325_4704_train_gate_path_20_to_end`, `..._22_to_end`) set two branches;
  both true fires `5325_4704_relay_combine_shield_c_goes_down`:
  `track_forcefield_disable_relay` (the force field and fence `5325_4712`
  off, `train_switch_control_override_1`, the console's and the track
  items' templates, a teleport clip by the console on). *Starts:* a
  player's multitool. *Alone:* yes once powered. *Need:* Shared, a player
  causes it (`info_hlvr_toner_*`, `logic_branch_listener`).
- **The control station and the console.** Walking in
  (`control_station_entry_trigger`) starts `train_switch_control_override_3`,
  makes the battery and the tank lockers (`console_battery_template`,
  `console_locker_template`) and saves;
  `5325_3947_console_spawn_trigger` makes the console
  (`5325_3947_combine_console`). Opening it (`OnOpened`) starts
  `train_switch_control_battery` 1 s later (unless the battery was taken)
  and turns the track's force field back on (`track_forcefield_enable_relay`).
  An empty rack turns on `train_switch_control_tank_trigger`
  (`train_switch_control_tank_relay`: `train_switch_control_tank` after
  15 s). The tank in (`OnTankAdded`) shuts the station: the force field on,
  `5325_4913_combine_door_close_relay` (`5325_4913_door_prop`, open since
  load, `5325_4913_combine_door_open_relay`), `train_switch_control_override_4`.
  The hack done (`OnCompleted`, `console_hacked_relay`):
  `combine_console_lever` deploys, `console_handle_timer` blinks the
  handle, `train_switch_control_override_5`. Pulling the handle with the
  gloves (`combine_console_handle`, `OnPhysGunPickup`) fires
  `console_handle_relay`: `train_switch_control_override_6`, whose start
  fires `console_forcefield_relay` (the door sticks open and shut,
  `5325_4913_combine_door_open_stuck_relay`,
  `5325_4913_combine_door_close_stuck_relay`, then opens at 11 s with the
  force field off; `train_switch_control_override_7_relay` at 16 s), and
  turns on the train's arrival trigger, the station's save and
  `train_coming_timer` (lights and a beep; the lever's trigger turns on
  `train_approach_sound_timer`, an alarm, for 5 s). A battery or tank that falls
  out of reach is made again; a new tank replaces `console_tank_locker_5`
  (`combine_tank_refill_relay`). Opening the second station door makes two
  zombies (`tunnel_interior_template`). `5325_3139_locker_door_angle_relay`:
  nothing fires it. *Starts:* the player's place, a player's hands (tank,
  hack, handle). *Alone:* yes once each step is done (HM-117: the client's
  copy of the console had no wiring, fixed). *Need:* Shared, a player
  causes it (`item_combine_console`, `item_hlvr_combine_console_tank`,
  `item_combine_tank_locker`); the scenes and the force field Shared, host
  decides. **Question:** the tank going in shuts the station (force field
  and door) until 11 s after the handle: a second player outside is shut
  out for the whole hack: fine, or hold the door for every player?
- **The nags while the switch waits.** `train_switch_control_override_7`,
  then `train_switch_control_override_8` 10 s later
  (`train_switch_control_override_8_relay`), then
  `train_switch_control_override_nag_timer` repeats
  `train_switch_control_override_8a`; past the station's save,
  `train_switch_control_switch_nag_timer` picks
  `train_switch_control_override_8b` or `train_switch_control_override_8c`
  at random. *Starts:* timers. *Alone:* no (random pick). *Need:*
  Shared, host decides.
- **The train and the lever.** Walking up to the lever
  (`train_arrival_trigger`, on after the handle) starts
  `train_switch_control_override_9`, removes the tunnel zombies, and 5 s
  later fires `trainset_start_relay`: the train (`combine_trainset`, a
  `generic_actor`) is made with its bell and whistle, the fail hurts turn
  on one by one (after the crash `train_success_hurt_relay` turns on
  the success hurts instead), and 5.29 s later `relay_train_will_crash` fires if it is
  on, 5.5 s later `relay_train_continues` if not.
  `track_switch_lever` (a `prop_animinteractable` that springs back) pulled
  all the way fires `train_switch_relay` (the switch thrown, `trackswitch_left`,
  `track_switch_prop`, `relay_train_will_crash` on); let go, it fires
  `train_switch_reset_relay` and `train_switch_control_override_10_relay`
  (`train_switch_control_override_10`). So the train crashes only while a
  player holds the lever when it arrives. *Starts:* the player's place,
  then a fixed delay; a player's hands, held. *Alone:* no: the result
  depends on a hand held at one moment (a client's copy of the lever holds
  the host's turn, HM-112, fixed). *Need:* the lever Shared, a player causes it; the
  result Shared, host decides. **Question:** two players: may either hold
  the lever, and does the train wait while one is still on the track?
- **The mission fail.** `relay_train_continues`: saving off, failure music,
  and 4.5 s later `mission_fail_relay`: a fade, `mission_fail_teleport`
  moves `!player` under the map, then a look or timeout
  (`mission_fail_look_trigger`) fires `mission_fail_start_relay`: three
  world panels with the failure text, `mission_fail_suppress_teleport`
  (a `point_hlvr_player_input_modifier`: no teleport moves), a fade at
  12 s and `mission_fail_hurt_trigger` at 15 s (the death loads the save).
  *Starts:* the lever not held. *Alone:* no: the host's relay only.
  *Need:* Per player (the teleport, the panels, the fade) or every player:
  the `trigger_hurt` Question 9 and the "Death and what follows it"
  Question.
- **The crash.** `relay_train_will_crash` fires `train_destruction_relay`:
  the beam falls (`a2_tc_beam_active`, `a2_beam_destruction`), sparks, the
  smokestack, the tunnel blockers go, the lever locks, success music, and
  1.8 s later `trainwreck_relay`: `train_switch_crash_1` (Russell; its
  start makes `traincar_01_template`) and, 16 s later,
  `trainwreck_endfade_relay`: a fade, the train removed, Eli and the
  vortigaunt made (`eli_template`: `eli`, `eli_train_piece`, `eli_device`;
  `vort_template`: `vortigaunt`), `teleport_trainwreck_trigger` (a
  `trigger_teleport`) on 1 s later to move whoever stands in it to the
  wreck, the skybox moved, the achievement, and `train_switch_crash_relay`
  (debris, a save, `train_switch_crash_2` 8 s later, whose end starts
  `train_switch_crash_nag` 15 s later). At the wreck a second lever
  (`train_switch_fake`) won't turn. *Starts:* the lever, then fixed
  delays. *Alone:* yes (fixed delays). *Need:* Shared, host
  decides; who is moved to the wreck is the `trigger_teleport` Question 8;
  the fade Per player (`env_fade`).
- **The advisors' car.** A hack on the wrecked car
  (`traincar_01_hackplug`, instant) fires `traincar_01_hack_relay`: the
  hatch and its door slide open and the climb in is allowed; a hand pose
  on the hatch opens it too. Inside (`traincar_01_interior_trigger`): the
  dead soldiers, music, and a look at the advisor
  (`traincar_01_advisor_look`, or its timeout) fires
  `traincar_01_advisor_look_relay`: `train_switch_crash_3`, the flashlight
  off on the way out. *Starts:* a player's hack, hands, place, look.
  *Alone:* yes. *Need:* the hatch Shared, a player causes it; the scenes
  Shared, host decides; whose look is the `trigger_look` Question.
- **Eli's rescue.** A look at the pod (`eli_pod_look_trigger`) fires
  `eli_rescue_1`; the search (`eli_rescue_search_trigger`) and its end
  count to `eli_rescue_1a_relay` (`eli_rescue_1a`); the search saves,
  stops saving and starts `trainwreck_shake_timer` (sparks and falling
  debris every 3 to 10 s). On
  (`eli_rescue_2_trigger`): `eli_rescue_2_relay` (`eli_rescue_2`, then nags
  from `eli_rescue_nag_timer`, one of `eli_rescue_nag_1`, `eli_rescue_nag_2`
  and `eli_rescue_nag_3` at random,
  `eli_rescue_nag_case`). Down (a trigger) fires `eli_rescue_3_relay`:
  `eli_rescue_3` with Eli hanging (`ss_eli_hanging`) and
  `eli_hanging_loop_timer`; at its end a hand reaching him
  (`trigger_hand_rescue`) with the loop's count fires `eli_fall_relay`: he
  falls (`ss_eli_falling`) and `eli_rescue_4` runs, waiting for a gunshot
  (`listener_gun_shot`, `Resume`); its cues fire `vort_start_fx_relay`,
  `vort_exit_relay` (the vortigaunt's blast, the far door open) and
  `cleanup_relay`. `vort_fx_relay` plays the blast's sound. `cancel_vcds_relay`
  cuts any scene still playing. *Starts:* a player's look and place, a
  hand, a gunshot. *Alone:* no: random nags and shakes. *Need:* Shared,
  host decides (Eli's and the vortigaunt's entries). **Question:** whose
  look, hand and shot count (Eli's Question), and can a player without VR
  reach him?
- **The exit platform.** `exit_platform_relay` (5.25 s after the blast):
  the platform and bridge swing up (`exit_platform_rotating`,
  `exit_bridge_rotating`, `func_door_rotating`), a jump hint and
  `!player.givevortenergyhint`. Across, a trigger saves, turns saving back
  on and shuts the door behind (`5325_4205_5250_combine_door_close_relay`;
  `5325_4205_5250_combine_door_open_relay` opened it, both moving
  `5325_4205_5250_door_prop`;
  `5325_4205_5250_combine_door_close_stuck_relay` and
  `5325_4205_5250_combine_door_open_stuck_relay`: nothing fires them).
  *Starts:* the blast, the player's place. *Alone:* yes. *Need:* Shared,
  host decides; the hint Per player; the door behind the HM-274 Question 6.
- **The last rooms.** A locker that starts open
  (`5325_4205_5025_combine_locker`, `5325_4205_5025_start_open_branch`
  true) and a door hack (`5325_4205_5030_door_hack_prop`, point match);
  sparks (`5325_4205_5031_sparks_timer_1`, 2.5 to 6 s); a pulsing cable
  sound (`12681_160_snd_hotel_cable_deep_interior_relay`,
  `12681_160_snd_hotel_cable_pulse_deep_interior_timer`); Russell's "keep
  an eye out". *Starts:* a player's hack, the player's place. *Alone:* no
  (random sparks). *Need:* the hack Shared, a player causes it; sparks
  and sound Each game alone.
- **How it ends.** The unnamed `trigger_changelevel` (its landmark
  `@landmark_a2_train_yard` inside it) loads `a3_station_street`. Must be
  true first: Eli's rescue done (the vortigaunt's blast opens the way).
  *Starts:* a player walking in. *Need:* Shared, host decides.
- **The makers' debug relays.** `debug_train_switch_success_relay`,
  `debug_console_hack_relay`, `debug_console_open_relay`,
  `debug_train_crash_relay`, `debug_rescue_relay` and their teleports;
  `vcd_russell_exit` (only ever cancelled); `eli_train_car_exit_open_relay`
  and `eli_train_car_exit_close_relay`: nothing in play fires them.
  *Starts:* only the makers' console. *Need:* none (never fired in play).

## Chapter 4: Superweapon

`a3_station_street`. 3 starts; level change to `a3_hotel_lobby_basement`
(unnamed, landmark inside: stand); 2 trigger and 7 logic autosaves; 20
doors; a wire puzzle (7 paths), 3 sphere-trace hacks, an instant plug, the
crafting station, 4 physical buttons. **Enemies:** 5 grunts, 2 captains, 5
chargers, 2 manhacks, 7 zombies, 2 headcrabs, 2 armored and 1 poison
headcrab, 12 barnacles. 43 scenes (42 scripted), a train, 5 explosions, a
Combine fence (shared since HM-92). Manhacks (HM-95), the headcrab
variants (HM-94) and every Combine soldier (HM-96, as the grunt's kind) are
shared. **Not shared yet:** the captains' and chargers' own animation names
(their puppets are told the grunt's, which their models mostly lack), the
soldiers' grenades (HM-113).

### What co-op needs here (HM-290)

Chapter 4's one-off scripted events, in about the order a player meets
them, in the same shape as chapters 1 to 3 (*Starts*, *Alone*, *Need*; the
Need values of [coop-requirements.md](coop-requirements.md), "What each
Need means"). Every one-off scripted entity that `tools/inventory.py
--chapters 4` names for this map (its `SCRIPTED` lines, 151 names) is
listed under its event, by name or by a pattern (`2_7532_relay_removed_board`
to `2_7536_relay_removed_board`). Found with `tools/entlump.py` (the
wiring, templates included), `tools/randomlogic.py` (what is random),
`tools/storycues.py` (no fades, teleports or shakes but the elevator's) and
`tools/campaign.py` (starts, level changes, saves). No route runs this map
yet (`chapter3.route` ends at its start), so *Alone* rests on the wiring.
Each class is covered in general by its entry in coop-requirements.md
(chapters 1 to 3's, or chapters 4 to 6's kind entries, HM-286 to HM-289);
the short list there ("Chapter 4") points back here. "Nothing fires it"
means no output in the map's wiring, templates included, names it.
Spawnflags are read as coop-requirements.md's "Map logic and scripted
machinery (HM-287)" says. Design questions are marked **Question:**; a
number is one already in "Design questions for chapters 1 to 3", and a
new one is left for HM-294 to number.

**The same all through the map.** Russell's lines (`player_radio_station`,
`player_radio_street`, `player_radio_substation`: `point_player_speak`s,
on looks, places, pickups and deaths): the voice-line rules ("Sound and
voice lines Alyx hears"), Question 43. The `playerat:` contexts
(`trigger_multiple`s on the street that `AddContext` `playerat:van`,
`car`, `tunnel`, `elevator`, `hut`, `trash` to `worldent` and remove it on
leaving): Per player, what Alyx's lines read (Question 43). The music and
sound triggers (`snd_music_*`, `snd_pulseinteriorlayer_01` to `_10`,
`@snd_*_relay`s, `snd_greenhouse_counter`): Each game alone. The stair
triggers (`bsp_stair_animgraph_trigger_c`,
`12_7473_bsp_stair_animgraph_trigger_a` and `_b`; NPCs only, flag 2) set an NPC's `b_isonstairs_override`: Shared, host decides,
as the NPC. The random sparks (`2_7784_sparks_timer_1`, on from load,
2.5 to 6 s; `timer_wire_sparks_hallway`, 0.85 to 2 s while the toner
puzzle's third path has power): Each game alone (random timers).

**How it starts.** `a2_train_yard`'s last trigger keeps the player where
they stood, relative to `@landmark_a2_train_yard` (1768 1096 -360), in the
station. Three `info_player_start`s: 1712 1077 -504 (the one flagged, under
`3802_player_equp`, the `info_hlvr_equip_player` a direct start is given),
1655 1275 -503 on the platform, and 1639 -272 -488 past the toner door.
At load the `logic_auto`s make both keycards
(`control_door_1_key_template`, `control_door_2_key_template`), test each
grenade locker's "start open" branch (`2_7288_start_open_branch`,
`2_7371_...`, `2_8797_...`) and turn its light off, stop the ceiling tiles
from being pulled with the gloves (`keycard_return_tile_prop_*`
`DisablePhyscannonPickup`) and free the hotel window's wedge after 3 s
(`2860_window_wedge`). The way back (`trigger_changelevel` to
`a2_train_yard`) starts off and nothing turns it on. **Fail states:** the
zombies (7), headcrabs (2, 2 armored, 1 poison), 12 barnacles, 2 manhacks,
5 grunts, 2 captains and 5 chargers (their entries); the charger's door
kick (`charger_door_prop_trigger_hurt`, a `trigger_hurt` for players and
physics, flag 1 and 8, on for 0.2 s); and explosions: the vent room's two
`oildrum001_explosive`s, the propane canister on the vault floor (909 1699
113, no wiring) and a player's own grenades. None sends
`PerformFakeExplosiveDeath` as `a2_drainage`'s drums do. **Blocks:** the two
keycard doors, the padlocked door by the vent until a blast breaks the
lock, the Combine fence until the shield station is hacked and pressed,
the Combine door until the toner puzzle is solved, the boards over the
wandering zombies' passage, and the street elevator, which Russell says
can't be used (`russell_cant_use_elevator_hint_2`). It ends at the hotel
window.

- **The platform.** Walking off the train's landing plays the interior
  pulse (`snd_start_interior_pulse_loop_trigger`, which also turns on
  `3096_snd_hotel_cable_pulse_deep_interior_timer` and fires
  `3096_snd_hotel_cable_deep_interior_relay` 2 s later: the vault's pulse
  sound, its particles' attributes, and `vault_view_cable_pulse_fx` tested
  so the cables seen from the vault windows light up), Russell's
  `combine_looking_for_us` (`player_radio_combine_looking`), and
  `platform_spawn_barnacles` makes two barnacles over the platform
  (`platform_template_1`). *Starts:* places. *Alone:* yes (fixed). *Need:*
  the barnacles Shared, host decides; the pulse Each game alone; lines as
  above.
- **The mantle hints and Russell's pep talk.** `hint_mantle` and
  `hint_mantle_railing_1` (the second turned on by a look,
  `hint_mantle_railing_trigger_1`) start `2_12783_hint_mantle_delay`, which
  shows a `point_instructor_event` 4 s later unless the player leaves.
  `2_12783_hint_jump_delay`, `_stand_delay` and `_crouch_delay`: nothing
  fires them. `player_radio_pep_talk` plays `russell_pep_talk`. *Starts:* a
  place, a look. *Need:* Per player (`point_instructor_event` Question);
  the unfired three none.
- **The control room.** A trigger at 800 1544 -200 makes the barnacle hall
  (`barnacle_hall_template_1`, 7 barnacles), a zombie's body
  (`control_zombie_ragdoll_template_1`), an armored headcrab
  (`control_headcrab_template_1`) and items (`ctrl_room_item_template`);
  the next saves (`autosave_ctrl_room`). *Starts:* places. *Alone:* yes.
  *Need:* Shared, host decides; the save as "Saves and checkpoints".
- **The elevator.** `2_8127_elev_base_ent` (a `func_tracktrain`) runs
  between `2_8127_elev_path_floor_1` (z -200) and `_floor_2` (z 64), the
  floor with the vault windows. Pressing a button (`2_8127_elev_button_floor_1`,
  `_floor_2` inside, `_floor_1_call`, `_floor_2_call` outside;
  `func_physical_button`s) tests which floor it is at
  (`2_8127_elev_logic_atFloor1`, `_atFloor2`) and fires
  `2_8127_elev_relay_move`: the doors shut (`2_8127_elev_door`,
  `2_8127_elev_door_floor_1` or `_floor_2`), a clip turns on
  (`2_8127_elev_door_clip`), `2_8127_elev_trigger_player_inside` turns on
  and anchors whoever touches it to the car (`SetAnchorParent`, players
  only, flag 1), and 1 s later the car starts with a shake and a haptic
  pulse (`2_8127_elev_feedback_shake`, `_feedback_haptic`). At the other
  path it stops, opens its doors, drops the clip and the anchor trigger,
  and allows the next move 0.1 s later. `2_8127_elev_button_test_floor_1`
  and `_floor_2`: nothing fires them. *Starts:* a player's press. *Alone:*
  no: the press is one player's. *Need:* the car, doors and clip Shared,
  host decides (`func_tracktrain`); the press Shared, a player causes it
  (`func_physical_button`); being carried Per player (each game anchors
  its own player); the shake and haptics Per player, for whoever is in it.
  **Question:** the car leaves 1 s after any press, with whoever is inside;
  the other player calls it back from the other floor. Wait for both, or
  let it go? (chapter 1's refuge elevator never moves, so this is the
  first that carries a player.)
- **The first keycard and the vault view.** The card
  (`control_door_1_key_prop`) sits upstairs. Taking it plays
  `russell_keypad_prompt` (`player_radio_vault_keycard_picked_up`) and turns
  on the return save, the way-back conversation and the ambush trigger
  (below). At the windows, `player_radio_vault_look_hint_1_trigger` has
  Russell ask to look out (`russell_look_out_window`), and a look at the
  vault (`player_radio_vault_look_trigger`) plays `alyx_russell_see_vault`,
  cancels the reminder (`player_radio_vault_look_hint_2_relay`, 5 s after
  its trigger) and 26 s later allows the cables line
  (`player_radio_vault_look_trigger_cables`). Leaving with the card
  without having looked plays `alyx_russell_leaves_vault_view`
  (`player_radio_vault_look_hint_final_trigger`). Headcrab noises and dust in the ceiling
  (`vault_view_hc_hint_trigger_1` to `_3`, `snd_headcrab_foreshadow`) come
  on fixed delays. A ceiling tile falls when used or shot
  (`vault_view_tile_1`, its hinge broken). The skybox triggers switch the
  station's cable glow on and off (`skybox_trigger_enable_station_view_fx`,
  `_disable_...`, `vault_view_station_enable`). *Starts:* a player's hands
  (the card), places, looks. *Alone:* yes, given the same card pickup.
  *Need:* the card Shared, a player causes it (its entry); the tile Shared,
  a player causes it (`prop_physics`); lines Per player (Question 43); the
  glow Each game alone.
- **The ceiling ambush on the way back.** `keycard_return_spawn_trigger`
  (turned on by the card's pickup) fires `keycard_return_spawn`: three
  headcrabs drop through the ceiling tiles at 0, 0.3 and 1.1 s
  (`keycard_return_hc_template_1` to `_3`: one armored, two plain; each
  frees its tiles and breaks their constraints) and a supply crate 1.5 s in
  (`keycard_return_crate_template_1`). Their three deaths
  (`keycard_return_post_combat_counter`) play `news_on_dad_3` 4.5 s later,
  or walking back down does (`trigger_convo_back_down`); a save on the way
  (`vault_view_return_save_trigger`). *Starts:* a place, after a player's
  pickup. *Alone:* yes once started. *Need:* Shared, host decides; whose
  pickup starts it is Question 4.
- **The keycard doors.** `control_door_1` and `control_door_2` are locked;
  a reader on each (`control_door_1_lock_trigger`, `control_door_2_lock_trigger`,
  `trigger_multiple`s filtered to their own card's name) unlocks the door,
  lights the reader and plays the unlock. The second card in the first
  reader only plays the locked sound (`control_door_1_lock_trigger_incorrect`).
  A first card that falls out of reach (three
  `control_door_1_key_trigger_illegal_pos`) is made again and the fallen
  one removed 6 s later. Taking the second card plays `keycard_excuse_me`;
  its door plays `russell_affirmation`. *Starts:* a card in a reader.
  *Alone:* yes, given the card's place. *Need:* the cards Shared, a player
  causes it; the doors Shared, host decides
  (`prop_door_rotating_physics`).
- **The zombies behind the second door.** Its first `OnOpen` makes two
  zombies (`control_zombie_template_1`); either death turns on
  `control_zombie_radio_russell_pep_talk_retry`, a timer that repeats
  Russell's `data_pod` line (nothing turns it off). *Starts:* a door, a
  kill. *Alone:* yes. *Need:* Shared, host decides; the line Per player.
- **Grenades and the barnacles.** Hacking a Combine locker
  (`2_7288_locker_hack_plug` on `2_7288_combine_locker`;
  `2_7371_combine_locker` by the vent) opens it (`SetAnimation open`) and plays `open_grenades`; the
  three loose grenades by the barnacle hall do the same when first taken.
  The first locker's hack or a loose grenade's pickup turns on the barnacle
  listeners (`listener_barnacle_grenade_enable`):
  a barnacle that grabs or dies by a grenade plays a line. *Starts:* a
  player's hack or pickup. *Alone:* yes, given the hack. *Need:* the lockers
  Shared, a player causes it (`info_hlvr_holo_hacking_plug`, Question 29);
  the listeners as their entry (Question 4).
- **The wandering zombies.** A trigger at 644 876 -88 fires
  `wander_zombie_trigger_start`: four zombies walk their paths
  (`wander_zombie_template`) and are set on `!player`
  (`wander_zombie_relationship`). Below, the save
  (`trigger_autosave_wander_zombie_enter`) also turns on the grenade-kill
  listener and makes three barnacles at the drop
  (`grenade_dropdown_barnacle_template`). `remove_zombies` (NPCs only)
  removes a zombie that walks into it until `wander_zombie_door_lower_1`
  first opens (which also makes `gvent_item_template`). Their four deaths
  (`grenade_drop_math_counter`) kill the "drop a grenade" line.
  *Starts:* places. *Alone:* yes (fixed paths), until they see a player.
  *Need:* Shared, host decides; the relationship to `!player` is
  Question 2.
- **The boards.** Five boards over the zombies' passage
  (`2_7532_wooden_board` to `2_7536_wooden_board`): a shot makes
  `<n>_relay_break_or_fall` pick break or fall at random, and
  `2_7532_relay_removed_board` to `2_7536_relay_removed_board` break their
  nails, as chapter 3's boards. *Starts:* a shot or a push. *Alone:* no
  (random). *Need:* Shared, a player causes it (`prop_physics`,
  constraints).
- **The vent: a grenade through the grating.** The setup room's trigger
  (`wander_zombie_trigger_setup_room`) reverts the zombies' relationship,
  removes their clip (`zombie_clip`), makes the zombie behind the padlocked
  door (`template_zombie_grenade_solution_room`, set on `!player`), the
  grenade locker's five grenades (`locker_grenade_template`) and a crate
  (`grenade_drop_item_template`), sends the four wanderers to stand at the
  door (`wander_zombie_clear_door_start`: `wander_zombie_clear_door_1` to
  `_4`, cancelled when a player comes near), and turns on the vent
  headcrab's look trigger. The locker refills: once all its grenades have
  left (`locker_grenade_trigger`), `locker_grenade_timer_attempt_spawn`
  has `locker_grenade_maker` try again until one appears (`env_entity_maker`).
  A grenade thrown into the vent (`grenade_filter`, a `filter_vr_grenade`)
  plays `zombie_grenade_drop`; one that misses plays `grenade_toss_fail`
  0.5 s later (`gvent_throw_trigger_miss`, `gvent_throw_relay_miss`); one
  that reaches the far end plays `grenade_toss_success`
  (`gvent_throw_trigger_success`). Its blast breaks the two explosive drums,
  whose `OnBreak` fires `cshield_access_relay_start`: the padlock breaks
  (`padlock` `Break`, then `relay_break_lock`: the hasp breaks, `door`
  unlocks, a push opens it and the grenade stopper goes), the NPC clips
  go, the locker stops refilling and shells appear inside 1 s later
  (`gvent_items_interior_template`). The padlock itself takes only the
  damage its filter allows (`padlock_dmgfilter`). *Starts:* a player's
  grenade. *Alone:* yes once the drums break; the grenade's flight no (one
  player's throw). *Need:* the grenade Shared, a player causes it
  ("Grenades as carried"); the drums, padlock and door Shared, host
  decides; the lines Per player; whose throw moves the lesson on is
  Question 4.
- **The vent headcrab.** A look at the vent (`gvent_hc_trigger_look`)
  fires `gvent_hc_start_event`: the vent cover pops 0.25 s later
  (`gvent_hc_vent_prop_1`, its constraint broken at 2 s, a physics push)
  and a poison headcrab (`gvent_hc_template_1`) climbs out
  (`gvent_hc_scripted_climbout_1`). *Starts:* a player's look. *Alone:*
  yes once started. *Need:* Shared, host decides; whose look as
  `trigger_look`.
- **The monitor and Overwatch after the grenade.** Through the door,
  `patrol_preamble_conv_trigger_start` fires `monitor_begin` (the screen
  `monitor_screen_1` shows `monitor_camera_1`; a captain, a charger and a
  grunt are made, `monitor_template_1`, and walk out with forced aim,
  `monitor_scripted_1` with `monitor_scripted_2`, `_3` and
  `_1_move_forward` as its further moves, which no output names; all
  removed 30 s later, with `monitor_remove_npcs_trigger`, NPCs only), starts
  `vcd_overwatch_post_grenade` on `speaker_overwatch` (a `ghost_speaker`)
  and ducks NPC footsteps until it ends. A look at the screen 2 s later
  plays `station_street_monitor` unless all three have died. The screen
  goes off when the charger's entrance starts. *Starts:* a place. *Alone:*
  yes (fixed). *Need:* the soldiers Shared, host decides (the captain's
  entry); the screen as `func_monitor` (it shows a fixed camera, so the
  same picture for both); the scene Shared, host decides its start, its
  voice Each game alone (`ghost_speaker`).
- **The Combine shield.** Hacking the switch box
  (`2_11128_cshield_station_hack_plug`) plays `2_11128_cshield_station_1`'s
  opening; when it ends a button is offered
  (`2_11128_cshield_station_handpose`). Posing a finger on it presses
  `2_11128_cshield_station_prop_button` and fires
  `2_11128_cshield_station_relay_button_pressed`: the status light goes
  red, the fence powers down (`cfence_relay_disable`, then
  `2_11145_cfence_relay_disable`: `2_11145_cfence_barrier_brush` off,
  pillars dark) and the next trigger saves
  (`cfence_save_after_shutdown`). `2_11145_cfence_relay_enable`: nothing
  fires it. *Starts:* a player's hack, then a player's hand. *Alone:* yes
  once pressed. *Need:* the hack and press Shared, a player causes it
  (`prop_handpose`, Question 29); the fence Shared, host decides
  (`func_combine_barrier`).
- **The charger's entrance.** `charger_trigger_begin` turns on the toner
  port (`power_stake_1_start`), turns the screen off and fires
  `charger_intro_begin`: a charger is made (`charger_intro_template_1`) and
  plays `charger_intro_seq` looking at `!player`; its script events
  break a window (`charger_window_break`: a crate breaks, two physics
  pushes) and kick a door open (`charger_door_kick_open`: two pushes, the
  door unlocked, the hurt trigger on for 0.2 s). Its shield is forced up
  for 6 s after. `charger_intro_logic_fire_enable` and `_disable`: nothing
  fires them. `charger_nav_block` keeps NPCs out of the next room until a
  player walks in (`charger_nav_block_trigger_remove`). *Starts:* a place.
  *Alone:* yes (fixed sequence). *Need:* Shared, host decides; who it looks
  at is Question 3; the door's hurt hits whoever stands there in the
  host's game (`trigger_hurt`).
- **The toner puzzle and the Combine door.** The port (`power_stake_1_start`)
  sits behind an electrical panel's door (`electrical_panel_1_door`, a
  physics door a hand swings; the `prop_handpose` beside it sends `Use` to
  `electrical_panel_3_door`, which the map doesn't have) and feeds six paths and three junctions
  (`toner_path_1` to `_6`). The third path's power runs the hallway sparks;
  power reaching the sixth fires `toner_path_6_complete`: the port is
  complete, the wire glows, three sparks, and 2 s later
  `2_11335_combine_door_open_relay` opens `2_11335_door_prop` and unblocks
  the nav. `2_11335_combine_door_close_relay`, `_close_stuck_relay`,
  `_open_stuck_relay`, `toner_path_6_relay_debug`: nothing fires them. A
  Combine locker beside it (`2_8797_combine_locker`, hacked at
  `2_8797_locker_hack_plug`) gives items
  (`toner_combine_locker_item_template`). *Starts:* a player's multitool.
  *Alone:* yes once solved; the sparks no (random). *Need:* Shared, a
  player causes it (`info_hlvr_toner_*`); the door Shared, host decides.
- **The toner alarm.** A wrong path (`toner_path_alarm_1`) powers an
  alarm: its sound, Russell's `station_street_puzzle_alarm`, and 2.2 s
  later a charger who walks over to look (`toner_trap_alarm_template_1`,
  `toner_trap_alarm_schedule_1`, `CHARGERINVESTIGATES`). It also turns off
  the exit save (`toner_trap_exit_save`) until that charger dies.
  `toner_trap_alarm_timer_timeout_1` breaks the alarm 10 s after power
  (sound stops, two breaks, sparks) unless the power is taken away first.
  `test_alarm_on` and `test_alarm_off`: nothing fires them. *Starts:* a
  player's multitool. *Alone:* yes once powered. *Need:* the path Shared, a
  player causes it; the alarm and the charger Shared, host decides.
- **The patrol room.** `patrol_trigger_spawn` makes two grunts
  (`patrol_template_1`) blind to the player (`SetPatrolBlind`);
  `patrol_trigger_seq_start_search` starts their search (`patrol_begin_seq`:
  `patrol_seq_1`, `patrol_seq_2`, aiming and firing by script events), and
  `patrol_trigger_seq_cancel` ends the blindness. Finding a player or the
  blindness broken fires `patrol_cancel_OnFoundEnemy_1` or `_2` (the
  sequence ends, the grunt joins `station_squad_1` 3 s later) and starts
  `patrol_combat_timer_1`: if both die before it ends
  (`patrol_combat_counter_1`, `patrol_combat_timer_ended_1` `OnFalse`),
  `patrol_combat_reinforce_template_1` makes a charger and a grunt who run
  in (`station_soldier_aiscripted_3`, `_4`); after it, nothing more comes. `patrol_seq_cancel_all`:
  nothing fires it. Items in the room (`patrol_room_items_template`).
  *Starts:* places, a soldier seeing a player. *Alone:* no: when they see
  whom depends on both players. *Need:* Shared, host decides (Question 1).
- **The station exit.** `station_exit_trigger_combat_1` makes two manhacks
  (`station_exit_manhack_template_1`) with music and Overwatch's
  announcement; their two deaths (`station_exit_manhack_counter_1`) or
  the next trigger (`station_exit_trigger_combat_2`) fire
  `station_exit_relay_spawn_soldiers`: a captain and a charger run in
  (`station_exit_soldier_npc_script_1`, `_2`) and `station_exit_soldier_timer_1`
  starts; if both die before it ends (`station_exit_soldier_counter_1`,
  `station_exit_soldier_timer_ended_1` `OnFalse`), a grunt comes too
  (`station_exit_soldier_npc_script_3`); after it, none. Walking on toward
  the street (`station_exit_trigger_cancel_extra_spawn`) cancels the extra
  one. Four deaths, five with the grunt (`station_exit_all_dead`), end the
  music. Two triggers switch the
  captain's and grunt's tactical variant (3, then 0). *Starts:* places,
  kills, a timer. *Alone:* no (a timer racing the players' kills). *Need:*
  Shared, host decides; the music Each game alone.
- **The street and the cables.** Coming up (`skybox_trigger_enable_street_view`)
  makes the five cables over the street (`cable_template`: `cable_a` to
  `cable_e`, `npc_furniture`). `snd_music_ext_vault_start_trigger` fires
  `substation_start_idle` (`ss_cable_idle_a` to `_e`; each loop alternates
  with `ss_cable_idle_a_second_half` to `_e_second_half` through
  `alternating_idle_relay`, `branch_idles`). `snd_music_ext_vault_pulse_trigger`
  turns on `cables_pulse_timer` and 10 s later fires
  `substation_trigger_pulse`: `relay_cable_pulse` (the pulse particles,
  `fx_pulse_*`), `@snd_start_pulse_relay` (the pulse and blast sounds),
  `ss_cable_pulse_a` to `_e` where `cable_pulse_*_isConnected` holds, and
  the idles again 12 s later; the timer repeats it. *Starts:* places, a
  timer. *Alone:* no: the first pulse waits on a player's place. *Need:*
  the cables Shared, host decides (`npc_furniture`); the sounds and
  particles Each game alone.
- **The substation, not reached here.** The map holds a copy of
  `a3_hotel_street`'s substation at the same place (z 720 to 1280; the
  hotel street's pod `@pod_shell` is at 2157 -784 720, and this copy's
  `cables_cut` names it and `@relay_lower_pod`, which this map doesn't
  have). Its five cable bolts sit behind shields
  (`3013_256_200_cable_exploder_shield` to `_204_`) that only
  `3013_256_200_relay_open` to `_204_relay_open` open, fired only by the
  casing relays (`substation_casing_*_open`) that only
  `relay_debug_inputopenall` fires. So `3013_256_200_relay_ondestroy` to
  `_204_relay_ondestroy`, `substation_onbreak_*`, `ss_break_cable_a` to
  `_e`, `substation_cut_counter`, `cables_cut`,
  `cables_any_cut_overwatch_relay`, `console_hint_controls_hint_success`
  and the hose pickers aren't reached in play here; `ss_cable_static_a` to
  `_e` and `ss_cable_prepare_a` to `_e` (`substation_start_static`,
  `substation_hack_started` and `substation_hack_counter`, whose only
  callers are commented out), `console_hint_controls_hint_delay` and the
  casing close relays: nothing fires them. The substation's own triggers
  (`player_radio_substation_trigger_arrive`, `_trigger_controls`,
  `player_radio_substation_enter_trigger` and its
  `player_radio_substation_enter_delay`, `substation_save_before_vort_trigger`,
  `substation_power_snd_ambient_temp_trigger`) are inside it, where a
  player doesn't go in this map. *Starts:* nothing in play (only the
  makers' `relay_debug_inputopenall`). *Need:* none here; chapter 5's part covers
  the hotel street's substation.
- **Russell on the street.** `player_radio_look_hotel_trigger`
  (`alyx_russell_see_hotel`), looks at the substation and its cables
  (`player_radio_look_substation_trigger`, `_cables_trigger`), and near the
  street elevator `player_radio_substation_hint_2_trigger` turns on
  `player_radio_substation_hint_2_timer` (`russell_cant_use_elevator_hint_2`
  once), unless the player has walked on
  (`player_radio_substation_hint_2_trigger_cancel`). Each line turns the
  others off for 5 to 20 s (`player_radio_street_disable_triggers`,
  `_enable_triggers`, `player_radio_substation_hint_2_timer_allowEnable`).
  *Starts:* places, looks, a timer. *Need:* Per player (Question 43).
- **The crows.** A trigger at 1728 768 -152 makes three crows on a roof
  (`crow_template_1`) and plays an Overwatch alert; a trigger at 1888 48
  79 fires `crow_relay_fly_away`, which turns on `crow_counter_timer`: each
  tick sends the three to their air hints (`crow_hint_fly_to_1` to `_3`),
  until `crow_counter` reaches 3 (each crow adds on `OnDeath` and on
  `OnKilled`). A trigger by the hints (crows only, `crow_filter`) removes
  them. *Starts:* places, a timer. *Alone:* yes once started; a shot crow
  no. *Need:* Shared, host decides (`npc_crow`); Question 8.
- **The cars.** Three wrecks on the street (`3226_64_*`, a sedan;
  `3226_65_*`, a van; `3226_66_*`, a second sedan): a shot breaks a window
  (`SetBodyGroup break`), bounces a headlight, grille or bonnet and steps
  its damage (`*_counter`, `*_case`), or makes a tyre flinch (flat or not,
  `*_tire_anim_logic`); the van's bumper falls free. The scripted parts:
  `3226_64_car_headlight_left` and `_right`, `3226_64_car_front_grille`,
  `3226_64_car_bonnet`, `3226_64_132_car_sedan_01_tire` to
  `3226_64_135_car_sedan_01_tire`; `3226_65_van_headlight_left` and
  `_right`, `3226_65_van_front_grille`, `3226_65_van_hood`,
  `3226_65_van_left_front_tyre`, `_left_rear_tyre`, `_right_front_tyre`,
  `_right_rear_tyre`; `3226_66_car_headlight_left` and `_right`,
  `3226_66_car_front_grille`, `3226_66_car_bonnet`,
  `3226_66_137_car_sedan_a03_tire` to `3226_66_140_car_sedan_a03_tire`. A
  flat palm on a
  steering wheel sounds the horn while held (`3226_64_snd_car_horn`,
  `3226_65_snd_van_horn`, `3226_66_snd_car_horn`); the first sedan's
  boot opens by its handle. *Starts:* a player's shot or hand. *Alone:*
  yes, given the same hits. *Need:* Shared, a player causes it: the props'
  bodygroups and animations (`prop_dynamic`, `prop_physics`); the horn is a
  sound the other player hears (`prop_handpose`).
- **The hotel window and the level change (the end).** A sliding window
  (`2860_window_sliding1`, a `func_physbox`) moves by a hand on its handle
  (`prop_handpose`); while it is open, `2860_window_sliding_trigger` turns
  on a traversal modifier so a player can climb through. Inside,
  `achievement_trigger` fires `achievement_reach_hotel`, and the
  `trigger_changelevel` at 1252 -1380 136 (on from the start, no name,
  landmark `landmark_hotel_street_entrance` inside it: stand) goes to
  `a3_hotel_lobby_basement`; `traversal_interrupt_trigger` stops a
  teleport there. *Starts:* a player's hand, then a place. *Alone:* yes
  once open. *Need:* the window Shared, a player causes it (`func_physbox`);
  the level change Shared, host decides (`trigger_changelevel`); the
  achievement Per player.
- **Nothing fires them in play:** the relays named above as unfired, and
  `1415_3_relay_remove_zombie_window`, `1415_4_relay_remove_zombie_window`
  (windows a zombie body was meant to break). Two `prop_handpose`s by the
  shield station send `Use` to `drawer_2`, which the map doesn't have.
  *Starts:* nothing. *Need:* none.

## Chapter 5: The Northern Star

Four maps, the hotel. Level changes: two need firing but have no name
(`a3_hotel_lobby_basement`, `a3_hotel_underground_pit`); the other two
stand. Checkpoints: 4, 7, 6 and 8. **Enemies:** poison and runner headcrabs
throughout (an `npc_maker` of 37 poison headcrabs in
`a3_hotel_interior_rooftop`), zombies, Revivers (`prop_reviver_heart` in
three maps), and in `a3_hotel_street` Combine soldiers (6 grunts, 4
captains, 2 chargers) and 2 manhacks. **Puzzles:** wire puzzles, sphere
trace and point-match hacks, crafting stations, `func_button`s, 2
batteries; the piano (`a3_hotel_lobby_basement`); electrified wire traps
(`a3_hotel_street`, HM-287: not water). Xen bloaters (17, 9) and grenade plants. The SMG
(`item_hlvr_weapon_rapidfire`) is found in `a3_hotel_interior_rooftop`,
trip mines in `a3_hotel_street`. 10 traversal points in
`a3_hotel_interior_rooftop`. **Not shared yet:** Revivers, the headcrab
variants, Combine soldiers, manhacks, Xen plants, the piano, electrified
wire traps; the unnamed triggers need a stand place. (The SMG is a found weapon
for everyone since HM-91, not yet run.)

### What co-op needs here (HM-291: the lobby and the pit)

The first half of chapter 5, `a3_hotel_lobby_basement` and
`a3_hotel_underground_pit`, one-off scripted events in about the order a
player meets them, in the same shape as chapter 4's part (*Starts*,
*Alone*, *Need*; the Need values of
[coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 5`
names for these two maps (their `SCRIPTED` lines: 42 and 114 names) is
listed under its event, by name or by a range (`combine_grate_1` to
`combine_grate_18`). Found with `tools/entlump.py` (the wiring, templates
included), `tools/randomlogic.py` (what is random), `tools/storycues.py`
and `tools/campaign.py` (starts, level changes, saves). No route runs
these maps yet, so *Alone* rests on the wiring. Each class is covered in
general by its entry in coop-requirements.md (chapters 1 to 3's, or
chapters 4 to 6's kind entries, HM-286 to HM-289); the short list there
("Chapter 5") points back here. "Nothing fires it" means no output in the
map's wiring, templates included, names it; "not in the map" means an
output names an entity the map doesn't have. Spawnflags are read as
coop-requirements.md's "Map logic and scripted machinery (HM-287)" says.
Design questions are marked **Question:**; a number is one already in
"Design questions for chapters 1 to 3", and a new one is left for HM-294
to number. The second half (`a3_hotel_interior_rooftop`,
`a3_hotel_street`) is HM-292's.

**The same all through both maps.** Russell's lines (`player_radio_lobby`,
`player_radio_stairwell`, `player_radio_reviver`, `player_radio_underground`,
`player_radio_substation`: `point_player_speak`s on looks, places, hands
and deaths): the voice-line rules ("Sound and voice lines Alyx hears"),
Question 43. The music and sound triggers (`snd_music_*`, the soundscapes,
`snd_elec_closet_trigger_01`, the skylight toggles, the transition
sounds): Each game alone. The stair and tail triggers (unnamed
`trigger_multiple`s that set an NPC's `b_isonstairs_override`, and the
three filtered to a live reviver, `filter_reviver_alive`, that set its
`f_tail_compression`): Shared, host decides, as the NPC. The Xen plants'
touch triggers and the `point_lightmodifier`s by the reviver's lights:
their HM-287 entries. Pictures that drop off their hinge when grabbed
(`*_picture1`, `phys_hinge_local`), breakable toilets and taps by hand
pose: Shared, a player causes it, as chapters 1 to 3's entries say.

#### `a3_hotel_lobby_basement`

**How it starts.** `a3_station_street`'s window trigger keeps the player
where they stood, relative to `landmark_hotel_street_entrance` (1323 -1423
192), at the lobby's street window. Three `info_player_start`s: 1280 -1436
136 (the one flagged, under `2555_player_equp`, the `info_hlvr_equip_player`
a direct start is given), 1663 -1457 272 on the upper floor and 1729 -1947
-96 in the basement. At load the `logic_auto`s turn the maintenance light
off (`power_logic_disable_lights_on_spawn`), turn the basement health
station off (`health_station_reviver_1` `DisableCharger`), light both
power units' "no power" lamps, test the Combine locker's "start open"
branch (`417_591_start_open_branch`, start value 0: shut) and turn its
light off, turn `junction_5`'s light off, and stop the clown door's knob
being pulled with the gloves (`door_handle_break_prop_1`). The way back
(an unnamed `trigger_changelevel` to `a3_station_street` at 1176 -1416 160)
has flag 2 (no touch) and nothing fires it. **Fail states:** a seated
zombie, three poison headcrabs, five barnacles and the reviver
(`npc_headcrab_runner`; four in the map, one that fights) (their entries);
17 Xen bloaters (`xen_foliage_bloater`). **Blocks:** the elevator, which
won't move until the wire puzzle powers it; the shaft, climbed by its
ladder; the arena's three `arena_hcr_blocker`s until the reviver dies; and
the exit door, locked until a battery or the reviver's heart powers its
unit. It ends through that door.

- **The window and the interior pulse.** `snd_music_pulse_interrior_trigger`
  (at the window) turns on `74_164_snd_hotel_cable_pulse_deep_interior_timer`
  and fires `74_164_snd_hotel_cable_deep_interior_relay` 15 s later: the
  cables' deep pulse, its blast 11.6 s on, and the render curves.
  *Starts:* a place, then a timer. *Alone:* yes. *Need:* Each game alone
  (sound and render attributes).
- **The lobby entrance.** `lobby_combat_trigger_setup` (1215 -1448 136)
  makes `lobby_combat_template_setup_1` (the barnacle `lobby_barnacle_npc_1`,
  a dead Combine soldier in the bar holding `lobby_bar_combine_battery_1`)
  and `lobby_bar_hc_template_1` (a poison headcrab behind the bar, moved to
  its mark), and saves (`save_lobby_entrance`). `listener_lobby_barnacle`
  stops Russell mid-line when a barnacle grabs (HM-287's entry; the
  barnacle's death removes it). *Starts:* a place. *Alone:* yes. *Need:*
  Shared, host decides; the save as "Saves and checkpoints".
- **The bar headcrab.** A look at the bar (`lobby_bar_hc_trigger_look_start`)
  or, failing that, a place (`lobby_bar_hc_trigger_failsafe`, 1016 -888
  136; each removes the other) starts `lobby_bar_hc_script_climb_over_1`:
  the headcrab climbs over the bar with a fake push
  (`lobby_bar_hc_phys_explode_fakery_1`) and a sound. *Starts:* a look or
  a place. *Alone:* no: the look is one player's. *Need:* Shared, host
  decides (`scripted_sequence`); Question 4.
- **The bar battery.** `lobby_bar_combine_battery_trigger_enable` (848
  -888 136) turns on the battery's motion; if it falls into
  `lobby_bar_combine_battery_replace_trigger`, it is removed and
  `lobby_bar_combine_battery_replace_template` makes another. *Starts:* a
  place, a player's hands. *Need:* Shared, a player causes it
  (`item_hlvr_prop_battery` `interactas=lobby_battery`).
- **The lift power-down.** A look at the elevator
  (`lift_powerdown_look_trigger`) or a place (`lift_powerdown_trigger_failsafe`,
  1168 -1528 136; each removes the other) fires `lift_powerdown_relay_start`
  1.5 s later: it stops `lift_powerdown_reviver_searching_timer` (on from
  load, a searching sound every 6 to 12 s, random), makes
  `lift_powerdown_hcr_template` (a reviver, `lift_powerdown_hcr_npc`, plays
  `lift_powerdown_hcr_script_seq`, `rhc_ss_reviver_disable_elevator`; a
  painting drops; a zapped body flashes for 2 s), plays Russell's
  `hotel_see_elevator`, and removes `lift_powerdown_trigger_interrupt` (a
  `trigger_traversal_tp_interrupt` that stops a teleport into the
  elevator) 3 s later. When the sequence ends the reviver is removed and
  1.5 s later `lift_powerdown_fx_relay_power_down` turns the lobby's lights
  off (`power_logic_disable_lights`, `fromMapPlug_PowerOff`), turns the
  lift's status light red and drops debris and three headcrab bodies
  (`lift_powerdown_debris_hc_template_1`, removed 10 s later). *Starts:* a
  look or a place. *Alone:* no: the start is one player's; after it, yes
  (fixed delays). The searching sound: no (random). *Need:* the reviver,
  lights, status light and debris Shared, host decides; the searching
  sound Each game alone; Question 4.
- **The seated zombie.** `lobby_combat_trigger_start` (1032 -1336 135)
  makes `lobby_zombie_sit_template_1` (a zombie in a chair);
  `lobby_zombie_sit_trigger_activate` (1032 -1208 135) fires
  `lobby_zombie_sit_relay_activate`: it stands (`lobby_zombie_sit_seq_stand`)
  and the suitcase on it falls 2 s later. The same trigger fires
  `player_radio_lobby_look_breaker_box_hint` (`look_for_breaker_box` 120 s
  later, cancelled by entering the breaker room). The zombie's `OnDamaged`
  goes to `417_1595_logic_relay_spawning_zombie` (not in the map) and to
  `worldspawn`. *Starts:* places. *Alone:* yes. *Need:* Shared, host
  decides; the hint Per player (Question 43).
- **The railing zombie: not reached.** `lobby_zombie_railing_script_1`
  (a zombie tripping over the railing, a rail break and fall sounds)
  begins only when `lobby_combat_zombie_fall_template_1` makes its zombie,
  and nothing fires that template; `lobby_combat_zombie_fall_relay_begin`
  has no outputs. *Starts:* nothing. *Need:* none.
- **The piano.** `hlvr_piano`: the first play fires `piano_played_first_time`
  (`use_piano` 1 s later, once; it turns on `piano_played_followup` 4.8 s
  later for 20 s, so a second play then gives `use_piano_followup`).
  *Starts:* a player's hands. *Alone:* no. *Need:* the keys Shared, a
  player causes it (`hlvr_piano`); the lines Per player.
- **The breaker room.** `door_maintenance`'s first opening turns on the
  look `player_radio_lobby_breaker_trigger_enter` (`enter_breaker_room`,
  the context `entered_breaker_room`; a failsafe place does the same) and
  makes the room's items. Two electrical panels open by a hand pose
  (`electrical_panel_1_door`, `_3_door`). The Combine locker
  (`417_591_combine_locker`): its hack (`417_591_locker_hack_plug`, a
  sphere trace) opens it, lights it and makes a grenade. *Starts:* a
  player's hands. *Alone:* no. *Need:* Shared, a player causes it
  (`info_hlvr_holo_hacking_plug`, Question 29); lines Per player.
- **The breaker room's power unit.** `417_149_trigger_open_power_unit` (a
  player near) fires `417_149_powerunit_anim_open`: the unit opens, its
  battery slot (`417_149_powerunit_trigger_battery`, a `trigger_lerp_object`)
  and heart trigger turn on, and `417_149_powerunit_relay_start_hologram_delay`
  shows the battery hologram 2.5 s later; leaving closes it. A battery in
  the slot (`417_149_powerunit_relay_battery_inserted`) or a reviver's
  heart by it (`417_149_powerunit_relay_reviver_inserted`; out again:
  `417_149_powerunit_relay_reviver_removed`) powers the wire puzzle's first
  port (`power_stake_1_start` on and shown, its cable lit), sparks
  (`417_156` to `417_158`), and turns on `lift_power_hint_timer_1` and
  `lift_power_hint_timer_2` (sparks at the port every 2 to 7 and 2 to 9 s,
  random). Taking the heart out doesn't turn the port off. *Starts:* a
  place, a player's hands. *Alone:* no. *Need:* the unit and slot Shared,
  a player causes it (`item_hlvr_prop_battery`, `prop_reviver_heart`,
  `trigger_lerp_object`); the hint sparks Each game alone.
- **The wire puzzle.** From `power_stake_1_start`: `toner_path_1` (lights
  the port's far end, `start_breaker_room_toner`), `toner_path_2`
  (`wiring_commentary`, and turns on `trigger_elevator_no_power`),
  `path_2_panel` (a panel light), `toner_path_lights_1` (the lobby's
  lights on or off, `power_logic_enable_lights` and `_disable_lights`),
  `toner_path_4` (`timer_outlet`: sparks at an outlet every 3 to 7 s,
  random, while powered), `toner_path_6` (`toner_path_6_relay_power_on`:
  the breaker room solved: the second port `power_stake_2_start` on 1 s
  later, `power_stake_wire_path_hint_timer` on (sparks every 2 to 6 s,
  random), `trigger_elevator_no_power` removed, `breaker_room_solved`,
  sparks), `toner_path_9` (a junction light) and `toner_path_11` (from
  `power_stake_2_start`: `power_logic_enable_lift` 2.9 s later, which
  turns the status light green and fires `elev_power_on_relay`, unlocking
  the elevator's button; `elevator_toner_solved`). The second port is
  behind a painting (`hidden_panel_painting_prop`: used, it falls free and
  turns on `electrical_panel_2_handpose`; damage breaks it).
  `test_lift_button` (a copy of path 11's outputs) and
  `power_logic_disable_lift`: nothing fires them. *Starts:* a player's
  multitool. *Alone:* no. *Need:* the paths Shared, a player causes it
  (`info_hlvr_toner_*`); the lights Shared, host decides; random sparks
  Each game alone; lines Per player.
- **The elevator's fall.** Before path 11, a press on `elev_button_floor_1`
  (a locked `func_physical_button`) fires `trigger_elevator_no_power`
  (once path 2 has turned it on: `check_elevator_early`). Unlocked, its
  press fires `elev_start_relay` (once): 5 s later the car (`elev_base_ent`,
  a `func_tracktrain` from `elev_path_start`, z 616) falls the shaft past
  the lobby to `elev_path_end` (z 24) with break sounds, sparks and a dead
  passenger (`elev_passenger`, `elev_passenger_hat`); at the bottom it
  crashes, the passenger goes, and 4 s later the lobby door opens
  (`elev_door_floor_1`, its clip removed) and `use_ladder` is looked for
  between 3.1 and 6.1 s. Nobody rides it (no anchor trigger). The car's
  zombie (`elev_zombie_template`) is commented out, so `elev_zombie_npc`,
  `elev_zombie_act_busy` and the upstairs trigger that kills it are left
  with nothing to act on; `elev_teleport_helper` is not in the map;
  `elev_button_floor_2` and `elev_logic_disable_on_start` have no outputs.
  *Starts:* a player's press. *Alone:* no: the press is one player's;
  after it, yes (fixed delays). *Need:* the car and door Shared, host
  decides (`func_tracktrain`); the press Shared, a player causes it
  (`func_physical_button`).
- **The shaft ladder.** `shaft_ladder_enable_trigger` (the shaft's foot,
  928 -1488 136) turns on nine hand holds (`shaft_ladder_handpose`), the
  traversal modifier (`shaft_ladder_traversal_trigger`) and a teleport
  magnet (`shaft_tp_magnet`); `shaft_ladder_disable_trigger` at the top
  turns the holds and the modifier off again, `shaft_tp_magnet_disable`
  the magnet. A look up the shaft (`hint_jump_shaft`) fires
  `417_1792_hint_jump_delay` (a jump hint 4 s later, ended on leaving).
  `417_1792_hint_mantle_delay`, `417_1792_hint_stand_delay` and
  `417_1792_hint_crouch_delay`: nothing fires them. The top (a trigger at 1040 -1472 272) saves
  (`save_exit_lift`), turns off two invalid-teleport volumes and makes the
  breakroom's items. *Starts:* places, a look. *Alone:* no: one player's
  feet turn the ladder on and off for both. *Need:* the holds and modifier
  Shared, host decides; the hint Per player (`point_instructor_event`).
  **Question (new):** the first player to reach the top turns the
  ladder's holds off while the other may still be below; turn them off
  only when both are up?
- **Upstairs (the Xen floor).** Looks (`bloater_intro_trigger_look`,
  `xen_pustule_intro`, removed when a bathroom bloater bursts;
  `trigger_mattress_man` then `trigger_mattress_man_close`), hand touches
  (`trigger_sharp`, `trigger_tentacle`, filtered to hands: `touch_xen_spike`,
  `touch_blue_xen`), places (`xen_foliage_smell`, the elevator top's
  `xen_foliage_elevator_top`), and the clown door's knob (a hand pose
  frees it: a sound and `clown_door_knob`, once). Items by place
  (`locker_room_items_template`, `upstairs_breakroom_items_template_2`).
  *Starts:* looks, hands, places. *Need:* lines Per player; the knob
  Shared, a player causes it (`carry_type_1h_rigid`).
- **The ceiling headcrabs.** A trigger at 1344 -1856 408 makes
  `apt_hall_bhc_template_1`: two poison headcrabs drop through the
  ceiling (dust, a break sound) and walk to a mark; when both die
  (`apt_hall_bhc_counter`, max 2) Alyx's `convo_xen_foliage_touching_cancer`
  plays 3 s later. `door302`'s opening fires `zombie_wallhole_stop_relay`
  (not in the map). *Starts:* a place. *Alone:* yes, once spawned. *Need:*
  Shared, host decides; the line Per player.
- **The drop to the basement.** A trigger at 1720 -1664 336 removes
  `hall_tp_blocker_1`; one at 1616 -1584 260 makes the drop's items and
  removes the fallen car's model (`elev_prop`). Below,
  `base_dropdown_setup_trigger` (1672 -1640 64) turns on
  `hint_reviver_1_refire_timer` (a reviver's call every 8 to 16 s, random),
  makes two barnacles (`base_dropdown_template_1`) and items; a trigger
  at 1672 -1663 -32 drops one barnacle's tongue and turns on
  `listener_steal_grenade` (`snatch_grenade`, HM-287); one at 1580 -1540
  -32 saves (`save_basement_entrance`). Two Xen grenade plants
  (`xen_foliage_grenade_spawner`). *Starts:* places. *Alone:* yes, but the
  call timer (random). *Need:* Shared, host decides; the call Each game
  alone. The drop is one way: Question 12 (a way back that shuts).
- **The reviver in the vent.** `vent_trigger_start` (1552 -2048 -96) and
  then `vent_hall_trigger_start` (1144 -1832 -96) start `vent_fx_train`, an
  invisible `func_tracktrain`, along the vent above the corridor: crawl
  sounds and particles (`vent_fx_relay_start`, `vent_fx_relay_stop`),
  screeches, dents in the vent panels in turn, two vent covers knocked
  loose (`hcr_vent_phys_prop_1`, `_2`, their constraints broken), and
  Russell's `first_reviver_intro` and its follow-up. On the way,
  `hint_reviver_1_trigger_disable` stops the call timer and makes a
  zombie's body's items (`basement_zombie_template_1`). *Starts:* places.
  *Alone:* yes once started (a fixed path and fixed speeds). *Need:* the
  train's start Shared, host decides; the covers Shared, host decides
  (`prop_physics`); sounds, particles and dents Each game alone.
- **The first reviver.** `hcr_vent_intro_setup_trigger` (1218 -1656 -32)
  makes `hcr_intro_vent_template_setup` (the reviver `hcr_intro_vent_unit`,
  moved to its mark). `hcr_vent_intro_trigger` (1080 -1272 -96) fires
  `hcr_intro_vent_relay_begin`: the reviver drops from the ceiling vent
  (`hcr_intro_vent_seq_drop`, `rhc_ss_intro_vent_drop`), a vent cover
  falls, sparks (a template, gone after 1 s), music, `alyx_startled`, and
  `listener_heart_pickup` turns on. At the drop's end the scripted reviver
  is removed and `hcr_intro_combat_template_1` makes the one that fights
  (`hcr_intro_combat_unit`), holding in
  `hcr_intro_combat_wait_scripted_sequence` until
  `hcr_intro_combat_enemyfinder` finds a player. `trigger_arena_save`
  saves. Its death removes the three `arena_hcr_blocker`s, saves 2 s later,
  stops the music and plays `first_reviver_killed`. A heart that falls out
  of reach is replaced (`hcr_heart_invalid_pos_trigger`, the
  `prop_reviver_heart` entry). *Starts:* places, then a player seen.
  *Alone:* no (a fight). *Need:* Shared, host decides
  (`npc_headcrab_runner`, `npc_enemyfinder`); Question 1; the heart
  Shared, a player causes it.
- **The exit door and its power unit (the end).** As the breaker room's
  unit (`12_3451_*`): a battery (`12_3451_powerunit_relay_battery_inserted`)
  or the heart (`12_3451_powerunit_relay_reviver_inserted`; its hologram
  `12_3451_powerunit_relay_start_hologram_delay`) turns on the health
  station 1 s later, lights the door's cables, fires
  `achievement_battery_override`, removes `hcr_door_exit_clip`, and 1 s
  later `12_1473_dlock_1_unlock` opens the door (`12_1473_dlock_1_door`,
  its light green). Taking the heart out
  (`12_3451_powerunit_relay_reviver_removed`) turns all of that off and
  shuts the door (`12_1473_dlock_1_lock`). Past it, the unnamed
  `trigger_changelevel` at 1376 -1152 -96 (on from load,
  `landmark_hotel_lobbybasement_pit` outside it: stand in its box) goes to
  `a3_hotel_underground_pit`; `traversal_interrupt_trigger` stops a
  teleport there. *Starts:* a player's hands, then a place. *Alone:* no.
  *Need:* the unit, heart and battery Shared, a player causes it; the
  door, cables and clip Shared, host decides; the health station
  Question 27; the achievement Per player (`logic_achievement`); the level
  change Shared, host decides. **Question (new):** a player who takes the
  heart back out shuts the door on the other player beyond it.
- **Nothing fires them in play:** the relays named above as unfired, and
  the trailer shot (`trailer_setup`, `trailer_spawn_reviver`,
  `trailer_teleport_player_to_shot_start`, `trailer_template_setup_entities`,
  `trailer_template_reviver_1`). The `npc_bullseye` `grenade_reward_bullseye_1`
  makes a body and pushes it when shot (`grenade_reward_template_1`): a
  player's shot, Shared, host decides. *Starts:* nothing, but the
  bullseye (a shot). *Need:* none for the unfired.

#### `a3_hotel_underground_pit`

**How it starts.** The lobby's trigger keeps the player where they stood,
relative to `landmark_hotel_lobbybasement_pit` (1445 -1084 -72), in the
corridor past the exit door; `save_start` (a `trigger_autosave`) saves
there. Two `info_player_start`s: 1444 -1160 -96 (the one flagged; an
`info_hlvr_equip_player` stands at 1532 -1290 -12) and 1698 -1169 -80. At
load the `logic_auto`s make the substation's five cables
(`cable_template`: `cable_a` to `cable_e`, `npc_furniture`, with their
sequences), block the revived zombie's way (`revived_zombie_blocker`),
unblock the arena's (`hcr_escape_nav_blocker`), turn one arena light off,
test the lockers' and doors' "start open" branches, and 3 s later give the
hanging zombie its items and turn on its grenade trigger. The way back (an
unnamed `trigger_changelevel` to the lobby at 1360 -1096 -240) starts off
and nothing turns it on. **Fail states:** seven zombies (one the reviver
brings back), four poison headcrabs, a barnacle and two revivers (their
entries); the elevator's crush (`2_203_elev_trigger_hurt_crush`, a
`trigger_hurt` on the car, on from the first call until the car reaches
the bottom); falls into the pit. **Blocks:** the reviver's door
(`hcr_door_rotating`, locked until the reviver runs through it), the Xen
grenade door, the ledge's hacked door and the pit gate, the elevator
(no power until a battery or a heart is in its unit), and, once the car
has gone up, `pitblocker`. It ends in the hotel's upper floor.

- **The basement zombies.** `basement_setup_trigger` (1663 -1240 -96) fires
  `basement_setup_relay`: `basement_zombie_template` (`basement_zombie_1`
  to `_3`, which search with `basement_zombie_act_busy` when they lose
  their enemy, and the barnacle `underground_barnacle_droppy_1`),
  `basement_zombie_template_4` (`basement_zombie_4`, lying as a ragdoll:
  `basement_zombie_4_trigger_stand` or a player's damage fires
  `basement_zombie_relay_4`, `StopTemporaryRagdollAndSetEnemy` `!player`),
  and `basement_zombie_upper_template_1` (a zombie pounding a door,
  `basement_zombie_upper_seq_door_push_1`, until
  `basement_zombie_upper_finder_1`, turned on by a trigger at 1736 -1228
  -16, finds a player). *Starts:* places, a player seen or a hit. *Alone:*
  no (fights). *Need:* Shared, host decides; Question 1, Question 2 (the
  `!player` enemy).
- **The ledge.** `wood_beam_1_trigger` creaks a beam; the two
  `trigger_traversal_modifier_to_line`s fire `ledgecrows_flyaway_relay` and
  `_timer`, not in the map. *Starts:* places. *Need:* the creak Each game
  alone; the line
  modifiers their HM-287 entry.
- **The hanging zombie.** `2_7999_dangly_zombie` (a `prop_ragdoll`) hangs
  through four ceiling tiles by a `phys_ragdollconstraint`, a grenade on
  it. Damage to a tile or to its body (`2_7999_dangly_ragdoll_jiggery_pokery`,
  a `func_breakable`), or the grenade taken off it
  (`2_7999_dangly_zombie_trigger_grenade_removal`), fires
  `2_7999_dangly_zombie_relay_wake`: the constraint breaks, the tiles fall
  (removed 20 s later), dust and a sound. The basement saves also kill
  `dangly_zombie` (not in the map). *Starts:* a player's shot or hands.
  *Alone:* no. *Need:* the wake Shared, a player causes it; the body's
  fall each game's physics (docs/research/chapter.md, "Not treated").
- **The Xen grenade door.** Two `prop_physics` by the door break (a
  grenade, a shot) and fire `xen_grenade_puzzle_relay_explode`: the door
  unlocks and swings open away from a chair, and
  `xen_grenade_puzzle_trigger_crate_swap` turns on (it swaps an unbreakable
  crate for a breakable one). A Xen grenade plant grows nearby
  (`2_4655_xen_grenade_spawner`). *Starts:* a player's grenade or shot.
  *Alone:* no. *Need:* Shared, a player causes it; Question 4.
- **The lockers.** `2_4255_combine_locker` (hack: items),
  `1962_combine_locker` (by the substation: items), `1761_combine_locker`
  (starts hacked and open, `1761_start_open_branch` true). *Starts:* a
  player's hack. *Need:* Shared, a player causes it (Question 29).
- **The ledge door and the pit gate.** `2_5425_door_hack_plug` on
  `2_5425_door_hack_prop`: the door opens, the ledge saves
  (`save_basement_ledge`), the look `player_radio_underground_trigger_see_elevator`
  turns on 5 s later, and 1 s later `pitgate_open_relay` fires
  `combine_grate_relay_open`: `combine_grate_1` to `combine_grate_18` open
  in a ripple over 1.9 s, a light shaft comes on. *Starts:* a player's
  hack. *Alone:* no. *Need:* the hack Shared, a player causes it
  (Question 29); the grates Shared, host decides (`prop_dynamic`).
  `combine_grate_relay_open_instant`: nothing fires it.
- **The reviver and the zombie in the chair.** Going down, a trigger at
  1956 -1152 -372 stops the vault music, removes `basement_zombie_upper_1`
  and fires `logic_relay_setup_prefab`: `template_npcs` makes
  `npc_zombie_unit` (head off, health 9999, `filter_invuln`), the reviver
  `npc_hcr_unit` (health 9999) and `npc_chair_unit` (a reviver strapped in
  a chair, `npc_furniture`), sets them in `seq_attract`, and 0.1 s later
  gives the zombie `SetReviverIntro`. On the way, `snd_hcr_idle_timer`
  (10 to 25 s, random) and then `snd_hcr_idle_timer_nearby` (3 to 6 s)
  play its calls. A look at it (`trigger_end_attract`) or a player's hit
  on it fires `logic_relay_end_attract`: `seq_attract` plays, music,
  `second_reviver_encounter`, and `trigger_begin_revival` turns on; walking
  into it (1504 -1575 -559) fires `logic_relay_begin_revival`:
  `seq_zombie_hcr_begin_revive` (the reviver, the zombie and the chair
  together): the reviver revives the zombie (`ForceRevive`), a push
  knocks things back, `second_reviver_enter_zombie`; the chair is swapped
  for a physics one (`npc_chair_unit_physics_template`), and the zombie
  walks off (`npc_zombie_unit_scripted`, an `aiscripted_schedule`). The
  reviver's `OnReviverEscape` starts `seq_hcr_escape_to_arena`: pushes, and
  on its event `hcr_door_relay_unlock` (a pipe falls free, the door
  unlocks and is blown open); at its end the reviver is removed,
  `vent_fx_train` carries its crawl sounds and particles along the vent,
  the game saves, items, `hc_arena_trigger_start` turns on, the revived
  zombie's way opens, `hc_arena_combat_setup_template` makes
  `hcr_escape_unit` (in `seq_hcr_enter_arena`), the zombies stop searching,
  and the hanging zombie's body goes. *Starts:* a place, a look or a
  player's shot, a place. *Alone:* no. *Need:* Shared, host decides
  (`scripted_sequence`, `npc_headcrab_runner`, `npc_zombie`
  `revivable=true`); the calls Each game alone; Question 4 and 13.
- **The arena.** `hc_arena_trigger_start` (1656 -1560 -560) fires
  `hc_arena_combat_vent_break_relay`: the reviver bursts out of the vent
  (`seq_hcr_enter_arena`), the vent cover flies, sparks and dust, an arena
  light turns on, music. Two `save_basement` triggers save. When a player
  runs out of ammo in the arena (`hcr_outofammo_trigger_1`, `_2`,
  `trigger_player_out_of_ammo`), `hcr_outofammo_template_1` makes three
  clips; picking one up turns the triggers back on. The reviver's death
  saves (`save_basement_post_reviver`) and plays `second_reviver_killed`;
  its heart is replaced if it falls out of reach.
  `test_arena_intro`, `debug_trigger_setup_prefab` and
  `debug_trigger_vent_fx`: nothing fires or turns them on. *Starts:* a
  place, a player's ammo. *Alone:* no. *Need:* the fight Shared, host
  decides; the clips Shared, host decides (Questions 26 and 51: whose
  empty gun counts).
- **The poison headcrab room.** A trigger at 1675 -1041 -364 makes
  `bhc_room_template_1` (two headcrabs and one in a wall hole);
  `bhc_room_door_1`'s first opening plays `bhc_room_seq_wall_1` 1 s later
  (it hops out) and makes items. *Starts:* a place, a player's hand on
  the door. *Alone:* no. *Need:* Shared, host decides.
- **The elevator's power unit.** As the lobby's (`2_518_*`): a battery
  (`2_518_powerunit_relay_battery_inserted`) or the heart
  (`2_518_powerunit_relay_reviver_inserted`; hologram
  `2_518_powerunit_relay_start_hologram_delay`) fires `2_203_elev_power_up`
  1 s later: the call box's light goes green, the car is powered, and the
  first time `2_203_elev_button_floor_1_open_box` opens the switch box
  (`2_203_elevator_switch_box`) and unlocks its button 2.9 s later. Taking
  the heart out (`2_518_powerunit_relay_reviver_removed`) fires
  `2_203_elev_power_down`: no power, the button locked and red, and the
  car stops where it is. *Starts:* a player's hands. *Alone:* no. *Need:*
  Shared, a player causes it. **Question (new):** taking the heart out
  while the other player rides the car stops it in the shaft.
- **The elevator.** `2_203_elev_base_ent` (a `func_tracktrain`) waits at
  `2_203_elev_path_floor_start` (z 384). The call button
  (`2_203_elev_button_floor_1`, a `func_button` pressed by its hand pose;
  `2_203_prop_button` shows it) starts it, if powered (`2_203_elev_start_move`):
  sound, shake, the anchor trigger on, the crush trigger on, a spotlight 4
  s later. At the bottom (`2_203_elev_path_floor_1`, z -512) it stops, the
  door (`2_203_elev_anim_door`, a `prop_animinteractable`
  `combine_elevator_car`) unlocks, and `basement_trigger_cleanup` and
  `basement_elevator_ride_convo` turn on. Shutting the door by hand unlocks
  the inside button (`2_203_elev_button_elevator`, by its hand pose;
  `2_203_inside_elevator_button` shows it); pressed with the door shut and
  power on, the car rises to `2_203_elev_path_floor_2` (z 552). While it
  moves `2_203_elev_trigger_player_inside` anchors whoever is in it
  (`SetAnchorParent`), and the first player in turns on the shaft's clips
  (`2_203_elev_clip_while_moving`). On the way `basement_trigger_cleanup`
  removes the basement's zombies and `basement_elevator_ride_convo` plays
  `underground_dad_back` and the achievement (`achievement_escape_pit`) 2 s
  later. At the top it stops, the door unlocks, the clips go, and it
  never moves again. While it stands, sparks fall at random
  (`2_203_elev_fx_timer_random` into `2_203_elev_fx_case`). *Starts:* a
  player's presses and hands. *Alone:* no. *Need:* the car Shared, host
  decides (`func_tracktrain`); the buttons and door Shared, a player
  causes it (`func_button`, `prop_handpose`, `prop_animinteractable`); being
  carried and the shake Per player; the sparks Each game alone; the
  achievement Per player. **Question** (chapter 4's new one): leave with
  whoever is inside, or wait for both? Here the car never comes back
  down.
- **The pit blocker.** `trigger_pitblocker` (in the shaft at z 350, which
  the rising car carries a player through) turns on `pitblocker` and
  `vis_pitblocker` and fires `combine_grate_relay_close`: the grates shut
  and the way down is closed. *Starts:* a place. *Alone:* yes. *Need:*
  Shared, host decides; Question 12 (the first player shuts the way for
  the other).
- **The substation's cables, seen from below.** `ext_vault_pulse_trigger1`
  (the ledge) starts the vortigaunt sounds and 6 s later
  `cables_pulse_timer` and `substation_trigger_pulse`: each pulse fires
  `relay_cable_pulse` (the pulse effects), `@snd_start_pulse_relay`, the
  `ss_cable_pulse_a` to `ss_cable_pulse_e` sequences of the cables still
  joined, and 12 s later the other half of the idle loop
  (`alternating_idle_relay`, `ss_cable_idle_a_second_half` to
  `ss_cable_idle_e_second_half`). `substation_cable_trigger` starts
  `substation_start_idle` (`ss_cable_idle_a` to `ss_cable_idle_e`).
  `ext_vault_pulse_trigger` in the shaft changes the sounds. *Starts:*
  places, then a timer. *Alone:* yes once started (a fixed timer). *Need:*
  the cables Shared, host decides (`npc_furniture`, as chapter 4's street
  cables); sounds and effects Each game alone.
- **The substation (the top).** Russell's arrival lines
  (`player_radio_substation_trigger_arrive`, the look
  `player_radio_substation_trigger_controls`, and inside
  `player_radio_substation_enter_trigger` with
  `player_radio_substation_enter_delay`, 4 s), the place line
  `underground_below_substation`, items (`combine_locker_2_template`). The
  shields over the cables (`1646_256_200_cable_exploder_shield` to
  `1646_256_204_cable_exploder_shield`) open only by
  `1646_256_200_relay_open` to `1646_256_204_relay_open`, fired only by
  `substation_casing_a_open` to `_e_open`, fired only by
  `relay_debug_inputopenall`, which nothing fires. So cutting the cables
  (`1646_256_200_relay_ondestroy` to `1646_256_204_relay_ondestroy`, the
  bolts, `substation_cut_counter`, `cables_cut`, `cables_any_cut_overwatch_relay`,
  `console_hint_controls_hint_success`, the hoses, `ss_break_cable_a` to
  `ss_break_cable_e`, `substation_onbreak_*`) isn't reached here, nor
  `substation_save_before_vort_trigger`. `ss_cable_static_a` to
  `ss_cable_static_e` and `ss_cable_prepare_a` to `ss_cable_prepare_e`
  (`substation_start_static`, `substation_hack_started` and the hack
  counter, whose only callers are commented out) and
  `console_hint_controls_hint_delay`: nothing fires them. *Starts:* places,
  a look. *Need:* lines Per player; the cutting none here (HM-292 covers
  `a3_hotel_street`'s).
- **Back into the hotel.** A trigger at 1808 -1568 407 saves
  (`save_transition_to_interior`, 0.2 s), plays a zombie's sound and makes
  `hotel_reentry_npc_template_2` (a poison headcrab at its mark); one at
  1816 -1695 408 makes `hotel_reentry_npc_template_1` (a zombie, pushed by
  two blasts 1.5 s later) and starts `hotel_reentry_bhc_seq_intro` (the
  headcrab jumps through a door). A look at a body
  (`bathroom_zombie_trigger_shirtless`) plays `shirtless_zombie`; items by
  place (`item_template_spawn`). The crafting station (`586_crafting_station`)
  and the door hack `2041_door_hack_plug` on `2041_door_hack_prop`.
  *Starts:* places, a look, a player's hack. *Alone:* no. *Need:* the
  enemies Shared, host decides; the station Question 30; the hack
  Question 29.
- **The level change (the end).** Two unnamed `trigger_changelevel`s
  (1588 -1768 272 and 1624 -1864 408, on from load,
  `landmark_pit_hotel_interior` outside both: stand in a box) go to
  `a3_hotel_interior_rooftop`. *Starts:* a place. *Need:* Shared, host
  decides (`trigger_changelevel`).

### What co-op needs here (HM-292: the interior, the rooftop and the street)

The second half of chapter 5, `a3_hotel_interior_rooftop` and
`a3_hotel_street`, in the same shape as HM-291's part above (*Starts*,
*Alone*, *Need*), in about the order a player meets them. Every one-off
scripted entity that `tools/inventory.py --chapters 5` names for these two
maps (their `SCRIPTED` lines: 110 and 147 names) is listed under its event,
by name or by a pattern (`elevshaft_crab_*_seq`, `3296_64_*`). Found the
same way: `tools/entlump.py` (templates included), `tools/randomlogic.py`,
`tools/storycues.py` and `tools/campaign.py`. No route runs these maps, so
*Alone* rests on the wiring. "Nothing fires it" and "not in the map" mean
what they mean above. Design questions are marked **Question:** as above.
The chapter line's "an `npc_maker` of 37 poison headcrabs" is 37
`npc_maker`s of one poison headcrab each (`tools/campaign.py`, `MAKERS`),
plus 6 `npc_template_maker`s.

**The same all through both maps.** Russell's lines
(`player_radio_stairwell`, `player_radio_alley`, `player_radio_infestation`,
`player_radio_interior` in the hotel; `player_radio_substation`,
`player_radio_street`, `167_player_radio_courtyard` outside): the
voice-line rules, Question 43. Music and sound triggers (`snd_music_*`,
`@snd_music_*`, the soundscapes, the skylight toggles `122_*_snd_*_toggle_trigger`,
`substation_power_snd_ambient_temp_trigger`, the transition sounds): Each
game alone. The interior cable pulse: at load
`snd_music_pulse_deep_int_start` turns on
`216_177_snd_hotel_cable_pulse_deep_interior_timer` and fires
`216_177_snd_hotel_cable_deep_interior_relay` 10 s later; window and stair
triggers switch between it and the outside one
(`snd_music_ext_pulse_loop_start_relay`, `snd_music_int_pulse_loop_start_relay`
and their stop relays, `216_181_snd_hotel_cable_deep_interior_relay`,
`216_181_snd_hotel_cable_pulse_deep_interior_timer`): sounds and render
curves, Each game alone. The stair triggers (`bsp_stair_animgraph_trigger_*`)
and the place contexts (`trigger_multiple`s that add `playerat:car`,
`:van`, `:hut`, `:trash`, `:tunnel`, `:elevator`, `:apartment` to
`worldent` or `167_worldent`, neither in the map, so they do nothing): as
the NPC; none. Hint instructors (`*_hint_mantle_delay`,
`*_hint_jump_delay`, `*_hint_stand_delay`, `*_hint_crouch_delay` for
`351_16557`, `1308_3382` and `167_22760`, shown 4 s after a place):
Question 44. Pictures on hinges, toilets and taps by hand pose: Shared, a
player causes it, as above. Combine lockers with a "start open" branch:
Shared, a player causes it (the hack, Question 29); the items each one
makes, Shared, host decides.

#### `a3_hotel_interior_rooftop`

**How it starts.** The pit's two triggers keep the player where they
stood, relative to `landmark_pit_hotel_interior` (1504 -1808 464), in the
hotel's ground floor. Five `info_player_start`s: 1682 -1817 279 (flagged;
`info_hlvr_equip_player` at 1691 -1816 378), 1663 -1457 272, 1128 -1723
544, 1272 -1592 680 and 1885 -2416 836. At load the `logic_auto`s start
the Xen music and the interior pulse, light the three power units' "no
power" lamps, test the four lockers' "start open" branches, turn the
maintenance light off and set the teleport-invalid floors
(`setup_invalid_tp_locations`). `flashlight_fail_trigger_1` (1525 -1803
408, filtered to one class the dump doesn't name) sets what enters it to
brightness 0 a second later. The way back (an unnamed `trigger_changelevel`
to the pit at 1712 -1760 408) starts off and nothing turns it on.
**Fail states:** 14 zombies, 9 poison headcrabs from templates and 37 from
makers, 5 barnacles, 4 revivers (two that fight), 9 Xen bloaters (their
entries); `ledge_fall_trigger` (a `trigger_hurt` below the window ledge,
on once the crows come) and an unnamed `trigger_hurt` at 1140 -1420 328 (on
from load). **Blocks:** the shaft, climbed by its ladder; the infestation's
entrance door, locked behind the players after the lights go out; its exit
door, locked once a player is past it; the Combine fence on the area's
upper floor (`351_14301_cfence_barrier_brush`) until the lights go out; the
fence gate's padlock; the two power doors (`pdoor_1_door`, `pdoor_2_door`)
until hearts power them. It ends past `pdoor_1_door`.

- **The ground floor's Xen growth.** Touches (`trigger_sharp`,
  `trigger_tentacle`, filtered to hands), looks (`trigger_mattress_man`,
  then `trigger_mattress_man_close`; `bloater_intro_trigger_look`, removed
  when one of `7_8109_bloater_bathroom_1` to `7_8111_bloater_bathroom_1`
  bursts) and Russell's lines; `locker_room_items_template` by place.
  *Starts:* hands, looks, places. *Alone:* no (looks and touches are one
  player's). *Need:* lines Per player (Question 43); the bloaters their
  entry; the items Shared, host decides.
- **The hall headcrabs.** A trigger at 1344 -1856 408 makes
  `apt_hall_bhc_template_1` (two poison headcrabs drop from the ceiling with
  dust and a sound); when both die (`apt_hall_bhc_counter`) Russell's
  `convo_xen_foliage_touching_cancer`, 3 s later. *Starts:* a place, kills.
  *Alone:* no (fights). *Need:* Shared, host decides; the line Per player.
- **The shaft ladder.** `shaft_ladder_enable_trigger` (at the foot) turns on
  the nine `shaft_ladder_handpose`s, `shaft_ladder_traversal_trigger` and the
  teleport magnet `shaft_tp_magnet`; `shaft_ladder_disable_trigger` (at the
  top) turns the hand holds and the traversal off; `shaft_tp_magnet_disable`
  the magnet. *Starts:* places. *Alone:* yes. *Need:* Shared, host decides.
  **Question** (HM-291's new one, the lobby's ladder): the first player up
  turns the ladder off for the other.
- **The stair zombie and barnacles.** A trigger at 1096 -1336 544 makes
  `apt1_f2_zombie_stairs_template` (a zombie that walks down
  `apt1_f2_zombie_stairs_path_1`); `apt1_f2_barnacle_stairs_1` and `_2` hang
  over the stairs. *Starts:* a place. *Alone:* no. *Need:* Shared, host
  decides; Question 41 (the barnacles).
- **The window ledge and the crows.** A trigger at 1008 -1648 544 makes
  `ledgecrows_template` (`ledgecrows_crow1` to `_crow4`, made to like the
  player by `ledgecrows_like_player_relationship`, target `!player`) and
  turns on `ledge_fall_trigger`. One at 776 -1630 544 fires
  `ledgecrows_flyaway_relay` (each crow flies to its `ledgecrows_flyaway_node`
  0.1 to 1 s apart), turns on `ledgecrows_flyaway_timer` (which fires the
  relay again) and makes the three door zombies' templates
  (`1308_3253_point_template_zombie` to `_3255`). A filtered trigger at the
  far end removes each crow and counts it; at four the timer stops. The
  ledge's traversal triggers (`traversal_trigger`, `traversal_window_ledge_trigger`),
  a save (849 -1799 629) and the mantle hint (`1308_3382_hint_*_delay`).
  *Starts:* places. *Alone:* yes once started (fixed delays). *Need:* the
  crows Shared, host decides (`npc_crow`); Question 2 (the `!player`
  relationship); the fall Question 46.
- **The zombie party.** The sliding window (`window_sliding1`, a
  `func_physbox` with its glass, and its hand pose) sends `zombieparty_mic`
  `Enable` (not in the map); `zombieparty_window_state_trigger` turns the
  window's traversal on while the window is open, and
  `zombieparty_window_accessible` (`hl_vr_accessibility`) makes it slide
  easier in single-controller mode (Question 48). `zombieparty_toiletzombie_trigger`
  (894 -1354 608) unlocks and opens the toilet door 2 s later, makes
  `1308_3251_point_template_zombie` (its door-opening act,
  `1308_3251_scripted_sequence_zombie`, at 2.2 s) and fires
  `zombieparty_wake_all_relay` 3 s later: the three zombies pounding the
  boarded door (`1308_3253_scripted_sequence_zombie`,
  `1308_3254_scripted_sequence_zombie`, `1308_3255_scripted_sequence_zombie`, which also
  start when one is hurt) break through 0.4 to 1.4 s apart, and
  `prefab_zombie_arm_hole` (not in the map). A blast in the room
  (`zombieparty_explosion_detect`, `trigger_detect_explosion`) kills all
  three. The two boards on the door (`1308_3090_wooden_board`,
  `1308_3091_wooden_board`) creak when hit and, by a random pick
  (`1308_3090_relay_break_or_fall`, `PickRandom`), break or fall
  (`1308_3090_relay_removed_board`, `1308_3091_relay_removed_board`, their
  nails and constraints). A trigger at 956 -1324 608 removes
  `stairwell_clip_exploit_func_brush`; opening `door302` fires
  `zombie_wallhole_stop_relay` (not in the map). A dead headcrab lies in a
  toilet's cistern (`toiletflush_crab`, freed when the cistern breaks).
  *Starts:* a place, a hit, a blast. *Alone:* no (fights; the boards'
  pick is random). *Need:* the zombies Shared, host decides; the boards
  Shared, host decides (the host's pick); the window Shared, a player
  causes it (`func_physbox`).
- **The infestation's way in.** A trigger at 1208 -1584 736 makes
  `infest_intro_crab1_maker`'s and `infest_intro_crab2_maker`'s headcrabs
  and turns on `infest_intro_looktrigger`; that look, or
  `infest_intro_fallbacktrigger` (1512 -1584 736), fires
  `infest_intro_relay`: the two scurry along the wall
  (`infest_intro_crab1_seq`, `infest_intro_crab2_seq`, removed at the end;
  a hit on one starts it too) and 1 s later the bed crab
  (`infest_intro_bedcrab_maker`). The clown door (`clowndoor`) falling
  through two filtered triggers detaches, is pushed and starts
  `infest_intro_bedcrab_seq`. A trigger at 2012 -1584 736 turns on the four
  nest makers, applies `blackcrabarea_crabs_relationship` (target `!player`)
  and makes `bedcrabroom_template`. *Starts:* a place or a look, a door's
  fall. *Alone:* no: the look is one player's. *Need:* Shared, host
  decides; Question 4; Question 2.
- **The poison headcrab area.** A save (2236 -1968 600). `playerproxy`
  (`logic_playerproxy`) flickers or turns off the flashlight at four places
  (two of them infestation triggers). Upstairs, a look at the Combine fence
  (`combine_barrier_look_trigger`, removed at the lights out) plays
  Russell's `hotel_interior_combine_shield`. A look at a lamp fires `blackcrabarea_light2_flicker_relay` (two lights
  on, the two ceiling crabs: `infest_escape_ceiling_crab1_seq`,
  `infest_escape_ceiling_crab2_seq`, removed at the end). A creaky board
  (`blackcrabarea_creakyboard1_trigger`) drops `blackcrabarea_barnacle3`'s
  tongue. The four nests (`blackcrabarea_nestcrab1_maker` to `_4_maker`,
  each crab given `blackcrabarea_nestcrab1_sched` to `_nestcrab4_sched` 0.2
  s after it is made); four `trigger_traversal_invalid_spot`s and a
  trigger at 2400 -2032 606 raise each nest to three crabs. The basement
  (`blackcrabarea_playerinbasement_trigger`): entering sets the crabs'
  relationship back to default and opens `blackcrabarea_elevator_door1`
  once; leaving makes them neutral and sets
  `blackcrabarea_playernotinbasement_branch`; while that branch is true and
  a crab is alone in the basement, `blackcrabarea_crabkill_trigger` (a
  `trigger_hurt` for poison headcrabs) kills it. *Starts:* places, a look.
  *Alone:* no (fights, a look). *Need:* the crabs Shared, host decides; the
  flashlight Per player (`logic_playerproxy`). **Question (new):** the
  basement branch follows the last player to enter or leave, so one player
  leaving makes the crabs neutral and lets them die while the other is
  still down there.
- **The toilet crab.** `toiletcrab_1_trigger` (2350 -2101 573) has
  `toiletcrab_1_maker` make a crab that climbs out of a toilet
  (`toiletcrab_1_seq` and the seat's `toiletcrab_1_toilet_seq`, the seat an
  `npc_furniture`, `toiletcrab_1_toilet`). Breaking the bowl fires
  `toiletcrab_1_toiletbreak_relay` (the seat and its sequence removed, a
  loose seat made by `toiletcrab_1_lid_phys_template`, the maker removed)
  and `toiletcrab_1_killcrab_relay` (kills the crab, turned off 2 s after
  its climb starts). *Starts:* a place, a player's shot. *Alone:* no.
  *Need:* Shared, host decides; the bowl's break Shared, a player causes
  it.
- **The control room and the SMG.** The control room's door
  (`blackheadcrabarea_controlroom_door`) and `blackcrabarea_controlroom_save_counter`
  save (`auto_save`) once the door is shut with a player inside. The
  SMG (`rapidfiregun1`, `item_hlvr_weapon_rapidfire`, on a table with its
  clips in a crate): a look plays `hotel_find_rapid`; taking it fires
  `rapidfiregun1_achieve` and, once the crate's clips are gone too
  (`rapidfire_crate_ammogone_trigger`, `rapidfiregun1_pickup_counter`),
  `rapidfiregun1_pickup_relay` shuts the door and lets the table and crate
  fall. `controlroom_outofammo_trigger` makes a clip if a player runs out
  while no ammo lies in the room. The locker `351_2845_combine_locker`
  (hack). *Starts:* hands, a look, ammo. *Alone:* no. *Need:* the SMG
  Shared, a player causes it (Question 32); the achievement Per player;
  the door and table Shared, host decides; the clip Questions 26 and 51.
- **The caged zombies.** A trigger at 2300 -2574 464 makes
  `point_template_caged_zombies` (three zombies busy behind a fence,
  `actbusy_zombies`). Shooting the gate's padlock (`351_14150_padlock`)
  fires `351_14150_relay_break_lock`: the hasp and lock break, the gate
  unlocks and opens (`351_14150_relay_open_door`), the nav opens, and
  `controlroom_fencegate_padlock_break_relay` stops the act and sends
  `zombie_1` at `!player`, and removes the out-of-ammo trigger. *Starts:* a
  place, a player's shot. *Alone:* no. *Need:* Shared, a player causes it;
  Questions 1 and 2.
- **The lights out.** The circuit breaker (`room1_lights_circuitbreaker_switch`,
  a `frankenswitch` pulled by hand; the first grab saves) fires
  `controlroom_circuitbreaker_relay`: every light in the area off, the
  Combine fence off (`351_14301_cfence_relay_disable`; nothing fires
  `351_14301_cfence_relay_enable`), the infestation triggers on, the nests
  refilled and the old nest crabs removed, the escape makers fired
  (`infest_escape_start_maker`, `infest_escape_door1crab_maker`), the
  entrance door shut and its lock armed (`blackcrabarea_entrancedoor_lock_relay`:
  locked 5 s after it is fully shut), the control room door shut, the
  elevator opened (`blackcrabarea_elevator_relay`: `blackcrabarea_elevator`,
  a `func_movelinear`, opens, its ladder traversal on,
  `blackcrabarea_elevator_doors` open; `blackcrabarea_elevatordoors`,
  `blackcrabarea_elevator_woodslats` and `blackcrabarea_combine_gate` are
  not in the map), the shaft crabs started 2 s later, the flashlight
  allowed 3 s later (`playerproxy` `SetFlashlightEnable`) and Russell's
  `hotel_interior_lights_out` at 3.5 s. *Starts:* a player's hands. *Alone:*
  no. *Need:* the switch Shared, a player causes it
  (`prop_animinteractable` `model=frankenswitch`); lights, fence, doors and
  elevator Shared, host decides; the flashlight Per player
  (`logic_playerproxy`; Question 31); Question 12 (the entrance door locks
  out a player who isn't in).
- **The escape.** Nine `crabarea_infestcrab_triggers` (places and looks;
  a look's timeout fires it anyway) send crabs out of walls, doors,
  ceilings and rafters, each made unseen and faded in:
  `crab_wallspawn_01_seq` to `_03_seq`, `crab_jumpspawn_01_seq` and
  `_02_seq` (then `crab_jumpspawn_02_sched`, which sends it at `!player`),
  `crab_creepspawn_01_seq` to `_03_seq`, `blackcrabarea_infestcrab_4_seq`,
  `blackcrabarea_infestcrab_5_seq`, `blackcrabarea_infestcrab9_seq` then
  `blackcrabarea_infestcrab9_seq2`, `infest_escape_windowcrab_seq`, `infest_escape_door1crab_seq`,
  `infest_escape_rafters_crab1_seq` to `_crab3_seq` and
  `infest_escape_doorframe_crab1_seq`; with flashlight flickers and
  `711_npc_maker_E` (not in the map). The elevator ledge's trigger fires
  `blackcrabarea_boardbreak_relay` (two crabs fall as ragdolls through the
  boards). The shaft crabs: `elevshaft_crabs_relay1` and
  `elevshaft_crabs_relay2` fire each other every 25 s, making crabs that
  climb the shaft and vanish (the 13 `elevshaft_crab_*_seq`: 0b_1b, 0c_1b,
  0c_1c, 1b_2b, 1c_2b, 2a_3a, 2b_3b, 2c_3b, 2c_3c, 3a_4a, 3b_4b, 3c_4b and
  3c_4c; six of the makers the relays name are not in the map, and the
  3b_4b and 3c_4c makers nothing fires), paused
  5 s after a player stands in `elevshaft_crabs_toggle_trigger` and resumed
  10 s after they leave (`elevshaft_crabs_pause_relay`, `elevshaft_crabs_resume_relay`).
  The jump and crouch hints (`351_16557_hint_*_delay`). At the top, the
  exit door (`blackcrabarea_exitdoor`) shuts when a player leaves
  `blackcrabarea_exitdoor_trigger`; once it is shut with a player in
  `blackcrabarea_exitdoor_lock_trigger` beyond it, it locks and
  `blackcrabarea_killall_relay` fires: the shaft crabs stop
  (`blackcrabarea_elevatorcrabs_stop_relay`), a save 1.5 s later, the
  kill volumes remove every NPC in the area, the sequences and barnacles
  are removed and the nests turned off; opening it the first time makes
  `infest_post_items_template`. *Starts:* places, looks, timers. *Alone:*
  no (looks, fights). *Need:* the crabs Shared, host decides; the doors
  Shared, host decides. **Question:** Question 12: the exit door locks
  with the other player still inside the area, and everything left there
  is removed.
- **The reviver arena.** `rev_arena_zombie_2_trigger` (1848 -2392 832)
  makes two zombies lying as ragdolls (`rev_arena_zombie_ragdoll_1_template`,
  `_2_template`: a player's hit or a trigger near each,
  `rev_arena_zombie_ragdoll_relay_1` and `_2`, stands them up with
  `StopTemporaryRagdollAndSetEnemy` `!player`), items, starts the searching
  sound (`2_590_rev_arena_reviver_searching_timer`, every 6 to 12 s, random)
  and the intro: two revivers with 9999 health square off
  (`2_590_rev_arena_intro_seq_idle_1`, `_idle_2`) until a look
  (`2_590_rev_arena_intro_look_trigger`) or a hit fires
  `2_590_rev_arena_intro_cancel`: they retreat (`2_590_rev_arena_intro_seq_retreat_1`,
  `_retreat_2`) and are removed 8 s later or at their remove triggers.
  `rev_arena_trigger_spawn_zombies` and `2_590_rev_arena_trigger_spawn_revivers`
  (both 1576 -2160 816) start `rev_arena_relay_start` (four zombies on
  looping paths, the music, ammo) and make the two revivers that fight
  (`2_590_rev_arena_npc_3`, `_npc_4`, with an `npc_enemyfinder` on from
  1 to 8 s; music by how many are inside a body). When both die
  (`rev_arena_all_revivers_dead`): a save 2 s later, Russell's
  `third_reviver_killed`, the music stops, the out-of-ammo triggers go off.
  Until then `hcr_noammo_trigger_1` and `_2` make a clip at one of two
  places picked at random (`hcr_noammo_pick_random_1`, `_2`,
  `PickRandomShuffle`). A look plays `third_reviver_encounter`. *Starts:*
  places, a look or a hit, ammo. *Alone:* no (fights, a look, random
  picks). *Need:* Shared, host decides (`npc_headcrab_runner`,
  `npc_zombie` `revivable=true`); the searching sound Each game alone;
  the clip's place Shared, host decides (the host's pick); Questions 1, 2,
  4, 26 and 51.
- **The power doors.** Three power units take a battery or a heart:
  `2_5851` (upper floor), `2_5859` and `2_5861` (the arena floor), each
  with `*_powerunit_relay_battery_inserted`, `*_relay_reviver_inserted`,
  `*_relay_reviver_removed` and `*_relay_start_hologram_delay` for
  `2_5851`, `2_5859` and `2_5861`. `pdoor_1_door` (the way on) opens when
  `2_5851` and `2_5861` are powered, `pdoor_2_door` (a side room with a
  locker) when `2_5859` and `2_5861` are; taking a heart out turns its
  units off and shuts the doors they held open. No battery lies in the
  map, so the two fighting revivers' hearts open the way, moved between
  units. A heart dropped where it can't be reached
  (`hcr_heart_invalid_pos_trigger`) is removed and a new one made at the
  arena (`hcr_heart_invalid_pos_template`); past 1840 -1432 848
  (`hcr_heart_invalid_pos_trigger_prevent`) one is removed for good.
  *Starts:* a player's hands. *Alone:* no. *Need:* the units Shared, a
  player causes it (`trigger_lerp_object`, `prop_reviver_heart`); the
  doors Shared, host decides. **Question** (HM-291's new one): taking a
  heart out shuts a door on a player beyond it; here it has to be done to
  open the second door.
- **The lockers and the pool table.** `2_5877_combine_locker` and
  `2_11759_combine_locker` (past `pdoor_1_door`) and `2_6661_combine_locker`
  (past `pdoor_2_door`): a hack opens each, saves
  (`rev_arena_save_lockers`) and makes its items. The pool table: ten
  marked balls (`filter_activator_model` each) dropped in a pocket set
  their branch; all ten make resin (`ball_reward_template`); balls that
  fall off are teleported back. *Starts:* hacks, a player's hands. *Alone:*
  no. *Need:* the lockers Shared, a player causes it (Question 29); the
  balls Shared, a player causes it (Question 19), the reward Shared, host
  decides.
- **The level change (the end).** An unnamed `trigger_changelevel` at 2256
  -1456 699 (on from load, `landmark_hotel_to_street` inside its box: a
  touch fires it) goes to `a3_hotel_street`; `reviver_post_hall_items_trigger`
  on the way. *Starts:* a place (past `pdoor_1_door`). *Need:* Shared,
  host decides (`trigger_changelevel`).

#### `a3_hotel_street`

**How it starts.** The rooftop's trigger keeps the player where they
stood, relative to `landmark_hotel_to_street` (2252 -1488 712), at the top
of the substation. Five `info_player_start`s: 2304 -1436 704 (flagged;
`info_hlvr_equip_player` at 2317 -1414 756), 971 36 80, 768 358 49, 1416
859 224 and 742 1791 336. At load `cables_activate_idle` makes the five
cables (`cable_template`: `cable_a` to `cable_e`, `npc_furniture`) and
starts `substation_start_idle`, and the lockers' branches are tested. The way back (an unnamed `trigger_changelevel` at 2264 -1456 704)
starts off and nothing turns it on. **Fail states:** 12 Combine soldiers
(6 grunts, 4 captains, 2 chargers), 2 manhacks, 5 headcrabs and 2 poison
headcrabs (their entries); the placed trip mines (7
`item_hlvr_weapon_tripmine`); the spark traps (`trap_spark_trigger_hurt_1`,
`_2`, filtered to hands, and `trap_spark_effect_1`, `_2`,
`func_electrified_volume`) while their wires are powered; an unnamed
`trigger_hurt` at 1480 965 -20 (on from load). **Blocks:** the substation's
shields, the pod and the elevator, each in turn; the street's barriers
until the fight starts; the wire puzzle's spark traps; the Combine fence
`167_22509_cfence_barrier_brush`, which nothing turns off
(`167_22509_cfence_relay_disable` and `_enable`: nothing fires them); the
trip-mined door; `167_18697_return_jump_block` once a player is past it.
It ends at the tenement's entrance.

- **The substation's top.** Russell's lines
  (`player_radio_substation_trigger_arrive`, the look
  `player_radio_substation_trigger_controls`, `player_radio_substation_enter_trigger`
  with `player_radio_substation_enter_delay`, 4 s), the vortigaunt music
  (`snd_music_trigger_vorts`), `879_combine_locker` (hack, items), a health
  station, `substation_items_template` by place. `trigger_substation_pulse`
  turns on `cables_pulse_timer` and fires `substation_trigger_pulse`: the
  pulse effects (`relay_cable_pulse`), `@snd_start_pulse_relay`, the pulse
  sequences of the cables still joined (`ss_cable_pulse_a` to `_e`, through
  `cable_pulse_a_isConnected` to `_e_isConnected`) and 12 s later the other
  half of the idle loop (`alternating_idle_relay`, `ss_cable_idle_*_second_half`;
  `ss_cable_idle_a` to `_e` the first half). *Starts:*
  places, a look, then a timer. *Alone:* yes once started. *Need:* the
  cables Shared, host decides (`npc_furniture`); sounds and effects Each
  game alone; lines Per player; the station Question 27.
- **The console and the five cables.** A knob (`console_selector_interact`,
  `prop_animinteractable` `model=combine_switch_pulltwist_alt`) picks a
  cable as it turns through five filtered indicator triggers; pulling the
  lever (`console_opener_prop_handle_interact`, `model=lever_main_slide`)
  with a cable picked opens its casing (`substation_casing_a_open` to `_e_open`:
  `1065_256_200_relay_open` to `1065_256_204_relay_open` open the shields
  `1065_256_200_cable_exploder_shield` to `1065_256_204_cable_exploder_shield`),
  and letting go shuts it. The first use of both controls
  (`console_hint_controls_used_count`) starts the static loop
  (`substation_start_static`: `ss_cable_static_a` to `_e`, the pulse timer
  off) and `console_hint_controls_hint_delay` (Russell's shooting hint, 120
  s). Shooting a bolt (`prop_animating_breakable`) fires its
  `1065_256_200_relay_ondestroy` to `1065_256_204_relay_ondestroy`: a zap,
  3 s later an explosion and a physics push (`*_grav_trigger`, its
  `trigger_physics` entry), the hoses burst in a random order
  (`hose_a_release` to `hose_e_release`, `PickRandomShuffle`), the cable
  cut (`substation_onbreak_*`, `ss_break_cable_*`), its console
  choice removed with an alarm, `console_hint_controls_hint_success` and
  `cables_any_cut_overwatch_relay` (once). (`substation_onbreak_c`, `_d` and
  `_e` reset cable b's branch, not their own; with the pulse timer off by
  then, nothing shows it.) Five cut (`substation_cut_counter`) fire
  `cables_cut`: screens and red lights, the pod lowered (`@relay_lower_pod`:
  `pod_hoist`) and let open, music, Russell's `substation_deactivate` and
  the save before the vortigaunt (`substation_save_before_vort_trigger`).
  `ss_cable_prepare_a` to `_e`, `substation_hack_started` and the hack
  counter: only commented-out outputs name them. `relay_debug_inputopenall`
  and the `relay_skipToScene_*` relays: nothing fires them.
  `timer_open_pod_nags`: not in the map. *Starts:* a player's hands and
  shots. *Alone:* no (the knob, the lever, the shots; the hoses random).
  *Need:* the controls Shared, a player causes it (`prop_animinteractable`,
  Question 22); shields, cables and the pod Shared, host decides; the bolts
  Shared, a player causes it (`prop_animating_breakable`); the hoses Each
  game alone (effects); lines Per player.
- **The vortigaunt's pod.** Opening the pod by hand (`@pod_shell`,
  `prop_animinteractable` `model=combine_vort_pod`) starts
  `ss_pod_insides_open` (`pod_insides`, a `generic_actor`), whose event
  fires `relay_vort_dialogue`: `lcs_vort_substation_freed` with
  `vort_substation` (a `generic_actor`, harmed by nothing), sparks, and the
  pod's clips removed after 34 to 36 s. It also plays
  `lcs_vort_substation_russel_reaction` and stops saving
  (`substation_player_proxy` `SetPreventSaving`) until the elevator reaches
  the street. The scene's first cue turns on `trigger_player_on_catwalk`
  and `timer_catwalk_nags` (every 15 to 30 s, random, `case_catwalk_nags`
  plays one of `lcs_vort_catwalk_nag_01` to `_05`, shuffled). *Starts:* a
  player's hands. *Alone:* no (hands; random nags). *Need:* the pod
  Shared, a player causes it; the scenes Shared, host decides
  (`logic_choreographed_scene`); the nag's pick Shared, host decides;
  saving Question 47; Question 13.
- **The catwalk and the elevator scene.** `trigger_player_on_catwalk`
  (2353 -776 737) fires `relay_vort_substation_catwalk`:
  `lcs_vort_substation_catwalk` (its second cue removes the vortigaunt and
  fires `achieve_shut_down_substation`), the elevator raised by the
  vortigaunt at 41.5 s (`ss_elevator_move` on `elevator_choreo_anim`, a
  `ghost_actor`, carrying the car's door `elev_anim_door`), the door set
  open and unlocked at 53.2 s, `clip_elevator` removed at 54.2 s. The nags
  stop. `relay_vort_substation_catwalk_debug`: nothing fires it. *Starts:*
  a place. *Alone:* yes once started (fixed delays). *Need:* Shared, host
  decides; the achievement Per player; Question 13 (the first player on
  the catwalk starts it).
- **The substation elevator.** Shutting the car's door by hand
  (`elev_anim_door`, `prop_animinteractable` `model=combine_elevator_car`)
  plays `lcs_vort_substation_exit` (once) and unlocks the button. The
  button (`elev_button_elevator`, a `func_button`, pressed through its hand
  pose; `inside_elevator_button` animates) fires `elev_start_move`
  (`trigger_player_on_elev_2` anchors whoever is on the car, the door
  parented to it, the button locked, clips on, a shake) and Russell's
  `post_hotel_vista_2` (`player_radio_post_vort_begin`). The car
  (`elev_base_ent`, a `func_tracktrain`) goes down to `elev_path_floor_1`:
  the door unlocks, saving comes back, a shake and an Overwatch line, and
  `trigger_send_away` turns on; when nobody is left in it the car goes back
  up, its door shuts, `elev_clip_prevent_reenter` turns on and
  `elevator_save_on_exit` saves. `elev_door_lock` and `elev_door_unlock`:
  nothing fires them. *Starts:* a player's hands and press, everyone
  leaving. *Alone:* no. *Need:* the car Shared, host decides
  (`func_tracktrain`); door and button Shared, a player causes it; being
  carried and the shake Per player; chapter 4's elevator question (leave
  with whoever is inside, or wait for both?).
- **The street fight.** `street_trigger_combat` (2032 -1123 80) fires
  `street_spawn_manhack`: two manhacks (`street_squad_mhack_1_template`,
  `_2_template`), music and an announcement, and 9 s later
  `street_combat_begin` (`street_squad_1_template`: a charger, a captain
  and a grunt, each walking in by `street_charger_seq`, `street_officer_seq`,
  `street_grunt_seq`, which make each look at `!player`) and
  `wall_door_relay_open` (`barrier_opening_l` and `barrier_opening_r` open
  in two steps; `temp_barrier_collision` is not in the map). Each squad
  turns on `street_squad_1_npc_finder_1` for 5 s. Three dead
  (`street_squad_1_reinforce_counter`) make `street_squad_2_template` (two
  grunts) 2 s later; all five dead fire `overwatch_cooperate_relay` (a
  sound, Russell's `overwatch_cooperate` at 12.1 s). The music stops at
  `street_combat_end_all_music_failsafe` if not before.
  `post_street_combat_item_trigger` and `street_items_template` by place.
  *Starts:* a place, deaths. *Alone:* no (fights). *Need:* Shared, host
  decides (`npc_combine_s`, `npc_manhack`); the barriers Shared, host
  decides (`prop_dynamic`); Questions 1 and 2 (`ForceLookAtTarget`
  `!player`).
- **The laundry room's wire puzzle and spark traps.** The multitool on
  `power_stake_1_start` (`info_hlvr_toner_*`): powering `toner_path_7`
  fires `electrical_panel_1_explode` (the panel's door blows off 2 s
  later); `toner_path_12` and `toner_path_13` turn on spark trap 1
  (`trap_spark_timer_1_enable`) and trap 2 (`trap_spark_timer_2_enable`)
  while they carry power: the hand-filtered `trigger_hurt`s, the
  electrified volumes and sparks every 0.5 to 2 s, random
  (`trap_spark_timer_1_1` to `trap_spark_timer_2_2`, firing
  `trap_spark_start_1_1` to `trap_spark_start_2_2`). The last path
  (`toner_path_11`) completes the port, turns both traps and
  `trap_phys_trigger` off and the crafting station `418_46_crafting_station`
  on. Until then `trap_phys_trigger` pushes away an object of a filtered
  class pushed into the panel and makes `!player` drop what it holds. The
  locker `418_358_combine_locker` starts open (its branch starts true). The
  three washing machines: their doors and loaders turn by hand, and their
  buttons test `418_422_isPowered` to `418_424_isPowered`, which start
  false and nothing sets, so the drums (`418_422_drum_rotate`,
  `418_423_drum_rotate`, `418_424_drum_rotate`, `func_rotating`) never
  turn. *Starts:* a player's multitool and hands. *Alone:* no (the puzzle;
  the sparks random). *Need:* the puzzle Shared, a player causes it; the
  traps' on and off Shared, host decides; the sparks Each game alone
  (`func_electrified_volume`); the panel Shared, host decides; Question 2
  (`!player` drops); the station Question 30; the drums None.
- **The courtyard patrol.** A trigger at 896 512 48 makes
  `167_patrol_squad_1_template` (a captain on `167_patrol_squad_1_script_1`,
  a patrol, and a grunt coming through a broken wall,
  `167_patrol_squad_1_npc_2_seq`, with a line). Both dead fire
  `167_patrol_squad_1_relay_reinforce`: a charger kicks a door open 1.75 s
  later (`167_patrol_squad_2_charger_template`, `167_patrol_squad_2_charger_scripted`)
  and Russell's `post_hotel_vista_1`. Places play `eli_returns` and, after
  an overheard search, `saying_my_name` (19.5 s). Items by place
  (`167_courtyard_ammo_template_1`, `167_building_04_item_template`,
  `167_11866_building_04_items_template_2`) and the jump hint
  (`167_22760_hint_*_delay`). *Starts:* places, deaths. *Alone:* no.
  *Need:* Shared, host decides; Questions 1 and 2.
- **The apartment building.** A trigger at 1344 1112 256 makes a headcrab
  and an enemy finder (`167_18697_squad_interior_intro_template_1`); one at
  1464 896 224 makes `167_18697_squad_interior_1_template` (a grunt, a
  captain, three headcrabs) and its items; one at 1464 808 224 starts the
  captain's `167_18697_squad_interior_1_seq_npc_2`. Four headcrabs dead
  make another enemy finder. `167_18697_return_jump_block_trigger` turns
  on a block behind the player. The stairwell: `167_18697_stairwell_headcrab_trigger_setup`
  makes two poison headcrabs and items; a look or a failsafe place starts
  `167_18697_stairwell_headcrab_seq_jump`, another place
  `167_18697_stairwell_headcrab_seq_fall`. A trip-mined door: one mine
  shatters the balcony glass, the other blows the door
  (`167_18697_tripmine_trap_door_1`) open. *Starts:* places, a look, a
  mine. *Alone:* no. *Need:* Shared, host decides; the mines Shared, a
  player causes it (`item_hlvr_weapon_tripmine`); Question 12 (the
  block); Question 4 (the look).
- **The trip-mine lesson and the bridge squad.** A trigger shows the
  multitool hint on the first mine (`167_18945_hint_multitool_on_tripmine_1`);
  setting that mine off ends it and turns on the second hint's trigger,
  ended by the second mine. Bottles knocked over free a bucket. The mine
  at 605 1640 410 (hack difficulty easy), set off, blows the trip door
  open and fires `167_18945_bridge_squad_relay_spawn`: a grunt and a
  captain on the bridge fire at six `npc_bullseye`s in the apartment for
  25 s (`167_18945_bridge_squad_set_bullseye_relationship`), talk
  (`167_18945_bridge_squad_relay_speak`), and the bridge's nav is blocked.
  `167_18945_bridge_squad_trigger` (936 1664 336) fires
  `167_18945_bridge_squad_relay_start` (they look on, a relationship to
  `!player` applied, items); `167_18945_bridge_squad_scripted_exit_trigger`
  (1188 1352 256) reverts the relationships and sends them off patrolling.
  `167_18945_bridge_squad_trigger_remove_npcs` removes an NPC that reaches
  it; its kill trigger names `167_bridge_squad_trigger_remove_npcs` (not
  in the map). *Starts:* places, a mine. *Alone:* no. *Need:* Shared,
  host decides (`npc_bullseye`, `ai_relationship`); the mines Shared, a
  player causes it; the hints Question 44; Question 2.
- **The mannequin headcrab.** `167_mannequin_trigger_spawn_hc` (144 1440
  368) makes `mannequin_template` (a headcrab on a mannequin); a look
  (`167_mannequin_trigger_react`) or `167_mannequin_trigger_react_failsafe`
  starts `mannequin_seq_massage`; its event or the headcrab's death fires
  `mannequin_relay_phys_explode` (the mannequin pushed). The mannequin's
  pickup and damage outputs name `logic_auto_player_intterupt` (not in the
  map). *Starts:* a place or a look, a hit. *Alone:* no. *Need:* Shared,
  host decides; Question 4.
- **The cars.** `3296_64_*` and `3296_66_*` (sedans) and `3296_65_*` (a
  van): glass, headlights, grilles, bonnets and tyres change look when shot
  (counters and cases on damage), doors open, horns sound under a flat
  hand. *Starts:* a player's shots and hands. *Alone:* no. *Need:*
  Shared, a player causes it (as chapter 4's cars); the horns Shared, a
  player causes it (sound).
- **The other crafting station.** `167_18969_2024_crafting_station`, its
  sparks every 4 to 10 s (`167_18969_env_spark_timer_1`, random).
  *Starts:* a player's hack; the sparks a timer from load. *Alone:* the
  sparks no (random). *Need:* the station Question 30; the sparks Each
  game alone.
- **The level change (the end).** `landmark_tenement_entrance_trigger`
  (208 1656 216, on from load, `landmark_hotel_warehouse` inside its box:
  a touch fires it) goes to `a3_c17_processing_plant`, past
  `167_transition_door_1` and `_2`. *Starts:* a place. *Need:* Shared,
  host decides (`trigger_changelevel`).

## Chapter 6: Arms Race

`a3_c17_processing_plant`. 7 starts; level change to `a3_distillery`
(`landmark_processing_to_distillery_trigger`: fire); 12 checkpoints; 40
doors; 2 wire puzzles (11 paths), 3 sphere-trace hacks, 2 crafting stations,
4 handles, 4 physical buttons, 2 batteries, an electrified wire trap. **Enemies:**
5 grunts, 4 captains, 3 chargers, 5 suppressors, 2 manhacks, 13 zombies, 5
poison headcrabs, 16 barnacles. 106 hand poses, 9 traversal points.

### What co-op needs here (HM-293)

`a3_c17_processing_plant`'s one-off scripted events, in about the order a
player meets them (the seven starts give the order: the warehouse, the
factory floors, the construction rooms, the small courtyard, the trap room,
the tunnel, the yard and its shed), in the same shape as chapters 4 and
5's parts (*Starts*, *Alone*, *Need*; the Need values of
[coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 6` names
for this map (its `SCRIPTED` lines, 115 names) is listed under its event,
by name or by a pattern (`1517_772*_relay_removed_board`). Found with
`tools/entlump.py` (the wiring, templates included), `tools/randomlogic.py`
(what is random), `tools/storycues.py` (no fades, teleports or shakes;
three scenes, the music and the pallet mover) and `tools/campaign.py`
(starts, level changes, saves). No route runs this map yet, so *Alone*
rests on the wiring. Each class is covered in general by its entry in
coop-requirements.md (chapters 1 to 3's, or chapters 4 to 6's kind
entries, HM-286 to HM-289); the short list there ("Chapter 6") points back
here. "Nothing fires it" means no output in the map's wiring, templates
included, names it; "not in the map" means an output names an entity the
map doesn't have; "commented out" means the map's makers wrote `//` or
`\\` before an output or a name, so it never fires. Spawnflags are read as
coop-requirements.md's "Map logic and scripted machinery (HM-287)" says
(flag 1: players, flag 2: NPCs). Design questions are marked
**Question:**; a number is one already in "Design questions for chapters 1
to 3", and a new one is left for HM-294 to number.

**The same all through the map.** Russell's lines (`player_radio_vista`,
`player_radio_factory_interior`, `player_radio_court_small`,
`player_radio_construction`: `point_player_speak`s on places, looks and
deaths): the voice-line rules ("Sound and voice lines Alyx hears"),
Question 43. The music and sound triggers (`snd_music_*`,
`@snd_music_tripmines`, `snd_combat_music1`, `2` and `_inter` with their
relays and death counters, the skylight toggles `366_*_snd_*_toggle_trigger`,
the soundscapes): Each game alone. The stair trigger
(`bsp_stair_animgraph_trigger`, NPCs only) sets an NPC's
`b_isonstairs_override`: Shared, host decides, as the NPC. The hint
instructors (`254_16706_hint_*_delay`, `1517_7505_hint_*_delay`,
`1519_3090_hint_*_delay`, each a mantle, jump, stand and crouch delay):
only the jump ones are wired; three `hint_jump_trigger`s show the jump
hint 4 s after a player walks in and end it on leaving, and nothing fires
the mantle, stand and crouch delays. Question 44. The wrecked car
(`254_15056_car_*`), the two trucks (`254_16475_*`, `254_16476_*`) and the
van (`254_16963_*`: glass on counters, `254_16963_van_headlight_left` and
`254_16963_van_headlight_right`, `254_16963_van_front_grille`,
`254_16963_van_hood` that bounce and change look when shot, the tyres
`254_16963_van_left_front_tyre`, `254_16963_van_right_front_tyre`,
`254_16963_van_left_rear_tyre`, `254_16963_van_right_rear_tyre` that
flinch, a bumper shot loose, doors by hand, a tailgate a hinge motor
closes): Shared, a player causes it, as chapter 4's cars. The three Combine
lockers (`254_2183_1620_combine_locker` in the yard, `254_16189_combine_locker`
in the shed, `1517_1920_combine_locker` after the ambush), each with a
"start open" branch tested at load and a light: a player's hack (sphere
trace) opens one and makes its items (`yard_locker_1_template`,
`yard_locker_2_template`, `supp_locker_template_1`): Shared, a player
causes it (Question 29); the items Shared, host decides. Item templates
made at a place or on a door's opening (`yard_item_*`, `tunnel_item_template_1`,
`porto_items_template`, `hardware_zombie_room_items_template`,
`ragdoll_dangler_hall_items_template`, `1519_12_sgun_items_hall_template_1`,
`sweep_end_items_template`, `shed_items_template`): Shared, host decides.

**How it starts.** `a3_hotel_street`'s level change keeps the player where
they stood, relative to `landmark_hotel_warehouse` (400 -1504 904), at the
top of the warehouse. Seven `info_player_start`s: 364 -1548 884 (flagged;
`info_hlvr_equip_player` at 379 -1552 944), 345 -1587 881, 35 -2629 304,
574 -3744 326, -1284 -3917 280, -658 -3496 48 and -1938 -2186 180. At load
the `logic_auto`s start the vortigaunt pod music
(`snd_music_start_vort_pod_seq`), turn the shed's light off
(`shack_setup_lights`) and the yard's health charger off, start the crane's
and the hoist box's cables, stop the crane platform and the hoist box being
pulled with the gloves, light the power unit's "no power" lamp, test the
three lockers' "start open" branches, unlatch the trap room's exit door,
make `@point_template_hearing_flowers_start` (an empty template), run the
scissor lift down at ten times speed (`1517_3301_lift_logic_setup`) and
ask `acccessibility` (`hl_vr_accessibility`) whether single-controller mode
is on. The way back (`landmark_tenement_apt1_entrance_trigger` to
`a3_hotel_street`) starts off and nothing turns it on. **Fail states:** 13
zombies, 5 poison headcrabs, 16 barnacles, 5 grunts, 4 captains, 3
chargers, 5 suppressors, 2 manhacks (their entries); the trap room's fake
explosive death (`270_trip_fake_explosive_death`); trip mines and
explosive cans and drums; and the wire trap in the shed
(`shack_path_trap_trigger_hurt_1`, a `trigger_hurt` for hands only, with
`trap_spark_effect_1`, a `func_electrified_volume`, while `shack_path_8`
carries power). There is no other `trigger_hurt` and no fall kill.
**Blocks:** the scissor lift (the way to the upper floor); doors locked
until a place (`interior_door_return_1`, `balcony_door`,
`blocked_door_prop_1` and `_2`); three padlocked doors until the padlock
is shot (`door_factory_interior`, `alley_locked_door_1`, the trap room's
gate `270_2108_padlock_door`); five boards; the trap room's door lifted
with two hands; its entrance and exit doors, shut and latched behind the
players when they reach the yard; the shed's padlocked door; a Combine
fence (`254_8344_cfence_barrier_brush`) whose relays nothing fires; the
scanner scene's clips; and the yard's puzzle (the power unit, the shed's
wire paths, the pallet levers). It ends at
`landmark_processing_to_distillery_trigger`.

- **The officer in the warehouse.** A trigger at 336 -1628 936 fires
  `officer_intro_relay_spawn_npc` (`officer_intro_template_npc`: a captain,
  `officer_intro_npc`, blind to patrols and set to ignore barnacles,
  `officer_relation_ignore_barnacle`). A look
  (`officer_intro_look_trigger_start`, from 168 -1752 936 down to the
  scissor lift) or its failsafe fires `officer_intro_relay_begin_sequence`:
  `officer_intro_seq_search` (a search round the lift below), with
  `officer_intro_relay_chatterbox` (its `SEARCHING` line at 0, 2, 8, 15, 22
  and 38 s) and `officer_intro_relay_flashlight` (its glove light on and
  off at fixed times, 9.2 to 34.2 s). Seeing a player
  (`OnPatrolBlindBroken`), a thrown object in `officer_intro_trigger_phys`
  or `officer_intro_trigger_cancel` (77 -2034 644) fires
  `officer_intro_relay_retreat`: the search, lines and light are cancelled
  and it runs (`officer_intro_schedule_retreat`); the search's end or
  `officer_intro_trigger_remove_npc` (NPCs only) removes it.
  `officer_intro_relay_debug_start`: nothing fires it. *Starts:* places, a
  look, a soldier seeing a player. *Alone:* no (one AI; the delays are
  fixed once it starts). *Need:* Shared, host decides (the captain's
  entry); Questions 1 and 4.
- **The suppressor's introduction.** `supp_snd_hint_near_trigger` (344
  -1800 408) swaps the suppressor's distant sounds from far to near
  (`supp_snd_hint_far_random_timer` and `supp_snd_hint_near_random_timer`:
  every 6 to 12 s a random pick of a short or medium sound; the long one is
  commented out). `1517_197_supp_intro_trigger_setup` (400 -1984 408) fires
  `1517_197_supp_intro_relay_setup`: the suppressor
  (`1517_197_supp_intro_combine_template_1`, 10000 health, a relationship
  to `!player`) is made and the near sounds stop.
  `1517_197_supp_intro_trigger_begin` (392 -2208 408) fires
  `1517_197_supp_intro_relay_begin`: three zombies
  (`1517_197_supp_intro_zombie_template_1`, 10000 health, held there by
  `1517_197_supp_intro_zombie_timer_keep_alive`) are scripted onto it
  (`1517_197_supp_intro_zombie_scripted_sch_1`,
  `1517_197_supp_intro_zombie_scripted_sch_2`,
  `1517_197_supp_intro_zombie_scripted_sch_3`; the first leans on a wall,
  `1517_197_supp_intro_seq_zombie_1_reveal`, and turns on it 2 s in), and
  it backs down the hall firing (`1517_197_supp_intro_seq_fight`). At the
  fight's end `1517_197_supp_intro_relay_seq_end` drops the zombies to 50
  health and opens their blocker, and if a player has hurt the suppressor
  fires `1517_197_supp_intro_relay_retreat_combine` (as do the look
  `1517_197_supp_intro_trigger_look_retreat` and its failsafe): it retreats
  gagged (`1517_197_supp_intro_combine_script_sch_retreat_1`) and is
  removed where it arrives. When the three zombies die its relationship is
  reverted and its finder turned on. A player's shot stops a zombie's
  schedule; a trigger at 384 -2496 392 reverts the zombies' relationship
  to `!player` and removes a barrel blocker. *Starts:* places, a look, a
  player's shot. *Alone:* no (fights; the sound picks are random). *Need:*
  Shared, host decides (the suppressor's entry); the distant sounds Each
  game alone; Questions 1, 2 and 4.
- **The scissor lift.** The platform is `1517_3301_lift_prop_animated` (a
  `prop_dynamic` whose animation is played up or down);
  `1517_3301_lift_tracktrain_mover` (a `func_tracktrain` on two
  `path_track`s) never moves, because the outputs that would start it are
  commented out, and nothing fires its light
  (`1517_3301_lift_tracktrain_light_base_1`, a `func_rotating`). The hoist
  box (`lift_button_box`, a `prop_physics` on a cable) unlocks its up and
  down buttons (`lift_button_up`, `lift_button_down`,
  `func_physical_button`s) while it is held, or for good in
  single-controller mode (`acccessibility` freezes the box). Up held fires
  `lift_button_logic_up` and `1517_3301_lift_logic_extend`: unless at the
  top it plays up, with sounds, and turns on
  `1517_3301_lift_trigger_player_inside`, which anchors whoever stands on
  it; letting go stops it; down fires `1517_3301_lift_logic_retract`.
  Height triggers stop it at the top and the bottom. Carrying the box out
  of `lift_button_box_trigger_release` makes `!player` drop what it holds.
  On the platform, `1517_3301_lift_button_attached_down` lowers it once,
  with a failure spark and sound; the up button has no outputs, the two
  `_jiggery_pokery` brushes' button outputs never fire, and `test` and
  `1517_3301_lift_button_logic_*` are not in the map. Past the lift,
  `interior_door_trigger_unlock` unlocks `interior_door_return_1`, turns on
  the far sound trigger and swaps the teleport-invalid spots for a clip
  (`backtrack_lift_expoit_clip`); `backtrack_trigger` swaps them back.
  *Starts:* a player's hands on the box and a button. *Alone:* yes once
  pressed (no randomness), but the press is one player's. *Need:* the
  platform Shared, host decides (a mover); the box and buttons Shared, a
  player causes it (Question 19); being carried Per player; chapter 4's
  elevator question (leave with whoever is on it); Question 2 (the drop on
  `!player`); Question 48 (single-controller mode).
- **The first crafting station.** `1517_4537_2024_crafting_station`
  (point-search hack) and its sparks every 4 to 10 s from load
  (`1517_4537_env_spark_timer_1`, random). *Starts:* a player's hack; the
  sparks a timer. *Alone:* the sparks no (random). *Need:* the station
  Question 30; the sparks Each game alone.
- **The vista.** A trigger at -160 -2232 864 fires
  `skybox_sub_disconnect_begin`: Russell's `construction_yard_vista` 2 s
  later, the substation's removal sound, Overwatch 6 s later.
  `skybox_sub_disconnect_cables` does nothing (its output is commented
  out), so `skybox_sub_disconnect_pre_amble` (sky explosions every 0.3 to
  0.7 s by a random pick, `skybox_sub_explode_preamble_random`) never runs.
  A trigger at -208 -1852 792 unlocks `balcony_door`. *Starts:* places.
  *Alone:* yes. *Need:* sounds Each game alone; the line Per player
  (Question 43); the door Shared, host decides.
- **The control room zombie.** A trigger at 212 -2076 720 makes
  `control_zombie_template_1` (a zombie lying as a ragdoll among crates),
  three barnacles (`factory_int_up_barnacle_template`), real crates in
  place of the fakes, and Russell's `asks_about_eli`. A trigger at -112
  -2104 720 or a player's hit fires `control_zombie_relay_wake_1`: it gets
  up with `!player` as its enemy and a blast throws the crates. The vent
  cover (`vent_door`) turns its traversal on while it is open. *Starts:*
  places, a hit. *Alone:* no. *Need:* Shared, host decides; Questions 2
  and 41.
- **The factory door.** Shooting its padlock fires
  `1517_7273_relay_break_lock`: `door_factory_interior` unlocks and is
  pushed open; `lift_save_2` saves near it. *Starts:* a player's shot.
  *Alone:* yes. *Need:* the padlock Shared, a player causes it; the door
  Shared, host decides.
- **The suppressor ambush.** `supp_battle_trigger_setup` (-252 -2464 312)
  makes `supp_battle_combine_template_1` (a suppressor with its finder; two
  barnacles drop their tongues; a relationship to barnacles);
  `supp_battle_trigger_begin` starts `supp_battle_seq_surprise` (a roll
  from cover, looking at `!player`) and its `AMBUSH` line. Its death has
  Russell say `suppressor_finished` and frees a barrel.
  `supp_battle_scripted_sch_1`: nothing fires it. A trigger at -112 -2712
  400 (players) fires `blocked_door_relay_start` (unlocks
  `blocked_door_prop_1` and `_2`) and removes the suppressor if it is
  still alive; one at -256 -2736 408 plays Russell's `post_hotel_vista_3`
  and saves (`supp_post_fight_save`). *Starts:* places. *Alone:* no
  (fights). *Need:* Shared, host decides (the suppressor's entry);
  Question 3. **Question (new):** a player walking on past the blocked
  doors removes the suppressor the other player may still be fighting.
- **The boarded way.** Five boards (`1517_7724` to `1517_7728`, at -593
  -2526): a hit creaks one and picks at random (`1517_772*_relay_break_or_fall`)
  whether it breaks or falls (`1517_772*_relay_removed_board`, its nails
  and constraints). *Starts:* a player's shot or push. *Alone:* no (a
  random pick). *Need:* Shared, a player causes it (`prop_physics`, the
  host's pick).
- **The construction rooms.** `const_room_setup_room_trigger` (72 -2696
  304) makes `const_room_template_1` (two zombies lying as ragdolls) and 3 s
  later arms a hanging body: taking the ammo by it
  (`ragdoll_dangler_zombie_trigger`) or moving its hammer or hat fires
  `ragdoll_dangler_zombie_relay_activate` (blood, a push).
  `const_room_wake_zombies_trigger` wakes the first zombie with
  `!activator` as its enemy and makes `hardware_zombie_template_1`; a
  trigger at 576 -3088 316 or a player's hit wakes the second. A look
  (`hardware_zombie_trigger_look`) or its failsafe fires
  `hardware_zombie_relay_start`: planks fall and are blown aside, and the
  zombie's `hardware_zombie_scripted_seq` plays. A trigger at 664 -2788
  444 makes `const_room_hc_template_1`: one poison headcrab jumps through
  a door (`const_room_hc_seq_enter_1`), one drops from a ceiling hole
  (`const_room_hc_seq_enter_2`). In the second room
  (`const_room_2_zombie_template_1`, made at 144 -3456 216) a place or a
  hit wakes them on `!player`. *Starts:* places, a look, hands, hits.
  *Alone:* no. *Need:* Shared, host decides; the body Shared, a player
  causes it; Questions 2 and 4.
- **The hallway zombies.** `1519_12_sgun_trigger_zombie_telegraph` (80
  -2696 304) makes three zombies in place
  (`1519_12_165_point_template_zombie_wall_gap`,
  `1519_12_166_point_template_zombie_ceiling_drop`,
  `1519_12_167_point_template_zombie`) and turns on
  `1519_12_sgun_zombie_timer_breathing` (a breath every 6 to 10 s,
  random). Opening `1519_12_sgun_door_1` or `_2` by hand fires
  `1519_12_sgun_relay_combat_begin`: the breathing stops and
  `1519_12_165_ss_const_wall_gap`, `1519_12_166_ss_const_zombie_ceiling_drop`
  (two planks fall) and `1519_12_167_ss_const_zombie_slow_recover` begin;
  `1519_12_sgun_zombie_template_1` is not in the map. *Starts:* a place, a
  door opened by hand. *Alone:* no (fights; the breaths are random).
  *Need:* Shared, host decides; the breaths Each game alone.
- **The alley door.** Shooting its padlock fires
  `alley_locked_door_1_relay_break_lock`: `alley_locked_door_1` unlocks
  and is pushed open. *Starts:* a player's shot. *Alone:* yes. *Need:* as
  the factory door.
- **The small courtyard's crows.** A trigger at 350 -3527 439 makes
  `crow_template_1` (three crows) and saves. `crow_relay_fly_away` is fired
  by a trigger at 136 -4432 208 for NPCs (flag 2): `crow_counter_timer`
  then sends the crows to `crow_hint_fly_to` each tick; a crow-only trigger
  at the far end removes them, and `crow_counter` stops the timer at 3
  (deaths, each counted twice by `OnDeath` and `OnKilled`; a removed crow
  doesn't count, so the timer may run on with nothing to send). *Starts:* a
  place, then an NPC walking in. *Alone:* no. *Need:* Shared, host decides
  (`npc_crow`).
- **The sweep.** `sweep_trigger_spawn_npc` (677 -3907 223) makes
  `sweep_template_1` (two grunts, blind to patrols, searching:
  `sweep_npc_1_seq_investigate`, `sweep_npc_2_seq_investigate`, looking
  at `!player`), turns on Russell's `got_company` look 1 s later and
  removes the dumpster headcrabs. Both searches turn `sweep_npc_1`'s
  blindness off (7 and 8 s in), so `sweep_npc_2` stays blind until it
  finds a player. A grunt finding a player fires `sweep_relay_found_player`
  (the searches cancelled, `sweep_scripted_npc_1` and `sweep_scripted_npc_2`
  started) and the combat music. The first death makes the suppressor
  1.5 s later (`sweep_template_suppressor_1`); at half health or
  `sweep_npc_suppressor_retreat_trigger` (626 -4424 288) it jumps down
  (`sweep_npc_3_seq_jump_down`), moves its sentry to the alley, and a
  fourth grunt comes (`sweep_template_4`), whose schedule
  `sweep_scripted_npc_4` names `sweep_npc_2`, not the new grunt. Three
  deaths: music. *Starts:* places, a soldier finding a player, deaths,
  half health. *Alone:* no. *Need:* Shared, host decides; Questions 1, 3
  and 4.
- **The dumpster headcrabs and the courtyard exit squad.** A trigger at -64
  -3264 248 makes two poison headcrabs (`dumpster_bhc_template_1`, `_2`)
  and a zombie body with an item (`courtyard_exit_zombie_template_1`); one
  at -52 -3172 248 fires `dumpster_bhc_relay_begin_emerge`:
  `dumpster_bhc_seq_1_emerge`, `dumpster_bhc_seq_2_emerge` 4 s later,
  debris from three `env_entity_maker`s, a finder for 10 s. A trigger at
  116 -4096 208 makes `courtyard_exit_squad_template_1` (a charger and a
  suppressor walking in aiming, `courtyard_exit_squad_schedule_1`,
  `courtyard_exit_squad_schedule_2`), stopped by finding a player or an
  NPC trigger; music until both die. *Starts:* places, a soldier finding a
  player. *Alone:* no. *Need:* Shared, host decides; Questions 1 and 4.
- **The trap room.** A trigger at -908 -3700 280 shows the multitool hint
  on a mine outside (`270_hint_multitool_on_tripmine_1`, ended when that
  mine goes off), and one saves (`270_save_tripmines`).
  `270_trip_trap_trigger_spawn` (-1120 -3288 296) makes the trap zombie
  (`270_trip_trap_zombie_template`), items, and an `npc_bullseye` behind a
  window that shatters it when hurt (a trigger removes it later); a look
  (`270_trip_trap_trigger_start`) or its failsafe starts the zombie's
  lean (`270_trip_trap_scripted_wall_start`), then its walk
  (`270_trip_trap_zombie_aischedule_walk`). The door into the mines
  (`270_trip_trap_door`, `prop_animinteractable` `model=twohandlift`) is
  lifted with two hands; at the top it stays, starts the trip-mine music
  and, 1 s later, `270_trip_trap_hint_hack_start` (the hint on a second
  mine, `270_hint_multitool_on_tripmine_2`). A trigger at -1456 -3960 224
  makes `270_trip_template_1` (five mines and 21 explosive cans and
  drums) and `270_trip_save_1` saves. Any of those mines going off, or any
  can or drum being hurt, fires `270_trip_fake_explosive_death` (once):
  `!player` `PerformFakeExplosiveDeath`. Walking through
  `270_trip_fake_explosive_death_trigger_disable` (by the exit) turns it
  off and gives `270_achieve_tricky_trippy_trappy_room` (once);
  `270_trip_fake_explosive_death_trigger_enable` turns it on again. The
  gate (`270_2108_padlock_door`): shooting its padlock fires
  `270_2108_relay_break_lock` and `270_2108_relay_open_door` (unlock, a
  blast, open). A trigger at -1051 -3764 168 stops the music. *Starts:*
  places, a look, two hands, a mine or a shot. *Alone:* no (one player's
  hands; the mines). *Need:* the door Shared, a player causes it
  (Question 23); the mines Shared, a player causes it
  (`item_hlvr_weapon_tripmine`); the zombie Shared, host decides; the
  fake death Question 46; the achievement Per player; the hints Question
  44. **Question (new):** the trap's on and off follows the last player to
  cross its two triggers, so one player walking out turns it off while
  the other is still among the mines, and one walking back turns it on
  for both.
- **The tunnel barnacles.** `tunnel_barnacle_trigger_spawn` (-984 -3868
  168) makes six barnacles (`tunnel_barnacle_template_1`) and items;
  `tunnel_barnacle_trigger_tongue` (-808 -3440 48) drops two tongues 0.5 s
  apart. *Starts:* places. *Alone:* yes once made. *Need:* Shared, host
  decides; Question 41.
- **The yard and the resupply squad.** `resupply_trigger_spawn` (-808
  -3104 48) makes `resupply_template_1` (a grunt, blind to patrols, set to
  ignore barnacles, walking to check the power unit) and yard items, and
  fires `vis_courtyard_large_enable`, which shuts and latches the trap
  room's entrance and exit doors behind the players.
  `resupply_trigger_seq_start` (-741 -2743 112) starts
  `resupply_seq_check_battery_1` (looking at `!player`, its
  `ELECTRICALBOX` line). The grunt seeing, hearing or being hurt, or
  `resupply_trigger_seq_cancel` (-1152 -2448 48), fires
  `resupply_relay_template_2`: a captain and a suppressor
  (`resupply_template_2`, `resupply_scripted_2`, `resupply_scripted_3`).
  Two deaths make an enemy finder; three save (dangerous) and fire
  `resupply_squad_dead_speak_distillery` (Russell's `enter_distillery` 8 s
  later). *Starts:* places, a soldier seeing or hearing a player, deaths.
  *Alone:* no. *Need:* Shared, host decides; Questions 1 and 3; Question
  12 (the doors shut behind the first player into the yard).
- **The power unit.** Walking near (`254_2183_1621_trigger_open_power_unit`)
  opens it and shows the battery hologram 2.5 s later
  (`254_2183_1621_powerunit_relay_start_hologram_delay`). It takes a
  battery (`254_2183_1621_powerunit_trigger_battery`, a
  `trigger_lerp_object`: `254_2183_1621_powerunit_relay_battery_inserted`)
  or a reviver's heart (`254_2183_1621_powerunit_relay_reviver_inserted`,
  undone on removal by `254_2183_1621_powerunit_relay_reviver_removed`;
  no reviver is in this map). Either sparks (`resupply_battery_spark_relay`),
  turns on the health charger, the shed's wire port and crafting station
  (`shack_path_6_port_1_enable`), sends `worldspawn` `Output_BatteryInserted`,
  and 1 s later fires `resupply_reinforce_spawn`: a charger, a grunt and a
  captain 0, 1 and 4 s apart (`resupply_reinforce_template_1` to `_3`,
  each with `resupply_reinforce_schedule_*`), and a cover spot moved; three
  deaths save. The map's one battery lies in the shed by its locker; a
  battery dropped where it can't be fetched
  (`resupply_battery_trigger_invalid`, `_vertical` and two clip layers) is
  removed and a new one made in the shed (`resupply_battery_invalid_template`).
  *Starts:* a player's hands. *Alone:* yes once in. *Need:* the battery
  Shared, a player causes it (`item_hlvr_prop_battery`); the unit and the
  reinforcements Shared, host decides; the charger Question 27; HM-291's
  heart question.
- **The shed.** `shack_setup_trigger` (-1928 -2368 140) makes a headcrab
  body in a cabinet, a barnacle, five Xen clams, a poison headcrab at a
  window (`shack_bhc_template_1`, `shack_bhc_seq_1`) and items. Shooting
  the padlock (`shed_padlock_name`) or hurting the crab fires
  `shack_bhc_relay_begin`: the crab comes out, and 1.5 s later two
  branches blow the door (`shed_door`) open. The wire paths
  (`shack_path_1` to `shack_path_11`, two ports): with the unit powered,
  port 6 shows; `shack_path_11` done fires `shack_path_11_complete_relay`
  (port 1 shown while a player is near it, sparks); `shack_path_5` done
  powers the pallet panel (`pallet_panel_power_on`); `shack_path_9` blows
  an electrical panel's door open and sparks
  (`shack_path_9_fx_spark_timer_1`, 2 to 5 s) while powered;
  `shack_path_8` turns on the wire trap and its sparks
  (`shack_path_8_fx_spark_timer_1`, `shack_path_8_fx_spark_timer_2`) while
  powered. `shack_path_wire_2_fx_spark_1_timer`: nothing fires it. The
  second crafting station `254_2183_1855_crafting_station`. *Starts:* a
  player's shot, the multitool, a hack. *Alone:* yes for the paths' wiring
  (fixed); no for the sparks (random). *Need:* the paths Shared, a player
  causes it (`info_hlvr_toner_*`); the door and the trap Shared, host
  decides (`func_electrified_volume`, `trigger_hurt`); the sparks Each game
  alone; the station Question 30.
- **The pallet mover.** With power, `pallet_lever_template` replaces the
  two dead levers (`pallet_lever_unpowered`, which only click) with
  `pallet_lever` (three positions fire `pallet_logic_retract`,
  `pallet_logic_stop` and `pallet_logic_extend`, which move
  `pallet_move_linear`, a `func_movelinear`, at 35) and
  `pallet_lever_vertical` (`pallet_logic_phys_lower`, `pallet_logic_phys_stop`
  and `pallet_logic_phys_raise` set the crane platform's slide to -40, 0
  and 40); at either end a "stuck" sound. *Starts:* a player's hand on a
  lever. *Alone:* yes once set. *Need:* the levers Shared, a player causes
  it (`prop_animinteractable` `model=desk_lever02`, Question 22); the
  pallet and platform Shared, host decides (`func_movelinear`,
  `phys_slideconstraint`).
- **The scanner's return.** Hacking the shed's locker
  (`254_16189_locker_hack_plug` `OnPuzzleSuccess`) fires
  `scanner_return_start`: Russell's drone is made (`scanner_return_template`:
  `scanner_return_npc`, a `generic_actor` looking at `!player`), a clip
  shuts the door, a look and its failsafe are turned on, and
  `resupply_return_spawn_early` (-963 -2517 48) is turned on. The look
  (`scanner_return_trigger_look`) or failsafe fires `scanner_return_spawn`:
  `scanner_return_choreo_look_whos_back` 1 s later, then
  `scanner_return_choreo_say_hi` (`scanner_return_say_hi`), and the shed
  door opens away from `!player` (`scanner_return_door_clear`, with a
  blocker if it swings into the way). 3.8 s into the second scene a look
  (`scanner_return_trigger_start`) or its failsafe fires
  `scanner_return_choreo_return`: the drone flies off and is shot down
  (the `scanner_return_gunfire` particle, sparks, sound; the `env_gunfire`
  named `//scanner_return_gunfire` is never used), `scanner_return_end`
  brings the return squad, and `scanner_return_explode` breaks a physics
  copy (`spawner_scanner_explode`). The return squad
  (`resupply_return_template_1`: a captain, a charger, two manhacks, a
  finder removed 3 s after a player hurts the captain;
  `resupply_return_schedule_1`, `resupply_return_schedule_2`; held as
  sentries while in `resupply_return_sentry_trigger`) comes at once if a
  player reaches `resupply_return_spawn_early` first; four deaths save.
  *Starts:* a hack, looks, places. *Alone:* yes once started (fixed
  delays); no for the fight. *Need:* the drone and scenes Shared, host
  decides (`generic_actor`, `logic_choreographed_scene`); Questions 2, 4
  and 13 (one player walking ahead brings the squad while the other
  watches the scene).
- **The way out.** A Xen clam cluster with
  `254_14994_17_clam_cluster_noise_gen_b` (the zombie noise,
  `point_zombie_noise_generator`: nothing fires it, no blind zombie here;
  its entry), the Combine fence that stays on, and
  `@distillery_transition_door`. A trigger at -2396 -2960 432 sends
  `@player_speak_radio` the `distillery_vodka` line, not in the map, so it
  never plays. *Starts:* places. *Need:* the noise host only; the rest
  None.
- **The level change (the end).** `landmark_processing_to_distillery_trigger`
  (on from load, at -2264 -2984 364) goes to `a3_distillery`: a touch;
  its landmark (`@landmark_processing_to_distillery`, -2192 -2936 396) is
  outside its box, so a route fires it by name. Nothing must be true first
  but reaching it. *Starts:* a place. *Need:* Shared, host decides
  (`trigger_changelevel`).

## Chapter 7: Jeff

`a3_distillery`. 1 start; level change to `a4_c17_zoo` (unnamed, landmark
outside: stand in its box); checkpoints are mostly distance autosaves
(`@autosave_bz` and two more, fired from 19 places: they save only when Jeff
is far), which a client's game doesn't remove. 29 doors (15 of them
`prop_animinteractable`), 3 wire puzzles, a wheel, 6 handles, 5 physical
buttons, 6 batteries, 10 Combine fences, 6 trains (carts), 36
`point_teleport`s. **Enemies:** Jeff (`npc_zombie_blind`, a passive puppet
kind of his own since HM-369; it hunts by sound, through 43 wander and 26 sound areas,
`trigger_blind_zombie_*`), 5
headcrabs, 5 barnacles, 2 Xen bloaters. 53 scenes.

### What co-op needs here (HM-310)

`a3_distillery`'s one-off scripted events, in about the order a player
meets them (the start in the trench, Larry, the roll-up door, the freezer,
the elevator, the headcrab hallway, the cellar, the tank room and its
power units, the compactor, the plug console, the plug and the cave), in
the same shape as chapters 4 to 6's parts (*Starts*, *Alone*, *Need*; the
Need values of [coop-requirements.md](coop-requirements.md), "What each
Need means"). Every one-off scripted entity that `tools/inventory.py
--chapters 7` names for this map (its `SCRIPTED` lines, 284 names) is
listed under its event, by name or by a pattern (`11479_relay_hc_bash_*`).
Found with `tools/entlump.py` (the wiring, templates included),
`tools/randomlogic.py` (what is random), `tools/storycues.py` (the
elevator's fades, the movers, the music and the scenes) and
`tools/campaign.py` (starts, level changes, saves). No route runs this map
yet, so *Alone* rests on the wiring. Each class is covered in general by
its entry in coop-requirements.md (chapters 1 to 3's, 4 to 6's or 7 to
11's kind entries; Jeff is `npc_zombie_blind`'s, HM-307); the short list
there ("Chapter 7") points back here. "Nothing fires it" means no output
in the map's wiring, templates included, names it; "commented out" means
the map's makers wrote `\\` before an output, so it never fires. Design
questions are marked **Question:**; a number is one in "Design questions
for chapters 1 to 3" unless it says chapters 4 to 6's, and a new one is
left for HM-316 to number. *Built* is left for HM-316.

Much of the map is built twice or three times from one prefab, and only
one copy is wired into play: the elevator (`11479_*` is the lower car,
whose call, power and ride logic runs; `11950_*` is the upper car, whose
headcrab scene and doors run after the ride and whose call and ride logic
nothing reaches), and the freezer door (`barricade_*` at the freezer,
`5628_2901_*` by the start, `11578_2547_*` at the control room).

**The same all through the map.** Russell's and Alyx's lines
(`@player_speak_radio` `SpeakConcept` from scenes, relays and looks; Larry's
scenes silence the radio while they play): the voice-line rules ("Sound
and voice lines Alyx hears"), Question 43. Among them the vista
(`11632_relay_radio_distillery_vista`, a look at the start), Russell
seeing Jeff (`relay_russell_sees_jeff` and
`relay_russell_sees_jeff_whispered`, each killing the other: four looks,
`trigger_russell_sees_jeff_01` turned on 6.5 s after Jeff breaks into the
control room and `trigger_russell_sees_jeff_02` while he is headed to the
console), and the distant Overwatch call (`relay_distant_overwatch`, two
triggers, a sound 1.75 s later): Per player, Question 43. The music
(`snd_music_*` on triggers, sound volumes and relays; the storycues list):
Each game alone. The hints: `13405_hint_mantle_delay`,
`13405_hint_jump_delay`, `13405_hint_stand_delay`,
`13405_hint_crouch_delay`, started by `hint_mantle_trigger`,
`hint_crouch_trigger` and `11632_hint_crouch_trigger`,
`hint_jump_larry_catwalk_trigger` (on after Larry's catwalk scene),
`hint_stand_larry_ladder_trigger` (on once his ladder is down) and
`hint_stand_combine_console_trigger` (on once the three batteries are in):
Per player, Question 44. The five Combine fence prefabs (`11478_6596_*`,
`11553_2513_*`, `12416_964_*`, `5628_5816_*`, `11632_308_157_*`): each
`*_fencefield_enable_if_hacked_branch` is tested at load (nothing tests
`11632_308_157`'s) and plays the Combine or the citizen sound set,
`11478_6596_snd_set_to_combine_relay`, `11478_6596_snd_set_to_human_relay`,
`11553_2513_snd_set_to_combine_relay`, `11553_2513_snd_set_to_human_relay`,
`12416_964_snd_set_to_combine_relay`, `12416_964_snd_set_to_human_relay`,
`5628_5816_snd_set_to_combine_relay`, `5628_5816_snd_set_to_human_relay`,
`11632_308_157_snd_set_to_combine_relay`,
`11632_308_157_snd_set_to_human_relay`: the sounds Each game alone, the
fence as `func_combine_barrier`'s entry (Question 29 for the hack). Four
doors Jeff (or a blast) can tear off their hinges, `post_elevator_door`,
`bottle_door`, `headcrab_hallway_door` and `hall_door`: `OnHingeBreak`
fires `11553_4419_relay_door_smash`, `11553_4423_relay_door_smash`,
`11553_4424_relay_door_smash` and `11554_345_43_relay_door_smash`, each a
`trigger_hurt` (`*_door_damage`) on for 0.25 s and a physics blast 0.1 s
in: *Starts:* a hinge breaking. *Alone:* no (Jeff's AI, physics).
*Need:* Shared, host decides (`prop_door_rotating_physics`'s entry; the
hurt Per player, decided by the host). The spores' cough: `@timer_cough`
sends `!player.cough()` while a player is in one of seven
`*_cough_volume`s (they turn it on and off): Per player (the fungus entry, HM-305),
Question 2. `@timer_ears_hear_noise`, on while Jeff walks to the elevator
doors, makes every hearing flower group react each tick: as
`xen_hearing_flower`'s entry. The three cellar batteries
(`@barnacle_battery`, `@crank_battery`, `@clam_battery`) are made at load
and made again 0.1 to 3.1 s after one falls into a respawn volume
(`@trigger_barnacle_battery_respawn`, `@trigger_crank_battery_respawn`,
`@trigger_clam_battery_respawn`, 18 volumes): as `item_hlvr_prop_battery`
`interactas=cellar_battery`'s entry. Running out of ammo by Larry's
barnacle or the cellar's padlock makes a clip there
(`out_of_ammo_trigger_larry_barnacle`;
`out_of_ammo_trigger_cellar_padlock_door` with `out_of_ammo_case_cellar_padlock`,
a shuffled pick of two clips): as `trigger_player_out_of_ammo`'s entry;
*Alone:* no (whose ammo, a random pick). Test relays: nothing fires
`relay_debug_intro`, `relay_debug_larry_intro`, `relay_debug_intro_trench`,
`relay_debug_skip_larry`, `relay_debug_roller_door_open`,
`relay_debug_barricade_puzzle`, `relay_debug_barricade_puzzle_solved`,
`relay_debug_freezer_start`, `relay_debug_freezer_breakout`,
`relay_debug_toner_start`, `relay_debug_toner_pt2`, `relay_debug_elevator`,
`relay_debug_elevator_bash`, `debug_relay_elevator_ride`,
`debug_relay_elevator_lever`, `relay_debug_cheekyhc`,
`relay_debug_cellar_start`, `relay_debug_cellar_crank_puzzle`,
`relay_debug_cellar_crank_puzzle_preinstalled`, `relay_debug_storage`,
`relay_debug_unlock_door`, `relay_debug_outro_plug_puzzle_start`,
`relay_debug_outro_plug_puzzle_end`, `@relay_debug_outro_radio`,
`relay_debug_larry_outro_bz_dead`, `relay_debug_larry_outro_bz_alive` (or
the debug relays that fire one another, or the debug `point_teleport`s
they aim at `!player`): nothing to replicate.

**How it starts.** `a3_c17_processing_plant`'s level change keeps the
player where they stood, relative to `@landmark_processing_to_distillery`
(1228 -520 384). One
`info_player_start` (listed twice at the same spot, 1126 -543 352, both
flagged) with an `info_hlvr_equip_player` above it. At load the
`logic_auto`s close the transition door and lock it 2 s later
(`@distillery_transition_door`), make Jeff (`@point_template_blind_zombie`
at 1 s, deaf, held and gagged until his first scene), make the start's
hearing flowers (`@point_template_hearing_flowers_start`), make the three
cellar batteries, test the Combine fences, close and lock the freezer
door by the start (`5628_2901_barricade_doors_close_relay`), set up the
control room's breakout door (`11578_2547_relay_koolaid_setup`), open the
compactor (`relay_open_compactor_doors`, once) and light its button
(`relay_compactor_button_on`), and set the elevators' buttons and lamps off.
The way back (the `trigger_changelevel` at 1296 -256 352) starts off and
nothing turns it on. **Fail states:** Jeff's kill (any player he reaches,
or a cough close to him; `npc_zombie_blind`'s entry); 5 headcrabs, 5
barnacles (Larry's among them), 2 Xen bloaters (their entries); the four
door-smash `trigger_hurt`s; the compactor's crush
(`trigger_compactor_hurt`, on from 1.5 to 5 s after its button is
pressed); a fall in the tank room (`trigger_hurt_tanker_room_catwalk_fall`,
on from load, toggled by a trigger); and two unnamed `trigger_hurt`s at
-180 -880 112, on from load. **Blocks:** the locked transition door;
the top of Larry's ladder until it is pulled down
(`funcbrush_larry_ladder_top_blocker`); the roll-up door until two hands
lift it; the vertical door until its wheel is turned; the elevator until
the power is back and Jeff is at the back of the car; the cellar door
until its padlock is shot; the crank gate until the crank is fitted and
turned; the Combine fences until hacked; the control room's console until
three batteries are in; and the plug until the console opens it. It ends
at the `trigger_changelevel` to `a4_c17_zoo` (-530 1705 -154, landmark
`landmark_tunnel`, on from load), reached only through the opened plug.

- **The vista.** A look across the distillery at the start fires
  `11632_relay_radio_distillery_vista` (Russell's line 1.5 s later).
  *Starts:* a look. *Alone:* yes (a line). *Need:* Per player;
  Question 43.
- **Larry and the barnacle.** `trigger_pre_barnacles` (20 -565 325) makes
  Larry hanging from a barnacle (`spawner_larry`: `larry`, `barnacle_larry`
  slurping, `vcd_larry_hanging_idle_talk`). Walking under him
  (`trigger_larry_talks`) or a look (`trigger_look_larry_talks`) fires
  `relay_larry_talks`: `vcd_larry_talk_01`, then a weapon check: the
  player proxy's `TestWeaponActive` (`timer_gun_equipped_b`, then
  `timer_gun_equipped`) and `@logic_player_holding_weapon_pre_larry` pick
  `relay_larry_sees_weapon` (`vcd_larry_talk_03`, then
  `vcd_larry_hanging_idle_talk_02`) or the idle talk again. Any damage
  kills the barnacle (`OnDamaged` sets its health to 0); its death cancels
  every hanging scene and plays `vcd_larry_drop_01` 1.5 s later: Larry
  drops, Jeff's scream (`bz_scream_soundevent`) and Larry kicks his ladder
  partway down. `shoot_please` (a nag timer) is enabled only by itself,
  `relay_start_larry` and `vcd_larry_saved`: nothing fires them. *Starts:*
  a place, a look, the player's weapon out, a shot. *Alone:* no (one
  scene line, timed on the host's player's weapon). *Need:* Shared, host
  decides (`generic_actor`, `logic_choreographed_scene`, `npc_barnacle`
  entries); Questions 3 and 4. **Question:** Larry's weapon check reads
  one player through `@player_proxy` (`OnWeaponActive`); whose weapon
  counts, the host's player's, either player's, or the nearest?
- **Larry's ladder and the catwalk.** A player pulling `larry_ladder`
  down (`prop_animinteractable` `model=ladder_larry`'s entry) fires
  `relay_larry_catwalk_prep` 2.25 s after it passes A: `larry` is removed
  and `larry_catwalk` made on the catwalk (`spawner_larry_catwalk`), with
  the ladder's hand poses (`larry_ladder_hand_poses`).
  `trigger_larry_catwalk_b` (41 -92 610) starts him walking; 5 s later,
  with a player standing in `trigger_larry_catwalk_a`
  (`logic_larry_in_catwalk_position` and
  `logic_player_in_catwalk_position`, `larry_choreo_catwalk_listener`),
  `relay_larry_catwalk_choreo` plays `vcd_larry_catwalk_01`, gives him a
  bottle (`point_template_larry_bottle`; `larry_bottle` breaks 3.55 s after
  it is made, its own noise outputs commented out) and fires
  `relay_bz_showtime`: Jeff wakes, hears, moves and goes to
  `noise_gen_bz_showtime`. A gunshot (`larry_gunshot_listen`, a game event
  listener, on 1.85 s in) switches to `vcd_larry_catwalk_02` and breaks the
  bottle. Either scene's end removes Larry, opens the trench's wander areas
  and turns the jump hint on. *Starts:* a player's hands, places, a shot.
  *Alone:* no (Jeff; the shot). *Need:* Shared, host decides; the ladder
  Shared, a player causes it (Question 22); Question 7 (the place test
  follows whoever last walked in or out of `trigger_larry_catwalk_a`).
- **Larry coughing, Alyx's mouth and Larry's hat lines.**
  `coughtalk_prestart_tigger` (419 31 595) makes `larry_cough`
  (`spawner_larry_cougher`). `coughtalk_trigger` (555 31 609), either
  `trigger_look_larry_cough`, or a teleport cut short in front of him
  (`teleport_intrrupt_larry_cough_choreo`, a
  `trigger_traversal_tp_interrupt`) fires `relay_larry_cough_talk`: the
  catwalk scenes and Larry are removed, `vcd_larry_coughtalk_01` plays and
  `relay_bz_showtime` fires (if it hasn't). The scene tests twice whether
  the player's mouth is covered (`@logic_player_mouth_covered_01` and
  `_02`, set by the proxy's `OnPlayerCoverMouth`/`OnPlayerUncoverMouth`)
  and plays Alyx's muffled or plain reply
  (`vcd_larry_coughtalk_alyx_response_01_muffled`,
  `vcd_larry_coughtalk_alyx_response_01_not_muffled`,
  `vcd_larry_coughtalk_alyx_response_02_muffled`,
  `vcd_larry_coughtalk_alyx_response_02_not_muffled`). 2 s after it ends,
  `relay_check_hat_for_larry` makes `larry_hats_sound_target`
  (`spawner_larry_hat_sound_target`), whose spawn asks the proxy
  `CheckWearingHat`; by what the player wears, `@lc_hatresponse_pick_response_01`
  and `_02` play a line, picked at random within its kind
  (`@lc_larry_hatresponse_hat`, `@lc_hatresponse_helmet`,
  `@lc_hatresponse_mask`): `vcd_larry_hatresponse_hat_01`,
  `vcd_larry_hatresponse_hat_02`, `vcd_larry_hatresponse_helmet_01`,
  `vcd_larry_hatresponse_helmet_02`, `@vcd_larry_hatresponse_helmet_03`,
  `vcd_larry_hatresponse_mask_01`, `vcd_larry_hatresponse_mask_02`,
  `@vcd_larry_hatresponse_gasmask_01`. A clip and a traversal-invalid spot
  (`larry_cough_teleport_clip`, `@larry_cough_choreo_player_clip`) keep
  players off his spot until the scene ends, and
  `trigger_kill_larry_cougher` removes him. **The cough nags:** walking
  past `trigger_enable_cougher_nags` turns on `trigger_cougher_nags_on`
  (`trigger_disable_cougher_nags` turns it off again); while a player is in
  it, the player's cough (`OnPlayerCoughed`, `@branch_cougher_nags_on`)
  plays the next nag 2.5 s later, in turn `relay_larry_cough_nag_a`,
  `relay_larry_cough_nag_b`, `relay_larry_cough_nag_c`
  (`@vcd_larry_coughnag_01`, `@vcd_larry_coughnag_02`,
  `@vcd_larry_coughnag_03`; each re-arms the next after 12 s, the first
  again after 45 s). `larry_coughnag_target`, a hat-shaped actor by the
  nags: no output names it. *Starts:* places, looks, a teleport, a
  player's mouth, hat and cough. *Alone:* no (random hat lines; the reads
  are of one player). *Need:* Shared, host decides (the scenes); the
  cough Per player (Jeff's and the fungus entries' questions).
  **Question:** the same one-player reads as the weapon check: whose
  covered mouth picks Alyx's reply, whose hat picks Larry's line, and
  whose cough sets off the nags?
- **The ledge bottle and the trench.** A door closing (two
  `OnFullyClosed`) or a trigger fires `relay_ledge_bottle`, once: a bottle
  rolls off a ledge (`rolling_bottle_template`, `bottle_push`) and 30 s
  later the trench's wander areas open. *Starts:* a door, a place.
  *Alone:* no (physics; Jeff hears it). *Need:* Shared, host decides
  (the bottle as a prop).
- **The roll-up door and Jeff's headcrab.** `intro_rollup_door`
  (`prop_animinteractable` `model=twohandlift_no_move_singlehand`'s entry):
  touching it clears Jeff's sounds and breaks its Xen crust; at C and D
  `relay_door_xen_crust_c` and `relay_door_xen_crust_d` break the rest and
  set its resistance; at A it stays up, Jeff is let move, the alcove's
  wander areas and save trigger open, `@timer_bz_hc_prefight_sounds` (a
  random 9 to 15 s timer of sounds behind the door, turned on by a
  trigger) stops, and `ss_relay` makes a headcrab
  (`point_template_bz_intro_hc`) for `ss_breadbowl` (Jeff catches and eats
  it, two sequences); its end turns on `intro_bz_cheat_trigger` and saves
  (`@autosave_bz`). *Starts:* a player's two hands. *Alone:* no (Jeff, a
  random timer). *Need:* the door Shared, a player causes it (Question
  22); the scene Shared, host decides; Question 4.
- **The drop to the basement.** Either of two triggers (284 183 274, 284
  231 274) fires `basement_drop_relay`: the window's traversal modifier is
  turned off, the trench's wander areas closed and the freezer room's
  opened, `@xen_hearing_flower_trench_bottom` removed, a clip shuts the
  way back up (`funcbrush_trench_backtrack_teleport_clip`) and Jeff goes to
  the freezer's entrance noise; `@intro_bz_cheat_relay` remakes Jeff at
  the basement (`@blind_zombie_spawn_basement`) only while he is still in
  `intro_bz_cheat_trigger` (it enables and disables the relay). Turning
  the vertical door's wheel to C fires it too. *Starts:* a place.
  *Alone:* no. *Need:* Shared, host decides; Questions 7 and 12.
- **The freezer and the vertical door.** `verticaldoor_wheel` (a hand
  crank wheel) drives `@verticaldoor` through `verticaldoor_wheel_remap`;
  every turn makes a noise (`noisegen_crank_door`, 4). It turns farther per
  stop while Jeff is shut in the freezer (`verticaldoor_wheel_fast_relay`)
  than while he is out (`verticaldoor_wheel_slow_relay`). At A,
  `relay_verticaldoor_opened` locks the wheel open, saves and arms the
  freezer's breakout (`barricade_break_relay`,
  `barricade_begin_exit_relay`). The freezer door
  (`prop_animinteractable` `model=industrial_freezer_door` and
  `model=industrial_freezer_door_hook`'s entries): both shut with Jeff
  inside (`barricade_door_listener`, `bz_barricaded_listener`,
  `barricade_bz_inside_trigger`) lock him in (`SetInLockIn` with
  `barricade_exit_ss`, Alyx's relieved line); either opened again
  (`OnMixed`) fires `barricade_begin_exit_relay`: `b_control_room_breakout`
  is false here, so `barricade_exit_ss` (he breaks out, with
  `snd_music_freezer_escape`) fires `barricade_exit_relay` →
  `barricade_break_relay`: the door is swapped for `barricade_door_broken`
  (animated) and `phys_hook_spawn_relay` throws the hook
  (`point_template_phys_hook`). Jeff flinging the door from inside
  (`OnFling`) fires `barricade_fling` (the door slams back partway). The
  same prefab by the start (`5628_2901_*`) is a shut, locked door that
  unlocks when its hook is pulled (`5628_2901_barricade_doors_unlock_relay`);
  its `5628_2901_barricade_break_relay`, `5628_2901_phys_hook_spawn_relay`,
  `5628_2901_barricade_exit_ss`, `5628_2901_barricade_control_room_breakout_ss`
  and `5628_2901_barricade_door_broken` run only if Jeff is shut in it,
  and nothing fires `5628_2901_barricade_fling` (Jeff's `OnFling` names
  only `barricade_fling`). *Starts:* a player's hands, Jeff. *Alone:* no.
  *Need:* the wheel and the door Shared, a player causes it (Question 22,
  Question 21); the breakout Shared, host decides; HM-305's freezer
  question (a player shut in with him).
- **The elevator's arrival, the power cut and the wire puzzle.** The call
  button (`11479_2385_button_center_pusher`, `func_physical_button`) fires
  `11479_elevator_initial_call_relay` once: a save, debris, a noise and
  `@elevator_imposter_train` (the car seen coming down) starts; at its
  last path track `11479_imposter_elevator_arrives_relay` jams the lower
  door (`11479_elevator_busted_doors_relay`,
  `11479_elevator_lower_door_train`) and fires
  `@freezer_toner_activate_relay`: the power goes off (`@b_power_off`),
  the wire puzzle's first port opens 5 s later, the flashlight is allowed
  6.5 s later (`SetFlashlightEnable`) and the "lights out" music plays.
  The wire puzzle (`info_hlvr_toner_*` entries): two of its paths test
  whether Jeff is shut in the freezer (to save safely or not); the alarm
  path (`freezer_toner_alarm_2`) fires `relay_toner_alarm` (a speaker
  noise three times, then the speaker sparks each time the path is powered again, `relay_toner_alarm_after_sparks`);
  `freezer_toner_path_6` fires `freezer_toner_power_1_relay` (a save, the
  second port, the lower door opens: `11479_elevator_lower_door_open_relay`,
  Jeff hangs about the elevator); `freezer_toner_path_7` fires
  `11479_elevator_starts_sparking` (Jeff is sent to the elevator door,
  `11479_elevator_door_bz_ss`, and his ears are timed by
  `@timer_ears_hear_noise`); `freezer_toner_path_8` fires
  `freezer_toner_power_2_relay`, which waits for Jeff at the doors
  (`11479_timer_wait_for_bz_to_reach_elevator_doors`) and then fires
  `11479_relay_bz_enters_elevator`: both doors open
  (`11479_elevator_upper_door_train`) and `@relay_bz_enters_elevator_pt2`
  sends him into the car (`elevator_bz_ss_1`); the inside button lights 15 s
  later (`11479_elevator_activate_button`). *Starts:* a player's press, a
  player's hands on the wires, Jeff's arrival. *Alone:* no (Jeff).
  *Need:* the car and doors Shared, host decides (`func_tracktrain`'s
  entry); the press and the wires Shared, a player causes it; the
  flashlight Per player (`logic_playerproxy`).
- **The ride with Jeff.** A player pressing the inside button
  (`11479_2386_button_center_pusher`) is taken only once Jeff has reached
  the back of the car (his `OnElevatorBeat`;
  `11479_timer_wait_for_bz_to_reach_back_of_elevator` tests again until
  he has); until then `11479_elevator_player_lockdown_b` jostles the props
  (`11479_relay_elevator_phys_props_jostle`,
  `11479_timer_elevator_phys_props_bounce`, random 0.75 to 1.5 s) and his
  bashing flickers the lights at random (`logic_case_elevator_pre_ride_bashing`:
  `@relay_elevator_pre_ride_bash_flicker_instant`,
  `@relay_elevator_pre_ride_bash_flicker_short`,
  `@relay_elevator_pre_ride_bash_flicker_medium`,
  `@relay_elevator_pre_ride_bash_flicker_long`,
  `@relay_elevator_pre_ride_bash_end`). Then
  `11479_elevator_player_lockdown` (music, `11479_elevator_sparks_timer`,
  random 0.35 to 1.5 s) and 3.5 s later `11479_elevator_ride_pt1_relay`:
  lights (`@relay_elevator_main_lights_steady`,
  `@relay_elevator_main_lights_off`,
  `@relay_elevator_malfunction_lights_flicker`,
  `@relay_elevator_malfunction_lights_off`,
  `@timer_elevator_malfunction_light_spark`, random 0.2 to 2.5 s; nothing
  fires `@relay_elevator_malfunction_lights_steady`), physics blasts
  (`@timer_elevator_phys_props_physexplosions`, random), the headcrab
  rummaging above (`11479_relay_elevator_hc_rummage`, 9 s) and flickers
  that fade the view (`@elevator_light_flicker_fast`,
  `@elevator_light_flicker_medium`, `@elevator_light_flicker_ultra_fast`;
  `env_fade`s `elevator_fade_*`). At 13.1 s `@elevator_light_flicker_hide`
  fades out and in, at 13.2 s Jeff is removed and at 13.3 s made again in
  the upper car (`@blind_zombie_spawn_elevator`), the plug console's lever
  is locked, and `@relay_elevator_ride_ends` turns on
  `@teleport_elevator_trigger`: a `trigger_teleport` that moves the player
  and the loose props in the lower car to the upper car (relative to
  `teleport_elevator_landmark`). The car never moves. In the upper car
  `11950_point_template_bz_elevator_hc` makes a headcrab for
  `11950_elevator_headcrab_tussle` (Jeff kills it) whose start fires
  `11950_elevator_ride_pt2_relay` (a short save, blasts, the bash effects
  `11950_relay_hc_bash_effects`, `11950_relay_hc_bash_light_blink`,
  `11950_relay_hc_bash_light_flicker_start`,
  `11950_relay_hc_bash_light_flicker_end`, `@flicker_timer_a` with
  `logic_case_flicker`, random; at 12 s the doors open,
  `11950_elevator_lower_door_train`, `11950_elevator_upper_door_train`,
  and the corpse blast) and whose end fires `11950_relay_bz_exited_elevator`
  (Jeff walks out and hears again). The lower car's copies of these,
  `11479_elevator_headcrab_tussle`, `11479_elevator_ride_pt2_relay`,
  `11479_relay_bz_exited_elevator`, `11479_relay_hc_bash_effects`,
  `11479_relay_hc_bash_light_blink`, `11479_relay_hc_bash_light_flicker_start`,
  `11479_relay_hc_bash_light_flicker_end`, wait on
  `11479_point_template_bz_elevator_hc`, which nothing fires; and the upper
  car's own call and ride logic (`11950_elevator_initial_call_relay`,
  disabled by the ride, `11950_imposter_elevator_arrives_relay`,
  `11950_elevator_busted_doors_relay`, `11950_elevator_lower_door_open_relay`,
  `11950_elevator_starts_sparking`, `11950_elevator_door_bz_ss`,
  `11950_relay_bz_enters_elevator`,
  `11950_timer_wait_for_bz_to_reach_elevator_doors`,
  `11950_elevator_activate_button`, `11950_elevator_player_lockdown`,
  `11950_elevator_player_lockdown_b`, `11950_elevator_ride_pt1_relay`,
  `11950_elevator_sparks_timer`, `11950_relay_elevator_hc_rummage`,
  `11950_relay_elevator_phys_props_jostle`,
  `11950_timer_elevator_phys_props_bounce`,
  `11950_timer_wait_for_bz_to_reach_back_of_elevator`) is never reached:
  the ride disables its call relay, and its inside button tests a branch
  nothing sets. *Starts:* a player's press,
  Jeff reaching the back. *Alone:* no (Jeff; random flickers, blasts and
  timers). *Need:* the cars' doors Shared, host decides; the press Shared,
  a player causes it; the teleport Shared, host decides (Questions 9 and
  10: a player not in the lower car stays below; chapters 4 to 6's
  Question 5, leaving on one press); the fades Per player (Question 11);
  the blasts Shared, host decides (the props they push).
- **The falling planks.** A trigger after the ride fires
  `relay_falling_planks` 0.25 s later: a plank breaks and falls
  (`falling_plank_template`, debris woken), `post_elevator_door` is
  unlocked and Jeff is sent to `post_elevator_bz_hitmark_ss` (its start
  makes the noise he breaks the door for; its own cancel is commented
  out). *Starts:* a place. *Alone:* no (physics, Jeff). *Need:* Shared,
  host decides.
- **The cheeky headcrab.** A look at the bench (`look_trigger_headcrab_run`)
  or a trigger fires `relay_headcrab_bench_run`: a headcrab
  (`template_tenement_b_headcrab_d`: `cheeky_headcrab`, its run
  `cheeky_schedule_1`, stopped by a trigger, and `ss_cheeky_headcrab`)
  and a run of physics blasts that jostle crates (`relay_crate_jostle`,
  also killing the vent rattle `vent_fx_train`, a `func_tracktrain`
  started by `relay_vent_crawling` from two triggers and the hallway door
  opening); Jeff is made deaf 1 s later. `ss_cheeky_headcrab`'s start
  fires `relay_cheeky_explosions`: bottles pushed off shelves, more blasts
  (`relay_cheeky_explosions_e` at 2.4 s, `relay_cheeky_explosions_d` at
  2.6 s) and `relay_cheeky_bz_run_to_cellar`. A trigger fires
  `relay_cheeky_explosions_b`; nothing fires `relay_cheeky_explosions_b_alt`.
  Hurting the headcrab lets Jeff hear; its death cancels the blasts,
  counts for the achievement and sends Jeff on. The escapee: a trigger
  fires `relay_cheeky_hc_escape_go` → `ss_cheeky_headcrab_escapee` (a
  headcrab with a bottle on its head, `cheeky_headcrab_escapee_bottle`, an
  `npc_furniture`); at its end a look (`look_trigger_cheeky_headcrab_escapee_b`)
  plays `ss_cheeky_headcrab_escapee_b`, after which both are removed.
  Jeff's run: `relay_cheeky_bz_run_to_cellar` hit-marks
  `hc_hallway_bz_hitmark_ss`, whose start fires `relay_bz_teleport_to_cellar`
  (he is held for the cellar); `trigger_move_bz_to_cellar_backup` does the
  same if he didn't make it. `relay_trailer_hc_hallway` and
  `relay_trailer_bottle_door` (test starts that teleport the player):
  nothing fires them. *Starts:* a look, places, a shot. *Alone:* no
  (headcrab AI, physics). *Need:* Shared, host decides (`npc_headcrab`,
  `aiscripted_schedule`, `npc_furniture` entries); Question 4 (whose
  look).
- **The cellar door and the crank.** Shooting the padlock
  (`11478_6250_padlocked_door_padlock`) fires
  `11478_6250_locked_door_relay_break_lock` (the hasp falls, the door
  unlocks and is pushed open) and `relay_cellar_padlock_door_opens`: Jeff
  is released and hit-marked to `cellar_entrace_bz_hitmark_ss` (a mark
  with no sequence), the out-of-ammo trigger is turned off, and the crank
  and its socket are made (`@point_template_crank`). The crank
  (`prop_physics` `interactas=cellar_crank`'s entry) set on its shaft
  fills `11478_6233_math_count_wheel_installment`, which fires
  `@relay_installCrank` (a save; `11478_6233_template_tutorial_wheel`
  makes the wheel `11478_6233_tutorial_wheel`); turning it raises the gate
  `11478_6233_verticaldoor_wheel_tutorial` (a `func_movelinear`, set by the
  wheel's position; the remap `11478_6233_crankgate_wheel_remap` is fed
  only by a commented-out output), makes a noise when it slips back
  (`11478_6233_b_crank_pegged`) and speeds a push (`11478_6233_vending_push`).
  Opening a cabinet (`cabinet_door_a`) fires `relay_rollerdoor_cabinet_bottle`
  (a bottle rolls out). *Starts:* a shot, a player's hands. *Alone:* no
  (physics). *Need:* Shared, a player causes it (Question 22); the gate
  Shared, host decides.
- **The power units and Russell.** Three power units (`11578_2131_*`,
  `11578_2132_*`, `11578_2133_*`, chapter 6's kind): a battery lerped in
  (`*_powerunit_trigger_battery`) fires `11578_2131_powerunit_relay_battery_inserted`,
  `11578_2132_powerunit_relay_battery_inserted`,
  `11578_2133_powerunit_relay_battery_inserted` (the battery is removed,
  a save, `exit_counter` and `latch_counter` +1, the cable lights:
  `battery_1_spark_relay`, `battery_2_spark_relay`, `battery_3_spark_relay`),
  with Russell's lines `relay_russell_responds_to_batter_insert_01`,
  `relay_russell_responds_to_batter_insert_02` (at `latch_counter`'s max)
  and `relay_russell_responds_to_batter_insert_03` (at `exit_counter`'s
  max). A
  reviver's heart in a unit fires `11578_2131_powerunit_relay_reviver_inserted`,
  `11578_2132_powerunit_relay_reviver_inserted`,
  `11578_2133_powerunit_relay_reviver_inserted` and their `_removed`
  pairs (`11578_2131_powerunit_relay_reviver_removed`,
  `11578_2132_powerunit_relay_reviver_removed`,
  `11578_2133_powerunit_relay_reviver_removed`), each with a hologram
  delay (`11578_2131_powerunit_relay_start_hologram_delay`,
  `11578_2132_powerunit_relay_start_hologram_delay`,
  `11578_2133_powerunit_relay_start_hologram_delay`). The console's four
  lamps blink by timers (`11578_2420_243_timer_blink`,
  `11578_2420_243_timer_blink_red`, `11578_2420_244_timer_blink`,
  `11578_2420_244_timer_blink_red`, `11578_2420_247_timer_blink`,
  `11578_2420_247_timer_blink_red`, `11578_2420_248_timer_blink`,
  `11578_2420_248_timer_blink_red`). Three batteries in unlock the
  console's lever and open the tank room to Jeff. *Starts:* a player's
  hands. *Alone:* no (lerps of a carried battery). *Need:* Shared, a
  player causes it (`trigger_lerp_object`); the units' state Shared, host
  decides; chapters 4 to 6's Question 8 (the heart).
- **The compactor.** Its lever (`tc_door_control`, a frankenswitch)
  closes and opens its doors (`relay_close_compactor_doors`,
  `relay_open_compactor_doors`: `compactor_doors`, a `prop_dynamic`; while
  they open, `timer_trash_compactor_opening` makes a noise). With Jeff
  inside and the doors shut, `bz_compactor_lockin_listener` locks him in
  (`SetInLockIn` with `trash_compactor_exit`, a sequence nothing
  begins), arms
  `relay_bz_gets_squished` and turns on `@trigger_larry_jeff_alive`;
  opening the doors again frees him (`relay_bz_freed`). Its button
  (`11578_2635_380_button_center_pusher`) fires
  `11578_2635_380_relay_elevator_button_down`: with Jeff locked in,
  `relay_bz_gets_squished` (he is removed and made again as he dies, his
  squashed body 18 s later, Larry's "Jeff died" goodbye is chosen, the
  achievement 23 s later, `trigger_gross_cough` armed: a look at the body
  makes the player cough twice, `relay_alyx_laughs_at_corpse` on a look or
  when near); without him, `relay_dry_run` (an empty crush; its noise
  timer `timer_trash_compactor_crushing`). Both fire `relay_squish_trash`
  (once), turn the button off and on 18 s later
  (`relay_compactor_button_off`, `relay_compactor_button_on`) and open the
  doors 18 s later. The crush hurts from 1.5 to 5 s after the press
  (`trigger_compactor_hurt`); a traversal-invalid spot keeps teleports
  out. Its lamp blinks (`11578_2635_454_timer_blink`). *Starts:* a
  player's hands, Jeff's place. *Alone:* no (Jeff). *Need:* the lever and
  the button Shared, a player causes it; Jeff's death Shared, host
  decides; the crush Per player, decided by the host. **Question:** a
  player inside the compactor when the other shuts it and presses the
  button: the crush hurts whoever is inside (the invalid spot stops only a
  teleport in). Should the doors wait until no player is inside?
- **Larry's goodbye.** At 671 1222 585, `@trigger_larry_jeff_alive` (on
  when Jeff is locked in the compactor) or `@trigger_larry_jeff_died` (on
  when he is squashed) fires `relay_larry_choreo_jeff_lived` or
  `relay_larry_choreo_jeff_died`: `@ss_larry_goodbye_jeff_alive` or
  `ss_larry_goodbye_jeff_dead`, with `larry_goodbye` (made by
  `@point_template_larry_goodbye_jeff_alive` or `_dead`) and the scenes
  `larry_goodbye_vcd_jeff_alive` or `larry_goodbye_vcd_jeff_dead`; after
  it, Russell's "open the plug" line and reminders a minute later
  (`trigger_russell_find_console_reminders`). If Jeff is freed again
  (`@branch_is_bz_dead_larry_spawn_check` false), the "alive" trigger and
  Larry are removed: no goodbye. *Starts:* a place, after Jeff's fate.
  *Alone:* no (it hangs on Jeff). *Need:* Shared, host decides; Question
  13 (a scene the first player to arrive starts).
- **Jeff's breakout into the control room.** The plug console's lever
  (`plug_console_starter_lever`, unlocked by the three batteries) fires
  `relay_plug_console_timer_starts`; if Jeff isn't already out
  (`@branch_koolaid_door_broken` false) he breaks in 5 s later through
  the prefab door set up at load: `11578_2547_barricade_control_room_breakout_ss`
  (`11578_2547_barricade_break_relay`, `11578_2547_barricade_door_broken`,
  `11578_2547_phys_hook_spawn_relay`; a skewered corpse falls,
  `11578_5046_relay_skewered_corpse_drop`), the tank room opens to him,
  the compactor's doors are armed and Russell's "sees Jeff" looks turn on.
  `11578_2547_barricade_exit_ss` is removed at load; nothing fires
  `11578_2547_barricade_fling`. *Starts:* a player's hands. *Alone:* no
  (Jeff). *Need:* Shared, host decides.
- **The plug console.** `relay_plug_console_timer_starts` begins a 26 s
  countdown: `timer_console_plug_timer` beeps every 2 s, then 1.3, 1, 0.7
  and 0.2 s, and each beep makes every hearing flower group react; while
  it beeps and Jeff is free, `@timer_bz_freed_from_compactor_noise_gen`
  makes a noise he hears (`@branch_console_is_beeping`). The plug
  (`antlion_plug`, a `prop_dynamic`) plays a stage per handle: two
  pull-twist handles (`11578_2420_181_antlion_plug_crank_a`,
  `11578_2420_183_antlion_plug_crank_a`; unlocked 4.2 s in and after the
  first, by `11578_2420_181_relay_unlock_controls` and
  `11578_2420_183_relay_unlock_controls`, puffing steam at B,
  `11578_2420_181_relay_steam_puff`, `11578_2420_183_relay_steam_puff`)
  fire `relay_pulltwist_a_complete` and `relay_pulltwist_b_complete`
  (`relay_anim_3`), and the arc lever (`antlion_plug_crank_c`) fires
  `relay_open_the_plug`: the plug opens, a save, Russell's antlion line,
  the cave effects, and the teleport blockers over it go. If the 26 s run
  out first, `relay_plug_console_timer_ends` and `relay_plug_console_reset`
  set every handle back over 5 s (`11578_2420_181_relay_control_reset`,
  `11578_2420_183_relay_control_reset`; the plug's stages back with
  `relay_plug_reset_anim_1`, `relay_plug_reset_anim_2`,
  `relay_plug_reset_anim_3`; `relay_plug_cable_sparks`), and Jeff's bash
  at the console (`combine_console_bz_bash_ss`, the console hit mark) is
  removed. *Starts:* a player's hands. *Alone:* no (fixed delays once
  started, but Jeff and the handles). *Need:* the handles Shared, a player
  causes it (`model=combine_switch_slide`, `combine_switch_pulltwist`,
  `combine_switch_arclever` entries; chapters 4 to 6's Question 9 and
  Question 22); the countdown and the plug Shared, host decides.
  **Question:** the 26 s are set for one player working four handles; with
  two, should it stay 26 s?
- **The plug, the cave and the end.** A trigger below the plug (267 1296
  338) fires `@relay_plug_reset_anim_4` 9 s later: the plug closes behind
  and a shim blocks it (`antlion_plug_shim`); the Xen cave's music
  triggers and its two bloaters follow. The `trigger_changelevel` to
  `a4_c17_zoo` (-530 1705 -154, `landmark_tunnel` and its
  `trigger_transition`) is on from load; nothing else must be true.
  `relay_debug_level_end`: nothing fires it. *Starts:* places. *Alone:*
  yes (fixed). *Need:* the plug Shared, host decides; the level change
  Shared, host decides; Question 12 (the plug shuts behind the first
  player through).

## Chapter 8: Captivity

`a4_c17_zoo`. Level change to `a4_c17_tanker_yard` (unnamed, landmark
outside); 7 checkpoints; 6 wire puzzles (26 paths), the crafting station.
**Enemies:** antlions (28 placed and 20 template makers, from portals), 4
turrets, 2 grunts, a captain, a charger, 13 zombies, poison headcrabs, 8
barnacles. Xen bloaters (9) and grenade plants.

### What co-op needs here (HM-311)

`a4_c17_zoo`'s one-off scripted events, in about the order a player meets
them (the tunnel from the distillery, the vet building, the viewing
gallery, the feeding area, the first antlion fight, the reptile house, the
worker hall and the greenhouse, the aquarium, the canal and its Combine
platform, the health trap, the hidden room, the second arena, and the
storage building with its wire puzzle, zombies, Combine squad and shield),
in the same shape as chapter 7's part (*Starts*, *Alone*, *Need*; the Need
values of [coop-requirements.md](coop-requirements.md), "What each Need
means"). Every one-off scripted entity that `tools/inventory.py --chapters
8` names for this map (its `SCRIPTED` lines, 101 names) is listed under its
event. Found with `tools/entlump.py` (the wiring, templates included),
`tools/randomlogic.py` (what is random), `tools/storycues.py` (lines,
music and sounds) and `tools/campaign.py` (starts, level changes, saves).
No route runs this map yet, so *Alone* rests on the wiring. Each class is
covered in general by its entry in coop-requirements.md (chapters 1 to
3's, 4 to 6's or 7 to 11's; the antlions, their makers and spawn
destinations and the floor turrets are HM-308's entries); the short list
there ("Chapter 8") points back here. "Nothing fires it" means no output
in the map's wiring, templates included, names it; "names nothing" means
an output aims at a name no entity in the map has, so the input goes
nowhere; "commented out" means the map's makers wrote `//` or `\\` before
an output. Two entities, the power door's lock bar and the greenhouse
zombie's mask, are in the lump but `tools/entlump.py` can't read their
keys; they are known here by the outputs that name them. Design questions
are marked **Question:**; a number is one in "Design questions for
chapters 1 to 3" unless it says chapters 4 to 6's, and a new one is left
for HM-316 to number. *Built* is left for HM-316.

Several names are shared by two entities, so one input reaches both: the
two `twohander` lifts (the worker hall's and the reptile house's: each
one's `SetReturnToCompletionAmount` goes to both), the two `point_template`s
(the greenhouse's subway-sign zombie, `1345_2885`, and the storage
building's, `npc_zombie_spawning_a`: either `ForceSpawn` makes both), and
the two `surprise_tiger_mask_template_1`s (the storage building's and the
greenhouse's).

**The same all through the map.** Russell's and Alyx's lines
(`@player_speak_radio` `SpeakConcept`: `radio_holding_vodka`,
`zoo_gorilla`, `eli_vault`, `alyx_asks_about_data_pod`, `alyx_startled`,
`russell_antlions_2`, `eli_prison`, and the poison headcrab's
`first_headcrab_killed`, which names nothing): the voice-line rules,
Question 43; their events are below. The music (`snd_music_cats_*`,
`snd_music_insects`, `snd_music_aquatic`, `snd_music_xen1`,
`snd_music_puffer1`, `snd_music_vort_pod_seq`, `music_first_battle`
through `relay_start_first_battle_music`, and the cats' combat music with
its `antlion_cats_combat_counter`, a `logic_npc_counter_aabb` that sets
the close-combat mix by how near an antlion is to the player): Each game alone.
`counter_disable_first_battle_music` would stop the first battle's music
at 3, but nothing adds to it. The hints: `hint_mantle_delay`,
`hint_crouch_delay` and `hint_stand_delay`, started by player triggers
(nine for the mantle hint, two for the crouch, one for stand), each
showing its hint 4 s later; `hint_jump_delay`: nothing fires it. Per
player, Question 44. The flashlight: on 0.5 s after load, off and on again
by `trigger_transition_flashlight_off` and `_on` in the tunnel, and on and
off by `trigger_flashlight` in the greenhouse's dark tunnel
(`@player_proxy` `SetFlashlightEnable`): Per player (Question 31). The two
achievements (`achievement_vodka`, `achievement_aquarium`): Per player.
The wire puzzles' spark effects (the `*_pt_spark_effect` and
`*_point_template_elevator_sparks` templates): as the relays that make
them, below. Test relays: nothing fires `@debug_relay_end_combat`,
`@debug_relay_zombies`, `@debug_relay_zombies_and_combat`,
`@debug_relay_end_of_toner`, `@debug_relay_toner_no_combat`,
`@debug_relay_vertical_door_open` or
`589_puzzle_end_combine_debug_combat_relay` (they open the vertical door,
kill the storage building's enemies and teleport `!player` with
`589_debug_teleport_player_kitchen` or `589_debug_teleport_player_gate`):
nothing to replicate.

**How it starts.** `a3_distillery`'s level change keeps the player where
they stood, relative to `landmark_tunnel` (7626 -3728 56), in the cave
tunnel. Three `info_player_start`s: 7666 -3552 -58 (flagged, with the
`info_hlvr_equip_player` beside it), and two unflagged ones at the worker
hall (5408 -1984 -128) and the vet building's door (7193 -3695 32), by
their places for the makers' tests. At load the `logic_auto`s turn the
flashlight on, set the power unit's light (`295_469`), switch off the vet
hallway's and the exhibit signs' lights (`vet_hallway_lights_disable`),
make the gallery's Combine body (`viewing_ragdoll_combine_template_1`),
pause the Combine radio's static (`567_5529_relay_pause_static`), forbid
the platform captain's manhacks, place the ground-burst antlion
(`14_5_logic_auto_unburrow_ground_burst`), fix the stunt man's termite
mound (its outputs name nothing, `14_2827_antlion_termite_mound_03`) and
shut the storage building's floor drain. The way back (the
`trigger_changelevel` to `a3_distillery` at 8624 -4080 464) starts off and
nothing turns it on. **Fail states:** antlions (28 placed and 20 makers),
13 zombies, 4 headcrabs and a poison headcrab, 8 barnacles, the Combine
(a captain and a grunt on the canal platform, a charger and a grunt in the
storage building; the captain may throw manhacks once the fight with the
player starts), 9 Xen bloaters and 2 grenade plants (their entries); four
trip mines (`health_trap_tripmine_1` and `_3`, armed by the health trap's
wire, and two `589_vertical_door_tripmine`s by the vertical door); and the
grenade booby trap. No `trigger_hurt` and no fall kill. **Blocks:** the
vet building's power door until a battery or a heart is in its power unit
and its switch is pulled; the health trap's door until its wire is
powered; the hidden room's padlocked door until the padlock is shot (a
side room); the storage building's vertical door until its wire is
powered; and the Combine fence across the way out until wire path 11 and
the panel's switch take it down. It ends at the `trigger_changelevel` to
`a4_c17_tanker_yard` (6236 2392 -152, landmark `@landmark_alley1`, on from
load), past that fence. A second `trigger_changelevel` (6706 2092 -152, its
map key `a4_c17_zoo` itself) starts off and nothing turns it on.

- **The vodka bottles.** A `trigger_once` in the tunnel (7410 -3703) asks
  `@player_proxy` `CheckPlayerHasVodkaBottleInWristPocket`; one bottle
  fires `relay_player_carried_vodka` (a context for Russell's line,
  `achievement_vodka` on) and two `relay_player_carried_vodka_multi` (the
  same, a second context). A `trigger_multiple` with a filter of the
  distillery's bottle names (`filter_vodka_bottle`) does the same for a
  bottle carried in by hand, counted by `vodka_counter` (2 for the
  multi). `trigger_alyx_russell_radio_1` then plays
  `radio_holding_vodka` and fires the achievement. *Starts:* a place; the
  player's wrist pockets or hands. *Alone:* yes, given the same pockets
  (no randomness). *Need:* Per player (the line and the achievement);
  Question 43. **Question (new):** whose wrist pockets count for
  Russell's vodka line: each player's own line in their own game, or the
  host's player's for both?
- **The vet building's power door.** A `trigger_once` at the tunnel's end
  (7407 -3708) makes `vet_battery` (`template_vet_battery`); six fall triggers
  (`filter_vet_battery`) remove it and make it again 0.1 s later. The power
  unit `295_469` opens when a player is near
  (`295_469_trigger_open_power_unit`), shows its battery hologram 2.5 s
  later (`295_469_powerunit_relay_start_hologram_delay`,
  `_start_hologram`) and takes the battery
  (`295_469_powerunit_relay_battery_inserted`, through a
  `trigger_lerp_object`) or a reviver's heart
  (`295_469_powerunit_relay_reviver_inserted`; taking it out,
  `295_469_powerunit_relay_reviver_removed`). Either swaps the cable
  brushes and fires `relay_power_receive` 1.25 s later (the switch's light
  goes green and `relay_flip_switch` is enabled). Pulling `door_reset` (a
  frankenswitch, `prop_animinteractable`) fires `relay_flip_switch`: it
  locks the switch and opens `powered_door_lock_bar` 0.25 s later, whose
  fully-open fires `powered_door_relay_unlock`: the gate
  (`powered_door_rotating`) unlocks and is blown open, and 3 s later
  `vet_hallway_lights_enable` and `@exhibit_relay_lights_enable` light the
  hallway and the exhibit signs one by one (its own call to
  `exhibit_relay_lights_enable`, without the `@`, names nothing).
  *Starts:* a player's hands (the battery or heart, the switch); a place
  (the unit opening). *Alone:* no (who carries the battery; the heart is
  chapters 4 to 6's). *Need:* the battery and switch Shared, a player
  causes it (`item_hlvr_prop_battery` `interactas=introbattery`'s and the
  power unit's entries; chapters 4 to 6's Question 8 for the heart); the
  door, lights and unit Shared, host decides; the switch as
  `prop_animinteractable` `model=frankenswitch`'s entry.
- **The crafting station.** `295_797_crafting_station` with its hacking
  plug and four spawn targets, in the vet building. *Starts:* a player's
  hands. *Alone:* no. *Need:* as `prop_hlvr_crafting_station`'s entry;
  Question 30.
- **The stunt man.** A `trigger_once` at 6873 -3460 fires
  `14_2827_relay_start_sequence` 1 s later: the two upright turrets
  (`14_2827_combine_turret`) switch on, an antlion unburrows in the
  gallery's glass (`14_2827_ss_antlion_unburrow`), and 5 s later leaps at
  the turrets (`14_2827_ss_antlion_leap`) and is shot down through the
  middle pane (its event shatters the pane and makes the glass effect,
  `14_2827_spawn_vfx_middle_pane`; the turrets are disabled 5 s and
  removed 10 s after). `14_2827_relay_leggie_vo` plays Russell's
  `russell_antlions_2` 1.75 s later. A failsafe `trigger_once` nearer the
  glass (`14_2827_failsafe_trigger_antlion_death`) starts the leap at
  once. *Starts:* a place. *Alone:* no (the turrets' AI and aim, though
  the leap is a scripted sequence). *Need:* Shared, host decides
  (`npc_turret_floor`'s entry, "the stunt man"); the line Per player
  (Question 43).
- **The gallery and the first arena's set-up.**
  `arena_ragdoll_trigger_setup` (6320 -3399) makes the arena's Combine
  bodies (`arena_ragdoll_combine_template_1`) and the feeding area's
  zombie (`template_feeding_area_zombie`), and enables six background
  walker prefabs (`prefab_antlion_walkers_exhibit_a_interior_*`: they
  name nothing). `trigger_autosoave_viewing_gallery` is a
  `trigger_autosave` (its own save; its output to `intro_autosave` names
  nothing). *Starts:* places. *Alone:* yes (fixed). *Need:* the bodies
  Shared, host decides (chapters 1 to 3's Question 20).
- **The feeding area.** A `trigger_once` (6311 -3983) or a hit starts
  `ss_feeding_area_zombie` (a zombie leaning on the wall, then hunting the
  player: `UpdateEnemyMemory(!player)` at its end or cancel); an NPC-only
  trigger opens `exhibit_feeding_door_01` away from the zombie; a
  `trigger_once` at 6398 -3736 starts `schedule_hidden_headcrab` on
  `feeding_area_headcrab`. Items: `feeding_area_items_template`.
  *Starts:* places, a hit. *Alone:* no (AI). *Need:* Shared, host decides
  (`npc_zombie`'s and `aiscripted_schedule`'s entries); Question 2 for
  `!player`.
- **The turret and the antlion actor.**
  `14_7844_trigger_antlion_vs_turret` switches on the two turrets and the
  maker of the antlion actor (`14_7844_ss_antlion_crafted_walk_path_b`, a
  drop with a bullseye on its belly); tipping a turret ends it. *Starts:*
  a place; a player's push (tipping). *Alone:* no. *Need:* as
  `npc_turret_floor`'s entry, "Turret and antlion actor": Shared, host
  decides; the tip Shared, a player causes it.
- **The first antlion fight.** `trigger_smallcombat_entry` (6200 -2788)
  fires `relay_trigger_smallcombat_entry_trigger` 1 s later: dirt, the
  cats' music stops and the combat music starts
  (`@relay_snd_music_cats_stop_trigger_trigger`), and 0.1 s later
  `14_5_logic_relay_unburrow_ground_burst`: the placed antlion bursts out
  of the ground (`14_5_ss_unburrow_ground_burst`; its portal input names
  nothing). A player's hit on it fires the same relay. Its death and
  `trigger_smallcombat_middle` fill `counter_spawn_second_antlions` (2):
  `relay_spawn_second_antlions` starts the battle music and enables three
  termite-mound makers 0.7, 1.05 and 1.45 s later (`14_469_ss_antlion_portal`,
  `14_470_ss_antlion_portal`, `14_468_ss_antlion_portal`).
  `trigger_arena_surrounding_antlions` and
  `trigger_arena_upper_deck_antlions` start the upper deck's background
  walkers (`14_7861_ss_antlion_crafted_walk_path_a`,
  `14_7862_ss_antlion_crafted_walk_path_b`,
  `14_7850_ss_antlion_crafted_walk_path_b`; the prefab names nothing);
  `counter_first_antlion_combat` (5 deaths) stops them and the music, as
  does `exhibits_ragdoll_trigger_setup` further on. *Starts:* places,
  shots, deaths. *Alone:* no (AI; the makers' picks). *Need:* Shared,
  host decides (`npc_antlion`'s entry); a client's kill must count on the
  host's counters; the background walkers are HM-308's question.
- **The reptile house.** Lifting a `twohander` (5708 -1664, a two-handed
  lift) fires `relay_spawn_reptile_exhibit_creatures`: the glass case's
  poison headcrab (`template_headcrab_glass_exhibit`) and a Combine zombie
  (`template_zombie_combine_01`) are made, and 0.5 s later `skylight_relay`
  fires `14_1179_logic_relay_skylights`: four antlions made by
  `14_1179_triggers_the_point_template_antlions` run across the skylights
  (`14_1179_ss_antlion_termite_mound_skylight_runner_01`,
  `14_1179_ss_antlion_termite_mound_skylight_runner_02`,
  `14_1179_ss_antlion_termite_mound_skylight_runner_04`,
  `14_1179_ss_antlion_termite_mound_skylight_runner_05`) and remove themselves; a hit ragdolls one. A look at
  `antlion_crawl_target` (or its timeout) fires `antlion_crawl_relay`,
  whose maker names nothing (`antlion_spawn_corner_crawl_out`).
  *Starts:* a player's hands (the lift), a look. *Alone:* no (who lifts;
  AI). *Need:* the lift Shared, a player causes it (the two-handed
  lift's entry; Question 22); the rest
  Shared, host decides.
- **The worker hall's barnacles.** A `trigger_once` (5328 -2000) saves
  (`autosave_exhibit_c`) and fires `relay_drop_barnacle_tongues` 0.25 s
  later: seven barnacles drop their tongues and ceiling panels wake over
  3 s (four of the barnacle names and two panel names name nothing), and
  4 s in the `trigger_barnacle_tiles` turn on, making a barnacle let go of
  a stuck object (`filter_barnacle_stuck_objs`). Its call to
  `template_armored_headcrab_in_cage` names nothing. The hall's other
  `twohander` (5148 -2136) drops the mannequins (`falling_mannequin`) at
  its B end. *Starts:* a place; a player's hands. *Alone:* no (physics,
  AI). *Need:* Shared, host decides (`npc_barnacle`'s entry; Question
  41); the lift Shared, a player causes it.
- **The greenhouse's zombies.** Walking in (5048 -1792) makes
  `tempalte_c_zombie_01`'s five lying zombies, saves, and makes both
  `point_template`s (above); four `trigger_once`s and any player's hit
  wake them (`StopTemporaryRagdollAndSetEnemy(!player)`; two more
  `trigger_once`s send it to `!self`, the trigger, and wake nothing). The
  far one's trigger, a hit on `exhibit_c_zombie_06` or one of those
  `!self` triggers fires `relay_zombie_guy_mask`: a mask is made 0.5 s later (`surprise_tiger_mask_template_1`) and parented to the zombie
  4.5 s after. At the gorilla's glass (4152, ten `func_shatterglass`
  panes) a look plays `zoo_gorilla`, and a broken pane opens its nav
  blocker. The subway-sign zombie: a `trigger_once` or a hit fires
  `1345_2885_logic_relay_spawning_zombie`
  (`1345_2885_zombie_spawn_sequence`: it drops from a sign and looks at
  the player). The gnats, the bloaters and the two grenade plants
  (`1345_1432_xen_grenade_spawner`, `1345_1648_xen_grenade_spawner`) are
  their entries. *Starts:* places, hits, a look. *Alone:* no (AI).
  *Need:* Shared, host decides; Question 2 (`!player`); the gorilla line
  Per player.
- **The aquarium headcrab.** Walking in (5508 -936) makes
  `aquariumHeadcrab` (a `prop_dynamic` headcrab in the tank,
  `template_aquarium_headcrab`); a look at it (5650 -912) plays its jump
  at the glass (`headcrab_zoo_jumpscare_trigger_dmx`), Alyx's
  `alyx_startled` 0.4 s later, and removes it 15.65 s later.
  `achievement_aquarium` fires from a `trigger_once` 1 s after.
  *Starts:* a place, a look. *Alone:* yes, given the same look. *Need:*
  the headcrab Shared, host decides (one look plays it for both); the line
  Per player. **Question (new):** a scare one player's look starts: play
  it for both, or for the one who looked (it is a prop, not an enemy)?
- **The Combine and the antlions.** `trigger_combine` (5964 -880) makes the
  canal platform's captain and grunt (`template_combine`; they hate
  antlions, `combine_hate_antlions_relation`), enables
  `fodder_antlion_maker` (endless, two alive, hating `antlion_bullseye`),
  saves, and makes a Combine body. `end_combine_vs_antlions_relay` ends it
  when a player walks in (`trigger_end_combine_vs_antlions`), the fodder is
  all dead, a soldier dies, sees or is hurt by a player, or a blast is
  heard (`trigger_detect_explosion`): `kill_fodder_antlions_relay`
  burrows and removes the fodder, the soldiers turn on the player
  (`combine_hate_player_relation`, `UpdateEnemyMemory(!player)`), the
  captain may throw manhacks, and `enemyfinder_plat_combine` is on for
  5 s. `trigger_stop_fodder_antlions_spawning` removes the maker (its
  outputs that would start the second arena's walkers are commented
  out). *Starts:* places, deaths, a player seen, a blast. *Alone:* no
  (AI, endless random spawns). *Need:* Shared, host decides
  (`npc_combine_s`'s and `npc_antlion`'s entries); Questions 1 and 2.
- **The canal waves.** A `trigger_once` at 6196 -151 fires
  `antlion_wave1_start`: the antlions' cry, the bullseye relation off,
  `npc_finder_exhibit_b` on, a ceiling drop 5.7 s later
  (`567_780_ss_antlion_portal`) and the burrowed medium maker (its blast to
  tip a generator names nothing). `antlion_wave1_counter` (3) fires
  `antlion_wave2_start`: antlions turn on zombies and barnacles 2 s later
  and two termite mounds make more (`567_4115_ss_antlion_portal`,
  `567_4117_ss_antlion_portal`). `counter_second_antlion_combat` (5)
  turns the finder off and saves. `trigger_burrow`, on once a player is
  past 6471 626, sends any antlion touching it underground. A trigger at
  6148 1158 opens the exhibit's nav blocker. *Starts:* places, deaths.
  *Alone:* no. *Need:* Shared, host decides; a client's kill counts on
  the host's counters.
- **The van.** `567_2825`'s parts flinch and break when hit: the tyres
  (`567_2825_van_left_front_tyre`, `567_2825_van_left_rear_tyre`,
  `567_2825_van_right_rear_tyre`, `567_2825_van_right_front_tyre`, a flinch animation that becomes the default), the
  headlights, grille and hood (`567_2825_van_headlight_right`,
  `567_2825_van_headlight_left`, `567_2825_van_front_grille`, `567_2825_van_hood`: an
  animation and a counter that sets a broken body group on the first hit
  and another at its maximum), the windows and the bumper (body groups;
  the bumper comes loose). A hand posed on the wheel sounds the horn while
  held (`prop_handpose`). *Starts:* damage; a player's hand. *Alone:* no
  (who hits what). *Need:* the hits Shared, a player causes it; the parts'
  state Shared, host decides; the horn Shared, a player causes it (a
  sound). Cheap to leave per game, but then the two players see a
  different van.
- **The health trap.** A wire (`port_health_trap`): powering
  `path_health_trap_2` fires `logic_tripmine_enable` (two trip mines arm,
  and `logic_tripmine_enable_awaken_zombie` once) and unpowering it
  `logic_tripmine_disable`; `path_health_trap_4` runs
  `timer_wire_sparks_health_trap` (random 0.85 to 2 s); `path_health_trap_5`
  fires `health_trap_door_open` once (the door unlocks and is pushed open;
  its light goes blue). The zombie (`template_ragdoll_zombie_exhibit_b_01`,
  made by a `trigger_once` at 6148 1016) lies as a body: a `trigger_once`
  at 5930 1321 wakes it at the player; if the mines are armed first, the
  awaken relay stands it up 6 s later, liking the player (`ragdoll_zombie_exhibit_b_01_likes_player`,
  `schedule_ragdoll_zombie_exhibit_b_01` once it stands); 9 s in, a look
  (`look_trigger_tripmine_zombie`) or its 6 s timeout turns it on the
  player, so it walks into the mines; a hit turns it at once. The Combine
  radio nearby: `567_5529_timer_combine_static` (random 2 to 4 s) picks
  pause or unpause of the static at random
  (`567_5529_case_combine_static`, a shuffle); a `trigger_once` plays the
  Combine voice once (`567_5529_relay_combine_static_pause`), walking out
  pauses it (`567_5529_relay_pause_static`) and a trigger by the exhibit
  unpauses it (`567_5529_relay_unpause_static`). Items:
  `post_trap_toner_items_template`, `exhibit_b_items_1_template`.
  *Starts:* a player's hands (the wire), places, a look, a hit, timers.
  *Alone:* no (the wire, AI; the static is random). *Need:* the wire
  Shared, a player causes it (`info_hlvr_toner_port`'s entry); the mines
  and door Shared, host decides (chapters 4 to 6's Question 12); the
  zombie Shared, host decides; the static Each game alone (a sound).
  **Question (new):** the zombie's 6 s "look" test reads one player's
  view; whose look should send it walking, the host's player's or
  either's?
- **The hidden room.** A `trigger_once` makes the caged zombie
  (`567_5553_template_exhibit_b_zombie_01`) and another the cage's
  headcrabs (`567_5553_template_cage_headcrabs`); walking up, a look or a
  hit wakes the zombie (`567_5553_relay_exhibit_b_zombie_01_getup`).
  Shooting the padlock breaks its constraint and fires
  `567_5553_11_locked_door_relay_break_lock` (the hasp falls, the door
  unlocks and is pushed); `567_5553_hidden_room_save` saves inside.
  *Starts:* places, a look, a shot. *Alone:* no. *Need:* the padlock
  Shared, a player causes it (chapter 7's cellar padlock); the door and
  zombie Shared, host decides.
- **The second arena and Eli's prison line.** A `trigger_once` (6452
  1392) saves, makes a Combine body and disables the background walker
  makers whose sequences are `567_5543_ss_antlion_crafted_walk_path_a`,
  `567_5548_ss_antlion_crafted_walk_path_a`,
  `567_5549_ss_antlion_crafted_walk_path_b`,
  `567_5550_ss_antlion_crafted_walk_path_c` and
  `567_5545_ss_antlion_crafted_walk_path_c`: nothing enables them (the
  only enables are commented out), so they never walk. A `trigger_once`
  at 6732 1393 makes an antlion crawling in from a corner
  (`567_2743_ss_antlion_portal`, with its blast template). A `trigger_once`
  at 7240 1374 adds to `counter_eli_prison_vo` and fires
  `567_5497_logic_relay_skylights` 1 s later (three skylight runners,
  `567_5497_ss_antlion_termite_mound_skylight_runner_02`,
  `567_5497_ss_antlion_termite_mound_skylight_runner_03`,
  `567_5497_ss_antlion_termite_mound_skylight_runner_05`);
  the other is the crawling antlion's death: Eli's
  `eli_prison` 2 s later and a dangerous save. The booby trap: picking up
  `currency_booby_trap` fires `relay_grenade_booby_trap` (the grenade
  arms, a push, the body and chair move); picking up the grenade first
  disables it and cuts its rope. Two `trigger_once`s send
  `Spawn_Antlions` and `Destroy_Antlions` to `antlion_water_tower`, which
  names nothing. *Starts:* places, a death, a player's hands (the pickup).
  *Alone:* no. *Need:* Shared, host decides; the pickups Shared, a player
  causes it; the line Per player. **Question (new):** the booby trap goes
  off for whoever picks up the resin: should it, with two players, and
  whom does the grenade hurt (chapters 1 to 3's Question 42)?
- **The storage building's wire puzzle.** Walking in (7224 2047) starts
  `589_timer_looping_toner_sparks` and makes the first items
  (`589_storage_toner_items_1_template`); the next `trigger_once` (7224
  2143) removes `npc_zombie_spawning_a` if the greenhouse made it early
  (its own save is commented out). The paths and ports (six ports, 26
  paths, `info_hlvr_toner_*` entries): `589_path_2` shows and enables port
  2 and sparks once (`589_relay_puzzle_a_wire_sparks`), `589_path_6` port 3
  (`589_relay_puzzle_b_wire_sparks`), `589_path_12` port 5 and the floor
  drain's look triggers, `589_path_9` port 4a (`589_relay_enable_port4a`,
  `589_relay_disable_port4a`) and the dead-end sparks
  (`589_relay_puzzle_c_wire_sparks_on`, `_off`, whose `589_dead_end_sparks_c`
  names nothing), `589_path_a` removes those two relays, `589_path_7` runs
  `589_electrical_box_1_spark_timer` (random 3 to 9 s), `589_path_1` sets
  the looping sparks to 12 to 35 s 25 s after it is powered, and
  `589_path_unlock_door` and `589_path_11` open the vertical door and the
  shield's panel (below). The looping sparks pick one, two or three bursts
  at random (`589_toner_looping_spark_random_pick`,
  `589_relay_toner_looping_spark_oneshot`); a `trigger_once` (7076 2692)
  plays three. `589_relay_puzzle_d_wire_sparks` and
  `589_relay_headcrab_vent_scare`: nothing fires them;
  `589_storage_toner_items_3_template`: nothing makes it. The two
  `589_cough_volume`s cough the player on entering and run `@timer_cough`
  while inside (as chapter 7's spores). *Starts:* a player's hands (the
  wires), places. *Alone:* no (who connects; the sparks are random).
  *Need:* the wires Shared, a player causes it (chapters 1 to 3's
  Question 29 for seeing it played); the doors and relays they open
  Shared, host decides; the sparks Each game alone; the cough Per player
  (Question 2).
- **The floor drain headcrab.** Once `589_path_12` is powered, a look at
  the drain (`589_look_trigger_floor_drain_hc`, two) fires
  `589_relay_spawn_ground_headcrab`: a blast lifts the drain's cover and
  the maker makes a headcrab that climbs out of the pipe
  (`589_6253_headcrab_pipe_spawn`, two sequences of that name: the
  headcrab's and the pipe's, `589_6253_npc_headcrab_pipe_spawn_prop`, an
  `npc_furniture`; `589_6253_pipe_and_headcrab_no_collision`). Its bottle
  blast names nothing. *Starts:* a look, after a wire. *Alone:* no (AI,
  one player's look). *Need:* Shared, host decides; the look as the
  aquarium's question.
- **The vertical door.** Powering `589_path_unlock_door` fires
  `589_vertical_door_relay_open`: `589_vertical_door` (a `func_door`) opens
  slowly, the light goes blue, an autosave, and once only
  `589_vertical_door_hc_spawn`: two headcrabs behind it and a finder, and
  `589_storage_zombie_trigger_spawn` is turned on. Unpowering closes it
  (`589_vertical_door_relay_close`, faster). While it moves, two flicker
  timers (`589_vertical_door_flicker_light_on_timer`,
  `589_vertical_door_flicker_light_off_timer`, each
  random 0.5 to 1.5 s) flash the light and make sparks; six
  `trigger_multiple`s on the door's path spark as it passes
  (`589_filter_vertical_door_spark_widget`). Two trip mines lie by it.
  *Starts:* a player's hands (the wire). *Alone:* no. *Need:* as
  `func_door`'s entry: Shared, host decides; the flicker Each game alone.
- **The storage zombies and the cough.** `589_storage_zombie_trigger_spawn`
  (on once the door opens) fires `589_storage_zombie_relay_spawn`: the
  leaning zombie (`589_storage_zombie_template_1`, sequence
  `589_storage_zombie_1_seq_wall`), the surprise zombie
  (`surprise_tiger_template_1`) and both `point_template`s (the kitchen's
  `npc_zombie_spawning_a`, on `zombie_spawn_sequence`). A player's cough
  (`@player_proxy` `OnPlayerCoughed`) fires
  `@relay_player_coughed_zombies_attack` while it is on (a trigger deep in
  the building turns it on, one by the vertical door off): the leaning
  zombie starts (`589_storage_zombie_1_relay_begin_seq`, which fires the
  relay again 2.5 s later), hunts `!player`, the kitchen zombie wakes
  (`589_prefab_storage_zombie_2_npc_activate`, `logic_relay_spawning_zombie`)
  and, if the Combine are in, they spot the player. A gunshot inside does
  the same (`589_storage_building_gunshot_listen_zombies`, on while a
  player is in a trigger); so do walking up and a hit.
  `589_storage_zombie_2_relay_begin_seq` (fired by an `ai_markup_hlvr`'s
  `OnKilled`; its call from the cough relay is commented out) aims at
  `589_storage_zombie_2_*`, which names nothing. *Starts:* a player's
  cough, a gunshot, places, hits. *Alone:* no (whose cough; AI). *Need:*
  Shared, host decides; the cough Per player. **Question (new):** a
  client's player's cough should wake the host's zombies and alert the
  Combine here (the map listens to the one player proxy): yes, and does
  every player's cough count (chapter 7's cough question asks it of
  Larry)?
- **The surprise zombie.** `surprise_tiger_npc_1` lies on a stand
  (`surprise_tiger_stand_1`, hinged); a hit pushes it, and the hinge's
  limit, a hit on the zombie or `589_surprise_trigger_zombie_proximity`
  fires `surprise_tiger_relay_zombie_wake`: it gets up at the player, the
  push fires, and its mask is made 0.5 s later and re-parented 4.5 s
  after. *Starts:* a place, hits, physics. *Alone:* no. *Need:* Shared,
  host decides; Question 2.
- **The shield panel.** Powering `589_path_11` enables
  `589_relay_combine_shield_goes_down` and unlocks `589_panel_switch` (a
  frankenswitch; posing a hand on its panel opens a door,
  `589_electrical_panel_3_door`, which names nothing, and picking up the
  other panel door breaks a hinge that names nothing). Pulling the switch
  back fires the relay: sparks along the cable over 3.7 s, the fence brush
  off, the branch `589_branch_combine_gate_down` true, the switch stays,
  `589_6941_cfence_relay_disable` 4 s later (the fence `589_6941` powers
  down), a dangerous save 4 s later, and the looping sparks stop.
  `589_6941_cfence_relay_enable`: nothing fires it. A `logic_auto`'s lock
  of `589_panel_switch_pulltwist` names nothing. *Starts:* a player's
  hands. *Alone:* no. *Need:* the switch Shared, a player causes it
  (`prop_animinteractable` `model=frankenswitch`'s entry, Question 22); the fence
  Shared, host decides (`func_combine_barrier`'s entry).
- **The Combine squad.** With the shield down and the vertical door open
  (`589_puzzle_end_combine_branch_listener`, which also stops the door
  closing again), `589_puzzle_end_combine_trigger_spawn` turns on; a
  player walking into it (6795 2868) fires `589_relay_ending_combine_spawn`:
  a charger and a grunt are made 0.75 s later
  (`589_puzzle_end_combine_template_1`, gagged, liking zombies, antlions
  and barnacles), their radio chatter plays, they patrol their
  `path_corner`s with callouts, and `@relay_player_coughed_combine_attack`
  is turned on (a cough: their lines, then
  `589_relay_ending_combine_spot_player` 3.25 s later).
  `589_relay_ending_combine_spot_player` fires on any of: a soldier's
  `OnFoundPlayer` or hurt by a player, the patrol's last corner, a gunshot
  (`589_storage_building_gunshot_listen`), a cough, or the zombies' cough
  relay: chatter stops, both hunt `!player`, they turn on the storage
  zombies (two of the three relation targets name nothing), their enemy
  finder is made, they speak and ungag, and the zombies turn on them
  2.1 s later. `589_puzzle_end_schedule_1` and `589_puzzle_end_schedule_2`: nothing
  starts them.
  Two deaths fill `589_counter_supply_room_combine` (the finder is
  removed). *Starts:* a place (after two wires and the switch), then the
  player seen, a shot, a cough. *Alone:* no. *Need:* Shared, host decides
  (`npc_combine_s`'s entry); Questions 1 and 2; the cough as above.
- **The end.** The fence down, the way west is open: the
  `trigger_changelevel` to `a4_c17_tanker_yard` (6236 2392, on from load,
  landmark `@landmark_alley1` and its `trigger_transition`) plays the end
  sound on the change. Nothing else must be true; the Combine squad and
  the zombies may still be alive. *Starts:* a place. *Alone:* yes
  (fixed). *Need:* Shared, host decides; Question 12 (the first player
  through takes both).

## Chapter 9: Revelations

`a4_c17_tanker_yard`. Level change to `a4_c17_water_tower`
(`changelevel_to_antlions_3`: fire); 8 checkpoints; a wire puzzle, sphere
trace hacks, an instant plug (a switch box), the crafting station.
**Enemies:** antlions (59 placed, 50 template makers), 7 grunts, a captain,
a suppressor, 4 zombies, 6 barnacles. 75 scenes, 99 hand poses.

### What co-op needs here (HM-312)

`a4_c17_tanker_yard`'s one-off scripted events, in about the order a player
meets them (the alley from the zoo and its Combine gate, the falling cables
and the vault, the antlion alley, the garage and its barnacles, the
eavesdropping, the scientist's building with its scenes, Combine, scanner
and brick wall, the courtyard and the lab, the waste dump with its spitter,
barrel crew, winch, trip-mine room, power unit and toilet elevator, then
the tanker yard's arena and its wire puzzle door), in the same shape as
chapter 8's part (*Starts*, *Alone*, *Need*; the Need values of
[coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 9` names
for this map (its `SCRIPTED` lines, 281 names) is listed under its event.
Found with `tools/entlump.py` (the wiring, templates included),
`tools/randomlogic.py` (what is random), `tools/storycues.py` (lines,
music, scenes and movers) and `tools/campaign.py` (starts, level changes,
saves). No route runs this map yet, so *Alone* rests on the wiring and on
[chapter.md](chapter.md) ("Random map logic", "Damage and constraint
breaks"). Each class is covered in general by its entry in
coop-requirements.md (chapters 1 to 3's, 4 to 6's or 7 to 11's: the
antlions, their makers, spawn destinations, sequences and spitters are
`npc_antlion`'s and `info_npc_spawn_destination`'s entries, HM-308; the
winch and the elevator's slide are the `combine_barrel_arm_winch` and
`citizen_switch_slide` entries; the trip-mine room's blast is
`trigger_hurt` `damagetype=64`'s); the short list there ("Chapter 9")
points back here. "Nothing fires it" means no output in the map's wiring,
templates included, names it; "names nothing" means an output (or a
sequence's actor) aims at a name no entity in the map has, so it does
nothing; "commented out" means the map's makers wrote `//`, `\\` or `_`
before an output or a name. Design questions are marked **Question:**; a
number is one in "Design questions for chapters 1 to 3" unless it says
chapters 4 to 6's, and a new one is left for HM-316 to number. *Built* is
left for HM-316.

**The same all through the map.** Alyx's radio lines
(`@player_radio_speak` `SpeakConcept`: `combine_wall_closing_radio_reaction`,
`substation_collapse_radio_reaction1` to `3`, `radio_wheres_gordon_been`,
`antlion_experiment`, `alyx_crowbar`, `alyx_gordon_concern`,
`radio_saving_humanity`, `alyx_russ_come_fight`; `manhole_vista_3` is
commented out): the voice-line rules, Question 43; their events are below.
The scenes' `SilencePlayer` calls go to `@player_speak_radio`, which names
nothing (the map's speaker is `@player_radio_speak`), so no scene here
silences Alyx. The music (the alley's `@snd_music_antlion_alley_*` with
`antlion_counter`, the arena's `snd_music_arena_combat*` with
`snd_music_arena_combat_antlion_counter`, two `logic_npc_counter_aabb`s
that set the close-combat mix by how near an antlion is,
`@snd_music_vault_catch`, `@snd_rumpel_music`, and the arena intro
trigger's two calls to `Xsnd_music_*`, which name nothing): Each game
alone. The hints: `2683_hint_mantle_delay` (five `hint_mantle_trigger`s)
and `2683_hint_jump_delay` (`hint_jump_trigger`, and
`hint_jump_rumple_chasm_trigger` once the brick wall is down), each
showing its hint 4 s later; `2683_hint_stand_delay` and
`2683_hint_crouch_delay`: nothing fires them. Per player, Question 44. The
visibility boxes (`@vis_box_intro_alley`, `@vis_box_waste_dump_01` and
`_02`, `@vis_box_tanker_yard`, `vis_box_scientist_room`), switched by
player triggers as the player moves between areas: they only hide what the
player can't see. **Question (new):** should a client's game switch its
own visibility boxes by its own player's place (the triggers are host-only
logic, so today they follow the host's player, and a client's player in
another area could see holes)? The flashlight: off and on by
`trigger_flashlight_on` and `_off` (`player_proxy_waste_pit`
`SetFlashlightEnable`) at the garage's dark corridor, and off again
before the scientist's room: Per player (Question 31). The breakable
boards (19 nailed boards: `3_8731_514` to `517`, `616`, `617`, `6192` to
`6199`, `19_7533` to `7536`, `19_7557`; each with its
`*_relay_removed_board`: `3_8731_514_relay_removed_board`,
`3_8731_515_relay_removed_board`, `3_8731_516_relay_removed_board`,
`3_8731_517_relay_removed_board`, `3_8731_616_relay_removed_board`,
`3_8731_617_relay_removed_board`, `3_8731_6192_relay_removed_board`,
`3_8731_6193_relay_removed_board`, `3_8731_6194_relay_removed_board`,
`3_8731_6195_relay_removed_board`, `3_8731_6196_relay_removed_board`,
`3_8731_6197_relay_removed_board`, `3_8731_6198_relay_removed_board`,
`3_8731_6199_relay_removed_board`, `19_7533_relay_removed_board`,
`19_7534_relay_removed_board`, `19_7535_relay_removed_board`,
`19_7536_relay_removed_board`, `19_7557_relay_removed_board`; as in
`a2_pistol`): a hit makes the board's
`*_relay_break_or_fall` pick at random, so the boards are random map
logic; chapter.md's rule (only the host's game picks; a client's hit is
reported and the host fires it) covers them. The cars and the van in the
alley and the arena (`3_5576`, `3_7101`, `1489_1611`, `3_9146`: headlights,
grilles, bonnets, tyres and windows that bounce and break on hits,
`3_5576_car_headlight_left`, `3_5576_car_front_grille`,
`3_5576_car_headlight_right`, `3_5576_car_bonnet`,
`3_5576_133_car_sedan_01_tire`, `3_7101_car_front_grille`,
`3_7101_car_headlight_left`, `3_7101_car_headlight_right`,
`3_7101_car_bonnet`, `3_7101_car_front_grille_frame`,
`3_7101_256_car_hatchback_b01_tire` to `3_7101_259_car_hatchback_b01_tire`
(`3_7101_257_car_hatchback_b01_tire`, `3_7101_258_car_hatchback_b01_tire`),
`3_9146_van_left_front_tyre`, `3_9146_van_left_rear_tyre`,
`3_9146_van_right_rear_tyre`, `3_9146_van_right_front_tyre`,
`3_9146_van_headlight_right`, `3_9146_van_headlight_left`,
`3_9146_van_front_grille`, `3_9146_van_hood`, `1489_1611_car_front_grille`,
`1489_1611_car_headlight_left`, `1489_1611_car_headlight_right`,
`1489_1611_car_bonnet`, `1489_1611_car_front_grille_frame`,
`1489_1611_256_car_hatchback_b01_tire` to
`1489_1611_259_car_hatchback_b01_tire` (`1489_1611_257_car_hatchback_b01_tire`,
`1489_1611_258_car_hatchback_b01_tire`), with their counters, cases and
branches): no randomness, but each part's state counts the hits it took.
*Alone:* no (a hit in one game only). *Need:* Shared, a player causes it
(as chapter.md's damage rule: a client's hit on a prop with outputs is the
host's to run). The ammo for an empty gun (`trigger_out_of_ammo_spitter_building`
with `out_of_ammo_case_spitter_building`, which picks at random and makes a
clip with `out_of_ammo_spawner`, an `env_entity_maker`;
`out_of_ammo_case_waste_pit` and `out_of_ammo_case_pre_tanker_yard`:
nothing fires them, and the clip's call to
`trigger_out_of_ammo_waste_pit` names nothing): as the out-of-ammo triggers
before (chapter.md; Question 51). Test relays: nothing fires
`@relay_debug_rumpel_building`, `@relay_debug_spawn_combine`,
`@relay_debug_spawn_scanner` (its `logic_auto` call is commented out),
`@relay_debug_cancel_rumpel_choreo` (fired only by the other two) or
`@debug_relay_destroy_bloater` (they teleport `!player` with
`debug_teleport_player_rumpel_building` and `_rumpel_room`, kill the
alley's antlions with `trigger_debug_kill_antlions`, cancel the scientist's
scenes and blow up the toilet's bloater with `debug_bloater_killer`):
nothing to replicate. An editor note (`info_notepad`) holds an output to
`relay_cable_cut`, which names nothing (the relay is `@relay_cable_cut`)
and which a note can't fire.

**How it starts.** `a4_c17_zoo`'s level change keeps the player where they
stood, relative to `@landmark_alley1` (7331 2495 -59), in the alley. Two
`info_player_start`s: 7160 2493 -85 (flagged, with `3_7907_player_equip`
above it) and an unflagged one at the tanker yard's door (4791 5907 224),
by its place for the makers' tests. At load the `logic_auto`s open the
gate's switch box (`3_8223_mesh_combine_switch_box`), set the lab's antlion
juicers (`3_8731_856_dead_antlion` dead, `3_8731_856_pumping_antlion_02` on
its other loop), open locker `19_7105` (its plug starts hacked) and leave
`3_8731_888` shut, light the power unit (`19_6993`), make the waste dump's
upgrade-station blocker solid (`blocker_upgrade_station_door`, which names
nothing), make the tanker yard's backtrack blocker not solid, set the wire
puzzle's lights off, make the grenade tube not solid (`fb_grenade_tube`),
put the scientist in place and make him unhurtable
(`damage_filter_invincible_scientist`), and move the building eater's
sequence to its start (`25_7984_ss_eat`, below). One more `logic_auto`
tests `b_rumpel_combine_01_enroute_to_ss` on a loaded save. The way back
(the `trigger_changelevel` to `a4_c17_zoo` at 7697 2753 -11, landmark
`@landmark_alley1`) is on from load; a second `trigger_changelevel` at 7202
2496 -11 (its map key this map itself) starts off and nothing turns it on.
**Fail states:** antlions (59 placed and 50 makers, the four spitters among
them), 4 zombies, 6 barnacles, the Combine (7 grunts, the suppressor and
the captain, below), a Xen bloater, the explosive barrels and gas can of
the trip-mine room, three `trigger_hurt`s in the scientist's building (6156
4098 440 and 616, 6076 3890 616, players only through `@filter_player`:
the drops of the crawlspace and the lift shaft), the trip-mine room's
blast (`tripwire_room_hurt`), and the two hurts under and around the toilet
elevator (below). **Blocks:** the Combine gate (`intro_gate_01` and `_02`
with `gate_clip`) until the switch box is hacked and its button pressed;
the alley's nav blocker (for NPCs only); the brick wall in the scientist's
building until the captain's grenade breaks it; the waste pit until the
barrel arm is swung over; the Combine door to the crafting station until
the power unit has a battery or a heart; the tanker yard's backtrack
blocker once the arena starts; and the door out of the tanker yard until
the wire puzzle is solved. It ends at `changelevel_to_antlions_3` (2275
6544 96, to `a4_c17_water_tower`, landmark `landmark_antlions_3`, on from
load), past that door; its `OnChangeLevel` plays the end sound.

- **The alley gate and the gantry soldier.** A `trigger_once` (6882 2616
  316) fires `relay_gantry_combine_button_press`: `template_enemy_combine_gantry`
  makes `combine_gantry_01` (a grunt, gagged, hating the player through
  `combine_gantry_01_relationship_01`, with `item_manager_combine_gantry_01`),
  who walks to the gate's button (`combine_gantry_01_push_button_ss`,
  aiming at `!player`, speaking twice). 4.2 s into it `relay_gate_close`
  shuts `intro_gate_01` and `intro_gate_02` (`gate_clip` on, the gate's
  lights red, Alyx's `combine_wall_closing_radio_reaction`), and 4.6 s in
  `relay_close_button_case` shuts the switch box. A trigger by the gate
  (`trigger_gate_anim_speedup`) shuts it 2.5 times faster and starts the
  fight at once (`relay_gantry_combine_early_combat`); so does a gunshot
  (`gantry_combine_gunshot_listen_early_combat`) or a hit on him. Two more
  gunshot listeners (`gantry_combine_gunshot_listen`) test
  `@b_alyx_gantry_talking` and cut Alyx's line short. Its call to the
  patrol relay goes to `relay_gantry_combine_patrol`, which names nothing:
  that relay is named `\\relay_gantry_combine_patrol`, commented out, and
  nothing fires it. *Starts:* a place; a shot or a hit. *Alone:* no (the
  soldier's AI). *Need:* Shared, host decides (`npc_combine_s`'s entry);
  the gate Shared, host decides; the gunshot listeners hear the host's
  player only (`logic_gameevent_listener`'s entry); Questions 1, 2.
- **The switch box.** `3_8223_switch_box_hack_plug` (a holo hack, puzzle
  type 5, the instant plug in the box) opens `3_8223_mesh_combine_switch_box`
  and its cover (`3_8223_prop_button_cover`) and, 1.6 s later, enables the
  pointing hand pose; posing a hand on it presses `3_8223_prop_button` and
  fires `relay_gate_open` (the gate opens, `gate_clip` off, a save, the
  gate finder is removed, `trigger_gate_autosave` on, the alley's intro
  music). Its five indicator lights (`3_8223_indicator_light1` to `5`)
  name nothing. *Starts:* a player's hands (the hack, the hand pose).
  *Alone:* no. *Need:* Shared, a player causes it (the hacking plug's and
  `prop_handpose`'s entries; Questions 23, 29); the gate Shared, host
  decides.
- **The falling cables and the vault.** When the gantry soldier dies,
  `trigger_cables_fall` (a look at `look_target_cables_fall`) and
  `trigger_substation_pigeons` turn on; a look, or the `trigger_once` at
  6451 2886 436 (1 s later), fires `relay_cables_fall` and
  `@relay_cable_cut`. The cable (`cable_a`) is cut and falls, 10 s later
  the Combine vault in the sky (`vault`) moves off
  (`tanker_yard_vault_mover_anim`, its skin and SOS lights; its calls to
  `temp_brush_sos_lights` and `lights_vault_sos` name nothing), Alyx's
  `substation_collapse_radio_reaction1` plays, 16 s in
  `relay_tractor_beam_on` starts the vault's beam (`fx_vault_beam`, two more
  lines), the cables hit the ground at 21 s, and at 22 s
  `relay_rustle_up_antlions` wakes the antlions (below).
  `@snd_vault_crash_relay` plays the crash. The pigeons
  (`relay_substation_pigeons`, `point_template_substaiton_pigeons`) fly
  off the substation. *Starts:* a death, then a look or a place. *Alone:*
  yes once started (timed relays, the vault's animation), but who looks
  is the host's player's (trigger_look's entry). *Need:* Shared, host
  decides (Question 13: a scene the first player starts); the vault and
  cable are big moving props both must see in step; the lines Per player
  (Question 43); the pigeons as chapter 1's birds (Question 8).
- **The background antlions.** `relay_rustle_up_antlions` spawns
  `3_5693_spawn_antlions` (a termite mound in the distance: two antlions
  that burrow and unburrow in a loop through `3_5693_trigger_antlion_01`,
  `3_5693_trigger_antlion_02` and `3_5693_trigger_antlion_03`, a walker on `3_5693_ss_antlion_termite_mound_walking`
  and a hovering one on `3_5693_ss_antlion_termite_mound_buzzing`; shooting
  one makes it ragdoll or burrow and go), fires
  `relay_rustle_up_side_antlions` (makers `3_7659` and `3_7660` for 15 s,
  then `relay_despawn_side_antlions`), and enables the twelve walker
  makers `3_7649` to `3_7674` (each an endless maker whose antlion digs
  out, walks a path and is removed at its end:
  `3_7649_ss_antlion_crafted_walk_path_a`,
  `3_7650_ss_antlion_crafted_walk_path_b`,
  `3_7651_ss_antlion_crafted_walk_path_c`,
  `3_7652_ss_antlion_crafted_walk_path_c`,
  `3_7653_ss_antlion_crafted_walk_path_b`,
  `3_7654_ss_antlion_crafted_walk_path_a`,
  `3_7659_ss_antlion_crafted_walk_path_a`,
  `3_7660_ss_antlion_crafted_walk_path_b`,
  `3_7663_ss_antlion_crafted_walk_path_a`,
  `3_7664_ss_antlion_crafted_walk_path_b`,
  `3_7665_ss_antlion_crafted_walk_path_c`,
  `3_7672_ss_antlion_crafted_walk_path_a`,
  `3_7673_ss_antlion_crafted_walk_path_b`,
  `3_7674_ss_antlion_crafted_walk_path_c`). `relay_despawn_intro_alley_antlions`
  (when the alley's Combine arrive, below) disables them and removes the
  mound's antlions (`3_5693_logic_relay_antlion_destroy`). The mound's
  third antlion (`3_5693_antlion_termite_mound_03`) and the skylight
  relay's eight sequences (`3_5693_ss_antlion_01` to `08`) name nothing,
  and nothing fires `3_5693_logic_relay_skylights`. *Starts:* the cable's
  relay; a place. *Alone:* no (made by makers; the walkers' paths are
  fixed, but when each maker spawns is the host's). *Need:* Shared, host
  decides (`npc_antlion`'s entry, "Background walkers").
- **The building eater.** `25_7984_ss_eat`, a sequence on the skyline
  whose actor `25_7984_building_eater` names nothing; the load moves it to
  its start and nothing fires `25_7984_logic_relay_eat` or
  `25_7984_logic_relay_reset`, so it never plays. *Starts:* nothing (the
  load only places it). *Alone:* yes. *Need:* nothing to replicate.
- **The antlion alley.** `trigger_first_antlion_wave` (6062 3266) fires
  `antlion_alley_start`: makers `3_1079`, `3_1241`, `3_1273` (antlions
  climbing over the Combine wall and barricades:
  `3_1079_ss_antlion_portal`, `3_1241_ss_antlion_portal`,
  `3_1273_ss_antlion_portal`) and `3_5713` (out of a termite mound,
  `3_5713_ss_antlion_portal`), and turns on `enemyfinder_intro_alley`. Its
  `*_portal` calls name nothing (as HM-308 found). The three climbers'
  deaths count on `antlion_alley_wave2_counter`; at 3 it enables
  `trigger_wave_2`, which fires `antlion_alley_wave2` (a save; makers
  `3_446`, `3_5763`, `3_5764` with `3_446_ss_antlion_portal`,
  `3_5763_ss_antlion_portal`, `3_5764_ss_antlion_portal`).
  `@antlion_death_counter` counts the mound antlions (plus 3 from the
  wave counter); at 7 it stops the alley's music and opens
  `alley_nav_blocker`. A trigger at 5341 3687 saves; its calls to an upper
  street maker are commented out (`_OnTrigger`) and name nothing.
  `trigger_burrow` (on from the trigger at 5198 3900) makes any antlion in
  it burrow. *Starts:* places; deaths. *Alone:* no (makers, AI). *Need:*
  Shared, host decides (HM-308's entry); a client's kill counts on the
  host's counters (Question 2).
- **The alley's Combine.** `trigger_spawn_alley_combine` (5940 3266)
  spawns `template_combine_alley` (`combine_intro_alley_01`, a grunt, and
  `combine_intro_alley_02`, the suppressor, with their item managers; the
  suppressor runs `schedule_combine_intro_alley_02`) set to hate the
  antlions, and despawns the alley's background antlions. A grunt's death
  makes an enemy finder (`template_enemy_finder_alley_combine`); both
  deaths (`counter_combine_intro_alley_deaths`, 2) enable the second
  eavesdrop trigger (below). The trigger at 5198 3900 also kills the
  gantry soldier if he still lives, and the side antlions' makers.
  *Starts:* a place. *Alone:* no. *Need:* Shared, host decides
  (`npc_combine_s`'s entries; chapters 4 to 6's Question 4 for the
  suppressor); Questions 1, 2.
- **The garage: barnacles and the cone zombie.** `garage_trigger_setup`
  makes the garage's barnacles (`garage_barnacle_template`); a trigger at
  5956 3988 416 fires `garage_relay` (a teleport-invalid area on,
  `template_zombie_cone` and its ammo, a save, and the zombie's template,
  `point_template`, which makes `3_8731_1076_npc_zombie_spawning_a`, a
  zombie slapping a traffic cone on its idle). Two triggers (5637 4425,
  5571 4561), or a hit on it, start its exit
  (`3_8731_1076_logic_relay_spawning_zombie`,
  `3_8731_1076_zombie_spawn_sequence`). `relay_zombie_slapping_cone_damaged`
  (a hit on the cone or the zombie, or taking `alley_item_1`) frees the
  cone, makes the zombie's targets and finder. Hands in the trigger at
  5732 4520 (`@filter_hands`), a broken board there, or taking
  `alley_item_1` fire `relay_barnacle_tongue_drop`: the three
  `garage_exterior_barnacle_*` drop their tongues over 0.45 s. The three
  barnacles and the zombie count on `alley_gang_death_counter`; at 4 it
  enables `@roof_b_look_trigger` (below); its call to
  `primary_barnacle_dead` names nothing. *Starts:* places; a player's
  hands; a pickup; hits. *Alone:* no. *Need:* Shared, host decides
  (Question 41 for the barnacles); the hands trigger is the host's
  player's (Question 2-like: whose hands count; chapters 1 to 3's Question
  5's kind).
- **The eavesdropping.** `eavesdrop_start_trigger` (a look at
  `eavesdrop_look_target`, or its time out), a `trigger_once` at 5944 4332,
  or `eavesdrop_start_trigger_b` (once both alley Combine are dead, a look,
  2.25 s later) fires `eavesdrop_start_relay`: the alley Combine are
  removed, `@snd_rumpel_music` starts and the radio scene `eavesdrop_start_1`
  plays (`eavesdrop_suit_1.vcd`). 2.5 s after it ends
  `eavesdrop_contractor_pt_1` (enabled by the trigger at 5724 4170, or
  fired early by `trigger_start_contractor_pt_1_early`) starts
  `vcd_eavesdrop_contractor_1`; 9 s after that one ends,
  `eavesdrop_pt2_after_pt1_relay` fires `eavesdrop_pt2_relay`
  (`vcd_eavesdrop_contractor_2`), unless the player left the building
  (`trigger_player_left_rumpel_building` kills it). A trigger at 6196 4184
  and `trigger_contractor_eavesdrop_3` test whether each part finished
  (`b_eavesdrop_contractor_1_finished`, `_2_finished`), waiting with
  `timer_wait_for_eavesdrop_1` and `timer_wait_for_eavesdrop_2` until it
  has, then play the next (`eavesdrop_pt3_relay`,
  `vcd_eavesdrop_contractor_3`). *Starts:* a look or a place; the scenes'
  ends. *Alone:* no (who looks and walks is the host's player). *Need:*
  Shared, host decides; the radio voices heard by both (Question 13;
  Question 43 for whose radio).
- **The window scientist and the footsteps.** The trigger at 5724 4170 (or
  the second eavesdrop look) fires `relay_window_walk`:
  `pt_window_scientist` makes `scientist_window_walk`, who walks past the
  window (`ss_scientist_window_walk`) and is removed 4 s in; the footsteps
  overhead switch from `3_8731_6290_relay_footstep_sequence_01`,
  `3_8731_6290_relay_footstep_sequence_02` and
  `3_8731_6290_relay_footstep_sequence_03`
  (started by the trigger at 5524 4120, a loop of sounds every 12, 14 and
  8 s) to `3_8731_1226_relay_footstep_sequence_01`,
  `3_8731_1226_relay_footstep_sequence_02` and
  `3_8731_1226_relay_footstep_sequence_03`, which run
  until the scientist's scene starts. *Starts:* a place or a look.
  *Alone:* yes once started (fixed timers), but started by the host's
  player. *Need:* the scientist Shared, host decides; the footsteps Each
  game alone if both games start them together, otherwise Shared, host
  decides (they are sounds only).
- **The crawlspace and the scientist's scene.** In the scientist's building
  a trigger (6248 4212) turns the flashlight off and enables
  `scientist_start_look_trigger`; a look at `look_target_rumpel_scene_start`
  (or its time out) fires `relay_start_rumpel_choreo`: the player can't
  attack (`player_proxy_waste_pit` `SetCanAttackDisable`), the contractor
  scenes are cancelled and removed, the teleport magnet and the shaft's
  invalid area go, the light look trigger turns on, the two status lights
  (`3_8731_950_3611_*`, `3_8731_950_4370_*`, with their timers
  `3_8731_950_3611_timer_blink`, `3_8731_950_3611_timer_blink_red`,
  `3_8731_950_4370_timer_blink`, `3_8731_950_4370_timer_blink_red`) blink
  blue, and `relay_rumpel_choreo_start` starts the scientist's scene
  (`eavesdrop_scientist`, `scientist_main.vcd`), his shadow play
  (`scientist`, a `generic_actor`, on `ss_scientist_shadowplay`, removed at
  its end) and the advisor's screens (`advisor_screens_turnOn`:
  `spawner_screen`, `advisor_screen1`, `advisor_screen2`, `advisor_screen3`,
  `advisor_screen4`, `advisor_screen5` and `advisor_screen6` lit). When it
  ends, or 42 s in, `relay_rumpel_choreo_pt2` plays `eavesdrop_mystery`
  (`radio_about_gordon.vcd`) 2.5 s later, turns the screens off 5 s in
  (`advisor_screens_turnOff`: the movie removed, `advisor_screen1` to
  `advisor_screen7` close), the lights steady, and 45 s in (or at the
  scene's first cue) spawns the grunt and lets the player attack again.
  `rumpel_light_look_trigger` sets the lights steady blue when looked at.
  The two `3_8731_950_440_cfence_*` relays (a Combine fence, a
  `func_combine_barrier`): nothing fires them; the fence stays as placed.
  *Starts:* a place, then a look; the scene's end or a timer. *Alone:*
  yes once started (timed), but who looks is the host's player.
  *Need:* Shared, host decides (Question 13); "can't attack" goes to
  `!player`-like `logic_playerproxy`: Per player, but set by host logic,
  so a client's player can shoot during the scene (Question 9's kind).
  **Question (new):** while the scientist's scene runs the map stops the
  player from attacking; should every player be stopped, and should a
  client's shot that hits the scientist or a screen do anything?
- **The grunt's patrol, the scanner and the captain.**
  `relay_spawn_rumpel_combine_01` spawns `pt_combine_rumpel_hall_01`
  (`combine_rumpel_hall_01`, a grunt, gagged, with `resupply_rumpel_01_items`),
  enables `radio_eavesdrop_exit_trigger` and 11 s later fires
  `relay_patrol_starts` (also from `trigger_patrol_starts`, or on a loaded
  save through `b_rumpel_combine_01_enroute_to_ss`): he walks in
  (`ss_combine_rumpel_hall_01_patrol`, aiming at `!player`). Filtered
  triggers on his path block the hall's nav (`trigger_rat_crawl`), make
  the scanner (`trigger_scanner_spawn`: `spawner_scanner` makes `scanner`,
  an `npc_furniture` with one health that flies in on `ss_scanner_enter`,
  looking at `!player`, and is removed at its end; its sounds
  `snd_scanner_*` name nothing) and, at the end
  (`trigger_patrol_end`), `relay_rumpel_combine_01_attacks` 6.5 s later:
  he investigates (`ss_combine_rumpel_hall_01_investigate`) and then,
  through `ai_schedule_combine_rumpel_01` and `timer_news_bullseye` (every
  4 to 7 s, `logic_case_new_bullseye` `PickRandomShuffle`, one of eight
  bullseyes in the brick wall; `relay_kill_bullseyes` clears them), shoots
  at the wall; 12.5 s in, `relay_spawn_rumpel_combine_02` throws a grenade
  through the tube (`pt_rumpel_hall_grenade_01`, armed for 8 s, pushed by
  `grenade_push`; players in `trigger_filter_grenade_damage` get
  `damage_filter_grenade`) and spawns the captain
  (`pt_combine_rumpel_hall_02`: `combine_rumpel_hall_02`, `combine_captain`,
  running `ai_schedule_combine_rumpel_02`, set against the wall's
  bullseyes until a filtered trigger on his path joins him to the squad). The grenade's blast
  breaks the brick wall (`3_8731_950_487_relay_break_brick_wall`: the fake
  wall removed, debris made), opens the way out of the crawlspace (it
  enables `trigger_player_exited_crawlspace`, and a player leaving through
  it stops the bullseyes and the gunshot listener), and enables the jump
  hint. A hit on the grunt or the scanner, or a gunshot
  (`rumpel_combine_gunshot_listen`), starts the fight early
  (`relay_start_combat_early`, `relay_scanner_damaged`). Both deaths
  (`@math_counter_rumpel_combine_deaths`, 2) fire `@relay_eavesdrop_exit`
  9 s later (Alyx's `radio_wheres_gordon_been`, a save).
  `rumpel_hall_grenade_01`'s blast is a fail state. *Starts:* the scene's
  end or a timer; places on the soldier's path; a shot, a hit; deaths.
  *Alone:* no (AI, and the bullseye pick is random: chapter.md's rule, the
  host's game picks). *Need:* Shared, host decides; the scanner and the
  wall Shared, host decides; the grenade-damage filter Per player but set
  by host triggers (`!activator`, so the player who walks in);
  Questions 1, 2, 42. **Question (new):** the bullseye timer makes the
  soldiers shoot the brick wall at random spots until a grenade breaks
  it; should a client's player be able to break the wall's way out first
  (today only the grenade does)?
- **The lift shaft out.** In the building's lift shaft, triggers at 5930
  3892 596 and 524 move the teleport magnet down the shaft
  (`scientist_elevator_shaft_tele_magnet_01` to `_03`) and turn off the
  shaft's invalid areas; the first enables `radio_eavesdrop_exit_trigger`,
  which fires `@relay_eavesdrop_exit` 2.25 s later. Its call to start
  `eavesdrop_exit` (`radio_saving_humanity.vcd`) is commented out (`//Start`),
  so that scene never plays here. *Starts:* a place. *Alone:* no (host
  triggers). *Need:* the magnets Per player, but moved by the host's
  player (chapters 4 to 6's Question 7: map logic that follows one player
  through a trigger).
- **The roof antlions.** `roof_look_trigger` (a look at `roof_look_target`
  from the courtyard), `@roof_b_look_trigger` (after the garage's four
  deaths) or a `trigger_once` at 5718 4862 fire `roof_antlion_spawn_relay`:
  two bullseyes (`pt_roof_antlion_bullseye`) the roof antlions hate for
  15 s (they like the player for that time), and
  `19_4764_point_template_scripted_antlion_entrance` makes
  `@rooftop_antlion`, which climbs into a window
  (`19_4764_logic_relay_ceiling_cling_and_drop_02` starts
  `19_4764_ss_antlion_portal` and, 13 s later,
  `19_4764_ss_antlion_portal_looping_and_exti`, at whose end it is
  removed; a hit by the player skips to the exit). The bullseye's death
  breaks three boards (`19_7533`, `19_7534`, `19_7536`). *Starts:* a look,
  a death count or a place. *Alone:* no. *Need:* Shared, host decides
  (Question 13 for the look).
- **The antlion lab.** Five `npc_furniture` juicers
  (`3_8731_856_pumping_antlion`, two; `3_8731_856_dead_antlion`, two;
  `3_8731_856_pumping_antlion_02`) loop at load; three look triggers
  (`3_8731_856_trigger_look_at_antlions_01`, `_02`,
  `19_7493_trigger_look_at_antlions_03`) play Alyx's `antlion_experiment`
  once. *Starts:* load; a look. *Alone:* yes (loops at load). *Need:* the
  juicers Each game alone; the line Per player (Question 43).
- **The lockers.** `3_8731_888_locker_hack_plug` (a sphere-trace hack)
  opens `3_8731_888_combine_locker` and makes its items
  (`waste_locker_template_1`); `19_7105_combine_locker` starts open (its
  plug starts hacked and is disabled at load). *Starts:* a player's hands.
  *Alone:* no. *Need:* Shared, a player causes it (the hacking plug's
  entry, Question 29); the items as pickups (Question 26).
- **The courtyard and the walkway zombie.** A `trigger_once` (5508 4876)
  enables makers `19_5821` and `19_5822` (antlions over the window:
  `19_5821_ss_antlion_portal`, `19_5822_ss_antlion_portal`) and the
  walkway zombie's wake relay; 19_5822's death fires
  `relay_window_antlions_second_wave` 2 s later (maker `19_5801`,
  `19_5801_ss_antlion_portal`), unless a trigger at 5140 5384 has
  disabled it; their `*_logic_relay_burrow_away` calls name nothing. A
  trigger (5636 4764) saves and makes `zombie_waste_dumping_pit`, a zombie
  lying on the walkway; `relay_wakeup_walkway_zombie` (a trigger at 5118
  5024, or the player hit by antlion spit, `player_proxy_waste_pit`
  `OnPlayerHitBySpit`) gets it up after `!player`. The four deaths
  (`counter_waste_dump_deaths`) start Alyx's concern timer 4 s later.
  *Starts:* places; spit on the player; deaths. *Alone:* no. *Need:*
  Shared, host decides; `OnPlayerHitBySpit` is the host's player's
  (`logic_playerproxy`; Question 2). Its call to `pit_crane_weight` names
  nothing.
- **The canal spitter.** `canal_trigger` (5632 5272 48) makes
  `spitting_burrowed_antlion` (`npcmaker_antlion_canal_spitter`, which
  unburrows at one of two `lower_canal_spitter_spawn_destination`s); its
  death fires `relay_spawn_second_spitter` (the maker makes one more 2.75
  s later). *Starts:* a place; a death. *Alone:* no. *Need:* Shared, host
  decides (HM-308's spitter kind).
- **The barrel crew.** `19_6766_trigger_once_start` (5100 5058), or a
  player starting to heal at the health station at 4880 4957
  (`OnHealingPlayerStart`, 1.25 s later), fires
  `19_6766_logic_relay_combine_spawn`: `19_6766_template_combine` makes
  two grunts carrying a barrel (`19_6766_combine_soldier_spawned` and
  `_b_spawned`) on `19_6766_scripted_entrance_combine_s` and
  `19_6766_scripted_entrance_b_combine_s` with their scene
  (`19_6766_vcd_combine_clean_up`, `combine_waste_crew.vcd`), patrol-blind.
  A shot at either (`19_6766_trigger_exit_scripts_front_shot`,
  `19_6766_trigger_exit_scripts_back_shot`), a gunshot
  (`19_6766_barrel_combine_gunshot_listen`), the back one hearing combat or
  seeing the player, or a trigger at 5292 4994, fires
  `19_6766_trigger_exit_scripts`: they drop the barrel and turn to fight
  (`19_6766_scripted_exit_combine_s`, `19_6766_scripted_exit_b_combine_s`,
  their aim and fire relays). A trigger at 5024 5476 removes them if they
  are still there. *Starts:* a place; a player healing; shots. *Alone:*
  no. *Need:* Shared, host decides (Questions 1, 2). **Question (new):**
  the barrel crew also comes when a player starts healing at one health
  station; should a client's player healing there bring them (today only
  the host's station use fires it)?
- **The barrel arm bridge.** `bridge_crank` swings `driven_bridge` over
  the waste pit; A makes `drawbridge_brush` solid, B locks it and starts
  `timer_alyx_gordon_concern` (Alyx's `alyx_gordon_concern`, until the
  trigger at 5348 5652 removes it). A trigger at 5024 5476 starts
  `timer_alyx_give_gordon_a_gun` 1.75 s later (Alyx's `alyx_crowbar`, until
  the trigger at 5331 5888 removes it) and removes the courtyard's antlions
  and the barrel crew. *Starts:* a player's hand; places. *Alone:* no.
  *Need:* as the `combine_barrel_arm_winch` entry; the lines Per player
  (Question 43).
- **The trip-mine room.** `tripwire_room_trigger_setup` makes
  `tripwire_room_template` (two explosive drums and a gas can by trip
  mines). Shooting the hatch above (`hatch_breakable`, 1 health) drops it
  (`hatch_explosion`) and gives players under it the blast filter
  (`trigger_filter_blast_damage`). When a drum or the can breaks,
  `trip_main_backup_1` and `_4` explode and `tripwire_room_relay` turns
  `tripwire_room_hurt` on for 0.5 s, makes the stairs and their two
  zombies (`stairs_template`), lets the hall's boxes move, makes the
  battery (`waste_ammo_building_template_2`) and saves. A trigger at 5340
  5572 wakes the two stairs zombies after `!activator` and makes the vial and
  its barnacle (`waste_vial_template_1`). *Starts:* a shot or a mine; places. *Alone:* no (who sets it
  off; the blast's physics). *Need:* as `trigger_hurt` `damagetype=64`'s
  entry; the trip mines as chapters 4 to 6's Question 12; Question 46
  (death).
- **The power unit and the crafting station door.** `19_6993_trigger_open_power_unit`
  opens the unit when a player is near (`19_6993_powerunit_anim_open`,
  hologram 2.5 s later through `19_6993_powerunit_relay_start_hologram_delay`);
  the battery from the trip-mine room (through a `trigger_lerp_object`,
  `19_6993_powerunit_relay_battery_inserted`) or a reviver's heart
  (`19_6993_powerunit_relay_reviver_inserted`; taking it out,
  `19_6993_powerunit_relay_reviver_removed`) fires
  `19_6996_combine_door_open_relay`: the Combine door (`19_6996_door_prop`)
  opens. `19_6996_combine_door_close_relay`,
  `19_6996_combine_door_close_stuck_relay` and
  `19_6996_combine_door_open_stuck_relay`: nothing fires them. *Starts:* a
  player's hands (the battery or heart); a place. *Alone:* no. *Need:* as
  chapter 8's power door: Shared, a player causes it
  (`item_hlvr_prop_battery` and the power unit's entries; chapters 4 to
  6's Question 8 for the heart); the door Shared, host decides.
- **The crafting station.** `19_5192_crafting_station` with
  `19_5192_crafting_hacking_plug`, behind that door. *Starts:* a player's
  hands. *Alone:* no. *Need:* as `prop_hlvr_crafting_station`'s entry;
  Question 30.
- **The toilet elevator.** `plug_console_starter_lever` (a
  `citizen_switch_slide`) runs `@elevator_train`, a portable toilet on a
  `func_tracktrain` between the walkway (`elevator_path_1`, z 208) and the
  canal (`elevator_path_2`, z 4): C starts it back along its path and enables `elev_trigger_player_inside`, whose
  touch parents the activator to the car (`SetAnchorParent`), starts it,
  plays Alyx's `radio_saving_humanity` once, and turns on
  `elev_hurt_player_exterior_underneath` and, while it travels,
  `elev_hurt_player_detach_during_ride` (both players only, through
  `@filter_elevator_hurt`); B starts it forward (Xen splashes,
  `pt_xen_splash_effects`, and a dangerous save, once). Branches
  (`branch_elevator_is_locked`, `branch_elevator_at_top`,
  `branch_elevator_at_bottom_01` and `_02`, `b_elevator_is_traveling`)
  track where it is. The `!player.EnableTeleport` calls are commented out
  in this map, so teleport isn't turned off (the `citizen_switch_slide`
  entry says it is). Its calls to `elevator_toggle_collision`,
  `elev_hurt_player_exterior` and `snd_logic_bump_reverse` name nothing.
  In the toilet, `19_6248_159_bloater_bathroom_1` (a Xen bloater): when it
  bursts, the door blows open (`portaloo_door_explosion`), and
  `relay_portaloo_door` (also from the door touching
  `elev_trigger_portaloo_door`) breaks `portaloo_hc_constraint` and pushes
  the dead headcrab (`portaloo_hc`) out for 6 s; its call to
  `door_chair_constraint_a` names nothing. *Starts:* a player's hand; a
  player stepping in; a burst. *Alone:* no. *Need:* as the
  `citizen_switch_slide` entry: the car Shared, host decides, the slide
  Shared, a player causes it; the hurts are fail states for any player
  left under or off the car (chapters 4 to 6's Question 5; Question 10);
  the bloater as its entry (chapters 4 to 6's Question 13).
- **The tanker yard arena.** A `trigger_once` (5216 5910) saves
  (`tanker_autosave`) and enables twelve wall-walker makers (`1489_3623`
  to `1489_3640`: `1489_3639_ss_antlion_crafted_walk_path_b`,
  `1489_3623_ss_antlion_crafted_walk_path_a`,
  `1489_3640_ss_antlion_crafted_walk_path_c`,
  `1489_3635_ss_antlion_crafted_walk_path_c`,
  `1489_3627_ss_antlion_crafted_walk_path_a`,
  `1489_3634_ss_antlion_crafted_walk_path_b`,
  `1489_3631_ss_antlion_crafted_walk_path_b`,
  `1489_3632_ss_antlion_crafted_walk_path_c`,
  `1489_3633_ss_antlion_crafted_walk_path_a`,
  `1489_3636_ss_antlion_crafted_walk_path_a`,
  `1489_3637_ss_antlion_crafted_walk_path_c`,
  `1489_3638_ss_antlion_crafted_walk_path_b`). A `trigger_once` at 5176
  6424 fires `relay_antlions_spawn_tanker_01`: the backtrack blocker goes
  solid, an antlion enemy finder, the first Combine soldier
  (`template_combine_depot_01`), makers `1489_2449` and `1489_2450`
  (`1489_2449_ss_antlion_portal`, `1489_2450_ss_antlion_portal`), and the
  three spitters unburrow 2 and 4 s later (`antlion_tanker_spitter_01_spawn_relay`,
  `antlion_tanker_spitter_02_spawn_relay`,
  `antlion_tanker_spitter_03_spawn_relay`, the third on the first two
  portal antlions' deaths). Each spitter runs a schedule
  (`antlion_tanker_spitter_01_sched`, `antlion_tanker_spitter_02_sched`,
  `antlion_tanker_spitter_03_sched`, and on finding the player all three
  start `antlion_tanker_spitter_01_sched2`;
  `antlion_tanker_spitter_02_sched2` and
  `antlion_tanker_spitter_03_sched2`: nothing fires them) and spits at a bullseye on a mover that slides back and
  forth every 3 s (`antlion_tanker_spitter_01_bullseye_move`,
  `antlion_tanker_spitter_02_bullseye_move`,
  `antlion_tanker_spitter_03_bullseye_move`) until a player reaches its
  area (`trigger_side_antlions`, the trigger at 3792 6488), which frees it
  to hunt the player. The waves: `counter_antlion_tanker_wave_1` (the
  first two portal antlions) brings `1489_2452` and `1489_2462`
  (`1489_2452_ss_antlion_portal`, `1489_2462_ss_antlion_portal`);
  `counter_antlion_tanker_wave_2` brings `1489_2469` and `1489_2476`
  (`1489_2469_ss_antlion_portal`, `1489_2476_ss_antlion_portal`);
  `counter_antlion_tanker_wave_3_spawn_condition` (3: the spitters, those
  two and the trigger at 3792 6488) brings the second combat music and
  `1489_2477`, `1489_2478` (`1489_2477_ss_antlion_portal`,
  `1489_2478_ss_antlion_portal`); `1489_2477`'s death brings `1489_2630`
  (`1489_2630_ss_antlion_portal`). `trigger_side_antlions` brings
  `1489_1684` (`1489_1684_ss_antlion_portal`), whose death brings the
  flying `1489_1685` (`1489_1685_ss_flying_from_right`); the trigger at
  3792 6488 brings `1489_2458` (`1489_2458_ss_antlion_portal`, down from
  the bridge); a trigger at 5696 6240 removes the waste dump's zombies,
  shuts `door_named_for_audio_ent_01` and brings `1489_1607`
  (`1489_1607_ss_antlion_portal`, over a wall). All `*_portal` calls name
  nothing. `counter_antlion_tanker_all_deaths` (12, or 14 once the side
  trigger fires) ends it: `relay_disable_antlion_wall_crawlers` stops the
  wall walkers (also from `disabled_antlion_infestation_walks` at the
  door), Alyx's `alyx_russ_come_fight`, the music stops and the side
  trigger is disabled. Three calls name nothing:
  `counter_antlion_tanker_all_deaths_sans_side`, `template_spitter_01`
  (commented out) and `template_spitter_03`'s schedule target
  (`antlion_spitter_03`; nothing fires `template_spitter_03`, so
  `schedule_spitter_03` never runs). `intro_schedule`'s actor
  `intro_antlion_worker` names nothing and nothing fires it. *Starts:*
  places; deaths. *Alone:* no (makers, AI, counters). *Need:* Shared, host
  decides (HM-308's entries); a client's kill counts on the host's
  counters (Question 2); Question 1 for the spitters' hunt.
- **The depot Combine.** `template_combine_depot_01` makes `combine_depot_01`
  (a grunt, neutral to antlions and manhacks through
  `relationship_combine_neutral_antlion` and
  `relationship_manhack_neutral_antlion`) who walks in from the depot
  (`depot_01_enter_relay`, `combine_depot_01_enter_sched` and its trigger)
  and falls back (`depot_01_fallback_relay`, `combine_depot_01_fallback_sched`)
  as a player crosses a trigger at 3860 6488 and back; a trigger at 3248
  6488 sends him out (`combine_depot_01_exit_relay`,
  `combine_depot_01_exit_sched`, a kill trigger at the depot). His death
  (2 s) or `trigger_side_antlions` spawns `combine_depot_02`
  (`combine_depot_02_spawn_relay`; `depot_02_enter_relay`,
  `combine_depot_02_enter_sched`, `depot_02_fallback_relay`,
  `combine_depot_02_fallback_sched`); his death's
  `combine_depot_03_spawn_relay` and the first's
  `counter_combine_tanker_wave_2` name nothing. *Starts:* the arena relay;
  a player's place; deaths. *Alone:* no. *Need:* Shared, host decides;
  which player's place moves them (chapters 4 to 6's Question 7);
  Questions 1, 2.
- **The dropships.** The trigger at 5428 6423 makes
  `template_tankeryard_dropship` (`tankeryard_dropship`, a `generic_actor`,
  `ss_tankeryard_dropship`) and 13 s later `template_tankeryard_dropship_2`
  (`tankeryard_dropship_2`, `ss_tankeryard_dropship_2`); each flies past
  and is removed at its end. *Starts:* a place. *Alone:* yes once started
  (a fixed sequence). *Need:* Shared, host decides (a big moving thing both
  should see in step; chapter 1's gunships, the whole-world compare).
- **The wire puzzle door.** `1489_4074_port_demux` (an
  `info_hlvr_toner_port`) feeds three locks: powering each path's end
  (`1489_4074_path_demux_3_0`, `_3_3`, `_3_6`) fires
  `1489_4074_logic_open_lock_0`, `1489_4074_logic_open_lock_1` or
  `1489_4074_logic_open_lock_2` (the lock opens, its light goes steady
  blue, its branch is set); losing power fires
  `1489_4074_logic_close_lock_0`, `1489_4074_logic_close_lock_1` or
  `1489_4074_logic_close_lock_2` (the lock shuts, its light blinks red,
  and its timer, `1489_4074_timer_demux_0`, `1489_4074_timer_demux_1` or
  `1489_4074_timer_demux_2`, sets
  the branch false when it fires). With all three branches true
  (`1489_4074_listener_demux_door`), `1489_4074_relay_puzzle_solved` opens
  the tanker yard's door (`1489_4074_combine_tankeryard_door`, its locks,
  `1489_4074_tankeryarddoor_collision` slides open 1.25 s later), hides the
  port, and fires the achievement (`1489_4074_tanker_yard_completion_achievement`).
  The lights' blink timers (`1489_4074_84_timer_blink`,
  `1489_4074_84_timer_blink_red`, `1489_4074_92_timer_blink`,
  `1489_4074_92_timer_blink_red`, `1489_4074_95_timer_blink`,
  `1489_4074_95_timer_blink_red`) are set off at load and by these relays.
  `1489_4074_\\timer_door_test` is named with `\\` (commented out): the
  relay's call to it names nothing. The arena music stops when the first
  path is powered. *Starts:* a player's hands (the wire). *Alone:* no.
  *Need:* Shared, a player causes it (the toner entries; Questions 28,
  29); the door Shared, host decides; the achievement Per player.
- **The tanker yard's items and the end.** Triggers and the door's
  `OnOpen` make the item templates (`tanker_yard_items_template_1` and
  `_2`, `tanker_yard_arena_items_template_1`, `_2`, `_4` to `_6`,
  `tanker_yard_loo_items_template_1`; `_3` nothing fires): pickups as
  before (Question 26). `@snd_music_arena_combat_stop_trigger` at the door
  stops the music. **End:** past the opened door, `changelevel_to_antlions_3`
  to `a4_c17_water_tower` (landmark `landmark_antlions_3`, on from load);
  what must be true first is only the wire puzzle (the door).
  *Starts:* a place. *Need:* Shared, host decides; Question 12.

## Chapter 10: Breaking and Entering

`a4_c17_water_tower`, `a4_c17_parking_garage`. Level changes stand
(`changelevel_antlions_to_strider`, then an unnamed trigger to `a5_vault`).
One `@autosave` per map (fired from 10 and 11 places). **Enemies:** antlions
(with spitter templates), 8 manhacks, 2 turrets and 14 Combine soldiers of
four kinds in the water tower; the Strider and 14 Combine soldiers in the
parking garage. The vault's tractor-beam console, weapon stripping
(`point_hlvr_strip_player`), a Combine's armor piece, 90 hand poses in the
water tower.

### What co-op needs here (HM-313: the water tower)

`a4_c17_water_tower`'s one-off scripted events, in about the order a player
meets them (the pit from the tanker yard with its turrets, the sub level
with its play-dead zombies and spores, the chasm with its three cranes
and spitters, the topside yard's Combine, the water tower's climb with its
manhacks and suppressor, the substation building, then the control room's
tractor beam console and the vault's crash), in the same shape as chapter
9's part (*Starts*, *Alone*, *Need*; the Need values of
[coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 10` names
for this map (its `SCRIPTED` lines, 116 names) is listed under its event.
Found with `tools/entlump.py` (the wiring, templates included),
`tools/randomlogic.py` (what is random), `tools/storycues.py` (lines,
music, scenes and movers) and `tools/campaign.py` (starts, level changes,
saves). No route runs this map yet, so *Alone* rests on the wiring and on
[chapter.md](chapter.md) ("Random map logic", "Damage and constraint
breaks"). Each class is covered in general by its entry in
coop-requirements.md (chapters 1 to 3's, 4 to 6's or 7 to 11's: the
antlions, their makers and the floor turrets are HM-308's; the soldiers'
new inputs HM-309's; the console, the desk levers, the hoist control and
the hanging pipe have their own entries); the short list there ("Chapter
10") points back here. "Nothing fires it" means no output in the map's
wiring, templates included, names it; "names nothing" means an output (or
a sequence's actor) aims at a name no entity in the map has, so it does
nothing; "commented out" means the map's makers wrote `//` before an
output. Design questions are marked **Question:**; a number is one in
"Design questions for chapters 1 to 3" unless it says chapters 4 to 6's,
and a new one is left for HM-316 to number. *Built* is left for HM-316.

**The same all through the map.** Alyx's radio lines
(`@player_radio_speak` `SpeakConcept`: `crowbar`, `last_upgrade_station`,
`alyx_entering_tower_confirmation`, `see_control_room`,
`radio_vault_security`, `controls_dead_ahead`, the console's lines below;
`water_tower_see_generator` is fired by `relay_radio_grav_generator`,
which nothing fires; `water_tower_post_combat` waits on a counter that
never fills, below; `alyx_immediate_response_to_overwatch_alert` is
commented out): the voice-line rules, Question 43. The music
(`snd_music_puzzle` on and off by two triggers by the chasm, the
console's `@snd_music_vault_*`) and the sound boxes
(`snd_elevation_addin`, `snd_xen_pit_addin_opvar`, the skylight toggles):
Each game alone. The hints: `hint_jump_delay` (two triggers by the
chasm's drops) and `hint_mantle_delay` (one), each showing its hint 4 s
later and ended when the player steps out; `hint_stand_delay` and
`hint_crouch_delay`: nothing fires them. Per player, Question 44. The
breakable boards (60 nailed boards in ten boarded-up openings:
`2679_3283`, `2679_3280`, `2679_3129`, `2679_3690`, `2679_6516`,
`11570_1361`, `11570_1570`, `11571_2190` and `11571_2294`, six boards each,
and the six `2679_6790` to `2679_6795`; each with its
`*_relay_removed_board`: `2679_3283_5_relay_removed_board`,
`2679_3283_6_relay_removed_board`, `2679_3283_8_relay_removed_board`,
`2679_3283_9_relay_removed_board`, `2679_3283_10_relay_removed_board`,
`2679_3283_11_relay_removed_board`, `2679_3280_5_relay_removed_board`,
`2679_3280_6_relay_removed_board`, `2679_3280_8_relay_removed_board`,
`2679_3280_9_relay_removed_board`, `2679_3280_10_relay_removed_board`,
`2679_3280_11_relay_removed_board`, `2679_3129_5_relay_removed_board`,
`2679_3129_6_relay_removed_board`, `2679_3129_8_relay_removed_board`,
`2679_3129_9_relay_removed_board`, `2679_3129_10_relay_removed_board`,
`2679_3129_11_relay_removed_board`, `2679_3690_5_relay_removed_board`,
`2679_3690_6_relay_removed_board`, `2679_3690_8_relay_removed_board`,
`2679_3690_9_relay_removed_board`, `2679_3690_10_relay_removed_board`,
`2679_3690_11_relay_removed_board`, `2679_6516_5_relay_removed_board`,
`2679_6516_6_relay_removed_board`, `2679_6516_8_relay_removed_board`,
`2679_6516_9_relay_removed_board`, `2679_6516_10_relay_removed_board`,
`2679_6516_11_relay_removed_board`, `2679_6790_relay_removed_board`,
`2679_6791_relay_removed_board`, `2679_6792_relay_removed_board`,
`2679_6793_relay_removed_board`, `2679_6794_relay_removed_board`,
`2679_6795_relay_removed_board`, `11570_1361_5_relay_removed_board`,
`11570_1361_6_relay_removed_board`, `11570_1361_8_relay_removed_board`,
`11570_1361_9_relay_removed_board`, `11570_1361_10_relay_removed_board`,
`11570_1361_11_relay_removed_board`, `11570_1570_5_relay_removed_board`,
`11570_1570_6_relay_removed_board`, `11570_1570_8_relay_removed_board`,
`11570_1570_9_relay_removed_board`, `11570_1570_10_relay_removed_board`,
`11570_1570_11_relay_removed_board`, `11571_2190_5_relay_removed_board`,
`11571_2190_6_relay_removed_board`, `11571_2190_8_relay_removed_board`,
`11571_2190_9_relay_removed_board`, `11571_2190_10_relay_removed_board`,
`11571_2190_11_relay_removed_board`, `11571_2294_5_relay_removed_board`,
`11571_2294_6_relay_removed_board`, `11571_2294_8_relay_removed_board`,
`11571_2294_9_relay_removed_board`, `11571_2294_10_relay_removed_board`,
`11571_2294_11_relay_removed_board`; as in `a2_pistol`, each opening's
`*_teleport_clip` goes when a board of it breaks): a hit makes the
board's `*_relay_break_or_fall` pick at random, so the boards are random
map logic; chapter.md's rule (only the host's game picks; a client's hit
is reported and the host fires it) covers them. The vans on the topside
(`11571_320`, `11571_1324`: `11571_320_van_left_front_tyre`,
`11571_320_van_left_rear_tyre`, `11571_320_van_right_rear_tyre`,
`11571_320_van_right_front_tyre`, `11571_320_van_headlight_right`,
`11571_320_van_headlight_left`, `11571_320_van_front_grille`,
`11571_320_van_hood`, `11571_1324_van_left_front_tyre`,
`11571_1324_van_left_rear_tyre`, `11571_1324_van_right_rear_tyre`,
`11571_1324_van_right_front_tyre`, `11571_1324_van_headlight_right`,
`11571_1324_van_headlight_left`, `11571_1324_van_front_grille`,
`11571_1324_van_hood`, with their counters, cases and branches): no
randomness, but each part's state counts the hits it took; the two trucks
(`11571_1601`, `11571_9310`) break a window's glass on its first hit
(`SetBodyGroup`), and their doors and the phone booth's door
(`11571_1401_phonebooth_door`) open by hand poses. *Alone:* no (a hit in
one game only). *Need:* Shared, a player causes it (as chapter.md's
damage rule). The horns (a flat-palm hand pose on each van and truck
plays its horn while held): Shared, a player causes it (`prop_handpose`'s
entry). The ammo for an empty gun (`out_of_ammo_spawner`, an
`env_entity_maker` making `out_of_ammo_clip`, whose pickup turns the
triggers back on): `trigger_out_of_ammo_spitter_chasm` with
`out_of_ammo_spitter_chasm_case` (4 places) and `trigger_out_of_ammo`
with `out_of_ammo_case` (6 places on the topside), each picking at random;
the two `trigger_out_of_ammo_substation`s call
`out_of_ammo_substation_case`, which names nothing (its four places are
unused), and nothing fires `out_of_ammo_chasm_crane_case` (the clip's
call to `trigger_out_of_ammo_chasm_crane` names nothing): as the
out-of-ammo triggers before (chapter.md; Question 51). Nine
`trigger_resource_analyzer`s: as their entry. The `context_trigger`s
(`playerat` building, pipes, shack, truck, van, toilet, trash) send
`AddContext` to `worldent`, which names nothing. Test relays: nothing
fires `relay_debug_substation_building` (it teleports `!player` with
`debug_teleport_player_substation_building`) or
`@debug_swap_destruction_buildings_reset`: nothing to replicate.

**How it starts.** `a4_c17_tanker_yard`'s level change keeps the player
where they stood, relative to `landmark_antlions_3` (3748 6048 16), in
the pit below the tanker yard's door. Three `info_player_start`s: 3791
5793 0 (flagged, with the `info_hlvr_equip_player` above it) and two
unflagged ones in the sub level (2808 5899 -71) and at the water tower's
foot (2848 5744 319), by their places for the makers' tests. At load the
`logic_auto`s start the hoist control's cable particles
(`lift_button_box_cable`, `hanging_button_rope_2`), test
`2679_3633_start_open_branch` (false, so the Combine locker stays shut
and its light off) and set the tractor beam's particle
(`fx_grav_beam`) to its first stage. The way back
(`changelevel_to_antlions_2_from_3`, to `a4_c17_tanker_yard`) starts off
and nothing turns it on: the way back is shut from load. **Fail states:**
the enemies (5 antlions: the two spitters from the chasm's makers, the
two turret actors and the topside antlion; 5 zombies; a headcrab; 4
barnacles; 14 Combine soldiers of four kinds; 8 manhacks; their entries),
the soldiers' grenades, falls, and two `trigger_hurt`s: one deep under
the pit at the start (3424 6048 -576, with a `phys_ragdollmagnet`), and
`pit_hurt` in the substation building (2136 5576 536), which turns itself
off once it has hurt a player. **Blocks:** the two hanging wood blockers
in the chasm until the cranes lift them, `playerclip_chasm_nearside`
while the second hangs in place, `antlion_clip` until the two spitters
die, the padlocked doors (`2679_3558_locked_door`, `11571_2337_padlock_door`)
until their padlocks are shot, `fence_blocker` at the water tower's
foot until a player walks up to it, `clip_broken_vent` in the substation
building until a trigger past it, the platform door behind the player
once the console starts, and three Combine fences (`11570_1076`,
`11570_1100`, `11571_1331`, each a `func_combine_barrier`) that are on
from load: nothing fires their `*_cfence_relay_disable` or `_enable`, so
they never go down. It ends at `changelevel_antlions_to_strider` (-204
4924 -152, to `a4_c17_parking_garage`, landmark
`landmark_antlions_to_strider`, on from load), which no one can walk to:
31 s after the vault's crash `teleport_player_end_level` puts `!player`
inside it (below). Its `OnChangeLevel` plays the end sound.

- **The pit's turrets and antlion actors.** The `trigger_once` at 3748
  5976 56, a few steps from the start, makes `template_pit_antlion_combine`
  (`antlion_pit_ragdoll`, a body, its motion on by the trigger at 3600 6174
  64) and fires `11571_976_logic_relay_begin_antlion_attack_turret` and,
  3 s later, `11571_977_logic_relay_begin_antlion_attack_turret`: each
  turns on its floor turret (`11571_976_combine_turret`,
  `11571_977_combine_turret`) and its maker, whose antlion actor
  (`11571_976_antlion_actor`, `11571_977_antlion_actor`) unburrows at its
  spawn destination for the turret to shoot (the turret hates its
  `*_bullseye_for_antlion`). Tipping a turret
  self-destructs it, sends the actor away and stops its maker. The
  `trigger_once` at 3148 6048 192, further in, removes both turrets and
  actors (`KillHierarchy` 1.75 and 2.8 s later) and shows the `vault` (the
  vault in the sky, a `prop_dynamic` that triggers hide and show as the
  player goes in and out). The trigger at 3748 5872 56 plays a gunfire
  sound. The
  zombie fence's `PushOpenFence` (from `intro_zombie_door` and the gate
  beside it) and `ActivateSpawn` (the trigger at 3424 6160) go to
  `prefab_zombie_fence_headbash`, which names nothing. *Starts:* a
  player's place; a player's hands (a tipped turret). *Alone:* no (AI,
  makers). *Need:* Shared, host decides (`npc_turret_floor`'s and
  `npc_antlion`'s entries); a tipped turret Shared, a player causes it
  (Question 19).
- **The sub level's bodies and zombies.** Triggers make the sub level's
  templates as the player goes down: `template_undergound_spawns_01` (two
  zombie bodies, `prop_ragdoll`), `template_undergound_spawns_02`
  (a body and `ragdoll_zombie_underground_07`, a zombie lying as a
  ragdoll that gets up when a player hurts it, at the trigger at 2207 5542
  -161 or when the chasm crane comes free), `template_underground_spawner_03`
  (`ragdoll_zombie_underground_05` behind a box, told where the player
  is), `template_undergound_spawns_04` (`ragdoll_zombie_underground_06`,
  up at the trigger at 2351 6687 31) and `template_ventcrab` (a headcrab
  in a vent, at 2976 5640 -52). `zombie_sublevel_01`, woken by the
  trigger at 2848 6116 160, names nothing. *Starts:* a player's place;
  a hit. *Alone:* no (AI; the ragdolls fall by physics). *Need:* Shared,
  host decides (`npc_zombie`'s entry); the bodies as chapters 1 to 3's
  Question 20; the `StopTemporaryRagdollAndSetEnemy(!player)` calls aim
  at the host's player (Question 2).
- **The play-dead zombies, the spores and the cough.** The trigger at
  2972 6048 192 makes `template_undergound_spawns_03`
  (`playdead_zombie_underground_01` and `_02`, lying as dead), turns on
  `platform_pit_gunshot_listen` (two `logic_gameevent_listener`s, a
  gunshot by their name) and hides the `vault`. They get up on
  `@relay_player_coughed_zombies_attack` (0.75 s after a cough, once):
  the player's cough (`logic_playerproxy` `OnPlayerCoughed`; the two
  `cough_volume`s by the spore fungus make `!player` cough, and
  `@timer_cough` keeps them coughing while inside), a gunshot, a hit on
  either (`OnDamaged`), or the triggers at 2850 5554 103 and 2800 5678 112.
  The relay also wakes `prefab_zombie_seat_01`, which names nothing, and
  turns the gunshot listener off; a player's hit wakes the one hit. Past
  them, the trigger at 2442 5568 -41 starts
  `playdead_zombie_underground_death_script` (two `aiscripted_schedule`s
  that walk each zombie to its `*_death_target`) and removes both 7 s
  later, awake or not. The five fungus count their deaths to
  `11323_death_count` and `11323_40_death_count`, which name nothing, so
  killing the fungus never turns the cough volumes off;
  `xen_cougher_trigger_1` has no outputs. *Starts:* a player's cough, a
  gunshot, a hit, places. *Alone:* no (whose cough and shot; AI). *Need:*
  Shared, host decides; the cough Per player (`xen_foliage`
  `model=xen_v2_fungus`'s entry); the gunshot listener hears the host's
  player only (`logic_gameevent_listener`'s entry); a client's cough
  waking the host's zombies is chapter 8's new question (its storage
  zombies).
- **The sub level's lockers, doors and items.** `2679_3558_locked_door`
  opens when its padlock (`2679_3558_padlocked_door_padlock`, with a
  damage-type filter) breaks: `2679_3558_locked_door_relay_break_lock`
  frees the hasp, unlocks the door, takes its latch off and pushes it
  open. Two vent grates (`2679_6664`, `2679_6665`, the class unreadable in
  the dump) fall out with a push when hit. The Combine locker
  (`2679_3633_combine_locker`, a `prop_dynamic`) opens on a sphere-trace
  hack (`2679_3633_locker_hack_plug`), lights up and makes
  `platform_pit_locker_items_template_1`. `2679_3562_locker_door_angle_relay`
  (which would swing a locker door on its hinge's motor): nothing fires
  it. Item templates come from triggers and a door's first opening
  (`platform_pit_items_template_1` to `_4`). The crafting station
  (`2679_3692_crafting_station`, its point-search hack) and Alyx's
  `last_upgrade_station` line by it. *Starts:* a player's shot or hands.
  *Alone:* no. *Need:* Shared, a player causes it (the padlock, the
  grates and the hack: chapter.md's damage rule, Questions 26, 29, 30);
  the doors Shared, host decides.
- **The crowbar line.** `relay_crowbar_conversation` plays Alyx's
  `crowbar` 1.5 s after the trigger at 2798 5880 -304, or when
  `counter_backup_crowbar_convo` reaches 3 (the trigger at 2432 6260 12
  and the two spitters' deaths). *Starts:* a place or deaths. *Alone:*
  no. *Need:* Per player (Question 43); the counter Shared, host decides.
- **The chasm's cranes, the hanging pipe and the desk levers.** Three
  `func_tracktrain`s carry the chasm's hanging things on their
  `path_track`s, each held by an `info_constraint_anchor` parented to the
  mover. `mover_crane_1` lifts `hanging_wood_blocker` (a `func_physbox`
  with its chains and pipes parented): one `desk_lever`
  (`prop_animinteractable`, springing back) sends it forward, back or
  stop. `mover_crane_2` lifts `hanging_wood_blocker_2`: the other lever
  fires `relay_chasm_crane_up`, `_down` or `_stop` (second copies of
  these, which would also break the walkway's crust, start off and
  nothing turns them on; their `relay_chasm_walkway_crust_break` names
  nothing). `mover_crane_3` carries the hanging pipe's hook and is moved
  by the hoist control (`lift_button_box`, `interactas=crane_control`):
  held, its two buttons unlock and their hand poses turn on; pushed in,
  `lift_button_logic_up` or `_down` runs the crane, let out,
  `lift_button_logic_stop` stops it. The trigger at 2724 5880 -20 frees
  the box and `hidden_board` (a board behind it, also freed by the box's
  first pickup) and asks `accessibility` for single-controller mode (then
  the box stays put and its buttons unlocked). Carrying the box out of
  `lift_button_box_trigger_release` makes `!player` drop it. While
  `hanging_pipe` hangs inside its trigger (and two
  `func_clip_interaction_layer`s do the same), crane 2 is stuck
  (`relay_chasm_crane_stuck`); moved out, it is free
  (`relay_chasm_crane_free`: its path's alternate branch, and
  `ragdoll_zombie_underground_07` wakes). While `hanging_wood_blocker_2`
  hangs in its trigger, `playerclip_chasm_nearside` is on. Once
  `hanging_wood_blocker` leaves its trigger, `trigger_spawn_platform_spitters`
  and `trigger_autosave_before_chasm_combat` turn on (the save also turns
  the gunshot listener off). At the top, the trigger at 2432 6716 360
  turns the hanging things' motion on once
  (`relay_enable_hanging_objs_motion`, then off), and the one at 2432 6772
  360 kills every `npc_antlion` and turns their motion off
  (`relay_disable_hanging_objs_motion`). *Starts:* a player's hands (the
  levers, the box and its buttons, the pipe); places. *Alone:* no (the
  hands; the movers and relays are host-only logic; the pipe and the
  blockers swing on constraints). *Need:* the levers, the box and the
  pipe Shared, a player causes it (their entries; Questions 22, 48); the
  cranes and the blockers Shared, host decides (tied props, [Shared
  world](../systems/shared-world.md), "Physics props"); the box's
  `ForceDropPhysObjects` aims at the host's player (Question 2).
- **The chasm's spitters.** `trigger_spawn_platform_spitters` fires
  `relay_spawn_first_spitters` 1 s later: antlions hate zombies
  (`relationship_antlion_zombie`), and for 8 s hate
  `bullseye_chasm_spit_boards` (a bullseye on the boards, which removes
  itself 1 s after it is targeted); 0.7 s in, `2679_2130_npc_maker_B` and
  `2679_2147_npc_maker_B` each make one antlion worker (a spitter,
  `2679_2130_npc_antlion_portal`, `2679_2147_npc_antlion_portal`), faded
  in and played out of the termite mound by `2679_2130_ss_antlion_portal`
  and `2679_2147_ss_antlion_portal`. A player's hit fires their
  `*_logic_relay_ceiling_cling_and_drop_02`, which have no outputs. Both
  deaths fill `counter_antlions_bucket_area`: a save and `antlion_clip`
  off. The three `bucket_spitter_maker`s (each starting
  `bucket_spitter_ss`, an `aiscripted_schedule`, on what it makes) start
  off, nothing turns them on and their templates are empty: the bucket
  spitters never come. *Starts:* the first crane's blocker lifted (a
  player's hands). *Alone:* no (makers, AI). *Need:* Shared, host decides
  (`npc_antlion`'s entry); Questions 1, 2.
- **The topside entrance: the captain and the grunt.** The trigger at
  2704 6528 384 plays Overwatch's line 2 s later and fires
  `11571_471_logic_relay_grunt_spawn` and, 1 s later,
  `11571_470_logic_relay_captain_spawn`: each template makes its soldier,
  who runs a scripted entrance (`11571_470_scripted_entrance_captain_s`,
  `11571_471_scripted_entrance_grunt_s`: walking, aiming and firing on
  the sequence's events, looking at `!player`). The triggers at 3640 6364
  352 and 3144 6536 380 cancel them. Their deaths add to
  `topside_combat_save_counter`, which names nothing. *Starts:* a place.
  *Alone:* no. *Need:* Shared, host decides (the soldiers' entry, HM-309);
  the look at `!player` Question 2; the line Each game alone.
- **The antlion and Combine fight.** The door `door_named_for_audio_ent_02`
  on its first opening makes `template_antlion_topside_01`:
  `antlion_topside_01` and `cs_topside_antlion_suppressor_01` (a grunt)
  hate each other; `schedule_cs_topside_antlion_suppressor_01` sends him
  at the antlion, `antlion_grenade` is armed for 3 s, and the antlion's
  health is set to 0 3 s in (fully vulnerable): the grenade kills it.
  `ss_combine_s_kills_antlion_from_tower`'s actor names nothing, so it
  never plays, and `template_tower_antlion_combine` (from the trigger at
  2544 6716 360, which also makes `template_spawn_antlion_ragdolls`, five
  antlion bodies, and shows the `vault`) names nothing. *Starts:* a
  player's hand (the door). *Alone:* no (AI, the grenade). *Need:* Shared,
  host decides (Question 42).
- **The topside Combine.** The trigger at 3407 6510 384 makes
  `template_cs_topside_02` (`cs_topside_03`, a heavy soldier;
  `cs_topside_04`, a suppressor; `cs_topside_09`, a grunt sent by
  `sched_cs_topside_09`; `enemyfinder_topside_yard`; `sched_cs_topside_05`
  names nothing) and turns on `trigger_combine_go_defensive`: while a
  player stands in it every `npc_combine_s` takes tactical variant 3,
  back to 0 when they step out. The trigger at 3184 5568 384 makes
  `template_cs_topside_03` (`cs_topside_08`, a captain, not allowed to
  deploy manhacks until `cs_topside_07` or `cs_topside_06` dies;
  `sched_cs_topside_08` and `sched_cs_topside_06` move them).
  `relay_apply_topside_relationships` makes them hate antlions and ignore
  zombies, headcrabs and barnacles. Their deaths feed
  `counter_save_after_topside_combat` (max 9, but only 6 soldiers add to
  it) and `counter_topside_combat_02` (max 4, 3 add to it): neither fills,
  so their save, `counter_save_after_topside_combat_2`, the removal of
  the enemy finder and Alyx's `water_tower_post_combat` never happen.
  Ammo templates (`template_topside_ammo_02` to `_06`; `_01` is empty)
  come from places. The padlocked gate (`11571_2337_padlock_door`): a hit
  on its padlock fires `11571_2337_relay_break_lock` (unlock, a push, the
  padlock and hasp broken; `11571_2337_relay_open_door` starts off, so
  its `OpenAwayFrom` never runs, and `11571_2337_door_block_nav` names
  nothing). *Starts:* places; deaths; a shot. *Alone:* no. *Need:* Shared,
  host decides (the soldiers' entries; Questions 1, 2); the padlock
  Shared, a player causes it. **Question (new):** `trigger_combine_go_defensive`
  turns every soldier defensive on any player's `OnStartTouch` and back
  on any player's `OnEndTouch`: with two players, one leaving turns them
  back while the other is still inside. Should it hold while any player
  is in?
- **The water tower's foot.** The trigger at 2752 5740 384 saves
  (`SaveDangerous`), makes `template_water_tower_bodies` (six zombie
  bodies, one with `zombie_syringe_01`, a health syringe tied to it that
  comes loose when pulled or picked up) and `template_topside_ammo_05`,
  and drops `fence_blocker`. Alyx's `alyx_entering_tower_confirmation` at
  2850 6052 392. The trigger at 2848 5888 368 fires `achievement_reach_silo`
  1.5 s later and frees the silo's hanging barricade
  (`11571_2622_hanging_wood_blocker_2`, a `func_physbox`; the trigger at
  2468 5440 848 freezes it, the one at 2658 5440 848 frees it again; its
  rope's parent `11571_2622_mover_crane_2` names nothing). *Starts:* a
  place. *Alone:* no. *Need:* the bodies as Question 20; the syringe
  Shared, a player causes it (Question 26); the barricade Shared, host
  decides (a tied prop); the achievement Per player.
- **The water tower's climb: manhacks, the falling step and the
  suppressor.** The trigger at 2848 5956 368 makes
  `template_manhacks_water_tower_1` (three manhacks on
  `path_water_tower_manhacks_1` to `_6`), turns on `water_tower_enemy_finder`
  and plays the manhacks' announce sound; the trigger at 2832 6192 552
  makes `template_manhacks_water_tower_3` (one more). Each path corner's
  `OnPass` starts `schedule_water_tower_manhacks_2`, which names nothing.
  The trigger at 2761 5943 684 drops `falling_step` (a `func_physbox`; its
  `phys_ballsocket` breaks 1 s later, with a sound). Either trigger at
  2968 6003 568 or 2795 5950 592 fires `relay_spawn_silo_suppressor`:
  `template_combine_water_tower_1` makes `combine_s_water_tower_1` (a
  suppressor), who walks into place by `ss_water_tower_suppressor` (which
  blocks `blocker_water_tower_01`'s nav); his death removes the enemy
  finder and saves 1 s later. The manhack templates also start
  `ss_water_tower_suppressor` as they spawn. The trigger at 3010 6048 720
  blocks `blocker_water_tower_03` and makes
  `template_combine_s_water_tower_2` (a grunt); the one at 2640 6184 852
  unblocks it and calls `template_combine_s_water_tower_3`, which names
  nothing; the one at 2850 5840 852 turns the enemy finder off. At the
  top, the trigger at 2812 6252 849 makes `template_cs_water_tower_01`
  (`combine_s_water_tower_4`, a captain sent by
  `schedule_combine_s_water_tower_4`, and two manhacks on
  `path_water_tower_bridge_manhacks_1` to `_4`; its
  `sched_cs_water_tower_01` names nothing). *Starts:* places. *Alone:* no
  (AI; the step falls by physics). *Need:* Shared, host decides
  (`npc_manhack`'s and the soldiers' entries; Questions 1, 39); the step
  Shared, host decides (a tied prop).
- **The substation building.** Alyx's `see_control_room` (the trigger at
  2752 5784 866) and `radio_vault_security` (at 2192 5696 848). The
  trigger at 2752 5792 852 makes `template_spawn_zombie_ragdolls_substation_building`
  (five bodies); the trigger at 2580 5440 840 saves (`SaveDangerous`); the
  one at 2460 5440 840 makes `template_cs_building_interior_01`
  (`cs_building_interior_01`, a grunt, two manhacks and
  `enemyfinder_large_building_hall`); at half health he brings
  `template_cs_building_interior_02` (`cs_building_interior_02`, a heavy
  soldier, `SetMinAdvanceRange` 60), whose death removes the finder.
  `template_cs_building_interior_03` (a door's first opening) and `_04`
  (the trigger at 2460 5760 984) name nothing;
  `relay_building_interior_attack` starts off and nothing fires it. The
  trigger at 2204 5357 845 opens the broken vent (`clip_broken_vent` and
  `invalid_spot_broken_vent` off). `pit_hurt` hurts a player who falls in
  its pit, once. *Starts:* places; a soldier's health. *Alone:* no.
  *Need:* Shared, host decides; the lines Per player.
- **The tractor beam console and docking.** `controls_dead_ahead` as the
  player reaches the control room. Starting the console
  (`tractor_beam_console` `OnConsoleStarted`, a player's hand) fires
  `relay_engage_docking_mode`: the `vault` plays
  `water_tower_vault_mover_anim`, `platform_gangway` extends,
  `platform_door` shuts behind the player (`platoform_door_clip` on), the
  unlocked levers are clamped 1 s later, the gantry's lights come on,
  `vis_box_grav_station` and `grav_station_view_blocker` turn on, the
  docking music and Eli's and Alyx's `approach_controls_eli_alyx_convo`.
  The gangway's `OnAnimationDone` fires `relay_deploy_switch_array`: Alyx's
  line 1 s in, `DeployAllLevers` at 9.5 s, her reaction at 12 s, and at
  17 s the next step allowed, `trigger_player_hand_switches_01` on (by
  its name, a hand near the levers: `bad_lever_alyx_maybe`) and
  `timer_grav_station_nags` on (Russell's `russell_lever_nag` each time it
  fires). The first three levers are wrong (Russell's and Alyx's lines,
  the second's and third's music; each resets the nag timer and allows
  the next step 2.5 to 5.5 s later). `trigger_look_vault_falls` (Alyx's
  `vault_falls_no_look`) starts off, and the only call to turn a look on
  is commented out and names another trigger: it never fires. *Starts:*
  a player's hands (the console and its levers); timers. *Alone:* no.
  *Need:* as `hlvr_vault_tractor_beam_console`'s entry: each lever Shared,
  a player causes it; the vault, gangway, door and lights Shared, host
  decides; the lines Per player (Question 43); the door shutting behind
  whoever started it chapters 4 to 6's Question 5; two players at the
  levers Question 22; the hand trigger the host's player's hand only
  (Question 2).
- **The vault's crash.** The fourth lever fires
  `relay_engage_overdrive_mode` (the beam's particle to its third stage,
  the control room's light red, the overdrive music; its
  `temp_substation_playerclip` names nothing, `light_grav_station_mesh`
  gets an empty input) and `relay_vault_crash`: the `vault` plays
  `vault_crasher`; the gangway is destroyed (`gangway_destroy`, removed
  8.3 s in, its lights off at 8 s); the nova and explosion particles;
  `@swap_destruction_buildings` swaps `building_01d_static` for
  `building_01d_dynamic` (an `hl_vr_texture_based_animatable`, started 10
  s in) and shows `fx_building_flapper` (`crash`, 15.5 to 17 s);
  `@snd_logic_relay_main` plays 16 timed crash sounds (0 to 16.5 s);
  Alyx's and Russell's `alyx_overload_react1` and `russell_overload_react1`
  (1 and 6 s); `fade_out` at 19.25 s; and at 31 s
  `teleport_player_end_level` moves `!player` into
  `changelevel_antlions_to_strider`. `vault_nova` and
  `fx_vault_crash_explosion` name nothing; the calls to
  `trigger_look_vault_crash`, `teleport_vault_crash` and Alyx's
  `alyx_overload_react2` are commented out. *Starts:* a player's hands
  (the fourth lever). *Alone:* yes once started (fixed timers and
  animations, nothing random), but started in the host's game only.
  *Need:* Shared, host decides (the vault, the gangway and the buildings:
  a big moving thing both should see in step, as chapter 9's dropships);
  the sounds Each game alone once started; the fade Per player, started by
  the host's cue (`env_fade`'s entry); the teleport moves only the host's
  player (`point_teleport`'s entry, Questions 9, 11), whose level change
  then takes everyone (`trigger_changelevel`'s entry).
- **End:** `changelevel_antlions_to_strider` to `a4_c17_parking_garage`
  (landmark `landmark_antlions_to_strider`), on from load but reached
  only by the vault crash's teleport; what must be true first is the
  console's fourth lever (and so the docking and the levers before it).
  *Starts:* the crash's 31 s timer. *Need:* Shared, host decides; a
  client's player anywhere in the map is taken along by the host's level
  change (the levels page's rules).

### What co-op needs here (HM-314: the parking garage)

`a4_c17_parking_garage`'s one-off scripted events, in about the order a
player meets them (the wreck after the vault's crash, the flooded
basement with its pipe-room soldier and black headcrabs, the soldiers
looking over the downed strider, the wire puzzle and the elevator winch,
the elevator ride and the strider waking, the chase through the garage,
the garage's Combine, the two-hand lift and the bridge, the arena and the
truck gun, then the vault's beam), in the same shape as the water
tower's part above (*Starts*, *Alone*, *Need*; the Need values of
[coop-requirements.md](coop-requirements.md), "What each Need means").
Every one-off scripted entity that `tools/inventory.py --chapters 10`
names for this map (its `SCRIPTED` lines, 270 names) is listed under its
event. Found with `tools/entlump.py` (the wiring, templates included),
`tools/randomlogic.py` (what is random), `tools/storycues.py` (lines,
music, scenes and movers) and `tools/campaign.py` (starts, level changes,
saves); the hurt volumes' damage was read from the map's keys
(`damage`, `damagetype`, `damagecap`). No route runs this map yet, so
*Alone* rests on the wiring and on [chapter.md](chapter.md) ("Random map
logic", "Damage and constraint breaks"). Each class is covered in general
by its entry in coop-requirements.md: the strider (`npc_strider`, with
its 12 scenes, its gun, its cannon and how the fight ends), the truck gun
(`prop_animinteractable` `model=combine_truck_gun01_interactable`), the
shield on it (`combine_attached_armor_prop`), the falling cabinet door
(`prop_physics` `interactas=falling_door`), the kill volume (`trigger_hurt`
`damagetype=1024`), the beam's debris ("Debris groups"), the weapon strip
(`point_hlvr_strip_player`) and the health set at load ("Health, ammo,
resin and upgrades") are HM-305's, HM-306's and HM-309's; this part
gives the map's own wiring and points back to them. The short list in
coop-requirements.md ("Chapter 10") points back here. "Nothing fires
it", "names nothing" and "commented out" mean what they mean in the
water tower's part. Design questions are marked **Question:**; a number is
one in "Design questions for chapters 1 to 3" unless it says chapters 4
to 6's. *Built* is left for HM-316.

**The same all through the map.** Alyx's radio lines (`@player_radio_speak`
`SpeakConcept`: `after_explosion` 2 s after load, `deactivated_strider`,
`russell_affirmation`, `strider_is_alive`, `gun_first_hit`,
`strider_shot_at`, `see_mounted_gun`, `arrive_at_gun`, `strider_dies`,
`see_tractor_beam`, `russell_goodbye`, `eli_warning`, each under its event
below): the voice-line rules, Question 43. Two Overwatch announcements
(`snd_overwatch_07_10013` and `_10014`, 6 and 16 s after load, a
`logic_auto` each game runs) and the music (`@snd_music_garage_*`,
`@snd_music_parking_battle1` to `3`, `@snd_music_arena_0` to `5`, the beam's
`@snd_music_gravity_beam_*`, `snd_music_vault_reveal` at the trigger at 115
-47 993, `snd_music_garage_approach` stopped at the trigger at -312 798 98,
each under its event) and the sound boxes (the car alarms'
`snd_opvar_set_obb`s, `snd_transformer_box`, `snd_endgame_thrill`): Each
game alone. `snd_music_vault_warp_timer` (on from load, first fired 5 s in,
then every 40 to 90 s at random) plays the vault's warp sound: a random
timer, so the host's game only (chapter.md's rule); Each game alone would do
(a sound). The hints: `hint_jump_delay` (the trigger at -932 -312 905, a few
steps from the start) shows its hint 4 s later, ended when the player steps
out; `hint_mantle_delay`, `hint_stand_delay` and `hint_crouch_delay`:
nothing fires them. Per player, Question 44. The breakable boards (six
nailed boards in one boarded-up opening by the toner office, 18918_3178_5 to
_11, with `18918_3178_5_relay_removed_board`,
`18918_3178_6_relay_removed_board`, `18918_3178_8_relay_removed_board`,
`18918_3178_9_relay_removed_board`, `18918_3178_10_relay_removed_board`,
`18918_3178_11_relay_removed_board`; as in the water tower,
`18918_3178_teleport_clip` goes when a board breaks): a hit makes the
board's `*_relay_break_or_fall` pick at random, chapter.md's rule (only the
host's game picks; a client's hit is reported and the host fires it). The
cars and the van (`14675_236_car_headlight_left`,
`14675_236_car_front_grille`, `14675_236_car_headlight_right`,
`14675_236_car_bonnet`, `14675_2642_car_headlight_left`,
`14675_2642_car_front_grille`, `14675_2642_car_headlight_right`,
`14675_2642_car_bonnet`, `14675_2642_139_car_sedan_a03_tire`,
`14675_2642_138_car_sedan_a03_tire`, `18918_5093_car_headlight_left`,
`18918_5093_car_headlight_right`, `18918_1131_van_left_front_tyre`,
`18918_1131_van_left_rear_tyre`, `18918_1131_van_right_rear_tyre`,
`18918_1131_van_right_front_tyre`, `18918_1131_van_headlight_right`,
`18918_1131_van_headlight_left`, `18918_1131_van_front_grille`,
`18918_1131_van_hood`, `18918_1137_car_headlight_left`,
`18918_1137_car_front_grille`, `18918_1137_car_headlight_right`,
`18918_1137_car_bonnet`, `18918_1137_137_car_sedan_a03_tire`,
`18918_1137_139_car_sedan_a03_tire`, `18918_1137_140_car_sedan_a03_tire`,
`18918_1137_138_car_sedan_a03_tire`, `18918_1139_car_front_grille`,
`18918_1139_car_headlight_left`, `18918_1139_car_headlight_right`,
`18918_1139_car_bonnet`, `18918_1139_car_front_grille_frame`,
`18918_1139_256_car_hatchback_b01_tire`,
`18918_1139_257_car_hatchback_b01_tire`,
`18918_1139_258_car_hatchback_b01_tire`,
`18918_1139_259_car_hatchback_b01_tire`, `18918_1140_car_headlight_left`,
`18918_1140_car_front_grille`, `18918_1140_car_headlight_right`,
`18918_1140_car_bonnet`, `18918_1140_132_car_sedan_01_tire`,
`18918_1140_133_car_sedan_01_tire`, `18918_1140_134_car_sedan_01_tire`,
`18918_1140_135_car_sedan_01_tire`, `18918_1142_car_headlight_left`,
`18918_1142_car_front_grille`, `18918_1142_car_headlight_right`,
`18918_1142_car_bonnet`, `18918_1142_132_car_sedan_01_tire`,
`18918_1142_133_car_sedan_01_tire`, `18918_1142_134_car_sedan_01_tire`,
`18918_1142_135_car_sedan_01_tire`, `18918_1150_car_front_grille`,
`18918_1150_car_headlight_left`, `18918_1150_car_headlight_right`,
`18918_1150_car_bonnet`, `18918_1150_car_front_grille_frame`,
`18918_1150_256_car_hatchback_b01_tire`,
`18918_1150_257_car_hatchback_b01_tire`,
`18918_1150_258_car_hatchback_b01_tire`,
`18918_1150_259_car_hatchback_b01_tire`, `18918_1912_car_headlight_left`,
`18918_1912_car_front_grille`, `18918_1912_car_headlight_right`,
`18918_1912_car_bonnet`, `18918_1912_132_car_sedan_01_tire`,
`18918_1912_133_car_sedan_01_tire`, `18918_1912_134_car_sedan_01_tire`,
`18918_1912_135_car_sedan_01_tire`, `18915_2892_car_sedan_01_tire`,
`18915_2893_car_sedan_01_tire`, `18915_1154_car_front_grille`,
`18915_1154_car_headlight_left`, `18915_1154_car_headlight_right`,
`18915_1154_car_bonnet`, `18915_1154_car_front_grille_frame`,
`18915_1154_256_car_hatchback_b01_tire`,
`18915_1154_257_car_hatchback_b01_tire`,
`18915_1154_258_car_hatchback_b01_tire`,
`18915_1154_259_car_hatchback_b01_tire`, `18915_2842_car_headlight_left`,
`18915_2842_car_front_grille`, `18915_2842_car_headlight_right`,
`18915_2842_car_bonnet`, `18915_2842_140_car_sedan_a03_tire`, with their
counters, cases and branches): no randomness, but each part's state counts
the hits it took (headlights, grilles and bonnets break in steps; a tyre
goes flat once hit, by its `*_tire_anim_logic` branch); `18918_5093`'s
headlight counters and tyre branches name nothing, so its headlights only
bounce. *Alone:* no (a hit in one game only). *Need:* Shared, a player
causes it (chapter.md's damage rule). The horns (11 flat-palm hand poses,
one on each car and the van, play its horn while held): Shared, a player
causes it (`prop_handpose`'s entry). Sparks:
`14675_1406_timer_electrical_sparks` and four `timer_electrical_sparks` (on
from load, every 1 to 8 s at random) start spark particles by the arena and
the truck; `timer_sparks_call_button` (every 1 to 4 s, by the elevator's
call button, on at the trigger at -66 736 27, off when the winch runs)
sparks the button: random timers, the host's game only (chapter.md); Shared,
host decides, or Each game alone if a spark's timing doesn't matter (it
changes nothing else), as chapter 3's `timer_outlet`. The dust: 75 timers
(`19130_5_timer_dust`, `19130_6_timer_dust`, `19130_7_timer_dust`,
`19130_8_timer_dust`, `19130_9_timer_dust`, `19130_10_timer_dust`,
`19130_11_timer_dust`, `19130_12_timer_dust`, `19130_13_timer_dust`,
`19130_14_timer_dust`, `19130_15_timer_dust`, `19130_16_timer_dust`,
`19130_17_timer_dust`, `19130_18_timer_dust`, `19130_19_timer_dust`,
`19130_20_timer_dust`, `19130_21_timer_dust`, `19130_22_timer_dust`,
`19130_30_timer_dust`, `19130_31_timer_dust`, `19130_32_timer_dust`,
`19130_33_timer_dust`, `19130_34_timer_dust`, `19130_35_timer_dust`,
`19130_36_timer_dust`, `19130_37_timer_dust`, `19130_38_timer_dust`,
`19130_39_timer_dust`, `19130_40_timer_dust`, `19130_41_timer_dust`,
`19130_42_timer_dust`, `19130_44_timer_dust`, `19130_45_timer_dust`,
`19130_46_timer_dust`, `19130_48_timer_dust`, `19130_49_timer_dust`,
`19130_50_timer_dust`, `19130_51_timer_dust`, `19130_54_timer_dust`,
`19130_55_timer_dust`, `19130_56_timer_dust`, `19130_57_timer_dust`,
`19130_58_timer_dust`, `19130_59_timer_dust`, `19130_60_timer_dust`,
`19130_61_timer_dust`, `19130_62_timer_dust`, `19130_63_timer_dust`,
`19130_64_timer_dust`, `19130_65_timer_dust`, `19130_66_timer_dust`,
`19130_67_timer_dust`, `19130_68_timer_dust`, `19130_69_timer_dust`,
`19130_70_timer_dust`, `19130_71_timer_dust`, `19130_72_timer_dust`,
`19130_73_timer_dust`, `19130_74_timer_dust`, `19130_75_timer_dust`,
`19130_76_timer_dust`, `19130_82_timer_dust`, `19130_83_timer_dust`,
`19130_84_timer_dust`, `19130_85_timer_dust`, `19130_86_timer_dust`,
`19130_87_timer_dust`, `19130_88_timer_dust`, `19130_90_timer_dust`,
`19130_91_timer_dust`, `19130_92_timer_dust`, `19130_93_timer_dust`,
`19130_94_timer_dust`, `19130_95_timer_dust`, `19130_96_timer_dust`), every
5 to 12 s at random, each picking one of six puffs of dust and sounds at
random (`19130_*_case_dust` `PickRandom`); all start off. 5 to 22 (18
timers): nothing turns them on. The trigger at -432 712 254 turns on 30 to
51 (20), the trigger at 0 -44 600 swaps them for 54 to 96 (37), and the
trigger at 464 -136 1130 turns those off: as the sparks (random logic; dust
that changes nothing else). Three `item_healthcharger`s and nine
`trigger_resource_analyzer`s: as their entries. Health set to 20 at load:
Per player (the health entry). Test and dead relays: nothing fires
`cheat_code_relay` or `cheat_code_heli_fight_relay` (they jump the strider
to its fifth or seventh scene), `beam_test` (it kills `manhack_06`, which
names nothing, and the elevator's beam blockers),
`relay_disable_beam_blockers` (starts off) or
`relay_rubble_collapse_intro_02` (its `rubble_mesh_02` names nothing);
`trigger_winch_collapse` and the falling-debris trigger at 32 106 8 filter
for `mover_winch` and `falling_debris_strider_alert`, which the map doesn't
have, so they never fire: nothing to replicate.

**How it starts.** `a4_c17_water_tower`'s level change (its crash teleport
puts the player in `changelevel_antlions_to_strider`) keeps the player where
they stood, relative to `landmark_antlions_to_strider` (-958 -842 906), in
the wreck at the garage's top. Two `info_player_start`s: -958 -842 906
(flagged, with the `info_hlvr_equip_player` `equip` above it) and 469 300
1009 (unflagged, by the arena, for the makers' tests). At load the
`logic_auto`s start `intro_settling_rubble`'s motion, set the player's
health to 20 (`player_proxy_intro`), play Alyx's `after_explosion` 2 s in,
put the strider in its first scene under the elevator
(`ss_first_view_of_strider_under_elevator` `MoveToPosition`, `b_breathing`
false, `SetMinigunTarget !player`), test `18915_1985_start_open_branch`
(false: the basement locker stays shut, its light off), turn the falling
cabinet door's two triggers on 2 s in, ask the accessibility settings for
single-controller mode 1 s in (below), turn on the truck's player collision
(`truck_mesh`), and start the vault warp sound's timer. The fade-in
(`fadein`) and the teleport on arrival (`teleporter`, which names nothing)
are commented out. The way back (`changelevel_antlions_to_strider`, at 768
-1856 962, to `a4_c17_water_tower`) starts off and nothing turns it on: the
way back is shut from load. **Fail states:** the enemies (14 Combine
soldiers: 3 captains, 8 grunts, 2 suppressors and a charger; the strider; a
headcrab and a black headcrab; their entries), the soldiers' grenades, the
strider's gun, its kick's fire and its kill shot (below), falls, and the
hurt volumes: `trigger_player_killed_by_strider` (200 energy damage, off
until the kill scene), the arena pit's at 1312 384 448 (100 fall damage,
type 32), `elevator_hurt` (1000 crush damage, riding with the elevator car,
removed when the car rises), and 23 fires (10 burn damage a hit, type 8, at
most 20): 22 on from load, round the wreck at the start, the basement, the
garage and the arena, and `hurt_strider_kick_fire` at the arena's rock, off
until the strider's kick (below). **Blocks:** the elevator's call button
(locked until the winch runs), the boarded opening's teleport clip until a
board breaks, the fallen cabinet door's blockers once the elevator is
called, the elevator's clips while it moves, the one-way drop into the
arena, `player_clip_enter_apc_area` once a player reaches the truck (the
trigger at 1470 406 922), the beam's clips during the ride, and two
`trigger_traversal_no_teleport`s (`teleport_block_strider_alert` under the
elevator shaft, one under the cabinet door). It ends at an unnamed
`trigger_changelevel` (1471 -1920 1024, to `a5_vault`, landmark
`landmark_strider_to_vault`, on from load), which no one can walk to: 34 s
after a player steps into the vault's beam, `@teleport_beam` puts `!player`
inside it (below). Its `OnChangeLevel` plays the end sound.

- **The wreck and the way down.** The trigger at -894 -210 904 drops
  `intro_falling_rubble` (motion on, woken, a fall and an impact sound).
  The trigger at -1370 -37 600 turns on `prefab_eli_screen`, which names
  nothing. The trigger at -1220 24 400 (a save) removes the crash's
  bodies (`relay_ragdoll_cleanup_intro`: `ragdoll_antlion_intro_garage`,
  `ragdoll_combine_intro_garage` and `_1`, `_01` to `_04`,
  `ragdoll_strider_intro`, `ragdoll_magnet_01` off; `combine_radio_idles`
  removed), sends `KillCombine` to `combine_spawn_pit_dazed`, which names
  nothing, and makes the pipe room's soldier (next). *Starts:* a player's
  place. *Alone:* no (one player's triggers; the rubble falls by
  physics). *Need:* Shared, host decides; the bodies as Question 20 (here
  they are removed, so only their removal is shared).
- **The pipe room's soldier.** `18915_1155_template_combine_pipe_room`
  makes `18915_1155_combine_soldier_spawned` (with its item manager) and
  puts it in place for
  `18915_1155_scripted_entrance_combine_s` (its start schedule,
  `18915_1155_ai_start_state`, names nothing). The trigger at -1168 76 328
  starts the entrance (`soldier_entrance_02`, looking at `!player`) and
  its scene, `18915_1155_vcd_combine_post_explosion`
  (`combine_after_explosion.vcd`). `18915_1155_logic_relay_combine_exit`
  breaks it off: the too-close trigger
  (`18915_1155_trigger_once_too_close`), the trigger at -688 347 276, a
  gunshot (`trigger_detect_bullet_fire`) or blast
  (`trigger_detect_explosion`) by the pipes, the soldier hurt by a player
  or hearing combat. It cancels the entrance, plays
  `18915_1155_vcd_combine_post_explosion_interrupted` and turns on two
  triggers: `18915_1155_trigger_once_behind` (cancels the entrance) and
  `18915_1155_trigger_once_west` (starts
  `18915_1155_scripted_exit_combine_s`). Nothing fires
  `18915_1155_scripted_exit_b_combine_s` or
  `18915_1155_logic_relay_combine_aiming_disable`. *Starts:* a player's
  place, shot, blast or hit. *Alone:* no (AI; the gunshot volume hears
  the host's player). *Need:* Shared, host decides (Question 2: the look
  at `!player`); the scene's lines as the soldier's (Each game alone once
  started, as chapters 4 to 6's soldier scenes).
- **The basement's headcrabs, locker and items.** The trigger at -736 80
  328 makes `template_spawn_black_headcrabs_01`
  (`headcrab_black_underground_01` unburrows; `_02` and `_03`, and
  `cs_intro_underground_01`'s wake-up, name nothing). The locker
  (`18915_1985_combine_locker`, a `prop_dynamic`) opens on a sphere-trace
  hack (`18915_1985_locker_hack_plug`), lights up and makes
  `intro_locker_item_template_1` (a frag grenade and an SMG clip). The
  trigger at -320 -483 47 makes `template_toner_office_headcrab`
  (`headcrab_toner_office`, told where `!player` is). The building's item
  templates (`building_core_template_1`, `_2`,
  `building_core_items_template_3`, `_4`) come from triggers.
  `relay_collapsing_debris_01` (the trigger at 16 810 387) creaks, then
  1 s later makes `template_ragdoll_zombie_01` and plays a collapse
  sound; its `debris_props_01` names nothing, and so do
  `template_ammo_zombie_01` and `_02` (the trigger at -324 724 541).
  *Starts:* places; a player's hands (the hack); a hit. *Alone:* no.
  *Need:* the headcrabs Shared, host decides (`npc_headcrab_black`'s
  entry; Question 2 for the `!player` memory); the locker Shared, a player
  causes it (Question 29); the items Shared, a player causes it (Question
  26).
- **The soldiers at the downed strider.** The trigger at -144 768 56 (a
  save) makes `template_strider_combine_s` (`combine_soldier_spawned` with
  a flashlight, and `combine_soldier_spawned_b`), each put in place. The
  trigger at -66 736 27 fires `logic_relay_start_sequence` 0.1 s later:
  `scripted_entrance_combine_s` and `scripted_entrance_combine_s_2` (both
  looking at `!player`, blind to patrols for 20 s; the flashlight's spot
  on, both removed 19.75 s in), their scene `vcd_combine_strider`
  (`combine_downed_strider.vcd`), and the grenade watch
  (`trigger_detect_grenades_exam_combine` on; `listener_exam_combine_grenades`
  names nothing). `logic_relay_combine_exit` breaks it off: the trigger at
  -18 68 57 (which also removes the spot), a blast
  (`trigger_detect_explosion` at -84 216 94), a grenade thrown in (1 s
  later) or `combine_soldier_spawned_b` hearing combat. It starts
  `scripted_exit_combine_s` and `scripted_exit_b_combine_s` and
  `vcd_combine_strider_interrupted`; `logic_relay_turn_off_exit_logic_relay`
  (from the second entrance) removes the exit relay 28.7 s after it
  starts. The aim relays come from script events
  (`logic_relay_combine_aiming_enable`, `_enable_b`); nothing fires
  `logic_relay_combine_aiming_disable`. When both die
  (`counter_combine_death`), `@trigger_see_strider` turns on 2 s later: a
  look at the strider (or its time running out) plays
  `deactivated_strider`. *Starts:* a player's place, a blast, a grenade,
  combat. *Alone:* no. *Need:* Shared, host decides (Questions 1, 2); the
  look the host's player's only (`trigger_look`'s entry, Question 2).
- **The wire puzzle and the winch.** Three wire puzzles in a row
  (`info_hlvr_toner_*`'s entry): `toner_port` (by the electrical
  cabinet) powers `toner_path_2`, which turns on `toner_port_2`, sparks
  (`relay_toner_sparks_2`) and lights `stake_b_1`; `toner_port_2`'s
  `toner_path_5` turns on `toner_port_3`, its stakes and status lights
  green and sparks (`relay_toner_sparks_1`); `toner_port_3`'s
  `toner_path_8` marks it done and turns on `relay_activate_elev_winch`.
  The sliding ladder (`toner_sliding_ladder`, `model=ladder_sliding`'s
  entry) pulled down turns on its hand poses and its climb
  (`18035_sliding_ladder`). Pulling the reset switch (`door_reset`, a
  `prop_animinteractable` `model=frankenswitch`) to A then fires
  `relay_activate_elev_winch`: the call button unlocked
  (`18918_5275_button_branch` false, its light green), the winch's
  sounds, the shaft's light, a save, Russell's `russell_affirmation` 2 s
  in, the call button's sparks off and the winch's sparks
  (`relay_winch_sparks`); the switch locks. Before that, pressing the call
  button (`18918_5275_button_center_pusher`, a `func_physical_button`)
  plays its locked animation and `relay_call_elevator_fail`, which has no
  outputs. The spark relays make and remove their `*_pt_spark_effect`
  templates and play their sounds on fixed delays. *Starts:* a player's
  hands (the multitool, the ladder, the switch, the button). *Alone:* no.
  *Need:* Shared, a player causes it (the puzzles, the ladder, the switch
  and the button); the sparks and lights Shared, host decides (or Each
  game alone: fixed effects started by shared logic); the line Per player
  (Question 43).
- **The elevator call: the strider wakes.** The unlocked button fires
  `relay_call_elevator`: the car (`@elev_base_ent`, a `func_tracktrain`)
  comes down 2 s later from `elev_path_1` to `elev_path_2`, the cabinet
  door falls (`relay_close_falling_cabinet_door`, its entry: the way back
  shut; four `point_aimat`s, two on the door (`falling_door_aimat`,
  `falling_door_aimat_2_1`) and two above it (`falling_door_aimat_2`,
  `falling_door_aimat_2_2`), carry the ropes' hooks so the ropes follow
  the door as it swings), a save, the garage music 2 s in, `strider_is_alive` 4 s in, the
  achievement `achievement_strider_wakes_up` 6 s in, and at 3.5 s
  `logic_relay_strider_first_seen`: the strider breathes, its tarp
  (`strider_tarp`) moves, the player stops colliding with it
  (`player_vs_strider_pair`), `proxy_strider_mesh` goes, it takes the
  player as its enemy and its first scene starts (it recovers and shoots up
  at the player). At the bottom (`elev_path_2` `OnPass`) the car stops,
  its doors (`elev_door_top`, `elev_door_bottom`, `@prop_elev_door`,
  which names nothing) open and its clips go; 8 s later the wasted-shots
  count starts (`relay_strider_attackedbyplayernodamage`, the strider's
  entry). `elevator_hurt` rides under the car. *Starts:* a player's hand
  (the button). *Alone:* no. *Need:* the car Shared, host decides
  (chapters 4 to 6's Question 5, elevators that leave on one press); the
  door Shared, host decides (Question 12); the strider as its entry; the
  achievement Per player.
- **The elevator ride: the strider pins it.** The button in the car
  (`18918_5316_button_center_pusher`, its branch false from the start)
  fires `relay_elevator_raise`: the doors shut, the car's clips and
  bullet blocker on (the clip and the blocker name nothing), the cable
  and `elevator_hurt` removed, the car rises 2 s later to `elev_path_3`,
  and at 3 s `logic_relay_Elevator_pinning_strider_moved_up`: the strider's
  pinning scene (`ss_Elevator_pinning_strider_moved_up`), its tarp removed
  5 s later (`button_strider_escapes_elevator_shaft` names nothing). At
  the top the car stops and opens, with its music.
  `trigger_parent_player_to_elevator` (on the car) anchors
  `!activator` to the car while it touches. `relay_cleanup_lower_area`
  (the trigger at 0 -136 600) turns off the basement's work light and
  generator, which name nothing. *Starts:* a player's hand (the button).
  *Alone:* no. *Need:* the car Shared, host decides (chapters 4 to 6's
  Question 5; a player left below is Question 10); the anchor Per player
  (each game anchors its own player; the trigger sees the host's player
  only, Question 9); the strider as its entry.
- **The strider's chase through the garage.** Triggers move the
  strider's scenes on: the trigger at -13 -19 548
  (`logic_relay_strider_collapsed_twitch_01`, its scene
  `ss_strider_collapsed_twitch_01`), the trigger at -13 269 456
  (`logic_relay_strider_collapsed_twitch_02`,
  `ss_strider_collapsed_twitch_02`), the trigger at -281 657 561
  (`logic_relay_strider_bathroom_bash`, `ss_strider_bathroom_bash` and the
  smash music), and `trigger_strider_turns_to_face_player_on_pillar`
  (`logic_relay_strider_bathroom_bash_exit`, `ss_strider_bathroom_bash_exit`);
  `trigger_strider_swaps_local_space_bullshit` moves the next scene into
  place. The bash's eighth event breaks the wall
  (`bathroom_bash_wall` `a4_set_b_anim`, `spawn_vfx_emitters_bathroom_bash`,
  `vfx_bathroom_bash`) and swaps its collision
  (`relay_post_strider_bash_collision_swap`: `post_strider_bash_collision`
  on; `couch_explosion` and `pre_strider_bash_collision` name nothing).
  Every scene's script events turn its gun and look on and off
  (`relay_enable_strider_lookat`, which aims its look at `!player`,
  `relay_disable_strider_lookat`, `relay_enable_strider_minigun_firing`,
  `relay_disable_strider_minigun_firing`); the bash's exit turns on
  `logic_relay_strider_hurt_by_explosive_farside` (a flinch), which
  nothing then fires. Music triggers along the way
  (`snd_music_garage_run1_trigger`, `snd_music_garage_wall_trigger`, the
  trigger at 325 -41 773). *Starts:* a player's place. *Alone:* no.
  *Need:* Shared, host decides (the strider's entry and its Questions;
  chapters 4 to 6's Question 7 for a player behind).
- **The garage's soldiers.** Three groups, each in its scripted
  entrance looking at `!player`, with aim and fire relays from their
  script events (`*_logic_relay_combine_aiming_*`, `*_firing_*`):
  - *The investigation.* The trigger at -60 529 591 makes
    `18918_1978_template_spawn_investigate_soldiers`
    (`18918_1978_combine_soldier_spawned`, `_c` and an enemy finder); the
    trigger at 75 529 591 fires `18918_1978_logic_relay_start_sequence`
    (`18918_1978_scripted_entrance_combine_s` and its scene
    `18918_1978_vcd_combine_damage`). `18918_1978_logic_relay_combine_exit`
    breaks it off (damage, combat heard, the too-close triggers
    `18918_1978_trigger_once_too_close` and `_too_close_2`,
    `18918_1978_trigger_once_exit_all`):
    `18918_1978_scripted_exit_combine_s` and
    `18918_1978_vcd_combine_damage_interrupted`; 1.75 s later
    `18918_1978_logic_relay_start_sequence_c`
    (`18918_1978_scripted_entrance_combine_c_s`; its exit
    `18918_1978_logic_relay_combine_exit_c`,
    `18918_1978_scripted_exit_combine_c_s`, also when `_c` walks into
    its run path). When two are dead, or at `_too_close_2`,
    `18918_1978_relay_spawn_investigate_officer` makes the officer
    (`18918_1978_combine_soldier_spawned_b`), who starts
    `18918_1978_logic_relay_start_sequence_b`
    (`18918_1978_scripted_entrance_combine_b_s`, music); his exits
    (`18918_1978_scripted_exit_combine_b_s`,
    `18918_1978_scripted_exit_combine_b_short_s`) wait on triggers
    filtered to him, turned on when he is hurt while his scene allows it
    or by `18918_1978_trigger_once_exit_all`.
    All three dead: the music's end and 3 to the car park's count.
  - *The car park.* `trigger_parking_garage_combine_01` (424 -96 776)
    makes `template_combine_carpark_01` (two soldiers) and the
    suppressor (`18918_5270_logic_relay_combine_spawn`: its entrance
    `18918_5270_scripted_entrance_combine_s`; hurt, it leaves by
    `18918_5270_trigger_exit_scripts` and
    `18918_5270_scripted_exit_combine_s`; at half health it falls back to
    a sentry node; its two relationships and its bullseye name nothing).
    A look at the charger's spot (`trigger_parking_garage_combine`, or its
    time running out) fires `relay_trigger_parking_garage_combine_trigger`:
    `template_combine_carpark_02` (one soldier) and 3 s later the charger
    (`18918_4826_logic_relay_combine_spawn`, also from
    `18918_4826_trigger_once_start`: `18918_4826_scripted_entrance_combine_s`;
    hurt, `18918_4826_trigger_exit_scripts` and
    `18918_4826_scripted_exit_combine_s`). At 8 deaths
    (`counter_combine_killed_01`: these five and the investigation's 3)
    the battle music stops, the enemy finder goes and
    `relay_strider_blast_collapse` fires (also from the trigger at -188
    -208 776); it turns on `trigger_send_strider_to_arena`, which names
    nothing.
  - *The apartment.* 5 s after the bridge falls (below),
    `relay_start_apartment_combat`: a dangerous save, the ragdoll magnet
    over the gap on, and 4 s later `relay_spawn_combine_group_01` makes
    three soldiers a second apart (`18918_4974`, `_4975`, `_4976`
    `_logic_relay_combine_spawn`), each popping up in its own entrance
    (`18918_4974_scripted_entrance_combine_s`,
    `18918_4975_scripted_entrance_combine_s`,
    `18918_4976_scripted_entrance_combine_s`); their deaths count to
    `counter_spawn_squad_02`, which names nothing.
    `relay_cleanup_apartment_combine` (the trigger at 684 35 959) removes
    them (its six `apartment_soldier_*` name nothing).
  *Starts:* places, a look, damage, combat, deaths. *Alone:* no. *Need:*
  Shared, host decides (Questions 1, 2; the soldiers' entries); the look
  the host's player's only (Question 2).
- **The two-hand lift, the bridge and the strider's exit.** Lifting the
  `twohander` (a `prop_animinteractable` `model=twohandlift`) to A starts
  the arena music and fires
  `logic_relay_strider_elevator_collapsed_recover_exit_parkade`: the
  strider climbs out (`ss_strider_collapsed_recover_exit`). Its eighth
  event fires `relay_collapse_bridge`: `prefab_bridge`'s
  `Trigger_bridge_collapse` (no entity of that name in the dump), the
  bridge's effects (`spawn_vfx_emitters_bridge_collapse`), the cannon's
  sound and the ion-blast wall (`ion_blast_wall`, its effect), and 5 s
  later the apartment's soldiers (above);
  `trigger_player_hurt_by_warp_cannon` names nothing, so the blast hurts
  nobody. `trigger_kill_vfx` removes `vfx_path_collapse`. *Starts:* a
  player's hands (two hands on the lift). *Alone:* no. *Need:* the lift
  Shared, a player causes it (`prop_animinteractable`'s entry; two
  players on it Question 22); the rest Shared, host decides.
- **The arena.** `trigger_player_one_way_drop_into_arena` fires
  `logic_relay_strider_arena_restablish_player_target`: the strider climbs
  from the pit and looks for the player
  (`ss_strider_arena_restablish_player_target`), music. The trigger at 957
  -269 1062 aims it at the upper deck
  (`logic_relay_strider_arena_target_upperdeck`,
  `ss_strider_arena_target_upperdeck`). `trigger_Strider_rock_crack`
  fires `logic_relay_strider_arena_cover_crack`
  (`ss_strider_arena_cover_crack`), whose eighth event is the kick
  (`rock_break_relay`): the cover breaks (`a4_set_c_destr`
  `a4_set_c_anim`, `spawn_vfx_emitters_cracked_rock`), fires start, its
  light and sound, `hurt_strider_kick_fire` on 2 s later, and the
  collision swaps 1.2 s later (`relay_post_strider_kick_collision_swap`:
  `post_strider_kick_collision` on; `pre_strider_kick_collision`,
  `block_player` and `block_bullets` name nothing). A look at the gun
  plays `see_mounted_gun`; saves at the triggers at 390 -66 1065 and 1751
  -239 1258. *Starts:* a player's place. *Alone:* no. *Need:* Shared,
  host decides (the strider's entry); the drop one way, Question 12 and
  chapters 4 to 6's Question 7; the fire Shared, host decides (where it
  burns), its hurt as `trigger_hurt`'s entry.
- **The truck gun.** Walking onto the truck
  (`trigger_player_entered_heli_activate_strider`) starts the gun fight
  (`logic_relay_player_entered_heli_activate_strider`,
  `ss_strider_arena_heli_entered`, music; hits move the strider from
  here). The trigger at 1496 380 968 plays `arrive_at_gun`; another saves.
  `trigger_truck_cab` (a `trigger_multiple`) closes the truck's cab
  (`truck_mesh`, an `npc_furniture`: `b_open` false) and starts the
  shield's effect and a mix that quiets the strider's gun while a player
  is inside, and opens it when the player steps out. The gun
  (`combine_gun_interact`, `grab_gun`, `aim_gun`, `aim_gun_yaw`,
  `combine_gun_mechanical`, the shield `combine_armor`, its entries):
  `relay_shoot_gun` makes a bomb (`maker_bomb`, from `template_gun`),
  flashes, shakes and pulses `!player`'s hands. Grabbing it sends to
  `branch_gun_fire_pose`, `text_gun_fire_pose` and `template_pit_manhacks`,
  which name nothing: no manhacks come here (the truck gun's entry says
  they do; the dump has no such template). In single-controller mode
  (`relay_single_controller_gun`, from `accessibility`'s query) the pump
  is removed and `timer_single_hand_gun_fire` fires while the gun is held.
  Two `phys_keepupright`s sit at the truck (their entry). *Starts:* a
  player's place and hands. *Alone:* no. *Need:* as the gun's entry: Shared, a player
  causes it (the aim and the shot; Questions 22, 48); the cab Shared, host
  decides. **Question:** the cab opens when any player steps out of
  `trigger_truck_cab`, even with the other still inside: the water
  tower's new question (`trigger_combine_go_defensive`) asks the same of
  a volume that changes the world while a player is in it.
- **The strider's end.** At a quarter health its kill scene and the
  kill volume (`logic_relay_strider_heli_kill_player`,
  `ss_strider_arena_heli_kill_player`, `logic_relay_strider_heli_kill_player_shoot`,
  `trigger_vfx_warp_cannon_blast`; `trigger_hurt` `damagetype=1024`'s
  entry). Its death: the music, `sound_strider_death`, a save, the pit's
  effects (`spawn_vfx_emitters_strider_fell_in_pit`), `strider_dies`, and
  20 s later `relay_ufo_beam_surge` (next). *Starts:* the strider's health
  (a client's bomb as the gun's entry). *Alone:* no. *Need:* Shared, host
  decides (the strider's entry and its two new Questions).
- **The beam surge.** `relay_ufo_beam_surge`: the debris starts again 6 s
  later (`debris_ufo_beam_stop_relay`, `debris_ufo_beam_timer`; the
  timer first runs from the trigger at -264 -208 776, while the player is
  still in the garage), `ufo_beam_simulated_debris` and
  `ufo_beam_debris_point_template`, the debris sounds over 38 s
  (`snd_debris_relay`: the bridge's impact at 30.7 s, the tearing at 32.4
  s, `@snd_gravity_event`, the beam music), the beam's float
  (`trig_phys_ufo_beam`) off for 5 s, `vault_pit_objects_kill_triggers` on
  for 5 s, the path's clips on at 32 s, and `see_tractor_beam` at 37 s.
  The debris: `debris_ufo_beam_spawn_relay`, every 1 to 3 s at random,
  picks one of 14 templates (`debris_ufo_beam_case` `PickRandomShuffle`)
  and pushes it (`physexplode_ufo_beam_debris`) while fewer than 110 are
  out (`debris_ufo_beam_toomanyprops_counter`); kill triggers at the
  top (`stairwell_objects_kill_triggers`) and in the pit count them down.
  `template_vault_debris`: nothing makes it. *Starts:* the strider's
  death; a place. *Alone:* no (random picks, physics). *Need:* as "Debris
  groups" (`ufo_beam_debris`): Each game alone, or Shared, host decides
  (that entry's Question); the sounds Each game alone once started.
- **The beam ride.** Stepping into the beam (the `trigger_once` at 1114
  632 920) fires `relay_enter_ufo_beam`: the beam's platform
  (`mover_ufo_beam`, a `func_tracktrain`, from `path_ufo_beam_1` up to
  `path_ufo_beam_2`, 548 units) starts 0.1 s later, with its clips
  (`player_clip_ufo_beam`, `mover_ufo_beam_clip`) and its own
  `trigger_parent_player_to_elevator` anchoring whoever touches it;
  `!player`'s teleport off; health 100 at 2 s (`player_proxy`) and the
  beam's look (`post_ufo_beam`); `russell_goodbye` at 4 s; the weapons
  stripped at 5 s (`playerstrip`, quiet); `eli_warning` at 20 s; and at
  34 s `@teleport_beam` moves `!player` into the level change. The call
  to `teleport_ufo_beam` (it names nothing) is commented out. Two more
  `trigger_once`s in the same spot, filtered to the gnome's model
  (`trigger_gnome`, `trigger_gnome_magnet`), fire `relay_gnome_achievement`:
  the achievement 8 s later. *Starts:* a player's place. *Alone:* yes
  once started (fixed timers, a mover on a path), but started in the
  host's game only. *Need:* the platform Shared, host decides (a mover
  both stand on, as the elevator); the anchor and teleport-off Per player
  (Question 9); the health and the strip Per player (their entries; the
  strip's Question); the look Per player; the teleport moves only the
  host's player (`point_teleport`'s entry, Questions 9, 10), whose level
  change takes everyone; the gnome achievement Per player (whose gnome:
  the one who carried it, a prop claim).
- **End:** the unnamed `trigger_changelevel` to `a5_vault` (landmark
  `landmark_strider_to_vault`), on from load but reached only by the
  beam's teleport; what must be true first is the strider's death (its
  surge opens the beam's path) and a player stepping into the beam.
  *Starts:* the ride's 34 s timer. *Need:* Shared, host decides; a
  client's player anywhere in the map is taken along by the host's level
  change (the levels page's rules).
- **Checks only a person can make here** (for HM-316's list): with a VR
  headset, run the wire puzzles and pull the reset switch as a client,
  then press the call button: does the elevator come in both games; ride
  the elevator up with both players inside, and with only the client
  inside; lift the two-hand lift as a client; drop into the arena as the
  host with the client still above; step into and out of the truck's cab
  with the other player inside; step into the beam as the client: does
  the host's platform rise, are both players stripped, and do both arrive
  in `a5_vault` together.

## Chapter 11: Point Extraction

`a5_vault`, `a5_ending`. Level change to `a5_ending` (`changelevel_trigger`,
enabled by the map's logic: stand once it is); `a5_ending` ends with the
credits and `map startup`. **Enemies:** 20 grunts, a charger, 2 suppressors
in the vault; none in the ending. The piano, weapon stripping, 13
`func_movelinear`s and 5 teleport triggers in the vault; 40 scenes in the
ending.

### What co-op needs here (HM-315)

The two maps' one-off scripted events, in about the order a player meets
them, in the same shape as chapter 10's parts above (*Starts*, *Alone*,
*Need*; the Need values of [coop-requirements.md](coop-requirements.md),
"What each Need means"). Every one-off scripted entity that
`tools/inventory.py --chapters 11` names (its `SCRIPTED` lines: 94 names
for `a5_vault`, 104 for `a5_ending`) is listed under its event. Found with
`tools/entlump.py` (the wiring, templates included), `tools/randomlogic.py`
(what is random), `tools/storycues.py` (which outputs are story cues: in
these maps fades, movers, music, scenes, sounds and teleport triggers,
never particles, lights or `point_teleport`) and `tools/campaign.py`
(starts, level changes, saves); timers' and movers' keys were read with the
inventory's `key_value`. No route runs these maps yet, so *Alone* rests on
the wiring and on [chapter.md](chapter.md) ("Random map logic", "Damage and
constraint breaks"). Each class is covered in general by its entry in
coop-requirements.md: the vault's soldiers ("The vault's and the water
tower's Combine soldiers"), the debris groups, `point_vort_energy`, the
vortigaunt energy in the gloves, `point_hlvr_strip_player`, the health set
by the map, `env_tonemap_controller` and `game_text` are HM-305's,
HM-306's and HM-309's ("Debris groups" says the upside-down apartment's
event is HM-314's: it is this ticket's, below); this part gives the maps'
own wiring and points back to them. The short list in coop-requirements.md
("Chapter 11") points back here. "Nothing fires it", "names nothing" and
"commented out" mean what they mean in the water tower's part. Design
questions are marked **Question:**; a number is one in "Design questions
for chapters 1 to 3" unless it says chapters 4 to 6's. *Built* is left for
HM-316.

#### `a5_vault`

The vault is a run of rooms the G-Man's prison has torn loose, joined by
four teleports, then a two-part fight with the Combine and an airlock that
takes the weapons. In order: the first room and corridor, the stairwell,
teleport 1 to the supply room and the rooftop, teleport 2 to the sideways
lobby, the upside-down kitchen, the second corridor, teleport 3 to the
peeled corridor, teleport 4 to the upside-down apartment whose gravity
turns over, the teleport out to the Combine catwalk, the fight at the two
locks, the long corridor's fight and the energy wave, the end door and
the airlock.

**The same all through the map.** The music (`@snd_music_hallway1`,
`@snd_music_sideways_room`, `@snd_music_kitchen2`, `@snd_music_mirror1`,
`@snd_music_inner_vault1` to `3`, `@snd_music_combat1` to `4`,
`@snd_music_combat_end` from `@snd_music_combat_stop_relay`, the gravity
beam's and stairwell's, each under its event) and the sound boxes
(`snd_opvar_set_obb`s such as `snd_sideways_addin_obb` and
`@snd_combine_hall_addin_obb`): story cues, Each game alone once started.
The vortigaunt-energy blasts: `@snd_d20_explo_relay` plays eight
`snd_d20_vort_energy_explo_*` sounds over 37 s; three fixed timers fire it
every 40 s, each over one stretch (`@snd_d20_explosion_timer` from the
rooftop door's opening to the trigger at -1039 -39 -516,
`@snd_d20_explosion_timer_02` from the catwalk to the lock area's entry,
`@snd_d20_explosion_timer_03` from the end door to the airlock; the
commented-out `snd_explo_txt` `game_text` showed them). The timers are
host-only logic, the sounds cues: *Need:* Each game alone once started,
started by the host. The main chamber's storm (`mainvault_rubble_FX_start_relay`
with `mainvault_rubble_FX_stop_relay`, `_enable_relay`, `_disable_relay`:
the debris field, the falling chunks, the core's lightning, the lights'
flicker, `gman_warp_fx`; `timer_electrical_storm`, every 40 s while on,
restarts the lightning and the flicker) is started and stopped by doors and
triggers on the way: particles and lights, not cue kinds, so they run in
the host's game only. *Need:* Each game alone once started, started and
stopped by the host. The hints: `energy_hint_offhand` and
`energy_hint_dominanthand` (`point_instructor_event`) show 20 s after the
host's player's hand takes energy (`playerproxy`'s
`OnVortEnergyAcquiredOffHand` and `PrimaryHand` through
`energy_aquired_offhand_relay`, `energy_aquired_dominanthand_relay` and
their branches, armed at the lock area's entry), end when the energy is
released or lock 1 breaks: Per player, Question 44. The picture frames
(hinges that break when the frame is picked up or swings to its limit) and
the two toilets (`20691_toilet_cistern`, `3739_81_toilet_cistern`): their
entries (Shared, a player causes it; the cisterns are in the world table's
damage list). The cabinets' and closets' knobs (`prop_handpose` on
`updowntapt_cabinet*` and `3739_564_door*`, `use` on the door): Shared, a
player causes it. The kill volumes (`firstroom_killthings_trigger`,
`supplyroom_killthings_trigger`, `apartment_killthings_trigger`,
`lobby_killthings_trigger`, `corridor2_killthings_trigger`,
`corridorfight_firstarea_killragdolls_trigger`,
`corridorfight_killragdolls_trigger`, the stairwell's and the
apartment's) take physics props or bodies only (their spawn flags), so a
player is never removed: they clear props left behind as a door shuts.
*Need:* with the props (Shared, host decides). Two health stations
(`item_healthcharger`) and three vials: their entries.

- **Start.** From `a4_c17_parking_garage` (the beam's teleport), relative to
  `landmark_strider_to_vault` (-1830 2932 -6). Three `info_player_start`s,
  none flagged: -1830 2930 -6 by the landmark, -2570 -2370 -78 in the
  upside-down apartment and -1017 377 -520 by the rooftop door, for
  starting there directly. A `logic_auto` at load: `start_fade`,
  `firstroom_dust_sound`, `equip_player` `EquipNow` (the gloves, pockets and
  backpack, no weapons), `!player.EnableTeleport(1)` at 3 s, `start_map_lcs`
  at 3 s, once (Alyx's reaction as the view fades up,
  `alyx_react_fade_up_in_apartments.vcd`), and the first corridor's boards
  set loose (`firstcorridor_boards_setup_expl` at 1.1 s, the welds off, the
  physics volume's limits). *Starts:* the load (each game runs its own
  `logic_auto`). *Alone:* yes for the kit, the teleport and the fade (each
  game at its own load); the scene is a cue. *Need:* the kit, teleport and
  fade Per player (Question 16 for a client loading later); the scene
  Shared, host decides (Question 43 for Alyx's line). The way back: the
  unnamed `trigger_changelevel` to `a4_c17_parking_garage`, on from load, a
  box beside the start (-1796..-1736, 2804..2880); the garage is left by a
  teleport, so whether a player can walk into it is a person-only check
  (the host's player there would take everyone back).
- **The first room's view.** `firstroom_vista_debris_01_timer` (a
  `logic_auto`, despite its name) fires `firstroom_vista_debris_03_relay`
  at load, `firstroom_vista_debris_02_relay` at 3 s and
  `firstroom_vista_debris_01_relay` at 6 s; each spawns its template's
  props now and again 15 s later, and three `trigger_multiple`s fire their
  relay again whenever their volume empties (`OnEndTouchAll`); three more
  remove props that drift out. `firstroom_dust_particle_timer` (on from
  load, every 5 to 12 s at random) picks one of six puffs of dust
  (`firstroom_dust_particle_case` `PickRandom`). Leaving the room (the
  trigger at -1732 2708 24) locks `firstroom_exitdoor` behind (its
  no-backtrack brush, a slam) and 5 s later `firstroom_killvista_relay`
  removes the skybox, the three groups' props, the dust timer and the
  relays. *Starts:* the load; a place. *Alone:* no (a random timer,
  physics, host-only triggers). *Need:* the props as "Debris groups"
  (`firstvista_debris`); the dust: a random timer, host's game only
  (chapter.md), Each game alone would do (it changes nothing else); the
  door Shared, host decides (Question 12: it shuts behind the first player
  out).
- **The first corridor's flash and boards.** `firstcorridor_looktrigger`
  (a look at `firstcorridor_trigger_target`, or its time-out) fires
  `firstcorridor_looktrigger_relay`: `firstcorridor_flash_relay` (two
  bright lights for 0.15 s and the exposure pushed up with
  `tonemap_controller`) and 0.3 s later `firstcorridor_boards_relay` (the
  welded boards let go and caught again in steps over 15 s,
  `firstcorridor_boards_expl`, `firstcorridor_physics`' push, dust,
  `@snd_creepy_vox_01`), with `@snd_music_hallway1_2`. The trigger at
  -1543 2604 24 locks `firstcorridor_exitdoor` behind, saves and turns on
  `firstroom_killthings_trigger`. *Starts:* a player's look or the
  time-out. *Alone:* no. *Need:* the look Shared, a player causes it
  (`trigger_look`'s entry; in the world table's looks); the boards Shared,
  host decides (physics the map moves); the flash and exposure as
  `env_tonemap_controller`'s entry; the door Question 12.
- **The stairwell.** `stairwell_object_timer` (on from load, every 0.1 to
  1 s at random) fires `stairwell_object_spawn_relay`, which picks one of
  13 gravel templates (`stairwell_object_case` `PickRandomShuffle`; case
  12 also makes `stairwell_object_healthpen_template`, a health pen) while
  `stairwell_object_toomanyprops_counter` is under 110;
  `stairwell_objects_kill_triggers` remove them at the top. The trigger at
  the top (-1515 2742 302): `stairwell_object_stop_relay` (the props
  removed 2 s later, the timer off), `teleport_1_trigger` on, the main
  chamber's storm enabled, the first corridor's boards and `citizen1` (a
  vault citizen figure, `prop_dynamic`, with its suitcase and plunger)
  removed 1 s later, `teleport_1_door_slam`. *Starts:* the load; a place.
  *Alone:* no (random picks, physics). *Need:* as "Debris groups"
  (`stairwell_objects`); the health pen once taken Shared, a player causes
  it (Question 26).
- **Teleport 1: to the supply room.** `teleport_1_trigger` (filtered by
  `filter_teleport_trigger`) moves whoever stands in it to
  `teleport_1_destination` (-1282 352 -512). Turning it on is a story cue:
  each game turns on its own and moves its own player, and it stays on, so
  a player who comes later goes through on their own. *Need:* Per player,
  turned on by the host's cue (`trigger_teleport`'s entry; Question 10).
  The same holds for teleports 2 to 4 and the apartment's exit below.
- **The rooftop.** `rooftop_door` (a player opens it): a save 2 s later
  (once), `floating_debris_explode`, `@snd_music_inner_vault1`, the storm
  started, `rooftoparea_zerog_trigger` on, `@snd_d20_explosion_timer` on,
  and 23 s later `rooftop_concretedislodge_relay` (three concrete chunks
  set moving and pushed, lightning, a save, their invalid spot removed).
  The trigger at -938 362 -468 shuts and locks the door behind and turns
  on `supplyroom_killthings_trigger`. *Starts:* a player's hand on the
  door; a timer. *Alone:* no. *Need:* the door Shared, a player causes it;
  the chunks and the zero-g volume Shared, host decides; Question 12.
- **Teleport 2: to the lobby.** The trigger at -1039 -39 -516:
  `teleport_2_trigger` on (to `teleport_2_destination`, -368 3324 -554),
  `citizen2` removed, the rooftop's zero-g off 1 s later, a slam, the
  explosion sounds' timer off and reset (`@snd_d20_explo_relay` back on
  5 s later). `first_teleport_apartment_objects` and `teleport_2_branch2`
  (from `teleport_2_door1`) name nothing. *Need:* as teleport 1.
- **The sideways lobby.** The `clowndoor`: a player opening it swings it
  into a trigger filtered to the door itself (`filter_clowndoor`), which
  detaches it, blows it off (`clowndoor_physexpl`, magnitude 1000), starts
  `@snd_music_sideways_room` and 0.7 s later `lobby_reaction_lcs` (Alyx,
  `alyx_react_first_instance_weird_gravity.vcd`); a `trigger_autosave` with
  the same filter saves. The trigger at -296 2953 -570 spawns
  `lobby_fallingdebris_template` and 1 s later `lobby_fallingcrab_template`;
  the one at -372 2953 -614 spawns `lobby_fallingdebris1_template` and
  `lobby_fallingdebris1a_template` and pushes `lobby_physicstrigger`; two
  triggers filtered to the debris play its landing and the piano's sound.
  The `piano` (`hlvr_piano`) stands here until `corridor2_start_relay`
  removes it. *Starts:* a player's hand on the door; places. *Alone:* no.
  *Need:* the door's break Shared, a player causes it; the debris Shared,
  host decides; the piano as its entry (chapters 4 to 6's Question 11);
  the scene Shared, host decides (Question 43).
- **The upside-down kitchen.** `kitchen_cutlery_trigger`: the cutlery
  (`upsidedownapt_cutlery`) set moving and blown, and 5 s later
  `upsidedownapt_cutlery_relay` and `@snd_music_kitchen2`. The two cutlery
  relays call each other (`upsidedownapt_cutlery_relay2` 20 s after the
  first, the first 17 s after the second): the cutlery floats in
  `upsidedownapt_cutlery_phystrigger`, is held, let go and blown, on a loop
  until `kitchen_cleanup_relay` (from `corridor2_start_relay`) stops both
  and removes the cutlery and the chairs. The trigger at 188 2744 -488:
  `upsidedownapt_chairs_relay` (the three chairs `upsidedownapt_chair1` to
  `3`, `prop_welded_physics_to_target`, welded to their ceiling targets for
  3 s, then let go into `upsidedownapt_chairs_physics`;
  `@snd_creepy_vox_04`). `closet_trigger` (filtered to the closet's doors,
  `filter_closet_doors`: a player opening them) pushes `closet_items` out
  for 4 s; the room's door at 52 2881 frees the closet doors 2 s after it
  opens. *Starts:* places; a player's hand on the closet. *Alone:* no
  (physics on host-only relays). *Need:* the cutlery and chairs Shared,
  host decides; the closet Shared, a player causes it.
- **The second corridor.** `corridor2_looktrigger` (a look at
  `corridor2_boards_trigger_target`) or `corridor2_trigger` (a place),
  whichever is first, fires `corridor2_start_relay`: `corridor2_boards1_relay`
  (the boards as "Debris groups", `corridor2_objects`; a dead headcrab
  blown off; at 15 s the pinned zombie's body, `corridor2_zombie`, let go:
  its constraint off, its invalid spot and player clip removed,
  `corridor2_zombie_explode`), `upsidedownroom_exitdoor` locked behind
  with its brush, `kitchen_cleanup_relay`, `lobby_killthings_trigger` on,
  the piano removed, `corridor2_music`. The target's `OnMapSpawn` makes
  `corridor1a_template` at load and its objects 5 s later; the trigger at
  231 2674 -491 makes `filter_corridor2_debris_template`, which blows its
  debris. *Starts:* a look or a place. *Alone:* no. *Need:* the look
  Shared, a player causes it; the rest Shared, host decides; Question 12.
- **Teleport 3: to the peeled corridor.** The trigger at 248 2248 -672:
  `teleport_3_trigger` on (to `teleport_3_destination`, -1306 474 280),
  `teleport_3_door` unlocked, `corridor2_debris` removed,
  `corridor2_killthings_trigger` on 1 s later. *Need:* as teleport 1.
- **The peeled corridor and the soldiers' assembly.** `peeled_corridor_door`
  opening pushes the exposure up and lights `peeled_corridor_brightlight`
  (`@snd_music_mirror1`). `soldiers_assemble_looktrigger` (a look at
  `soldiers_assemle_trigger_target`) makes `template_grunt_01`: four grunts
  (`combine_grunt_01_spawned` to `combine_grunt_04_spawned`) in
  `scripted_entrance_grunt_01_s`, `scripted_entrance_grunt_02_s`,
  `scripted_entrance_grunt_03_s` and `scripted_entrance_grunt_04_s`
  (looping `vault_grunt_*` poses, gravity ignored), with "in position"
  lines; a trigger at -1344 333 304 flashes lightning (`core_lightningstrike_b1`,
  `_b2`). The trigger at -1534 458 272: the light off, the door shut and
  locked behind, `peeled_corridor_fade`, `peeled_corridor_explode`,
  `peeled_corridor_phystriggers` pulling then pushing, `peeled_corridor_objects`
  woken, the four grunts removed 3 s later (they never fight),
  `@snd_music_mirror1_2`, `@snd_creepy_vox_02`. Picking up any of the
  corridor's objects frees `peeled_corridor_killobject1` and `2`
  (`peeled_corridor_killobject1_2_relay`, once);
  `peeled_corridor_killphysobjects_trigger` removes props that fall into it
  with a flash and a sound (`peeled_corridor_killphysobjects_relay`). The
  trigger at -1534 358 272 shuts `apartment2_door` behind and stops the
  storm. *Starts:* a player's hand on the door; a look; places. *Alone:*
  no. *Need:* the grunts Shared, host decides (scripted sequences' entry;
  they never fight); the look Shared, a player causes it; the fade Per
  player by the host's cue (Question 11); the props Shared, host decides,
  and one a player holds Shared, a player causes it.
- **Teleport 4: to the upside-down apartment.** The trigger at -1583 650 74
  (the teleport's own spot): `teleport_4_trigger` on (to
  `teleport_4_destination`, -2576 -2372 -34), the fog's indirect light off,
  `updownapt_bathroom_door2` locked, the peeled corridor's objects, boards
  and mirror plane removed; `vault_orbit_stop_relay` names nothing.
  `teleport_to_inverted_relay` starts off and nothing fires it; it would
  turn on `teleport_to_inverted`, which names nothing. *Need:* as
  teleport 1.
- **The upside-down apartment: gravity turns over.** The trigger at -2499
  -2336 -24 shuts and locks the bathroom's doors behind
  (`updownapt_bathroom_door`, `updownapt_bathroom_door2`, a brush) and
  removes `updownapt_objects_bathroom` 3 s later. The trigger at -2690
  -2290 -30: a shake and sound, 1.5 s later `updownapt_lights_flicker_relay`
  (the rooms' lights and their models flicker, sparks), 3 s later
  `updownapt_ashtrays_relay` (the ashtrays, `updownapt_ashtrays`, woken and
  floated by `updownapt_ashtray_phystriggers` and the hall's volume,
  `@snd_music_mirror2_ashtrays`; 15 s later
  `updownapt_evac_exitdoor_creak_timer` on: every 3 to 7 s at random the
  exit door bangs open and shut and the ashtrays are blown, the first time
  with a save; 28 s later `updownapt_evac_start_trigger` on).
  `updownapt_evac_start_trigger` (a look at its target): the creak timer
  off, 1.5 s later `updownapt_evac_relay`: the hall's gravity inverter
  removed, the exit door (`updownapt_evac_exitdoor`) torn off, the rooms
  turned over one by one (`updownapt_evac_maintop_relay` now, then the
  kitchen's top and bottom at 3 and 5 s, the living room's at 7 and 9 s,
  the bedroom's at 11 and 13 s, through `updownapt_evac_kitchentop_relay`
  and its kin: each wakes its room's objects, turns on its
  `trigger_physics` volumes, removes its gravity inverter and puts its
  lights out), `updownapt_evac_dislodge_kitchen_relay`,
  `updownapt_evac_dislodge_living_relay` and
  `updownapt_evac_dislodge_bedroom_relay` at 10, 14 and 18 s (the room's
  volumes off for 1.5 s while a dislodge volume shakes things loose; the
  bedroom's also fires `updownapt_evac_wakeall_relay`), and
  `updownapt_evac_timer` from 10 s (fired at once, then every 3 s:
  `updownapt_evac_physexpl`, the exit's volume flicked off and on,
  `updownapt_evac_wakeall_relay`, which wakes every room's objects; 12.5 s
  after its first firing, once: the exit's interaction layer removed,
  `updownapt_exit_traversal` and `updownapt_exit_teleport_trigger` on, the
  exit's physics volume, `updownapt_exitdoor_bottom` torn off, a light,
  `updownapt_exitdoor_bottom_killtriggers`, which remove props that reach
  them and turn on `updownapt_evac_killtrigger1` and `2`; 16.5 s after:
  `updownapt_evac_stop_relay` removes every volume). *Starts:* places, a
  timer, a player's look. *Alone:* no (the creak timer is random,
  host-only: the world table's choosers; physics; host-only relays).
  *Need:* the props as "Debris groups" (`updownapt_evac_objects`); the
  rooms' gravity volumes Shared, host decides; the look Shared, a player
  causes it; the lights' flicker Each game alone once started; Question 12
  for the bathroom.
- **The way out: the Combine catwalk.** `updownapt_exit_teleport_trigger`
  moves whoever stands in it to `updownapt_exit_teleport_target` (-1834
  -752 104; as teleport 1). Arriving there sets off `combine_catwalk` (a
  `trigger_once` at -1920 -736 144): `backtomainvault_fade`, the storm
  started, `updownapt_evac_killall_relay` (the apartment's props removed),
  `soldier_a_group1_1_template` and `soldier_a_group1_2_template`,
  `corridorfight_firstarea_objects_template` (168 props; once spawned,
  `corridorfight_firstarea_disturb_objects_relay` sets them moving in a
  zero-g volume), `longcorridor_outerdoor1` opened, `@snd_music_inner_vault2`,
  `@snd_d20_explosion_timer_02` on. `devonly_setupmap_relay` does the same
  for a direct start; nothing fires it. *Starts:* a place. *Need:* the
  fade Per player by the host's cue (Question 11); the props as "Debris
  groups" (`corridorfight_firstarea_objects_layer`); the soldiers and door
  Shared, host decides. **Question:** the catwalk's trigger removes the
  apartment's props and starts the fight when the first player arrives,
  while the other may still be in the apartment: Question 13 (a scene the
  first player to arrive starts) and Question 12.
- **Lock 1: the first fight.** The trigger at -2454 -682 133 (past
  `longcorridor_outerdoor1`): the outer door and `longcorridor_airlockdoors`
  shut behind (a brush), the storm stopped, the damage taken scaled to 0.75
  (`playerproxy`), the energy hints armed, a save, lock 2's and the end
  door's mugs (`5_3178_mug`, `5_4194_mug`) given filters no damage passes,
  the explosion sounds reset. Beside it `soldier_a_group1_1_seq_looktrigger`
  (a `trigger_once`, despite its name) starts `soldier_a_group1_1_seq1`
  (`vault_ending_grunt_01`, looped: the grunt aims at `!player`,
  `SetForceAim`, `ForceLookAtTarget`) and his alert line, and
  `soldier_a_group1_1_seq2_relay`: 20 s later his loop ends,
  `soldier_a_group1_1_seq2` (the exit) begins, `SetForceAim !player`,
  `soldier_a_group1_1_seq2_release_relay` is armed and
  `soldier_a_group1_2_seq1` begins. The lock is two mugs (`5_3193_mug`,
  `5_7087_mug`, `priority_energy_target`, hurt only by vortigaunt energy),
  broken with energy pulled from lock 1's bank (`point_vort_energy`'s
  entry); both broken (`lock1a_lock1b_counter`) fire
  `longcorridor_doors_1_relay`: `longcorridor_doors_1` opens, the grunts'
  sequences end, `soldiers_a_enemyfinder` on, `soldiers_relationship` back
  to its default, the release relay starts `soldier_a_group1_sched` (a
  schedule toward `!player`), `soldier_a_group2_1_template` and
  `soldier_a_group2_2_template` (their `soldier_a_group2_1_seq` and
  `soldier_a_group2_2_seq` begin when `soldier_a_group2_2` finds a player
  or dies), lock 1's bank removed, the hints ended,
  `@snd_music_combat1`. *Starts:* places; a player's energy breaking the
  mugs. *Alone:* no. *Need:* the soldiers Shared, host decides (Questions
  1 and 2: `SetForceAim` and `ForceLookAtTarget` aim at the host's player);
  the mugs Shared, a player causes it (the world table reports a client's
  damage); the doors Shared, host decides; Question 12.
- **The closet ambush.** The trigger at -2548 -395 96 (past
  `longcorridor_doors_1`): `soldier_a_group4_1_template` (its
  `soldier_a_group4_1_seq1`), the doors shut behind, lock 1's 12 nodes off
  1 s later. The trigger at -2638 -224 96, or `soldiercloset_door_looktrigger`
  (turned on after three of the soldiers die,
  `soldiercloset_door_looktrigger_counter`), fires
  `soldier_a_group3_spawn_relay`: three soldiers from the closet
  (`soldier_a_group3_1_template` to `_3_template`, `soldiercloset_door`
  opening; `soldier_a_group3_1_seq`, `soldier_a_group3_3_seq`, and
  `soldier_a_group3_2_seq1` held until `soldier_a_group3_2_release_relay`),
  and ends `soldier_a_group4_1_seq1`. The trigger at -2596 -56 96,
  `soldier_a_group4_spawn_trigger` (on after two of the closet's three
  die) or all three dead fire `soldier_a_group4_spawn_relay` once: the
  charger `soldier_a_group4_2` (health 50, `soldier_a_group4_2_seq`) and the
  suppressor `soldier_a_group4_suppressor` (`soldier_a_group4_suppressor_seq`).
  `grenade_magnet_volume` turns thrown grenades on an enemy (`TargetEnemy`,
  `filter_grenade`). All ten of these soldiers dead
  (`soldiers_a_alldead_counter`): the enemy finder off,
  `soldiers_spawn_relay` (the long corridor's five), a save
  (`SaveDangerous`), `grenades_template` once, `@snd_music_combat2`, lock
  2's mug opened to energy. *Starts:* places, a look, deaths. *Need:* the
  soldiers Shared, host decides; the look Shared, a player causes it; the
  save as `logic_autosave`'s entry.
- **Lock 2 and the long corridor's start.** `5_3178_mug` (lock 2, on its
  bank of 9 nodes refilled at random: `lock2_energysource_counter`,
  `lock2_energysource_case`) broken with energy: `longcorridor_innerdoor`
  opens, lock 2's bank and every other node removed
  (`corridorfight_firstarea_killenergysources_relay`), its light. The
  trigger at -2246 -70 124 shuts `longcorridor_innerdoor` behind (a player
  clip); fully shut, once: bodies removed and 0.5 s later
  `longcorridor_start_relay`: the relationship back to default,
  `debris_shoot_in_relay` (the long corridor's debris,
  `debris2_models_template` then `debris1_models_template`, made and shot
  in by `debris_shooter_trigger1a` to `2b` and the push-out volumes; the
  shooters' brushes removed at 5 s, `longcorridor_killphysclips_relay` at
  7 s removing the debris' clips and blockers, the main room's zero-g on;
  four volumes put a `debris_blocker` back and stop their shooter once the
  debris has left them; the G-Man's disturbance sounds),
  `longcorridor_airlockdoors` open, `soldiers_enemyfinder` on, group 1's
  sequences moved on (`soldier_group1_02_seq1` to `soldier_group1_02_seq2`,
  `soldier_group1_01_seq1` to `soldier_group1_01_seq2`, each letting its
  soldier walk 5 s later), `soldier_suppressor_seq` ended,
  `energy_event_countdown_timer` on, `@snd_music_combat3`. *Starts:* a
  player's energy; a place. *Need:* the mug Shared, a player causes it;
  the debris as "Debris groups" (`debris1a`, `debris1b`, `debris2a`,
  `debris2b`); the door and the rest Shared, host decides; Question 12.
- **The long corridor's fight and the energy wave.** The five from
  `soldiers_spawn_relay` (`soldier_group1_01_template`,
  `soldier_group1_02_template`, `soldier_group2_01_template`,
  `soldier_group2_02_template`, `soldier_suppressor_template`; sequences
  `soldier_group1_01_seq1`, `soldier_group1_02_seq1`, `soldier_group2_01_seq`,
  `soldier_group2_02_seq`, `soldier_suppressor_seq`) run in, group 2
  unhurt on the way (the soldiers' entry); the triggers at -1966 -70 124
  and -1358 -70 124 and group 1's deaths (`soldier_group1_alldead_counter`)
  end group 2's runs and make them killable. `soldiers_aggressive_relay`:
  nothing fires it. `energy_event_countdown_timer` adds 1 a second to
  `energy_event_counter` (to 120); each of the 14 grenades
  `grenades_template` made (`grenades`) adds 5 the first time a player
  picks it up, each death of
  groups 1 and 2 takes 20, and all four dead adds 500 three seconds later.
  At 120, `longcorridor_energyevent_attack_relay` tests
  `suppressor_stand_aside_listener` (on `is_suppressor_alive_branch`): the
  suppressor alive (`stand_aside_listener_alltrue_relay`) runs
  `suppressor_stand_aside_relay`: `soldier_suppressor_sched` walks him to
  `soldier_suppressor_sched_target`, where
  `soldier_suppressor_standaside_trigger` (filtered to him) starts
  `soldier_suppressor_standaside_seq` and tests the two branches below;
  dead (`stand_aside_listener_allfalse_relay`) starts the energy wave and
  `corridorfight_soldiers_alldead_trigger`; `stand_aside_listener_mixed_relay`
  tests the branches. `group3_spawn_branch` (set once group 1 or group 2 is
  all dead): true fires `group3_spawn_relay` once
  (`soldier_group3_01_template`, `soldier_group3_02_template` with
  `soldier_group3_01_seq` and `soldier_group3_02_seq`, `longcorridor_enddoor`
  open, `group3_4_soldiers_throughdoor_trigger`, which shuts the end door
  once they are through and ends the suppressor's stand-aside,
  `corridorfight_soldiers_alldead_trigger`, the energy wave 3 s later,
  `group4_spawn_relay` removed); false starts the wave at once.
  `group4_spawn_branch` (set once groups 1 and 2 are all dead) fires
  `group4_spawn_relay` (`soldier_group4_01_template`,
  `soldier_group4_02_template`; `soldier_group4_01_seq`,
  `soldier_group4_02_seq`). The wave, `longcorridor_energyevent_relay`: the
  debris woken and floated (`longcorridor_levitate_physicstrigger` for
  5.5 s), and 0.5 s later `surpriseattack_particlewave_train` (a
  `func_tracktrain`, 250 units a second) runs from
  `surpriseattack_particlewave_train_path1` to `_path8` with the wave's
  particles; passing each track turns on three nodes
  (`longcorridor_energysource_01_activate_relay`,
  `longcorridor_energysource_02_activate_relay`,
  `longcorridor_energysource_03_activate_relay`,
  `longcorridor_energysource_04_activate_relay`,
  `longcorridor_energysource_05_activate_relay`,
  `longcorridor_energysource_06_activate_relay`,
  `longcorridor_energysource_07_activate_relay`: 21 nodes), and the train
  carries `surpriseattack_particlewave_train_energytrigger`, which gives
  `!player` the energy (`GiveVortEnergy`); at the last track the wave and
  train are removed. *Starts:* time, grenades picked up, deaths, the
  suppressor's place. *Alone:* no (host-only counters and branches; the
  train is not a cue). *Need:* the soldiers Shared, host decides; the
  count Shared, host decides, and a grenade any player picks up should
  count (Question 4: whose action moves a scene on); the train Shared,
  host decides (a mover both see, `func_tracktrain`'s entry); the nodes as
  `point_vort_energy`'s entry; the energy Per player (its entry): the
  trigger gives it to the host's player only (Question 2).
- **The end door.** `corridorfight_soldiers_alldead_trigger` (a volume
  for NPCs), once no soldier is in it: the combat music stopped
  (`@snd_music_combat_stop_relay`), `5_4194_mug` opened to energy; breaking
  it fires `longcorridor_enddoor_open_relay` (`longcorridor_enddoor` open,
  the storm, `@snd_music_inner_vault3`, its player clip off,
  `@snd_d20_explosion_timer_03` on). The trigger at -706 -16 194 past it
  shuts the end door behind (a clip) and clears bodies 2 s later.
  *Starts:* the last soldier gone; a player's energy. *Need:* the mug
  Shared, a player causes it; the door Shared, host decides; Question 12.
- **The airlock and the weapons.** `aitlock_door_trigger` (-90 -16 194,
  its name misspelt) opens `airlock_outerdoor`. The trigger inside (126 -24
  152): the outer door shut behind (a brush), the hall's sounds off, 2 s
  later the six `airlock_lightstrips` open (8 units at 40 a second), the
  storm stopped, the explosion sounds ended. The strips fully open (the
  one at 160 -96 176, once): `weaponstrip_sound1` to `3`, the red light,
  `airlock_ceilingdevices_start` (the ceiling devices spun) and 6 s later
  `airlock_ceilingdevices_stop` (let go and removed), 2 s `strip_player`
  `StripPlayer` (with sound), 1.5 s the health refilled over 4 s, 1 s the
  brush removed, 9 s the strips shut and the light off, 12 s
  `changelevel_trigger` on. *Starts:* places; a mover's end. *Alone:* no
  (the movers are cues, but their `OnFullyOpen` runs in the host's game
  only). *Need:* the doors and strips Shared, host decides; the strip and
  health Per player (their entries and the strip's Question); chapters 4
  to 6's Question 5 and Question 12 (the door shuts with whoever is in).
- **End.** `changelevel_trigger` (to `a5_ending`, `landmark_vault_ending`,
  with a `trigger_transition` of the same name; `OnChangeLevel` plays
  `@snd_a5_vault_end_transition`), off until 12 s after the strips open;
  its box holds the airlock's trigger, so whoever is in the airlock then
  leaves. What must be true first: lock 1's two mugs, lock 2's and the end
  door's broken, every soldier of the first fight dead (lock 2's filter),
  no soldier left in the long corridor (the end door's), and a player in
  the airlock. *Starts:* the strips' 12 s. *Need:* Shared, host decides; a
  client's player anywhere is taken along by the host's level change (the
  levels page's rules).
- **Fail states.** What kills: the 19 soldiers who fight (the vault's 23
  less the assembly's four: grunts, the charger, two suppressors; their
  entries and grenades), the player's own grenades, falls and thrown
  physics. No `trigger_hurt`, kill volume for players or hurt-on-touch is
  in the map. The blocks: every no-backtrack door above (`firstroom_exitdoor`,
  `firstcorridor_exitdoor`, `rooftop_door`, `upsidedownroom_exitdoor`,
  `apartment2_door`, `peeled_corridor_door`, the bathroom's two,
  `longcorridor_outerdoor1`, `longcorridor_doors_1`,
  `longcorridor_innerdoor`, `longcorridor_enddoor`, `airlock_outerdoor`:
  each shut by a `trigger_once` as the first player passes, Question 12),
  the three energy locks, the debris' blockers and clips, the end door's
  clip, and the teleports, which work only once turned on.
- **Checks only a person can make here** (for HM-316's list): with a VR
  headset, see whether the start's way back can be walked into; pull
  energy from a node and break lock 1's mugs as a client; stand in the
  long corridor as a client when the energy wave passes and see whether
  the client's gloves get energy; walk through each teleport as the client
  after the host; step into the airlock with only one player inside and
  see who is stripped and who arrives in `a5_ending`.

#### `a5_ending`

The G-Man's inner vault, then a chain of scenes the player is teleported
between: the G-Man's void, the warehouse where Eli dies, the Advisor's
void, the credits, and Gordon's warehouse after them. No enemies; nothing
in the map damages the player.

**The same all through the map.** The music and sounds (`innervault_music`,
`snd_music_innervault_approach`, `snd_music_shutdown`, the force field's
`snd_forcefield_c` and `snd_forcefield_l` points through
`snd_forcefield_logic` and `snd_forcefield_stop_logic`,
`snd_music_planet_reveal`, `snd_music_white_xfer`, `snd_music_triumph`,
`snd_music_crowbar`, `snd_music_alyx`, `@snd_warehouse_amb`'s volume, each
under its event) and the 13 scenes: story cues, each game plays them on
the host's cue; the scenes' outputs run in the host's game only. The
fades (`fade_*`): cues, Per player by the host's cue (Question 11). Every
move of the player is a `point_teleport` aimed at `!player`
(`teleport_void`, `teleport_warehouse_player`, `teleport_gordon_end`,
`teleport_ending`): not cues, so they move the host's player only
(`point_teleport`'s entry, Question 9); the one `trigger_teleport`
(`trigger_teleport_advisor_void`) moves each game's own player standing in
it. The lighting rigs' teleports (`teleport_gman_light_3`,
`teleport_lighting_briefcase`, `teleport_lighting_gman_2`,
`teleport_lighting_intro`, `target_gordon_lighting`): Shared, host
decides. The energy inputs on `!player` (`GiveVortEnergyHint`,
`GiveVortEnergyResidual`, `GiveVortEnergyOverload` and their stops) and
`player_proxy`'s (`SetHUDDisable`, `SetPreventSaving`, `SetGlovesGordon`,
`HapticPulseHands`): the host's player only; Per player (the energy's
entry, Question 2). The ghost speakers (`speaker_gman_a`, `speaker_gman_b`
in the warehouse, `ghost_gman_1` in the void, `speaker_eli` by the credits
room): no wiring of their own, the scenes speak through them; the first
three are removed with their scene (`relay_advisor_void`,
`relay_clean_up_space_actors`). *Need:* Each game alone
(`ghost_speaker`'s entry).

- **Start.** From `a5_vault`, relative to `landmark_vault_ending`, in this
  map's copy of the airlock. Three `info_player_start`s, none flagged: -143
  -144 -2448 and -60 -144 -2440 in the airlock, 759 2678 -339 in the void
  (for starting there); an unnamed `info_hlvr_equip_player` at the start
  (Per player, its entry). `logic_auto`s at load: `innervault_enter_relay`
  at 2 s (`innervault_door` opens 1 s later, `innervault_music` and
  `snd_music_innervault_approach`, the force field's sounds), the fog's
  draw distance, `gmanvault_template` (the G-Man in his cage, `gmanvault`,
  idle), `gmanvault_grav_explode`, the cage's lights. The airlock's parts
  copied from the vault (`airlock_lightstrips`, six; `airlock_ceilingdevices_start`;
  `airlock_ceilingdevices_stop`; the strips' `OnFullyOpen` with a strip and
  `changelevel_trigger.Enable`, which names nothing here): nothing opens
  the strips, so none of it runs. The way back (an unnamed
  `trigger_changelevel` to `a5_vault`) is on and its box holds the
  arrival; single player isn't sent back, so the game lets a player who
  arrives inside it stay (not checked here); the inner door shuts it off.
  *Starts:* the load. *Need:* the door Shared, host decides (a mover cue);
  the cage Shared, host decides; the level change as the levels page.
- **Into the inner vault.** The trigger at -45 -152 -2392: `innervault_door`
  shuts behind (`innervault_door_nobacktrack_brush`), the transition light
  off, the vault's sound boxes off, the G-Man's free idle,
  `achievement_reach_weapon` 2 s later, `!player` residual energy. The
  trigger at 188 -148 -2432: `innervault_energize_event_relay` (an overload
  on `!player` 1 s later, the cage's arcs and sounds, the handles' lights,
  `gmancage_energy_timer` faster, the handles `g_release_hand1` and
  `g_release_hand2` on 1.1 s later), 2 s later `innervault_unenergize_relay`
  (all of it back, a quiet strip, the handles off; it sets
  `lefthand_energized_branch` and `righthand_energized_branch`, which name
  nothing), the force field's sounds 4 s later. The trigger at 496 -146
  -2414: the candelabras `l_candler` and `r_candler` rise. All through,
  `gmancage_energy_timer` (every 0.15 s from load) picks one of nine arcs
  at random (`gmancage_energy_case` `PickRandomShuffle`). *Starts:*
  places; a timer. *Alone:* no (host-only triggers; the arcs random,
  host-only: the world table's choosers). *Need:* the door Shared, host
  decides (Question 12); the arcs Each game alone would do (looks), today
  the host's game picks; the achievement Per player (its entry); the
  energy Per player.
- **The cage: freeing the G-Man.** The trigger at 620 -144 -2432: the
  light bridge behind removed (`innervault_lightbridge`, a brush), its
  sounds, `gmancage_reaction_lcs` (Alyx, `alyx_approach_gman_cube.vcd`),
  and 13 s later, once, the energize relay again: the overload, the
  handles on. Each hand posed on a handle (`prop_handpose` grab poles on
  the apparatus) fires its relay (`left_hand_posed_and_energized_relay`,
  `right_hand_posed_and_energized_relay`): 1 on
  `single_handed_mode_freegman_counter`, its effect, that hand's overload
  stopped. In single-controller mode (`accessibiity`, the
  `hl_vr_accessibility`, turns on `single_handed_mode_active_relay`) each
  pose counts 2. At 2, `energy_overload_relay` (once): a quiet strip,
  `player_hands_posedandenergized_listener` removed (it names nothing), the
  wind-up, `relay_handles_grabbed` (the cage breaking; the candelabras'
  `busted` outputs are disabled), residual energy, the overload stopped
  and the handles let go at 3 s, `snd_music_shutdown`, and 2.2 s later
  `innvervault_powerdown_relay`: the cage's arcs out and exploding, its
  lights, `@snd_vault_shutdown` (the cage's explosion 0.8 s later), the
  force field's sounds and the arcs' timer off, and 3 s later
  `gmancage_reveal_relay`: the hero light, then `gmanvault_wake_relay`:
  the G-Man freed (`bGmanFree`), his gravity field off at 3 s,
  `relay_teleport_fade_outof_innervault` at 9 s (a white screen effect; its
  two fades are disabled outputs), the G-Man removed at 10 s,
  `innervault_exit_relay` at 11 s (the light off, `relay_gman_space`).
  `@snd_gman_space` (stops the cage's sound) is aimed at with a trailing
  space in `relay_gman_space`, so nothing fires it. *Starts:* a place;
  hands on the handles. *Alone:* no (a hand pose fires in the host's game;
  the counter is host-only). *Need:* the handles Shared, a player causes
  it (`prop_handpose`'s entry); the cage and the G-Man Shared, host
  decides. **Question:** the counter counts poses, not players: one
  player's two hands free the G-Man, and so would one hand from each of
  two players. Should two players be able to share the handles, and whose
  overload stops (Question 23; single-controller mode Question 48)?
- **The G-Man's void.** `relay_gman_space`: 4.5 s `teleport_void` moves
  `!player` to the void (800 2673 -339) and turns its teleport off;
  `player_speak` silences Alyx (`SilencePlayer`); `@snd_music_intro`,
  `snd_gman_space`, `snd_space_whoosh`; the lighting rigs moved;
  `spawner_gman` makes `gman_enter`; the starfield at 4.5 s; the HUD off;
  `tonemap_void`; at 9 s `vcd_gman_space` (`gman_speech_alyx.vcd`),
  `vcd_gman_space_enter` and `ss_gman_intro` (`gman_enter`'s entrance; its
  event makes `gman_enter_split` in `ss_gman_enter_split`). `vcd_gman_space`
  makes the next G-Man at each mark: `gman_1` (`ss_gman_1`, which starts
  `vcd_gman_space_1`; its event makes the seven split G-Men, `npc_furniture`:
  `gman_split_a`, `gman_split_b`, `gman_split_c`, `gman_split_d`,
  `gman_split_e`, `gman_split_f` and `gman_split_g` in `ss_gman_split_a`,
  `ss_gman_split_b`, `ss_gman_split_c`, `ss_gman_split_d`,
  `ss_gman_split_e`, `ss_gman_split_f` and `ss_gman_split_g`), `gman_2` (`ss_gman_2`, `vcd_gman_space_2`;
  `gman_2_split` in `ss_gman_split_2`), `gman_3` (`ss_gman_3`,
  `vcd_gman_space_3`; 14 s later `gman_3_b` in `ss_gman_3_b`), `gman_4`
  (`ss_gman_4`, `vcd_gman_space_4`; its event makes the briefcase), the
  negative look and `snd_music_planet_reveal`. Each G-Man is removed as his
  sequence or scene ends. *Starts:* the cage's end (timers). *Alone:* no:
  the teleport moves the host's player only; the scenes are cues and the
  G-Men are scene actors (their poses go out with them). *Need:* the
  teleport Needs a decision (Question 9); the actors Shared, host decides
  (`generic_actor`'s entry; whom he faces, the scenes' Question).
- **The briefcase.** `briefcase` (a `prop_physics_override`) appears by
  the player; a player pulling or grabbing it (`OnPhysGunPickup`), or
  `timer_briefcase` 15 s after it appears, fires `relay_fade_to_warehouse`:
  the fades, its sound, at 1 s `teleport_warehouse_player` (`!player` to
  the warehouse, 792 -3832 -240), `spawner_die_actors` (`alyx_die`,
  `eli_die`, `advisor_warehouse`), `vcd_warehouse_a` and the two
  `ss_father_die` (Eli's and Alyx's "the moment"), `snd_music_white_xfer`,
  and 2 s later `relay_clean_up_space_actors` (`gman_4`, the briefcase, its
  timer, the starfield, the skybox). *Starts:* a player's hand or the
  timer. *Need:* the grab Shared, a player causes it (Question 4: whose
  grab moves the scene on); the teleport Question 9.
- **The warehouse: the moment undone.** `vcd_warehouse_a`
  (`gman_warehouse_unless_alt.vcd`): the black-and-white look,
  `GiveVortEnergyHint` and residual energy on `!player`, `sound_time_freeze`,
  then the three `ss_rewind`s (the Advisor, Alyx and Eli rewinding; Eli's
  blood). The Advisor's rewind event: `fade_void_in` and `fade_void_out`,
  and 0.5 s later `trigger_teleport_advisor_void` on: it moves whoever
  stands in it to `target_player_teleport` (the Advisor's void, 816 -3841
  -1317); a cue, so each game moves its own player if that player stands
  there. Its end: `relay_advisor_void`: `vcd_mask_prompt_b` 3 s later,
  `spawner_void_actors` (`gman`, `eli_void`, `advisor_void`, in the two
  `ss_advisor_void`), the mask's starfield and the void's look, the
  warehouse's actors removed, the speakers removed, the hint at 4 s and an
  overload at 7 s on `!player`, `relay_void_energy_counter` on. *Need:* the
  actors Shared, host decides; the trigger teleport Per player by the
  host's cue, but only the host's player stands in it (Question 10).
- **Killing the Advisor.** `brush_target` (a `func_physbox` only the
  energy beam hurts, `filter_energy_beam_only`; the world table leaves its
  filter alone) damaged fires `relay_advisor_dead`. Each release of the
  player's energy (`player_proxy` `OnVortEnergyReleasedLeft`, `Right`)
  adds 1 to `counter_energy_use`; at 2 with the Advisor alive,
  `branch_advisor_dead` gives the overload again. `relay_advisor_dead`: at
  5 s `vcd_warehouse_combined` and `ss_gman_post_advisor_death`, the
  prompt timers removed (`timer_buzz_hands` and `timer_mask_prompt`:
  nothing turns them on, so `case_mask_prompt` and `vcd_mask_prompt_d`
  never play), `brush_target` removed, `ss_advisor_void` (the Advisor's
  drop), a quiet strip, `snd_music_triumph`, the lights, the energy
  stopped, `achievement_ending`. `ss_gman_post_advisor_death`'s events:
  `spawner_gordon` (Gordon, faded in), `spawner_crowbar_gman` (the G-Man's
  crowbar, `prop_crowbar_gman`, then removed), `spawner_gman_door`
  (`gman_door` opens, a light, a sound), the door shut, the G-Man faded
  out. `prop_crowbar_gman`, if a player takes it before it goes, fires
  `relay_end_credits`. `vcd_warehouse_combined` fades the Advisor and Eli
  out and at its 14th trigger fires `relay_dossier`.
  `dev_relay_advisor_void`: nothing fires it. *Starts:* the host's
  player's energy on the target. *Alone:* no. *Need:* the target Shared, a
  player causes it (any player's beam: the energy's entry and Question 2);
  the scenes and door Shared, host decides; the achievement Per player.
- **The dossier and the credits.** `relay_dossier`: the fades, the white
  brush and the door's light removed 2 s later, hands hidden 0.5 s later
  (`player_no_hands`, a `point_hlvr_player_input_modifier`), saving
  prevented, `relay_first_credits_start`: `teleport_ending` (`!player` to
  the credits room, 0 1024 -1436) at 0.5 s, the three dossier panels
  (`spawner_panel_1` to `3`, with `snd_dossier_01` to `03`), and at 14 s
  `relay_credits` (the credits panels, `point_clientui_world_panel`s, given
  `StartCredits`) as the dossier fades. `@relay_credits_end` (the credits
  done) and `@relay_credits_skip` (skipped: `snd_music_alyx`): no output in
  the map fires them; by their `@` names and the panels, the credits
  panel's own script does (not checked). Both fire `relay_alyx_logo`: the
  logo (`logo_intro_relay`: `logo_prop_face` and `logo_prop_y_face`
  animate; `logo_skin_draw_dark_relay`), `logo_outro_relay` at 8 s,
  `relay_post_credit` at 10 s. `logo_alpha_relay`, `logo_alpha_start_relay`,
  `logo_skin_relay` and `logo_skin_dark_relay`: nothing fires them.
  *Starts:* a scene's trigger; the credits' end or a skip. *Need:* the
  teleport Question 9; the hands Per player (their entry); the panels as
  their entry. **Question (new):** the credits run in a world panel that
  ends or is skipped by the viewer: whose skip moves everyone on, and
  should a client see the credits at all if only the host's player was
  moved to the credits room?
- **After the credits: Gordon.** `relay_post_credit` (once) starts
  `vcd_ending` (`warehouse_ending.vcd`): `relay_ending_prep`
  (`spawner_ending`: `eli_ending`, `dog_ending`, `helicopter_end`,
  `prop_crowbar`; `spawner_gman_balcony` (`gman_balcony`) and
  `trigger_look_gman` on; the void's actors and `gordon` removed; smoke),
  then `vcd_ending_eli` (`eli_warehouse_ending.vcd`) and the three
  `ss_gordon`s (Eli; the dog, with its glove effect; the helicopter), the
  dog's loop 12 s later. `vcd_ending_eli`: `fade_gordon_in`, then
  `teleport_gordon_end` (`!player` to 824 712 -240) with `fade_gordon_out`,
  `equip_ending`, `SetGlovesGordon`, the hands back, the glasses' effect.
  `trigger_look_gman` (a look at `gman_balcony`; in the world table's
  looks) fires `ss_gman_balcony`: he turns and leaves, and is removed.
  Eli's `ss_gordon` event lets `prop_crowbar` be picked up; its end turns
  on `timer_ending` (10 s). *Starts:* the credits' end. *Need:* the
  teleport Question 9; the equipping Per player (Question 33); the look
  Shared, a player causes it; the actors Shared, host decides.
- **End.** `prop_crowbar` picked up (`OnPlayerPickup`: Eli lets go, a
  pulse in the hands, `snd_music_crowbar`) 1 s later, or `timer_ending`,
  fires `relay_end_credits`: `relay_teleport_fade` 1 s later (`fade_in_teleport`,
  `fade_out_teleport` at 3 s), the crowbar removed and the hands hidden at
  4 s, the glasses off, `relay_end_credits_start`: `teleport_ending` at
  4 s (`!player` back to the credits room) and at 10 s `credits_clientcommand`
  (`point_clientcommand`) sends `map startup`: the game's start map, its
  menu. What must be true first: the G-Man freed, the briefcase taken or
  its 15 s passed, the Advisor hit, the credits ended or skipped, then
  the crowbar taken or 10 s. *Starts:* a player's hand or the timer.
  *Need:* the crowbar Shared, a player causes it (Question 4); the map
  command Shared, host decides (`point_clientcommand`'s entry: the host's
  map command takes everyone). **Question (new):** the game's end loads
  `startup` through the host's map command, which takes every player to
  the menu and ends the co-op run: should it, or should each player's game
  end on its own? And what each player sees: every move in this map is a
  teleport of "the player" (void, warehouse, credits room, Gordon, credits
  room again), so today a client's player stays in the inner vault and
  hears the scenes from there, far from them. Nothing in the map waits for
  a second player (the cage counts poses, the Advisor one beam, the
  crowbar one pickup): whether both must be there is Question 9's
  decision.
- **Fail states.** Nothing kills: no enemies, no hurt volumes, nothing
  aimed at the player's health (map data). The blocks: the inner door and
  the light bridge behind, the void and the warehouse reached only by
  teleport, the teleport turned off in the void (`enableteleport(0)`, never
  turned back on in the map), the hands hidden in the credits, saving
  prevented from the dossier on.
- **Checks only a person can make here** (for HM-316's list): with a VR
  headset, pose a hand on a cage handle as a client, and one hand each
  with the host; take the briefcase and the crowbar as a client; see what
  a client's player sees and hears from the G-Man's void to the menu while
  only the host's player is teleported; see whether both games reach the
  menu at the end.

## Tickets made for chapters 1 to 3 (P-2 m1)

| Ticket | What | Needed by |
| --- | --- | --- |
| HM-90 | `a1_intro_world`'s `map` load: a route instruction, and the session following it | HM-86 |
| HM-91 | Weapons found in the world for every player (the pistol, the shotgun) | HM-86, HM-88 |
| HM-92 | Combine fences shared and compared (since HM-92: `fences.route`) | HM-86, HM-88 |
| HM-93 | A route instruction that fires an entity's output as a player | HM-86, HM-88 |
| HM-94 | Armored, poison and fast headcrabs | HM-88 |
| HM-95 | Manhacks | HM-88 |
| HM-96 | Combine soldiers (grunts) | HM-88 |
| HM-97 | Citizens and other NPCs that aren't enemies (since HM-97: citizens are the host's, `citizens.route`) | HM-86 |
| HM-107 | `a1_intro_world_2`'s carousel turns differently in each game (found by HM-90) | HM-86 |
| HM-108 | `a1_intro_world_2`'s van grenade handles move only in the host's game (found by HM-90; since HM-108 a prop the host's game makes riding something sends its motion and rests: P-1, "A prop the host's game makes riding something") | HM-86 |
| HM-115 | The client's game never finishes the level change into `a2_train_yard` (found by HM-88) | HM-89 |
| HM-116 | `a2_drainage`'s electric door stays shut in the client's game (found by HM-88) | HM-89 |
| HM-117 | `a2_train_yard`'s console handle turned apart (found by HM-88; the client's copy of the template's console had no wiring, so its lever never deployed) | HM-89 |
| HM-118 | `a2_headcrabs_tunnel`'s lift and shotgun-bar wheel fully turned in the client's game (found by HM-88) | HM-89 |
| HM-120 | `npc_furniture` and `generic_actor` (scanners, scene soldiers, the strider, Olga) run their own scripted sequences in a client's game (found by HM-97; since HM-120 they are the host's, drawn by puppets) | HM-86 |
| HM-121 | Lamar's and Linda's choreo bread and bottle go in a client's game (found by HM-97; a template's `prop_dynamic_override` reads back as `prop_dynamic`, and the client's `prop_dynamic` of a physics model removed itself; since HM-121 a client makes it as the override) | HM-86 |
| HM-122 | `a1_intro_world`'s TV apartment door stays 30 degrees apart after the client's game opens it by itself (found by HM-86) | HM-89 |
| HM-123 | `a1_intro_world`'s bench guy's cola can goes in a client's game (found by HM-86; the same cause as HM-121, a template's `prop_dynamic_override` of a physics model, and fixed by it: `chapter1.route` rechecked after HM-121 and HM-122 shows no cola can difference) | HM-89 |
| HM-124 | `a1_intro_world`'s opening train runs 10 to 13 units behind in the client's game (found by HM-86) | HM-89 |

Later chapters' gaps stay in this doc for their milestones (m3, m4).
