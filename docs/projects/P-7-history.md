# P-7: the dated record

history: see docs/systems/bots.md

The dated record of P-7 ([its plan](P-7.md)) that no longer holds as it
stands. HM-270 moved it out of the plan so a ticket reads less; what holds
now is in the plan and in [Bots and chapter runs](../systems/bots.md),
"The whole-world compare".

## HM-260: what reading every entity cost

### Cost (v5, quiet game, no VR)

| Map | Entities (load) | A player could see* | One pass reading all | Walk only |
| --- | --- | --- | --- | --- |
| `a1_intro_world` | 1,972 | 605 | 10.5 ms (200 passes in 2.1 s) | 0.8 ms (500 in 0.4 s) |
| `a1_intro_world_2` | 1,803 | 670 | (v1: 20 passes in 0.2 s) | |
| `a2_quarantine_entrance` | 983 | 312 | 4.5 ms (200 in 0.9 s) | 0.4 ms |
| `a2_hideout` | 1,393 | 441 | (v1: 20 in 0.1 s) | |
| `a4_c17_zoo` (v6) | 3,495 | | | |

\* Not `logic_*`, `info_*`, `point_*`, `trigger_*`, `env_*`, `light_*`,
`snd_*`, `path_*`, `scripted_*` and the like. Times are from the console
log (the command's answer arrives when its passes are done; this Lua has
no clock), so about 0.1 s each.

- **A sample** is one line per entity of about 120 bytes (`i c n o a s y
  r al p at`): 234 KB for all of `a1_intro_world`, 116 KB for
  `a2_quarantine_entrance`.
- **Frames a second** (the game's frame count over 10 s of game time):
  `a1_intro_world` 20.8 and 23.2 with nothing, 17.7 reading everything 5
  or 10 times a second without printing, 17.6 to 21 printing it;
  `a2_quarantine_entrance` 31.8 and 32.1 with nothing, 32.0 and 31.9
  reading, 29.7 printing 5 a second and 27.3 printing 10 a second.
- **The console link carried it all**: 49,383 of 49,450 lines (5 a
  second, 5 s) and 90,603 of 90,758 (10 a second), about 2.3 MB/s, each
  within the 5 s it was sent in (the few missing are entities removed
  meanwhile or lost; not told apart).
- **Most lines never change**: between two samples only about 60 of
  `a1_intro_world`'s 1,972 lines changed (5 and 10 a second alike), 25 of
  `a2_quarantine_entrance`'s 984. Sending only changed lines is about
  7 KB a sample: 38 KB/s at 5 a second, 75 KB/s at 10.

## HM-260: the first draft of what is meant to differ

### Noise (the three pair runs)

At each dump, entities matched by class, name (with the client's story
cue copies' `_hlampcue` suffix removed) and nearest place within 16
units, then walk order:

| Run, dump | Host | Client | Only in one game | Matched but different |
| --- | --- | --- | --- | --- |
| train, start | 997 | 967 | 42 | 21 |
| train, mid-ride | 997 | 967 | 42 | 24 |
| train, after | 997 | 967 | 42 | 22 |
| cardboard, way in | 1,405 | 1,390 | 63 | 112 |
| cardboard, after the gate | 1,401 | 1,381 | 56 | 167 |
| intro, opening | 1,990 | 1,842 | 222 | 82 |
| intro, striders | 1,981 | 1,843 | 222 | 92 |

What they were, as a first draft of the rules for what is meant to
differ:

- **Stripped in the client's game by design** (rule 4): `point_template`,
  `logic_case`, `logic_timer`, `logic_autosave`, `scripted_sequence` and
  scene entities: 32 (train), 35 (cardboard), 176 to 181 (intro).
- **Each player's own things**: the avatars' `hlamp_head_N`,
  `hlamp_left_N`, `hlamp_right_N`, `hlamp_tag_N` (numbered per game, so
  never matched by name), the player and viewmodel: 8 only-in-one and 5
  to 8 different per dump.
- **The client's own additions**: puppets `hlamp_pup_*` (12 to 36), the
  damage filter `hlamp_damage_by_player`, `TeleportBuffer`.
- **Hidden copies**: `npc_furniture`, `generic_actor` and enemies at
  alpha 0 in the client's game (12 in the hideout, 31 to 36 in the
  intro): to be compared through their puppet, not as themselves.
- **Each game's own loops**: `prop_dynamic` idles out of phase (rats,
  fans: 7 to 16 per dump, cycle only) and `xen_flora_animatedmover`
  floaters with their `trigger_xen_flora_intercept` (10 to 40, place and
  cycle).
