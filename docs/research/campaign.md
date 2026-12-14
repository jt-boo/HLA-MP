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
Barnacles keep their own AI in each game. Any other `npc_` class is listed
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
| Barnacle | `npc_barnacle` | 2 | each game's own (as designed) |
| Armored, poison and fast headcrabs | `npc_headcrab_armored`, `npc_headcrab_black`, `npc_headcrab_fast` | 3 (`a2_headcrabs_tunnel`) | yes, each its own kind (HM-94; the armored one's shell isn't modelled) |
| Manhack | `npc_manhack` | 3 (`a2_drainage`, 7) | yes, flying, broken into each game's own pieces (HM-95) |
| Combine soldier (grunt) | `npc_combine_s` (`combine_grunt`) | 3 (`a2_train_yard`, 8) | yes: firing seen and heard, shots at other players (HM-96); its grenades too (HM-113) |
| Combine captain, Combine charger | `npc_combine_s` (`combine_captain`, `combine_soldier_heavy`) | 4 | shared as the grunt's kind (HM-96), but their models lack most of the grunt's animation names (the charger has 2 of 6, the captain's model was not read): their own names still to do |
| Runner headcrab | `npc_headcrab_runner` | 5 | puppet by prefix only |
| Reviver | `prop_reviver_heart` (the heart it carries) | 5 | no |
| Combine suppressor | `npc_combine_s` (`combine_suppressor`) | 6 | shared as the grunt's kind (HM-96); its model has 4 of the grunt's 6 animation names: its own still to do |
| Jeff | `npc_zombie_blind` | 7 | puppet by prefix only (a zombie's animations; it isn't one) |
| Antlion (and antlion spawners) | `npc_antlion`, many template makers | 8 | no |
| Combine turret | `npc_turret_floor` | 8 | no |
| Strider | `npc_strider` | 10 (`a4_c17_parking_garage`) | no |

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
- Later: electrified water (`func_electrified_volume`, 5), the piano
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

## Chapter 5: The Northern Star

Four maps, the hotel. Level changes: two need firing but have no name
(`a3_hotel_lobby_basement`, `a3_hotel_underground_pit`); the other two
stand. Checkpoints: 4, 7, 6 and 8. **Enemies:** poison and runner headcrabs
throughout (an `npc_maker` of 37 poison headcrabs in
`a3_hotel_interior_rooftop`), zombies, Revivers (`prop_reviver_heart` in
three maps), and in `a3_hotel_street` Combine soldiers (6 grunts, 4
captains, 2 chargers) and 2 manhacks. **Puzzles:** wire puzzles, sphere
trace and point-match hacks, crafting stations, `func_button`s, 2
batteries; the piano (`a3_hotel_lobby_basement`); electrified water
(`a3_hotel_street`). Xen bloaters (17, 9) and grenade plants. The SMG
(`item_hlvr_weapon_rapidfire`) is found in `a3_hotel_interior_rooftop`,
trip mines in `a3_hotel_street`. 10 traversal points in
`a3_hotel_interior_rooftop`. **Not shared yet:** Revivers, the headcrab
variants, Combine soldiers, manhacks, Xen plants, the piano, electrified
water; the unnamed triggers need a stand place. (The SMG is a found weapon
for everyone since HM-91, not yet run.)

## Chapter 6: Arms Race

`a3_c17_processing_plant`. 7 starts; level change to `a3_distillery`
(`landmark_processing_to_distillery_trigger`: fire); 12 checkpoints; 40
doors; 2 wire puzzles (11 paths), 3 sphere-trace hacks, 2 crafting stations,
4 handles, 4 physical buttons, 2 batteries, electrified water. **Enemies:**
5 grunts, 4 captains, 3 chargers, 5 suppressors, 2 manhacks, 13 zombies, 5
poison headcrabs, 16 barnacles. 106 hand poses, 9 traversal points.

## Chapter 7: Jeff

`a3_distillery`. 1 start; level change to `a4_c17_zoo` (unnamed, landmark
outside: stand in its box); checkpoints are mostly distance autosaves
(`@autosave_bz` and two more, fired from 19 places: they save only when Jeff
is far), which a client's game doesn't remove. 29 doors (15 of them
`prop_animinteractable`), 3 wire puzzles, a wheel, 6 handles, 5 physical
buttons, 6 batteries, 10 Combine fences, 6 trains (carts), 36
`point_teleport`s. **Enemies:** Jeff (`npc_zombie_blind`, a puppet kind by
prefix only; it hunts by sound, through 43 wander and 26 sound areas,
`trigger_blind_zombie_*`), 5
headcrabs, 5 barnacles, 2 Xen bloaters. 53 scenes.

## Chapter 8: Captivity

`a4_c17_zoo`. Level change to `a4_c17_tanker_yard` (unnamed, landmark
outside); 7 checkpoints; 6 wire puzzles (26 paths), the crafting station.
**Enemies:** antlions (28 placed and 20 template makers, from portals), 4
turrets, 2 grunts, a captain, a charger, 13 zombies, poison headcrabs, 8
barnacles. Xen bloaters (9) and grenade plants.

## Chapter 9: Revelations

`a4_c17_tanker_yard`. Level change to `a4_c17_water_tower`
(`changelevel_to_antlions_3`: fire); 8 checkpoints; a wire puzzle, sphere
trace hacks, an instant plug (a switch box), the crafting station.
**Enemies:** antlions (59 placed, 50 template makers), 7 grunts, a captain,
a suppressor, 4 zombies, 6 barnacles. 75 scenes, 99 hand poses.

## Chapter 10: Breaking and Entering

`a4_c17_water_tower`, `a4_c17_parking_garage`. Level changes stand
(`changelevel_antlions_to_strider`, then an unnamed trigger to `a5_vault`).
One `@autosave` per map (fired from 10 and 11 places). **Enemies:** antlions
(with spitter templates), 8 manhacks, 2 turrets and 14 Combine soldiers of
four kinds in the water tower; the Strider and 14 Combine soldiers in the
parking garage. The vault's tractor-beam console, weapon stripping
(`point_hlvr_strip_player`), a Combine's armor piece, 90 hand poses in the
water tower.

## Chapter 11: Point Extraction

`a5_vault`, `a5_ending`. Level change to `a5_ending` (`changelevel_trigger`,
enabled by the map's logic: stand once it is); `a5_ending` ends with the
credits and `map startup`. **Enemies:** 20 grunts, a charger, 2 suppressors
in the vault; none in the ending. The piano, weapon stripping, 13
`func_movelinear`s and 5 teleport triggers in the vault; 40 scenes in the
ending.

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
