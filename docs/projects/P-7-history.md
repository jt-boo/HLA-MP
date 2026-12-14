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