- **Not explained yet**: `prop_physics` at alpha 127 in the host's game
  and 112 in the client's (3 train, 22 to 23 hideout, 7 intro); a few
  ragdolls and items settling differently (`window_ragdoll`,
  `zombie_ragdoll_at_gate` and their clips, a dry-erase marker).
- **What's left is the examples**: the skybox reference and train doors,
  the 29 then 80 cardboard pieces, the skybox flybys, the dropships and
  the strider's footstep effects.

## HM-265: the gate's first run

Run 2026-12-14 on the current code (after HM-264), quiet, release build,
`hlamp-bot runs` for `chapter1.route` (real time, seeds 101, 102) and
`chapter2.route` (4x speed, seeds 201, 202), compare on; then
`chapter2.route` plain with `--no-tracks` for the time.

| Run | Plain | `--net bad` A | `--net bad` B |
| --- | --- | --- | --- |
| `chapter1.route`: track differences (new, known HM-184) | 5,092, 255 | 4,987, 266 | 5,098, 257 |
| `chapter1.route`: time | 924 s | 904 s | 905 s |
| `chapter2.route`: track differences (all new) | 5,044 | 4,791 | 4,695 |
| `chapter2.route`: time | 280 s | 301 s | 309 s |

- **The examples:** all three are reported in every run. Chapter 1's
  helicopters, dropships and striders (191 to 204 `heli`, 57 to 60
  `dropship`, 13 `strider` lines, labelled known HM-184), the opening
  train at the end of `chapter1.route` (11 `traincar_movelinear`, 46
  `train_arrival_props` lines, new: RQ-28) and the barge and hall
  cardboard in `chapter2.route` (1,467 to 1,469 `sp_vort_eye_*` lines,
  new: RQ-29). No `known.txt` line went unseen.
- **The time:** `chapter2.route` plain took 280 s with the compare and
  291 s without it: no slower, within the run-to-run spread, well inside
  the quarter.
- **What is meant to differ isn't ruled yet:** `expected.txt` still has
  only its two first rules, so about 5,000 differences a run are reported
  as new, almost all HM-260's noise list (hidden copies standing in
  for their puppets, `prop_physics` alpha 127 against 112, Xen flora and
  idle loops out of phase, each game's own entities, glass shards and
  ragdolls each game makes). That part of m1 isn't met: **HM-270** sorts
  them into rules with reasons, and the gate runs again after it (below).
- **The settled compare:** one difference per `chapter1.route` run; in
  `chapter2.route`'s seed 201 run the client's game lost
  `relay_deactivate_console_upper` at step 12, the Combine console (stuck,
  a `logic_relay` can't be made again). m2 files it.

## The first plan (2026-12-14)

The goal, approach and milestones P-7 was first planned with, before the
user changed the goal during m1. m1 was built to this plan; m2 to m6 were
dropped.

### Its goal

Find, without anyone playing through the game, every place where Half-Life:
Alyx's gameplay doesn't work for a second player: each scripted event, each
enemy and each chapter, and turn what's found into ranked tickets.

The game has a lot of scripted content, and playing through it again and
again to see whether it is right is what this project replaces. So the first
and main deliverable is automatic: the bots' chapter runs see what a player
sees, in both games, over time, and report every difference on their own.
Research then explains the differences and covers what a compare can't see
(senses, per-player mechanics, checks the map makes against the host's
player only).

Fixes to the game's sync are not made here: each gap becomes a ticket in P-1
(the co-op game) or P-2 (the campaign-wide checks), or names an existing one.

**Done when:** the chapter runs compare every entity's visibility, motion and
animation over time in both games and catch the examples below; a research
page per area (enemies, chapters, scripted events) under `docs/research/`
says, item by item, what works for a second player, what doesn't and why,
with evidence; each chapter's section of `docs/research/campaign.md` has a
short "co-op notes" part; a ranked gap list exists, every gap has a ticket in
P-1 or P-2 (or an existing ticket named), and the checks only a person can
make are gathered in one ticket for the tester.

#### The examples the compare must catch

Found by playing, on the current code:

1. **Chapter 1's gunships, helicopters and striders** (`a1_intro_world`,
   `a1_intro_world_2`) play broken in a client's game (HM-184, in P-2 m1).
2. **The opening train** of `a2_quarantine_entrance`, where the player starts
   on a moving train, isn't the same in a client's game.
3. **The floating paper**: "levitating cardboard or paper" in a puzzle area
   of a level with a talking vortigaunt (probably chapter 2, by the
   vortigaunt's hideout in `a2_hideout`; HM-191 tracks its sustenance
   actors) doesn't happen in a client's game.

### Its approach

1. **A whole-world compare over time (m1).** Each game records a track of
   every entity a player could see during a step, not just the shared ones,
   and the bot compares the two games' tracks:
   - **exists and visible** (valid, not nodraw, render alpha, effects);
   - **where**: origin and angles, plus a bone or attachment point for
     animated models whose origin doesn't move (flybys);
   - **how it moves**: the track itself, compared at matching times (the
     client's game 100 ms behind for things the host sends, HM-76), so a
     path that ends right but plays wrong is caught;
   - **animation**: sequence and cycle (where the game reports them) and
     playback rate;
   - **parent and attachment**.

   Entities are matched across games by their map id (the id scheme in
   `docs/research/chapter.md`), and entities made at run time by class,
   name and parent. What is meant to differ (each player's own hands and
   tools, the client's stripped makers and templates, per-player effects)
   is listed in one place with the reason, as rules, never as silence; a
   difference with an open ticket goes in `known.txt` as today. The new
   compare goes in its own module of `crates/bot`, not into `pair.rs`.
2. **Prove it on the examples (m1)**: on today's code it must report
   chapter 1's flybys, the opening train and the floating paper. A compare
   that passes them doesn't count.
3. **Run every route with it (m2)** and file each difference.
4. **Research what a compare can't see or explain (m3 to m5)**, one page
   per area, starting from what m2 found: scripted events, enemies,
   chapters. Evidence from map data, the addon and app code, and short
   quiet game runs; anything that needs a real VR player or a person's
   judgement goes into a list of checks for the tester, never guessed.
5. **Rank the gaps and ticket them (m6).**

### Its milestones

- **m1: The whole-world compare.** Done when: chapter runs record every
  visible entity's track in both games during each step and compare
  existence, visibility, motion, animation and parent over time; on the
  current code they report chapter 1's gunships, helicopters and striders,
  `a2_quarantine_entrance`'s opening train and the floating paper; a chapter
  run with it takes no more than a quarter longer than without; what is
  meant to differ is listed with reasons; `python tools/run_tests.py`
  passes.
- **m2: Every route run with it, every difference filed.** Done when: every
  chapter route P-2 has (chapters 1 to 3 and the short routes) has been run
  plain and with `--net bad` with the new compare, and every difference has
  a ticket in P-1 or P-2 (or an existing ticket named) and a `known.txt`
  line.
- **m3: Scripted events.** Done when: `docs/research/coop-scripted.md`
  lists each kind of scripted thing in every map (trains and platforms,
  choreo scenes, scripted sequences, furniture and actors, animated flybys,
  map-driven physics, event particles and sounds, timed relays), how the mod
  shares each today, checked against what a client sees, with the three
  examples first.
- **m4: Enemies.** Done when: `docs/research/coop-enemies.md` covers each
  enemy kind in the campaign: how it senses players, how it attacks
  (grabs, pulls, instant kills), its scripted behaviour, whether it can
  notice, chase and hurt a client today, how a client sees it, and what is
  built and missing, with evidence.
- **m5: Chapters.** Done when: `docs/research/coop-chapters.md` covers the
  11 chapters map by map (per-player mechanics, checks the map makes only
  against the host's player, scripted deaths and fail states, shared
  objects two players can fight over, level starts and changes with both
  players), and each chapter's section of `campaign.md` has "co-op notes".
- **m6: The gap list.** Done when: a ranked gap list exists, every gap has a
  ticket in P-1 or P-2 (or an existing ticket named), and the tester's
  checks are gathered in one ticket.

## What the compare reads

Found by HM-260 (2026-12-14): the map data (`tools/entlump.py`, the maps'
skybox maps included), four quiet one-game probe runs (`entdump`, scripts
`docs/research/seen-runs/v1.txt`, `v5.txt`, `v6.txt`) and three quiet pair
runs on today's code (`hlamp-bot chapter --quiet` with
`HLAMP_PAIR_CONSOLE`, routes `docs/research/seen-runs/seen-*.route`). The
probe is `addon/hlamp/scripts/vscripts/hlamp_seen.lua` (`hlv_*`
commands, [The addon](../../addon/README.md)); it only reads. Every run
was quiet (no window, no sound); raw captures stayed out of the repo.
All three pair runs **passed** today's chapter compare, and each showed
its example plainly in the whole-world dumps.

### Where the examples are

1. **Chapter 1's flybys and striders.** There are no gunships in either
   map: the flying things are Combine helicopters and dropships.
   - `a1_intro_world`: the helicopter buzz `205_6575_heli`
     (`npc_furniture`, `combine_helicopter.vmdl`, played by
     `scripted_sequence 205_6575_ss_hel`, started by `relay_helicopter_buzz`
     4 s after the opening's `relay_teleported_to_refuge`, about 43 s
     in); the skybox's `heli_01` to `heli_03` (`prop_dynamic_override`,
     looping `heli_intro_skybox_*` sequences from load) and `dropship_02`,
     `dropship_03` and their hidden `_sound` twins (`prop_dynamic`, set off
     by the skybox's `relay_start_skybox_dropships` 15 and 26 s after the
     opening relay), all in `a1_intro_world_skybox`; the dropships
     `basement_street_dropship` (`npc_furniture`) and `courtyard_dropship`
     (`generic_actor`, a template, `gardeners_dropship_trigger`); the
     striders `strider` (`npc_furniture` from `strider_template`, walking
     in on `ss_strider_enters_street_to_welding_spot` after
     `strider_start_trigger`), `205_6573_678_` and
     `205_6573_687_strider_top_of_building` (templates, the background and
     midground relays) and the strider's `cable`. Route: `chapter1.route`
     "the opening" and "the refuge: the radio and the monitor's dial" (the
     buzz plays across both), "the balcony door, opened by the host, and
     the strider" (`strider_start_trigger`), "the roof door ... and the
     gardeners' dropship".
   - `a1_intro_world_2`: the skybox flybys `3969_` to `3974_heli_flyby`
     and `3975_`, `3978_dropship_flyby` (`prop_dynamic_override` in
     `a1_intro_world_2_skybox`, `SetAnimation` then `TurnOff` on
     `OnAnimationDone`), set off by `trigger_heli_flyby1` through
     `@relay_skybox_heli_flyby_start`, and a random loop from
     `trigger_heli_flyby2` (`logic_case`, `logic_timer`); the strider
     `strider_evac` (`generic_actor`, a template, `trigger_strider_evac`).
     Route: `chapter1.route` "past the gate, the helicopter and the
     overwatch voice" (`trigger_heli_flyby1`) and "the strider".
     `trigger_heli_flyby2` (-2092 -483 -64) is on no step today.
2. **The opening train** (`a2_quarantine_entrance`). The player never
   rides anything: the player stands in a still boxcar at the
   `info_player_start` (3246 2417 453) while the world outside moves. A
   `logic_auto` moves `@traincar_movelinear` (`func_movelinear`, speed
   400) with `SetPosition(1)` after 1 s and parents `@skybox_reference`
   (the 3D skybox's place) and 23 `train_arrival_props`
   (`prop_dynamic_override`) to it; `traincar_move_relay` starts
   explosions, shakes and sounds on timers. The player's
   `trigger_arrival` starts `traincar_tunnel_relay` (`Close`: the world
   slides back) after 5 s and the scene `vcd_arrival` after 5.5 s, whose
   `OnTrigger2` runs `relay_train_arrival`: `@skybox_reference`
   `ClearParent` and teleported back, the car's doors opened
   (`traincar_door_open_relay`), the player teleported to the real car
   (-865 2453 450) by `traincar_teleport`. It plays at map start, so in
   `chapter1.route`'s last step (the level change) and at the start of
   `chapter2.route`, whose first step moves the players away at once.
   Route: `arrival.route` and `arrival-direct.route` ("the train
   arrives", 45 s), which pass today.
3. **The floating paper** (`a2_hideout`): the cardboard view puzzles.
   Cut cardboard pieces (`prop_welded_physics_to_target`,
   `models/architecture/train_tunnels/cardboard_messages/...`) fly to
   their targets (`prop_welded_physics_target`) when welded and form the
   Vortigaunt eye when seen from the right place: 29 `sp_vort_eye_barge*`
   by the barge (welded by `trigger_look trigger_start_barge_viewpuzzle`,
   with `particle_eye_barge_effects`; `trigger_reset_barge_viewpuzzle`
   drops them while a hand is inside) and 51 `sp_vort_eye_hall*` in the
   hall behind the coup gate (welded in four waves by
   `relay_release_cardboard`, from `coup_gate`'s `_OnOpen` and
   `trigger_coop_door`). Nearby, `timer_cardboard_explosion` shakes the
   cardboard cage with an `env_physexplosion`. Route: `chapter2.route`
   "the way in and its checkpoint" (1108 577 -64 is inside the barge's
   look trigger) and "the coup gate".

What the pair runs saw, all on today's code (host, then client):

- **Train** (`seen-train.route`): after the ride the host's
  `@skybox_reference` is unparented at 0,0,0; the client's is still at
  4096,0,0, parented to its `@traincar_movelinear_hlampcue`. Both
  boxcars' doors play `open_idle` in the host's game and `close_idle` in
  the client's (`traincar_door_prop`, `19621_219_traincar_door_prop`).
  `relay_train_arrival` is host-only logic and nothing carries its
  results.
- **Cardboard** (`seen-cardboard.route`): after "the way in" all 29 barge
  pieces had flown 150 to 420 units in the host's game and lay where the
  map put them in the client's
  (`sp_vort_eye_barge9 place 364: 750.7,524.1,-69.3 vs 1103.3,593.5,-126.8`);
  after the coup gate the same held for 51 more hall pieces.
- **Flybys** (`seen-intro.route`): the host's `205_6575_heli` flew 9,000
  units (its first attachment) while the client's copy was hidden
  (alpha 0) and its puppet `hlamp_pup_1058` sat on `pre_idle`, then was
  gone; the skybox helicopters loop on each game's own clock (the
  client's `heli_01` ran a cycle 0.23 behind the host's, 21 s of game time,
  because its map loaded later) and its dropships set off 21 s later; the
  host's `strider` walked (its attachment moved about 800 units) while the
  client's was hidden and frozen with no strider puppet among the
  client's 36.

### What a script can read, per class

`hle_methods` on `npc_furniture`, `prop_dynamic`, `func_movelinear`,
`func_tracktrain`, `func_door`, `func_door_rotating` and
`prop_welded_physics_to_target` (v1, v6): the getters are the same base
set everywhere. **There is no `GetEffects`, `IsNoDraw`,
`GetPlaybackRate`, bone getter or particle state.** What exists and what
it proved:

| Class | Where it is | Animation | Visible |
| --- | --- | --- | --- |
| `npc_furniture`, `generic_actor` without an animgraph (`205_6575_heli`, `cable`, bikes, pigeons) | Origin stays put; **attachment 1** (`GetAttachmentOrigin(1)`) moves with the animation | `GetSequence`, `GetCycle` honest | `GetRenderAlpha` |
| `npc_furniture` with an animgraph (striders, citizens, scanners) | Origin moves only when the sequence moves it (the strider's did, a walking citizen's didn't); attachment 1 follows the body | `GetSequence` stuck on the idle, cycle 0 (HM-120) | alpha |
| `prop_dynamic(_override)` (skybox flybys, rats, doors) | Origin 0,0,0 for skybox flybys; **attachment 1** carries the flight | Honest (these models have no animgraph) | alpha; **`TurnOff` (nodraw) can't be read**: a finished flyby still reads alpha 255 |
| `func_movelinear`, `func_door`, `func_door_rotating`, `func_tracktrain` | Origin and angles honest | none | alpha |
| `prop_physics`, `prop_welded_physics_to_target`, `xen_flora_animatedmover` | Origin and angles honest | the floaters' cycle honest | alpha |
| `skybox_reference`, `info_particle_system` | Origin; `GetMoveParent` | none | particles: existence only, nothing says whether one plays |

`GetCenter` and `GetBoundingMins`/`Maxs` don't help: an NPC's are its
fixed hull (-11..11, 0..72) wherever its body is. `GetMoveParent` is
honest (it found the skybox's parent). What proved it (v1, quoted with
the time, class, origin, attachment, sequence and cycle):

```
HLVT t=53.51 i=851 c=npc_furniture n=205_6575_heli o=141.5,1246.9,823.0 at=14.8,394.7,9.7 s=combine_helicopter_vista_straight y=0.02
HLVT t=61.69 i=851 c=npc_furniture n=205_6575_heli o=141.5,1246.9,823.0 at=-3708.9,6424.7,-188.6 s=combine_helicopter_vista_straight y=0.50
HLVT t=72.54 ... n=205_6573_687_strider_top_of_building o=1850.2,5239.2,375.9 at=-366.8,311.5,-773.5 s=strider_anim_choreo_construction_payload_enter_preidle y=0.00
HLVT t=84.54 ... n=205_6573_687_strider_top_of_building o=2024.2,5135.2,375.9 at=-160.3,117.0,-263.4 s=strider_anim_choreo_construction_payload_enter_preidle y=0.00
HLVREAD t=6.47 ... n=citizen_talking_walker_01 o=1340.0,1744.0,-647.8 at=-19.3,14.4,13.0 s=idle_subtle y=0.00
HLVREAD t=110.56 ... n=citizen_talking_walker_01 o=1340.0,1744.0,-647.8 at=-30.1,781.1,4.0 s=idle_subtle y=0.00
HLVT t=10.33 i=1041 c=prop_dynamic n=3969_heli_flyby o=-636.3,160.9,98.0 at=139.2,-13.3,46.1 s=heli_intro_skybox_flyby1 y=0.13 al=255
HLVT t=28.73 i=1041 c=prop_dynamic n=3969_heli_flyby o=-636.3,160.9,98.0 at=1090.9,-268.9,-11.7 s=heli_intro_skybox_flyby1 y=1.00 al=255
HLVT t=9.74 i=1349 c=func_movelinear n=@traincar_movelinear o=2107.8,4785.9,800.0
HLVT t=9.74 i=1218 c=skybox_reference n=@skybox_reference o=3547.8,1297.9,0.0 p=1349
HLVT t=11.17 i=72 c=func_door n=589_vertical_door o=7384.0,2716.0,-131.7
```

So "where" is origin and angles plus attachment 1's offset (when the
model has attachments: 93 of 605 visible entities in `a1_intro_world`;
models without one read 0,0,0 and only origin moves); "what plays" is
sequence and cycle where the model has no animgraph, and for animgraph
NPCs only what the host sent (the puppets' script) and the attachment;
"visible" is alpha and existence. Nodraw and particles stay unseen: a
`TurnOff` or `Stop` has to be followed from the map's outputs (story
cues) or not at all.

### Recommendation for the recorder

- **Format**: one line per entity, `i c n o a s y al p at` (index, class,
  name, origin, angles, sequence, cycle, alpha, parent's index,
  attachment 1's offset), about 120 bytes; the parent sent as the
  parent's key, not its index. Playback rate, nodraw and particle state
  can't be read and are left out.
- **What**: entities of the kinds a player could see (about a third of a
  map), plus `skybox_reference` and anything with a parent.
- **Rate**: 5 a second, sending only lines that changed since the last
  sample and a full sample when a step starts. 10 a second costs twice
  as much for nothing a 10 s flyby or ride needs. Spread a pass over
  frames (a full pass is 4.5 to 10.5 ms in one frame).
- **Time**: each game's own times differ by how much later the client's
  map loaded (21 s in the intro run), so tracks are lined up by wall time
  (the bot's clock when each line arrives), not by the games' `Time()`.
- **Key**: map entities by the id scheme in
  `docs/research/chapter.md` (class, name, nearest place within 16 units
  at load, then walk order), with `_hlampcue` removed from names; run-time
  entities by class, name and parent's key; the client's hidden copies
  matched to their puppet (`hlamp_pup_*`); avatars, puppets and
  probe entities never compared as world.

Built by HM-261 as the addon's `hlamp_wtrack` (`TRK*` lines, format and
measured cost in [The addon](../../addon/README.md), "The whole-world
track recorder"). The addon can't compute the cross-game key itself, so
it sends what the key is made from (class, name without `_hlampcue`, k-th
seen, place and parent's key at first sight); the client's playback time
is the app's, so the bot takes `DELAY_MS` off on the client's side.

The bot's half is HM-262's `crates/bot/src/tracks.rs`, with the rules for
what is meant to differ in `crates/bot/routes/expected.txt` (two to start:
the client's puppets and each game's own player; the rest of the noise
list above is left to show until a run proves it harmless; HM-270
sorted it, [P-7.md](P-7.md), "What is meant to differ (HM-270)"). How it lines
up times, matches entities and which tolerances it uses: [Bots and chapter
runs](../systems/bots.md), "The whole-world compare".

HM-263 puts both into every chapter run: each step records from its start
through its settling (again in the new map after a level change or a
load), the bot compares the recordings map by map, and each difference no
rule covers is one of the step's differences, labelled through
`known.txt` and kept in `runs`' results file (`tracks`). `--no-tracks`
turns it off. What it costs: [Bots and chapter runs](../systems/bots.md),
"In the chapter runs".
