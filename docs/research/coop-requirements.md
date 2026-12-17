# What co-op needs to replicate

This page is the requirements list of project P-7
([P-7.md](../projects/P-7.md)): every entity class, system, enemy and
one-off scripted event in Half-Life: Alyx's campaign, in the order a player
meets them, with what co-op has to do about each. It says what needs
replicating, not what the mod gets wrong today; only the *Built* line of
each entry looks at today's mod.

The page grows in three batches, matching P-2's milestones: chapters 1 to 3,
4 to 6, and 7 to 11. Each thing is researched fully where it first appears;
a later batch adds only what is new or used in a new way, to the earlier
entry, never rewriting it. Per-map detail (each chapter's starts, level
changes and routes) stays in [campaign.md](campaign.md), and the findings of
[enemies.md](enemies.md) and [puzzles-and-physics.md](puzzles-and-physics.md)
are cited here, not repeated.

## The whole campaign in short (HM-316)

All three batches are written and marked: every entry, variant and
one-off event from `a1_intro_world` to `a5_ending` has its *Need* and its
*Built* line, and the inventory's check finds nothing missing for
chapters 1 to 3, 4 to 6 or 7 to 11. Entries count once for each value
their *Need* names, so those numbers overlap.

| | Chapters 1 to 3 | Chapters 4 to 6 | Chapters 7 to 11 | Whole campaign |
|---|---|---|---|---|
| Entries | 120 | 52 | 52 | 224 |
| One-off events | 93 | 121 | 146 | 360 |
| Shared (host decides / a player causes it) | 86 (62 / 30) | 44 (23 / 28) | 44 (28 / 34) | 174 (113 / 92) |
| Each game alone | 17 | 5 | 4 | 26 |
| Per player (at least a part) | 48 | 20 | 11 | 79 |
| Needs a decision | 13 | 1 | 3 | 17 |
| Entries built / partly / not built | 62 / 40 / 18 | 25 / 19 / 8 | 21 / 23 / 8 | 108 / 82 / 34 |
| Events built / partly / not built | 54 / 34 / 5 | 31 / 86 / 4 | 34 / 99 / 13 | 119 / 219 / 22 |
| New design questions | 51 | 14 | 28 | 93 |
| Checks only a person can make | 54 | 57 | 31 | 142 |

Chapters 1 to 3 also have 8 notes on characters and animals, all partly
built, and chapters 7 to 11's 19 debris lines are counted with their one
entry. Each later batch names the earlier questions it raises again by
number instead of repeating them (chapters 4 to 6: 26 of chapters 1 to
3's; chapters 7 to 11: 32 of chapters 1 to 3's and 9 of chapters 4 to
6's). None of them is answered yet.

Where each batch's lists are:

- Chapters 1 to 3: [Design questions for chapters 1 to 3](#design-questions-for-chapters-1-to-3)
  and [Checks only a person can make](#checks-only-a-person-can-make).
- Chapters 4 to 6: [Design questions for chapters 4 to 6](#design-questions-for-chapters-4-to-6)
  and [Checks only a person can make (chapters 4 to 6)](#checks-only-a-person-can-make-chapters-4-to-6).
- Chapters 7 to 11: [Design questions for chapters 7 to 11](#design-questions-for-chapters-7-to-11)
  and [Checks only a person can make (chapters 7 to 11)](#checks-only-a-person-can-make-chapters-7-to-11).

The most common gap across the campaign is the same in every batch: map
logic and inputs aimed at "the player" reach only the host's player, and
classes nothing shares yet (hand poses, particles, shakes, brushes,
teleports) change in one game only.

## How to check it is complete

"Every class" is a finite list that a tool checks. `tools/inventory.py`
([Map tools](../systems/map-tools.md)) reads every campaign map, templates
included, and lists every entity class with its count per map, the map and
chapter it first appears in, and its kind. Its `--check` mode names every
class first seen in a chapter range that this page has no entry for:

```
python tools/inventory.py "<game>/game/hlvr/maps" --check docs/research/coop-requirements.md --chapters 1-3
python tools/inventory.py "<game>/game/hlvr/maps" --classes --chapters 1-3 --new
python tools/inventory.py "<game>/game/hlvr/maps" --chapters 1-3
```

The first prints `MISSING <class> <kind> first=<map>` for each class with no
entry and exits 1 if there is any; the second lists the batch's new classes
with their kind and counts; the third prints each map's classes and its
one-off scripted entities (`SCRIPTED` lines: named trains, movers, scenes,
scripted sequences, actors, timers, timed relays and animated props), the
list the per-map research works through. `<game>` is the Half-Life: Alyx
install folder; with no folder the tool uses Steam's usual one.

**What counts as an entry:** a heading that starts with the class in
backticks (several classes may share one heading, for example
`` #### `prop_physics`, `prop_physics_override` ``), or a list item that
starts with it. So a one-line list item already counts, and a ticket that
grows one into a full entry keeps the check passing. A class
moved to the "Nothing to replicate" list counts too. The check passes once
every class in the batch has one, and every ticket that edits this page
keeps it passing.

**Old classes used in a new way (variants, HM-285).** From chapter 4 on,
much of what is new is an old class with a new model or kind: the Combine
captain is `npc_combine_s` with the captain's model. The inventory lists,
for a few classes, the keys that make one a different thing in play (the
list and why each key is on it are in [Map tools](../systems/map-tools.md),
"The inventory"), and `--variants` prints each value with where it first
appears:

```
python tools/inventory.py "<game>/game/hlvr/maps" --variants --chapters 4-6 --new
```

With `--new` it keeps the variants first seen in the range of classes
first seen before it (a class new in the range has its own entry). The
check needs an entry for each of those too: a heading or list item that
starts with the class and the variant, each in backticks, the variant as
`key=value` (the model as its file's base name, every value in lower case,
as `--variants` prints it), for example
`` #### `npc_combine_s` `model=combine_captain` `` or
`` - `npc_zombie` `revivable=true` `waitforrevival=true`: ... `` (one line
may name several). A line for the class alone doesn't cover its variants.
A variant that is the same thing in play as the class's earlier entry gets
a list item in "Nothing to replicate" saying why. The check prints
`MISSING <class> <key>=<value> ...` for each one with none.

## The entry shape

One entry per class or system, grouped by kind, each with the same labelled
lines:

- **First in:** the map (and chapter) it first appears in, and where else it
  is used in a new way.
- **State:** what a player can see or that changes play: place, animation,
  open or shut, health, who holds it.
- **Changed by:** what changes that state: a player's hands, AI, map logic
  and outputs, physics, time.
- **Alone:** whether two games given the same start and inputs stay the
  same on their own, with the evidence (a chapter run's whole-world compare,
  map data, the game's files).
- **Need:** one of the values below.
- **Built:** built, partly built or not built in today's mod, citing the
  code or tickets (filled in by the batch's marking ticket).

Design questions are marked **Question:** where they first come up and
gathered at the end of each batch's section, with the checks only a person
(a VR player) can do.

### What each Need means

- **Shared, host decides:** one state for everyone. By the rules in
  [Shared world](../systems/shared-world.md) ("Changes: who may cause
  what"), the host's game runs it and its state goes to everyone; a
  client's game puts its own copy back to the host's state (local drift).
- **Shared, a player causes it:** one state for everyone, but a client's
  own player can change it (a press, a grab, a shot, a throw). The client's
  change goes to the host as a request, the host checks it (the entity, the
  action fitting its class, the player in reach) and does it, and the
  result goes to everyone.
- **Each game alone:** each game runs it for itself and nothing is sent,
  because it never changes play or every game gets the same result on its
  own (fog, a soundscape, a light, a load-time relay).
- **Per player:** belongs to one player by nature: their own hands, body,
  resin, view, the screen fade or vignette in their own headset.
- **Needs a decision:** none of these fits on its own, and the user decides
  (two players and Jeff, a wheel both grab, which player an enemy hunts).

## Chapters 1 to 3

Chapters 1 (Entanglement), 2 (The Quarantine Zone) and 3 (Is or Will Be):
`a1_intro_world` to `a2_train_yard`, eight maps. The inventory finds 201
classes first seen here. Each kind below has a full entry for each of its
classes (classes that behave alike share one), written by the ticket named
in the kind's heading.

**In short (HM-282).** 120 entries (classes that behave alike share one,
and the player's own systems have one each), 8 notes on characters and
animals, and 93 one-off events in the eight maps.

- **Needs.** An entry counts once for each value its *Need* names, so the
  numbers overlap: 86 entries need something shared (62 host decides, 30
  a player causes it), 17 name each game alone, 48 per player for at
  least a part, and 13 need a decision.
- **Built today.** Entries: 62 built, 41 partly built, 17 not built. The 8
  character notes: all partly built. Events: 56 built, 32 partly built, 5
  not built.
- **What is most often missing:** classes nothing shares yet (hand poses,
  `func_brush`, `point_teleport`, particles, shakes, screens), things only
  the host's player can do (game events, hands up, Russell's headset),
  and what one player sees of another (a weapon, its flash, a light).
- **Gathered at the end:** 51 design questions for the user to decide and
  54 checks only a person in VR can make.

### Enemies and NPCs (HM-276, HM-277: enemies)

Enemies, the AI around them (relationships, makers, targets, nodes and nav
markup) and the armor and items enemies carry. HM-276 and HM-277 research
how each senses, targets, moves, attacks, takes damage and dies, and how the
maps script it.

HM-276 covers headcrabs, zombies, barnacles and the AI helpers; HM-277
covers manhacks, Combine soldiers (grunts) and their grenades, and the
navigation markup and nodes every enemy walks on. With those, every enemy
class first seen in chapters 1 to 3 has its full entry.

**Enemy-like things that aren't enemies.** Chapter 1's gunships,
helicopters, striders and dropship are scripted flybys and scene actors
(`npc_furniture`, `generic_actor`, `prop_dynamic`, under "Map logic and
scripted machinery"): nothing in the batch makes them attack a player. The
batch's hazards that hurt a player (the street, the train yard's trains
and its mission fail) are `trigger_hurt` ("Triggers and player checks"). The inventory sorts none of them here.

#### Where the game keeps enemy numbers (HM-276)

This answers [P-7.md](../projects/P-7.md)'s open question. An enemy's
numbers live in four places, and the entries below name which one each
number came from:

- **Skill files** (`game/hlvr/cfg/`, plain text in the install folder, not
  in `pak01`): `skill_manifest.cfg` runs `skill.cfg` (Half-Life 2's old
  values), then `skill_episodic.cfg`, then `skill_hlvr.cfg`, the values
  Half-Life: Alyx plays with (health, damage, the zombie's head
  multiplier, flinch limits). The difficulty files change some of them:
  `skill_hlvr0.cfg` (Story), `skill_hlvr1.cfg` (Easy), `skill_hlvr3.cfg`
  (Hard); `skill_hlvr2.cfg` (Normal) is empty ("Base Difficulty level,
  should not have any changes"). Cited below as "skill_hlvr.cfg" with the
  difficulty values beside it.
- **Cvar defaults in the game's code** (`server.dll`): values no file sets
  (the barnacle's pull and lift damage, the headcrab's deliberate misses,
  the poison's amount). They were read in a quiet no-VR game on
  2026-12-14 at difficulty 2 (Normal): `cvarlist` with a filter lists
  every cvar but rounds fractions to whole numbers (it showed
  `sk_zombie_dmg_head` as 1, the file says 1.75), so the exact values were
  read one by one (probes `s89`, `s90` in
  `docs/research/enemies-runs/`). Cited as "cvar".
- **The maps' key values** (map data, `tools/entlump.py`): which enemy
  stands where, asleep or awake, its squad, look (`zombie_style`), held
  object, damage filter, `sprint_proclivity`, a barnacle's `restdist`; and
  the AI helpers that steer it (relationships, enemy finders, scripted
  schedules). The NPC entries set **no health, damage or sense range**:
  every `wakeradius` is 0, `sleepstate` 0, `ignoreunseenenemies` false,
  and none has a field of view or look distance key.
- **The game's `pak01` files:** `scripts/actbusy.txt` (the zombie's four
  act-busy entries and their times), the models and animgraphs
  (`tools/modelseqs.py`, as HM-94 read them), and no other NPC data or
  script: no `npc_*.txt`, no VScript for these enemies.

**What no file gives: the senses.** How far an enemy sees, its field of
view and how well it hears are code in `server.dll` (`CAI_Senses`,
`m_flFieldOfView`, `m_flDistTooFar` are only names there; the console has
no command that prints them, and VScript has no getter, [enemies.md](enemies.md),
"What the host can read from VScript"). The names in `server.dll` do say
*which* senses exist: hearing combat, the player, bullet impacts,
glass breaking, physics objects and danger (`COND_HEAR_*`), smell
(`COND_SMELL`), and sight (`b_can_see_enemy` on the zombie's graph). The
only sense ranges the maps set are on `npc_enemyfinder`s (below).
**How to measure them** in a short quiet run: a player without VR is
ignored by enemies (enemies.md, s6), so use an awake stand-in the enemy
already hates (a Combine soldier for a zombie, as s2 and s18 showed),
made to like the zombie so it doesn't shoot; move it away step by step
along an open line (`a2_train_yard`'s yard) and read the zombie's
`b_can_see_enemy` at each step for sight distance, and at angles for the
field of view; for hearing, an `ai_sound` (the class is in `server.dll`)
fired with `EmitAISound` at growing distances behind a wall while
watching for the zombie to turn or walk (`NpcNavGoalActive`).

**Sources used below.** "Map data": the eight maps' lumps, templates
included, read on 2026-12-14 (with key names recovered from
`server.dll`'s strings). "server.dll": names of schedules, tasks,
conditions, animation events and sounds in the game's code: they say
what a kind can do, never how much. Spawn flags are read with Half-Life
2's flag names, since Half-Life: Alyx's entity definitions aren't in the
game files.

#### `npc_headcrab`

- **First in:** `a2_pistol` (3, all from templates: `room_headcrab`,
  the template maker's pipe headcrab, the one that leaps out of a hole);
  `a2_hideout` 1 (on the roof cables), `a2_headcrabs_tunnel` 11 (4 placed,
  7 from templates), `a2_drainage` 1. 16 in the batch (map data).
- **State:** place, facing, animation (idle, walk, run, the leap, on a
  face, burrowed, on a ceiling, flinch), health, alive or dead; on a
  player's face or not; its enemy.
- **Changed by:** its AI; map logic (templates, scripted sequences,
  scripted schedules, `Kill`, `BecomeTemporaryRagdoll`); damage (shots,
  thrown objects, a barnacle).
- **Senses:** sight and hearing as above; no range is in the data. It
  wakes on what it sees or hears; maps never use `wakeradius` (0) or a
  sleep state (0) for it.
- **Targets:** hostile to the player (and, by Half-Life 2's class table for
  `CLASS_HEADCRAB`, to citizens and Combine; not checked in this game). No
  map in the batch changes a classic headcrab's relationships. `headcrab_face_enemy` 1 (cvar): it turns to
  its enemy. A barnacle can take it (`SCHED_HEADCRAB_BARNACLED`).
- **Movement and behaviour** (server.dll's schedules, which this build
  has): idle, hop randomly, harass, back away, ambush, crawl, the leap,
  burrow in and out (`SCHED_HEADCRAB_BURROW_*`), wait on a ceiling and
  drop (`SCHED_HEADCRAB_CEILING_*`), crawl from a canister, drown in water,
  flip over, return to the nav mesh. Chapters 1 to 3 use none of
  burrowing, ceilings or canisters (`startburrowed` false in all 16,
  no `env_headcrabcanister`); their headcrabs come out of things by
  scripted sequence instead (pipes, oil drums, a pillar, roof cables, a
  vent).
- **Attacks:** the leap (`SCHED_HEADCRAB_RANGE_ATTACK1`): 10 damage on a
  hit (`sk_headcrab_melee_dmg`, skill_hlvr.cfg; Story 3, Hard 20). Its
  first leaps miss on purpose: `hl_headcrab_deliberate_miss_chance` 0.6,
  lowered by 0.2 each time (`_decrement`) (cvar; Hard sets 0.4 and 0.4).
  **The face hug** (`SCHED_HEADCRAB_FACE_HUG`,
  `ACT_HEADCRAB_FACE_HUG_PLAYER`): a headcrab can land on the player's face
  and stay there (`hl_headcrab_facehug_offset` 5 -3 -10 places it);
  `sk_headcrab_facehug_delay` 8 (Story 60), `_rate` 1 and
  `_damage_scalar` 0.5 (cvar) by their names set how often a face hug may
  come and what it does each tick; what exactly each does is a person-only
  check. No instant kill.
- **Health and damage taken:** 20 (`sk_headcrab_health`, skill_hlvr.cfg;
  Story 8, Hard 28). No head: every hit counts the same (HM-94: no `eyes`
  or `chest` attachment). `sk_headcrab_max_additional_ammo_shots` 4
  (skill_hlvr.cfg) belongs to the game's ammo balancing
  (`hlvr_player_ammobal_*`), which reads the player's ammo.
- **How the maps script it** (map data): 3 `npc_template_maker`s (one
  headcrab each, off until told; `OnSpawnNPC` starts its pipe's
  `scripted_sequence` and, in two, blows a bottle open), and templates
  forced by relays; 10 `scripted_sequence`s
  (`headcrab_classic_spawn_pipe_01`, `_spawn_oildrum_on_top`,
  `_spawn_pillar`, `_spawn_wall_pipes_02`, `_spawn_cable_roof_bundle`,
  `headcrab_armored_leap_out_of_space`,
  `headcrab_classic_choreo_double_pipe_dangler`); the scripted schedule
  `room_headcrab` (set enemy, combat state). 3 spawn as ragdolls
  (`spawnasragdoll` 1) and 5 wait for a script (spawn flag 128). Outputs:
  `OnKilled` makes Alyx speak (3) and counts kills.
- **How it dies:** a ragdoll (`headcrab_death_force_multiplier` 1,
  `headcrab_extra_death_force` 0, cvar); corpses fade (spawn flag 512 on
  all). It leaves no item in the batch. A barnacle can eat it.
- **Alone:** no. Its AI reacts to that game's player, and its leaps roll
  dice (the deliberate miss); a client's game doesn't run the templates or
  scripted schedules (leftovers rule 4). [enemies.md](enemies.md),
  "As built (HM-32)".
- **Need:** Shared, host decides (one AI, its place, health and death); a
  client's shot is a request (Shared, a player causes it); what it does to
  a player (a bite, a face hug) is Per player, decided by the host.
- **Question:** a headcrab leaps at whom, the nearest player, the one that
  hurt it, or the one it saw first? And when it lands on a client's
  player's face, who can pull it off or shoot it, only that player or the
  other too?
- **Built:** partly built. One AI in the host's game; its place, look,
  health and death reach every game and a client's shots are requests
  (HM-32, HM-53; `KINDS` in hlamp_npcs.lua); a client's thrown object
  takes what the host's game takes from every headcrab kind at
  that speed (HM-338, measured again in HM-372: 5, then 100 from 650, never 500); the host's addon sends it after
  the nearest player's avatar and its hit lands in that player's own game
  (`hlamp_whurt`). Missing: a face hug on a client's player (the host's
  headcrab only attacks the avatar), and the hit is a fixed 5, not the
  game's value (RQ-32).

#### `npc_headcrab_armored`

- **First in:** `a2_headcrabs_tunnel` (5: 1 placed, 4 from templates),
  the "armor intro" by the power unit (map data). Kind, model and
  animations: [enemies.md](enemies.md), "Armored, poison and fast
  headcrabs (HM-94)".
- **State, changed by:** as `npc_headcrab`.
- **Senses, targets:** as `npc_headcrab`. Three are in squad `panopticon`
  with two `npc_enemyfinder`s (awake from the start, 2048 units, all
  round), so one finder's sight of the player becomes the squad's.
  Two `ai_relationship`s, off until a relay turns them on, make every
  armored headcrab hate `9658_fake_player` and `_2` (`npc_bullseye`s) at
  rank 10000: the intro aims their leaps at a fixed spot.
- **Movement:** as the classic; the intro's `headcrab_armored_leap_to_chainlink_fence`
  (it clings to a fence, `headcrab_armored_chainlink_fence_idle`), and
  `headcrab_classic_jumpattack_facesucker_02` on the lock.
- **Attacks:** as the classic (one `sk_headcrab_melee_dmg`, no value of
  its own in any skill file).
- **Health and damage taken:** 20 (HM-94, measured). Its shell stops
  bullets; only the belly (hit group 3, under the shell's group 10) is
  hurt (HM-94).
- **How the maps script it:** `StartScripting`, `StopScripting` and
  `SetAnimGraphParameter` from a `logic_auto` and relays;
  `BecomeTemporaryRagdoll` (2); `OnDamaged` fires a relay. One spawns as a
  ragdoll.
- **How it dies:** as the classic.
- **Alone:** no (as the classic).
- **Need:** as the classic. A client's shot must be tested against the
  shell by the host with the real hit place, not applied as plain damage
  (HM-94's open point).
- **Question:** the fake-player leap targets stay the host's (they are
  bullseyes); is that enough when the client's player stands at the fence?
- **Built:** partly built: as the classic (HM-94, `KINDS`), but its shell
  isn't modelled, so a client's shot on the shell counts as plain damage
  (hlamp_npcs.lua's note; HM-94's open point). HM-335 found the game's
  bullets from the front take nothing while a script's damage goes
  through the shell from any side, so HM-337 left it open: a client's 8
  still counts, and which shots the shell stops is for m5's VR checks.

#### `npc_headcrab_black`

- **First in:** `a2_headcrabs_tunnel` (6, all from templates, the dark
  part: `template_darkness_poison_headcrabs_*`, `template_black_headcrabs`)
  (map data). The poison headcrab.
- **State, changed by:** as `npc_headcrab`, plus its panic
  (`b_panicking`, HM-94).
- **Senses, targets:** as `npc_headcrab`. Three are sent at the player by
  scripted schedules (set enemy `!player` and run, combat state, hard to
  interrupt).
- **Movement:** walk (24 units a second) and scurry (87), threat display,
  panic run (`ACT_BLACKHEADCRAB_RUN_PANIC`); no run parameter (HM-94).
- **Attacks:** the leap and bite. **Poison:** a bite takes the player's
  health down by `sk_headcrab_poison_accumulate_dmg_amt` 25 (cvar), which
  then comes back slowly (`sk_headcrab_poison_do_poison` 2); against an
  NPC it does `sk_headcrab_poison_npc_damage` 20 (skill_episodic.cfg).
  The game's own Half-Life 2 rule (a poison bite never kills) isn't in
  any file here: a person-only check.
- **Health and damage taken:** 50 (`sk_headcrab_poison_health`,
  skill_hlvr.cfg; Story 15, Hard 65). No head.
- **How the maps script it:** templates forced by triggers; `OnKilled`
  adds to a counter (3) that opens the way on.
- **How it dies:** a ragdoll, as the classic.
- **Alone:** no (as the classic).
- **Need:** as the classic; the poison and its return are Per player.
- **Question:** as the classic's; and does the bitten player alone get
  the slow return?
- **Built:** partly built: as the classic (HM-94, `KINDS`); a bite on a
  client's player takes the poison's 25 as poison (HM-326), which the
  client's own game gives back as single player does (25 back in about
  5 s, s169, s170); only the bitten player gets it back.

#### `npc_headcrab_fast`

- **First in:** `a2_headcrabs_tunnel` (2, from
  `template_fast_headcrab_rush`) (map data).
- **State, changed by:** as `npc_headcrab`.
- **Senses, targets:** as `npc_headcrab`. Its rush: two scripted
  schedules set `!player` as enemy and run at it, without forcing a state.
- **Movement:** the older headcrab model; in a no-VR game it doesn't walk
  even when told to (HM-94); its leap (`SCHED_FAST_HEADCRAB_RANGE_ATTACK1`)
  wasn't seen without a player to leap at.
- **Attacks:** the classic's leap value (no fast headcrab damage in any
  skill file).
- **Health and damage taken:** 20 in the game (HM-94, measured), though
  `sk_headcrab_fast_health` is 10 (skill.cfg, cvar): this kind uses the
  classic's health.
- **How the maps script it, how it dies:** the rush template; a ragdoll.
- **Alone:** no (as the classic).
- **Need:** as the classic.
- **Question:** as the classic's: its rush is aimed at `!player`, the
  host's player; should it pick either player?
- **Built:** partly built: as the classic (HM-94, `KINDS`): the host's AI, a
  client's shots as requests, its rush sent at the nearest player's avatar;
  the hit is a fixed 5 (RQ-32).

#### `npc_zombie`

- **First in:** `a2_pistol` (13: 6 placed, 7 from templates); `a2_hideout`
  1, `a2_headcrabs_tunnel` 15 (13 from templates), `a2_drainage` 6,
  `a2_train_yard` 7 (all from templates). 42 in the batch (map data).
- **The variants met** (map data): the look `zombie_style` `worker` (22),
  `hazmat` (4) and `SOLO_hazmat_male` (1), `zombine` (2, a Combine soldier
  zombie, `a2_train_yard`), and 13 with the class's default; 2 wear the
  armored headcrab (`armored_headcrab` 1: `a2_drainage`'s
  `zombie_third_area_zombie_c`, `a2_train_yard`'s
  `tunnel_interior_zombie_1`), which is only a look (HM-65); 2 carry an
  object (`held_object`: a bottle, a container, `a2_headcrabs_tunnel`);
  `bloater_position` is set on 17 (-1 on the rest), by its name where a
  Xen bloater grows on the body; `sprint_proclivity`
  is 1 (21), 0.5 (10), 0.25 (6) or 0 (5), how readily each sprints. None is
  `revivable` (revivers come in chapter 5).
- **State:** place, facing, animation (stand, stumble, sprint, swipe, swat,
  flinch, rage, act busy, door bash, knocked down and getting up), health,
  alive or dead, its headcrab on or off, its enemy, what it holds.
- **Changed by:** its AI; map logic; damage; physics (a heavy object
  knocks it down: it is a ragdoll for 3 to 5 s,
  `sk_zombie_club_ragdoll_time_min`/`_max`, skill_hlvr.cfg, then gets up,
  `b_ragdoll_recovery`).
- **Senses:** sight (`b_can_see_enemy`), hearing: it investigates gunfire
  (`SCHED_ZOMBIE_INVESTIGATE_BULLET_FIRE`), keeps interest in a noise for
  5 s (`hl_zombie_noise_interest_time`), and `hl_zombie_standby_time` is
  5 s (cvar; both read by their names). No range in the data; the one map
  ranges are enemy finders (`a2_drainage`'s `zombie_third_area`: 2048
  units, field of view 0.2, about 157 degrees; `a2_pistol`'s fence and
  `a2_headcrabs_tunnel`'s hallway squad: 256 units, the front half), which
  give their squad the enemy they see.
- **Targets:** the player, citizens and Combine (zombies and soldiers
  fight on sight, enemies.md s2, s18); not headcrabs or barnacles. Maps
  change it: in `a2_pistol` all zombies hate `bullseye_boards` (rank 4),
  so they pound the boarded windows, whose damage breaks the boards
  (`OnDamaged` → `Break`); in `a2_train_yard` zombies like the player or
  stay neutral (4 relationships) and hate the soldiers, until the player
  hurts one (`OnDamagedByPlayer` → `RevertRelationship`), and damage
  filters keep bullets off 4 of them while the soldiers fight them. How it
  switches between enemies isn't in the data (`ai_elude_time` 16 s, cvar,
  by its name how long a lost enemy is remembered).
- **Movement and behaviour** (server.dll): idle walk and wander
  (`SCHED_ZOMBIE_WANDER_*`), chase and charge, sprint after its enemy,
  ambush wait (`zombie_ambushdist` 16000, cvar), bash doors
  (`SCHED_ZOMBIE_BASH_DOOR`), swat or throw a physics object at the
  player (`SCHED_ZOMBIE_SWATITEM`, `_THROW_HELDOBJECT`; enemies.md,
  "Thrown objects (HM-56)"), rage, move away from close NPCs. Act busy:
  `scripts/actbusy.txt` has 4 entries (inspect the ground 5 to 10 s,
  inspect above 15 to 30 s, bang a fence and lean on a fence 40 to 45 s;
  the first stops for the player, the others when the enemy can be
  reached) (enemies.md, "Act-busy zombies (HM-60)"). It flinches
  (`flinch_chance` 1 on all; 2 to 3 flinches allowed,
  `hl_zombie_flinch_limit_min`/`_max`; a big flinch more likely the
  closer the shot, 0.9 at 128 units down to 0.2 at 512,
  skill_hlvr.cfg). It moans (`zombie_moanfreq` 1, cvar).
- **Attacks:** a one-arm swipe 20, a two-arm swipe 30
  (`sk_zombie_dmg_one_slash`, `_both_slash`, skill_hlvr.cfg; Story 5 and
  8, Hard 35 and 45); a swatted or thrown object (physics damage). Its
  reach isn't in the data (today's addon uses 72 units). No grab or
  instant kill.
- **Health and damage taken:** 45 (`sk_zombie_health`, skill_hlvr.cfg;
  Story 18, Hard 60); a head hit counts 1.75 times
  (`sk_zombie_dmg_head`), other NPCs' heads 1.0 (`sk_npc_head`,
  skill_hlvr.cfg). A head shot doesn't kill its headcrab
  (`sk_zombie_headshot_kills_crab` 0); a heavy blow may let the headcrab go
  (`zombie_headcrab_release_factor` 0.1, cvar; HM-32 saw a huge blow do
  it). `physdamagescale` 0 on 3 (thrown things can't hurt them).
  `sk_zombie_max_additional_ammo_shots` 18: ammo balancing.
- **How the maps script it** (map data): **asleep in a pose until
  something starts it:** 25 `scripted_sequence`s hold zombies: 18 in
  act-busy idles (on chairs and benches, slapping a machine, leaning on a
  wall, pounding its head, behind a sign, under a door, on the ground)
  until a relay, trigger or look begins them (enemies.md, "Scripted
  animations (HM-55)"), 3 that smash through brick doorways
  (`zombie_lunge_forward_01`), 3 standing unaware for the train yard's
  fights, and the glass smasher. **Spawned:** 32 come from templates forced by relays and triggers (the
  dark tunnel's waves, hallway squads, the train yard's fights);
  `a2_pistol`'s explosion platforms spawn 6 when their bullseyes die.
  **Sent at the player:** 6 dark-tunnel zombies by scripted schedules (set
  enemy `!player` and run or walk, combat state); the train yard's
  zombies at named soldiers. **Squads:** 6 squads (14 zombies), three with
  enemy finders. Also: `a2_hideout`'s glass smasher (HM-69) and its
  act-busy hint (HM-60), `a2_drainage`'s pump-room zombie walking a path,
  counters in boxes (`logic_npc_counter_aabb`, HM-274) and the teleports
  that move the player out of a bursting zombie's way
  (`teleport_player_away_from_zombie`, HM-274). Inputs it gets:
  `SetDamageFilter` 8, `Kill` 7, `SetAnimGraphParameter` 4, `SetHealth`
  2. Outputs: `OnDamaged` 19 (mostly to start its own sequence early),
  `OnKilled`/`OnDeath` to counters, speech and relays.
- **How it dies:** a `prop_ragdoll` with its name (enemies.md, "Death and
  ragdolls"), fading later (spawn flag 512); the items its
  `ai_attached_item_manager` hangs on it drop (below: 14 in the batch,
  pistol clips, shotgun shells, health vials). Its headcrab may come off
  (above).
- **Alone:** no. It acts on its own game's player and its rolls (flinch
  chances, sprint, knock-down times) differ; m1's leftovers show zombie
  puppets 10 to 56 units off their host's (P-7.md, "What is left").
- **Need:** Shared, host decides (one AI, place, pose, health, death,
  headcrab, held object); a client's shot or thrown object is a request;
  a swipe's damage is Per player, decided by the host.
- **Question:** which player a zombie goes for (nearest, the one that
  hurt it, the one its squad's finder saw); and whose hurt turns the
  train yard's friendly zombies hostile (any player's, for both?).
- **Built:** partly built. One AI in the host's game; place, pose, look,
  headcrab, health and death in every game (HM-32, HM-65), scripted and
  act-busy poses (HM-55, HM-60), a client's shots and thrown objects as
  requests (HM-53, HM-56), what it carries (HM-77); it goes for the nearest
  player's avatar. A client's thrown object takes what the host's game
  takes at that speed (HM-338, measured again in HM-372: 5, 100, 500 from 1050). Missing: a swipe on a client's player takes a fixed 10,
  not the game's 20 or 30 (RQ-32).

#### `npc_barnacle`

- **First in:** `a2_quarantine_entrance` (9); `a2_pistol` 9,
  `a2_headcrabs_tunnel` 7, `a2_drainage` 26 (one from a template). 51 in
  the batch (map data).
- **State:** health, alive or dead; its tongue (length, what it holds: a
  player, an NPC, an item, a grenade); lifting or eating.
- **Changed by:** whatever walks or falls into its tongue; damage (shots,
  grenades); map logic (`DropTongue` 2, `Kill` 3).
- **Senses:** touch only, through its tongue (`barnacle_grab_trigger`, an
  invisible helper entity; a teleport across a tongue is stopped by a
  24-unit box, `barnacle_vr_interrupt_box_width`, cvar). The tongue rests
  16 units above the floor (`restdist` 16 on all 51, map data).
- **Targets:** anything that touches the tongue: the player, zombies and
  headcrabs (`barnacle_grabbed_zombie`), items and grenades
  (`barnacle_grabbed_grenade`, `barnacle_killed_by_grenade`) (game event
  names). It doesn't choose.
- **Movement:** none: it hangs where the map puts it and has no
  schedules of its own in `server.dll` (no `SCHED_BARNACLE_*`; it thinks
  in `BarnacleThink`); only its tongue moves (lowered, pulling, purging,
  `AE_BARNACLE_*` events).
- **Behaviour and attacks** (cvar values, read by their names): **a player
  is grabbed and pulled up**:
  28 units per pull (`barnacle_vr_pull_distance`) over 4 s
  (`_pull_duration`), the next pull after 5 s (`_next_pull_time`), 5
  damage per pull (`_damage_pull`); once lifted, 9 damage every 4 s
  (`_newlift_damage`, `_interval`), or 17 every 3 s when it can't lift
  (`_nolift_damage`); 50 for the bite at the mouth
  (`barnacle_vr_damage_bite`, one every `barnacle_bite_damage_interval` 1
  s). The lift has types (`barnacle_vr_lift_type` 0; the game keeps a
  Steam stat for minutes in each of three) and 50 units of height offset
  (`barnacle_vr_z_offset`). It spits out what it can't eat after 1 s
  (`_purge_time`). Items sway on the tongue (`npc_barnacle_helditem_sway`
  300). A player can't grab the tongue (`barnacle_vr_player_can_grab_tongue`
  0). Game events `player_grabbed_by_barnacle` and
  `player_released_by_barnacle` reach map logic (HM-274). No instant kill
  is in the data.
- **Health and damage taken:** 24 (`sk_barnacle_health`,
  skill_hlvr.cfg; no difficulty changes it).
  `sk_barnacle_max_additional_ammo_shots` 8: ammo balancing.
- **How the maps script it** (map data): placed at load (50); 8 of
  `a2_quarantine_entrance`'s say "first dead barnacle" through Alyx's
  radio when killed; 8 items hang on barnacles' tongues in the batch
  (`ai_attached_item_manager`: pistol clips, resin); the gate's lock
  breaking drops two tongues (`DropTongue`); `a2_pistol`'s
  `relay_remove_barnacles` kills three; `a2_pistol`'s
  `barnacle_with_resin` is fed the fence zombie (enemies.md, "As built
  (HM-32)"); in `a2_drainage` one holds the valve wheel for good
  (`holdforever` 1) and `3338_wheel_barnacle` pulls at 15 (`basepullspeed`,
  0 on the rest).
- **How it dies:** the tongue lets go and what it held falls (items it
  carries drop, a held player is released,
  `player_released_by_barnacle`); `OnKilled` and `OnDeath` fire.
- **Alone:** partly. Placed at load in the same places, it does the same
  as long as the same things touch it; but each game's barnacle grabs its
  own game's player and objects (as designed today: [campaign.md](campaign.md),
  "Enemy kinds"), and m1's leftovers show tongue tips the client's game
  doesn't have (P-7.md).
- **Need:** Needs a decision: its health, death and the items on its
  tongue must be shared (host decides); who it holds is per game today.
- **Question:** a barnacle holding one player: does the other see them
  lifted by it (the host's barnacle holding the client's avatar), and can
  the other free them by shooting it? Can it hold two players? If it holds
  an item in one game, can a player in the other take it?
- **Built:** partly built: listed with the shared classes (`npc_` in
  `SHARED` in hlamp_world.lua), but it keeps its own AI in each game
  (`is_enemy` is false, crates/net/src/enemies.rs;
  [campaign.md](campaign.md), "Enemy kinds"), and a client's barnacles are
  told to leave the host's enemies alone (HM-49, `S.barnaclesIgnore` in
  hlamp_npcs.lua). HM-353: its life is the host's (a client's hit goes to the
  host, the host's death kills the client's; its tongue tips aren't
  shared), and a player who goes down in its grip is let go. It holds only
  its own game's player, and what hangs on it isn't the host's.

#### `npc_manhack`

- **First in:** `a2_drainage` (7, all from 4 templates) (map data); back
  in chapters 4, 5, 6 and 10 ([campaign.md](campaign.md)). A flying
  saw-blade drone. Model, flight and pieces: [enemies.md](enemies.md),
  "Manhacks (HM-95)".
- **State:** place in the air (height included), facing, blades spinning
  or folded (its graph's parameters all read `false`, so only its speed
  says what it does, HM-95), health, alive or dead, its enemy, held by a
  player or not.
- **Changed by:** its AI; map logic (templates, scripted schedules);
  damage (shots, thrown objects: `physdamagescale` 1 on all 7, map data);
  a player's hand (a grab or a punch, below).
- **Senses:** no range is in the data (`wakeradius` 0, `sleepstate` 0,
  `ignoreunseenenemies` false on all 7, map data). 5 of the 7 are sent at
  the player the moment they are made (four given it as their enemy, the
  intro one sent flying to it, below), so their senses matter most for
  the 2 at the wheel. How long any NPC takes to
  react once it sees an enemy: 0.1 s when alert, 0.3 s when idle
  (`ai_reaction_delay_alert`, `_idle`, cvar, s91). Sight and hearing
  ranges are code ("Where the game keeps enemy numbers"): not measured.
- **Targets:** the player, by the maps' scripted schedules aimed at
  `!player`. Who else it hates isn't in any file (Half-Life 2's class
  table makes `CLASS_MANHACK` hate citizens and zombies; not checked in
  this game). No map in the batch changes its relationships.
- **Movement and behaviour** (server.dll's schedules, which this build
  has): swarm (`SCHED_MANHACK_SWARM`, `_SWARM_IDLE`, `_SWARM_FAILURE`),
  regroup on its squad, strafe, hover and attack
  (`SCHED_MANHACK_ATTACK_HOVER`), back away from its enemy, pause then
  chase, and unpack or pack up (`SCHED_MANHACK_DEPLOY`, `_PACKUP`: for
  one thrown by a soldier or a metrocop, `npc_manhack_attached`, which no
  map in the batch has). Its flight bobs some 50 units up and down when
  it hovers (HM-95, s65). Two squads of two: `squad_manhacks_fences`,
  `squad_manhacks_end_of_tunnel` (map data). **A player's hands:** the
  game has `vr_manhack_punch_speed` 60 and `vr_manhack_punch_mult` 12
  (cvar, s91: by their names, a hand moving at least that fast hits it,
  the blow multiplied 12 times) and the message "Manhack grabbed by
  player" (server.dll): a player can grab one. What a grab does (held
  still, blades grinding, `NPC_Manhack.Grind`) is a person-only check.
- **Attacks:** its blades: 15 a hit (`sk_manhack_melee_dmg`,
  skill_hlvr.cfg; Story 5, Hard 25; Easy unchanged). It darts in and out:
  HM-95 saw 3, 3 and 4 taken from a player without a headset about 5 s
  apart (s66), so what a VR player takes is a person-only check. Sounds:
  `NPC_Manhack.Slice`, `.Grind`, `.Bat`, `.ChargeAnnounce`,
  `.EngineNoise` (server.dll). No grab or instant kill.
- **Health and damage taken:** 15 (`sk_manhack_health`, skill_hlvr.cfg;
  Story 8, Hard 25): two pistol shots (8 each, `vr_energygun_dmg`) kill it
  (HM-95, s64). No head. `sk_manhack_friendly_health` 100 is for a
  friendly manhack, which the batch doesn't have.
- **How the maps script it** (map data, `a2_drainage`):
  - **The intro manhack** (`manhack_start`): finding a dead Combine
    soldier (`trigger_first_dead_combine`) enables
    `@trigger_manhack_intro` 10 s later; walking into it fires
    `@relay_manhack_intro` 5 s later (another trigger fires it at once),
    which makes the manhack from its template, starts the music at 3 s
    and makes `blocker_manhack_door` non-solid. The template's
    `OnEntitySpawned` starts `ai_ss_manhack_start`: run to `!player`,
    alert state, hard to interrupt. A trigger that only this manhack sets
    off (`filter_intro_manhack`) opens a Combine door for it and, 1 s
    later, enables `trigger_look_manhack`: looking at it for 0.5 s makes
    Alyx say `first_manhack`.
  - **The fences pair** (`manhacks_2c`, `_2d`): `trigger_manhacks` makes
    them, plays an announcement, starts music and has Alyx say
    `alert_manhacks`; their scripted schedules set `!player` as their
    enemy in combat state. Both dead (`manhack_killed_counter`, 2), or a
    later trigger after 3 s, fires `relay_manhacks_2`: **the tunnel pair**
    (`manhacks_2a`, `_2b`), made the same way with a second announcement.
    All four dead (`manhack_counter2`, 4) stop the music and enable an
    Overwatch voice timer.
  - **The wheel pair** (`wheel_manhack_a`, `_b`): a trigger near a crank
    wheel makes them, with no schedule and no outputs: their own AI finds
    the player.
  - A relay and a schedule aim at `maker_swarm_manhacks_2` and
    `swarm_manhacks_2`, which no entity in the map is called: unused.
  - Spawn flags 4 and 512 on all (Half-Life 2's "fall to ground" and
    "fade corpse").
- **How it dies:** it breaks into eight pieces and a camera ragdoll,
  thrown about (HM-95, s66); `OnDeath` adds to the counters above. It
  drops nothing.
- **Alone:** no. Its AI flies at its own game's player, and its flight,
  darting and swarming differ run to run; a client's game doesn't make the
  templates or run the scripted schedules (leftovers rule 4); break pieces
  are each game's own (HM-45). [enemies.md](enemies.md), "Manhacks
  (HM-95)".
- **Need:** Shared, host decides (one AI, its place and height, health,
  death and the moment it breaks); a client's shot or thrown object is a
  request; a blade hit is Per player, decided by the host. A grab or
  punch by a client's player: Needs a decision.
- **Question:** a manhack goes for which player (its schedules name
  `!player`, the host's)? A manhack held in one player's hand: what does
  the other player see, can they shoot it or take it, and whose game
  decides it is held (the host's AI is flying it)? Does a client's punch
  count as the same blow the host's would?
- **Built:** partly built: the host's AI, height, health, death and the
  moment it breaks reach every game, a client's shots and throws are
  requests (HM-95, HM-53, HM-56; `KINDS`), and its pieces are each game's
  own (HM-45). What the host's drum takes from one was never measured (it
  can't be held, HM-341), so a client's throw takes the zombie's (HM-338). Not built: a client's player grabbing or punching one.

#### `npc_combine_s`

- **First in:** `a2_train_yard` (8, all from 5 templates; model
  `combine_grunt` on all) (map data). Combine soldiers fill chapters 4 to
  11; the captain, charger and suppressor are `npc_combine_s` too, with
  other models, and come in chapter 4 on (m3). Model, graph and carried
  items: [enemies.md](enemies.md), "Combine grunts (HM-96)".
- **State:** place, facing and aim (it aims with its spine, HM-96),
  animation (idle, walk, run, aim, fire, throw a grenade, stagger, limp,
  cover, reload), health, alive or dead, its enemy, its squad's plan,
  what it carries (gun, grenade, a clip), speech.
- **Changed by:** its AI and its squad's; map logic (templates, scripted
  sequences and schedules, relationships, `SetPatrolBlind`,
  `SetForceWalkRun`, `Kill`); damage.
- **Senses:** sight and hearing (`SCHED_COMBINE_INVESTIGATE_SOUND`,
  `_RUN_AWAY_FROM_BEST_SOUND`, server.dll); no range in the data
  (`wakeradius` 0, `sleepstate` 0 on all 8). HM-96 saw it notice a zombie
  300 units away at once in one place and not at all a few units over
  (s72): line of sight, not distance, decided it there. The two lower-left
  bridge soldiers have spawn flag 256 (Half-Life 2's "long visibility and
  shoot"). The first soldier's squad has an enemy finder (2048 units, all
  round, off until a trigger turns it on). `use_vrstealth_outside_combat`
  is false on all 8 (by its name, a stealth mode for a VR player, not
  used). Sight distance and field of view: not measured (the method is
  above).
- **Targets:** the player and zombies (soldiers and zombies fight on
  sight, enemies.md s2, s18). The maps set who fights whom in every fight
  (below): they make soldiers *like* the player while a zombie fight
  lasts, aim them at named zombies and at `npc_bullseye` spots, and make
  zombies like the player. A squad shares its enemy; one member at a time
  throws a grenade (`SQUAD_SLOT_GRENADE1`), two may attack at once
  (`SQUAD_SLOT_ATTACK1`, `_ATTACK2`) (server.dll).
- **Movement and behaviour** (server.dll's schedules): take cover and
  wait in it, establish a line of fire (also from cover), press the
  attack, assault, flank (`FlankEnemy`), suppressing fire, overwatch,
  patrol, reconnoitre, investigate a sound, flee a grenade
  (`SCHED_COMBINE_TAKE_COVER_FROM_BEST_SOUND`), hide and reload, kick an
  obstruction, signal its squad, victory dance. Cover is the maps'
  `ai_markup_hlvr` (below). Cvar values (s91, by their names): it panics
  at 200 units (`combine_panic_distance`), limps under 30 health
  (`combine_limp_health`), comes out of cover again after 5 to 10 s
  (`combine_reflush_time_min`/`_max`), waits 1.5 s before shooting on the
  move (`combine_moveshoot_delay`, 2 s to burst again). Keys on all 8:
  `tacticalvariant` 0, `usemarch` 0, `grenade_proclivity` 1,
  `manhack_proclivity` 1 with `initial_manhack_delay` 20 (but no map in
  the batch gives one a manhack to throw, and HM-96 never saw one).
- **Attacks:**
  - **Its gun** (`weapon_smg1`): 7 a hit (`sk_npc_dmg_smg1`,
    skill_hlvr.cfg; Story 2, Easy 5, Hard 11); HM-96 saw 6 hits on a
    zombie in a second. It fires a little slower than base
    (`combine_firing_baserofmult` 0.85) and faster when suppressing
    (`_supprofmult` 1.4), and its aim tightens the longer it fires at one
    target (`combine_aimrefine_*`: from 1.7 to 1.0, 0.02 a shot) (cvar,
    s91, by their names). Range isn't in the data; HM-96's built chase
    uses 400 to 600 units. Sound `CombineSMG.Fire`.
  - **A kick**: 10 (`sk_combine_s_kick`, skill_hlvr.cfg).
  - **Its grenade**: below, "A grunt's grenade".
  - No grab or instant kill.
- **Health and damage taken:** 70 (`sk_combine_grunt_health`,
  skill_hlvr.cfg; Story 24, Easy 48, Hard 80), not
  `sk_combine_s_health` 50 (skill.cfg) (HM-96 measured 70). A head hit
  counts 1.5 times (`sk_combine_dmg_head`, skill_hlvr.cfg), chest,
  stomach, arms and legs 1 (`sk_combine_dmg_*`), so `sk_npc_head` (1.0)
  is not the soldier's head value; HM-96's built hits scaled a client's
  head shot by `sk_npc_head` until HM-337 (see *Built*). It
  staggers (`b_stagger`, `COND_COMBINE_INTERRUPT_STAGGER`).
  `physdamagescale` 1.
- **How the maps script it** (map data, `a2_train_yard`; every soldier
  comes from a template a trigger or relay forces):
  - **Soldiers against a zombie** (`template_soldier_vs_zombies`, 2,
    squad `squad_soldier_vs_zombie_combine`): on spawn the two *like*
    `!player` and hate the zombie, which is raging (`b_rage`) and can't be
    hurt by bullets (a damage filter); when it dies the liking reverts and
    the player is their enemy. This is `grunts.route`'s fight (HM-96).
  - **The bridge, lower left** (2, `lower_left_squad`): they stand with
    rifles up (`idle_rifle_up`) until the player walks or looks at a
    trigger; then they hate the zombie, are told to attack it in combat
    state, and patrol blind (`SetPatrolBlind` 1: by its name, they ignore
    other things). If that breaks (`OnPatrolBlindBroken`) they fight
    normally; when the zombie dies they walk to two spots, where filtered
    triggers remove them (`Kill`). `relay_kill_bridge_left_guys` and
    `relay_bridge_guys_cleanup` remove them too.
  - **The bridge, lower right** (1): it hates a zombie that likes the
    player and can't be hurt by bullets until the player hurts it
    (`OnDamagedByPlayer` → `SetDamageFilter`). If the player hurts the
    soldier, or the zombie dies, it runs to a retreat sequence and is
    removed there. 6 cover spots come with it (`cover_lower_right`).
  - **The first soldier** (`combine_ss`, `squad_first_combine`, spawn flag
    2048): it waits in the pose `first_grunt_shoots_citizen_pre_idle`
    beside `citizen_shot`; the trigger `first_combine_enemy_finder` (or
    the player hurting it) plays the scene where it shoots the citizen and
    turns, and has Alyx speak (`see_combine_shoot_citizen`); another
    trigger turns its squad's enemy finder (`first_guy_enemy_finder`) on. `OnFoundPlayer` makes it say
    `COMBINE_SEE_PLAYER_FIRST_TIME`; 2.5 s after its death its radio plays
    `SoldierDecontamination.StatusOnFemale`.
  - **The second fight** (`template_second_combine_battle`, 2,
    `combine_second_group`): soldiers and two zombies hate each other, the
    soldiers also hate four `bullseye_second_combine` spots, the zombies
    are sent at named soldiers (scripted schedules) and like the player
    until the player hurts one; the zombies take no bullets until the
    player reaches a trigger (or a failsafe relay). `OnFoundPlayer` starts
    the combat music; both soldiers dead (`combine_counter`, 2) stop it
    and start the track switch scene 1 s later.
  - **Speech:** `responsecontext` on 3 (`first_encounter_soldiers`, the
    bridge's zombie lines), `SpeakResponseConcept`
    `COMBINE_SECOND_ENCOUNTER_ZOMBIE` from relays.
  - 7 `ai_attached_item_manager`s cover the 8: five hang one pistol clip
    (`item_hlvr_clip_energygun`) on a soldier (two marked removable); the
    lower-left pair's and the first soldier's hang none.
  - Unused: `soldier_training_1_sched_1`, `_2` and a nav blocker aim at
    `soldier_training_1_*`, which no soldier is called.
  - **Later maps (HM-309):** the vault makes two soldiers unkillable on
    their way in, shields most from friendly fire and crushing, and lowers
    their health; the vault and the water tower add `SetMinAdvanceRange`
    and `SetForceAim`. Under chapters 7 to 11, "The vault's and the water
    tower's Combine soldiers".
- **How it dies:** a ragdoll; it drops its carried grenade unarmed, or
  armed if it dies mid-throw (it then explodes), and the items its
  manager hung on it (HM-96, HM-113). `OnDeath` to counters, sounds and the
  enemy finder. A reload drops a `combine_smg_clip` (`prop_physics_override`,
  HM-113).
- **Alone:** no. Its squad's choices (cover, flanking, who throws), its
  aim and its rolls differ by game, and only the host's game makes the
  templates and runs the scripted fights (leftovers rule 4).
  [enemies.md](enemies.md), "Combine grunts (HM-96)".
- **Need:** Shared, host decides (one AI and squad, place, aim, pose,
  health, death, carried items, speech); a client's shot is a request; a
  hit on a player is Per player, decided by the host.
- **Question:** a squad facing two players: does it split its fire, pick
  the nearest, the one shooting it, or the one its finder saw? The maps'
  "like the player until the zombie dies" and "turn when the player hurts
  it" name `!player`: should they cover every player? Whose `OnFoundPlayer`
  starts the music (either player seen)?
- **Built:** partly built: one AI and squad in the host's game; place, aim,
  pose, health, death, gun and carried items in every game, a client's shots
  as requests (HM-96, HM-113); it fires at the nearest player's avatar. A
  client's head shot is scaled by the soldier's `sk_combine_dmg_head`
  (1.5) and a body shot by `sk_combine_dmg_chest` (1), as the game's own
  bullets are (HM-337, `KINDS` `headScale` and `bodyScale` in
  hlamp_npcs.lua; before it, `sk_npc_head` 1.0, RQ-33). A client's thrown
  object takes 100 from 450 and 500 from 1050, as the host's game does
  (HM-338, measured again in HM-372).

#### A grunt's grenade

The frag grenade a soldier carries and throws is an
`item_hlvr_grenade_frag` (its entry is under "Things a player touches";
the one a player carries comes in chapter 1). What a throw makes and how
it is shared: [enemies.md](enemies.md), "Grenades (HM-113)".

- **First in:** `a2_train_yard`, on every soldier (`<name>_attacheditem_0`,
  with a `grenade_handle`), from the soldier's own equipment, not the map
  (HM-113).
- **State:** carried, in the hand (armed), flying, resting, exploded; who
  threw it.
- **Changed by:** the soldier's AI (`SCHED_COMBINE_RANGE_ATTACK2`,
  `_TOSS_GRENADE_COVER1`, `_GRENADE_AND_RELOAD`); its death (dropped);
  physics; time.
- **Who it is thrown at:** the soldier's enemy; one squad member at a time
  (`SQUAD_SLOT_GRENADE1`); `grenade_proclivity` 1 on all 8 (map data);
  `combine_always_throw_grenade` 0 (cvar, s91). The maps never send a
  throw input (`ThrowGrenadeAtTarget` exists, server.dll; unused in the
  batch). By its name, a soldier drops a grenade when its enemy is within
  200 units (`combine_dropgren_enemy_dist`, cvar).
- **Timing:** it explodes 7 s after being armed, warning at 4 s
  (`combine_grenade_timer`, `_warn`, cvar, s91); HM-113 measured 5 to 8 s
  from the throw. It flies 300 to 400 units (HM-113).
- **Damage:** 75 to an NPC's target (`sk_npc_dmg_fraggrenade`, skill.cfg),
  125 from a player's (`sk_plr_dmg_fraggrenade`), within 175 units
  (`sk_fraggrenade_radius`, skill_hlvr.cfg; skill.cfg's 250 is
  overridden); the view shakes within 450 (`hlvr_grenade_shake_range`)
  (cvar, s91). What a VR player takes is a person-only check.
- **Alone:** no: its flight and rest are physics, and only the host's
  soldier throws it (HM-113).
- **Need:** Shared, host decides (thrown, flight, explosion); the blast's
  hit on each player is Per player, decided by the host. A player picking
  up a soldier's live grenade and throwing it back: Shared, a player
  causes it.
- **Question:** a grenade thrown at one player lands near the other:
  does the blast hurt both (today the host hurts every avatar in reach,
  HM-113)? Can a client's player pick up a soldier's grenade and throw it
  back?
- **Built:** partly built: carried, thrown, its flight, explosion and the
  blast's hit on each player in reach (HM-113). Not built or tried: a player
  picking up a soldier's live grenade and throwing it back.

#### `npc_template_maker`

- **First in:** `a2_pistol` (1); `a2_headcrabs_tunnel` 3 (map data). Each
  makes one headcrab from a template (`maxnpccount` 1, off until enabled)
  and starts its spawn sequence (`OnSpawnNPC`).
- **State:** on or off, how many it has made.
- **Changed by:** map logic.
- **Alone:** no: a client's game doesn't spawn (HM-32, "Templates").
- **Need:** Shared, host decides: the host makes the enemy and sends it.
- **Built:** built: a client's game removes its makers (`CLIENT_REMOVE` in
  hlamp_world.lua) and makes the host's enemies from the host's spawns
  (HM-32, HM-45, `hlamp_wspawn`).

#### `npc_bullseye`

- **First in:** `a2_pistol` (3); `a2_headcrabs_tunnel` 3,
  `a2_train_yard` 4 (map data). An invisible target: the boards zombies
  pound (`a2_pistol`), the armored headcrabs' fake players, a spot the
  train yard's soldiers fire at; two in `a2_pistol` spawn zombies when
  they die (`OnDeath`).
- **State:** health, alive or dead.
- **Changed by:** damage from NPCs (or a player); map logic.
- **Alone:** no: only the host's enemies hit them.
- **Need:** Shared, host decides (its death fires story outputs).
- **Built:** built: listed with the shared classes (`npc_`) and never drawn
  as an enemy (`is_enemy` false, crates/net/src/enemies.rs); its death and
  the outputs it fires happen in the host's game and reach the others as the
  state they change.

#### `npc_enemyfinder`

- **First in:** `a2_pistol` (1); `a2_headcrabs_tunnel` 3, `a2_drainage`
  3, `a2_train_yard` 2 (map data). An invisible watcher in a squad: what
  it sees, the squad attacks. Ranges: 256, 1024, 2048 or 4096 units
  (`maxsearchdist`); field of view all round (-1), the front half (0) or
  about 157 degrees (0.2); some on at load (`starton`).
- **State:** on or off; the enemy it has seen.
- **Changed by:** map logic; what it sees (the player).
- **Alone:** no: it sees only its own game's player.
- **Need:** Shared, host decides; it should see every player.
- **Question:** a finder that sees the client's player: should its squad
  attack then (it does only if the host's game knows that player)?
- **Built:** partly built: only the host's copy counts (`npc_` in `SHARED`
  in hlamp_world.lua), but it sees only the host's player; a client's player
  in its view starts nothing.

#### `ai_goal_actbusy`, `info_hint`

- **First in:** `a2_hideout` (1 each): `@actbusy_zombies` sends the glass
  smasher to the hint `Zombie_Bang_Fence` within 1024 units (map data;
  enemies.md, "Act-busy zombies (HM-60)").
- **State:** active or not; which zombie is busy at which hint.
- **Changed by:** map logic; the zombie's AI.
- **Alone:** no: only the host's zombie uses it.
- **Need:** Shared, host decides (the zombie's pose goes out with it).
- **Built:** built (HM-60, HM-55): only the host's zombie uses them, and its
  pose goes out with it.

#### `ai_attached_item_manager`

- **First in:** `a2_quarantine_entrance` (9); 52 in the batch (map
  data). Hangs items on an enemy or a body, which drop when it dies or is
  moved: on barnacles (8 items), zombies (14 items), placed ragdolls (18
  managers) and soldiers (7).
- **State:** which items hang where.
- **Changed by:** load; the carrier's death.
- **Alone:** no: m1's leftovers show a zombie's clip staying with the
  client's hidden copy (P-7.md, "What is left").
- **Need:** Shared, host decides: the items are shared things, and their
  drop follows the host's death.
- **Built:** partly built: what an enemy carries goes with it and drops at
  the host's death (HM-77, HM-113); m1's leftovers still show a zombie's
  clip staying with the client's hidden copy (P-7.md, "What is left").

#### `ai_relationship`

- **First in:** `a1_intro_world` (4: pigeons like the player); 18 in the
  batch (map data). Changes who likes or hates whom: zombies hate the
  boards (`a2_pistol`), armored headcrabs the fake players
  (`a2_headcrabs_tunnel`), and 11 in `a2_train_yard` that set zombies and
  soldiers against each other and make zombies friendly to `!player`
  until hurt.
- **State:** on or off.
- **Changed by:** map logic (`ApplyRelationship`, `RevertRelationship`).
- **Alone:** no: map logic runs on the host, and `!player` there means
  the host's player.
- **Need:** Shared, host decides.
- **Question:** a relationship aimed at `!player` should cover every
  player?
- **Built:** partly built: relationships run in the host's game, where
  `!player` is the host's player; a client's player is covered only by the
  host's addon sending enemies after the nearest avatar (hlamp_npcs.lua),
  not by these relationships.

#### `func_hlvr_nav_markup`, `func_nav_markup`

- **First in:** `func_hlvr_nav_markup` in `a1_intro_world` (8); 55 in the
  batch, in every map but `a2_quarantine_entrance`. `func_nav_markup` in
  `a2_pistol` (1) (map data). Brush volumes that tell the nav mesh
  builder where NPCs may walk: 48 `WALKABLESEED`, 5 `NONAV`, 1 `AVOID`
  (`navProperty_NavGen`, `_NavAttributes`).
- **State:** none in play: the nav mesh is built into the map, none starts
  disabled and no map sends them an input.
- **Changed by:** nothing.
- **Alone:** yes: every game loads the same map.
- **Need:** Each game alone.
- **Built:** built: nothing to send; every game loads the same markup.

#### `func_nav_blocker`

- **First in:** `a2_quarantine_entrance` (1, the gate's door:
  `18986_door_block_nav`); 15 in the batch (map data). Shuts part of the
  nav mesh to NPCs.
- **State:** blocking or not (3 start off).
- **Changed by:** map logic: `BlockNav` and `UnblockNav` from the Combine
  doors' open, close and stuck relays (`*_combine_door_clip_npc`, in 3
  maps), the gate's lock breaking, `a2_pistol`'s boards breaking
  (`counter_break_boards`) and its train doors, the fences that switch on
  and off in `a2_headcrabs_tunnel`, `a2_drainage`'s pump room path, and
  `a2_train_yard`'s locked train doors.
- **Alone:** no: it follows map logic, which runs on the host.
- **Need:** Shared, host decides, with nothing to send: only the host's
  AI walks (a client's enemies are puppets), so only the host's copy is
  read.
- **Built:** built: nothing to send; only the host's AI walks, a client's
  enemies are puppets (HM-32).

#### `info_node`, `info_node_hint`, `info_node_air`, `info_node_air_hint`

- **First in:** `info_node_air` and `info_node_air_hint` in
  `a1_intro_world` (68 and 1: the pigeons' roof, `pigeon_roof_hint_group`);
  `info_node_hint` in `a2_pistol` (1); `info_node` in
  `a2_headcrabs_tunnel` (2). In the batch: 95 air nodes (`a1_intro_world`,
  `a2_train_yard`), 172 air hints (158 in `a2_drainage`, where the
  manhacks fly), 7 ground nodes, 1 ground hint (map data). The node graph
  flying and walking NPCs path on, and hints that offer a place to do
  something.
- **State:** a hint on or off. The one ground hint,
  `act_busy_traincar_doors` (`Zombie_Frustrated`, hint type 12), is turned
  off by `@relay_train_door_teleport_blocker` (`DisableHint`); one air
  hint starts off.
- **Changed by:** map logic (that one `DisableHint`).
- **Alone:** yes for the graph (every game loads the same map); the hint's
  on or off follows map logic on the host.
- **Need:** Each game alone for the graph; the hint is Shared, host
  decides, with nothing to send (only the host's AI uses it).
- **Built:** built: nothing to send; the graph is the map's and only the
  host's AI uses the hints (HM-32).

#### `ai_markup_hlvr`

- **First in:** `a2_train_yard` (17: 11 in the map, 6 in the lower-right
  bridge fight's template) (map data). Volumes that mark cover for
  soldiers: 16 are `COVER_STRONG`, each with a reference position.
- **State:** there or removed: a trigger removes the 6 `cover_lower_right`
  spots (`Kill`).
- **Changed by:** templates (made with their fight); map logic.
- **Alone:** no: only the host's game makes the template and runs the
  trigger.
- **Need:** Shared, host decides, with nothing to send: only the host's
  soldiers take cover.
- **Built:** built: nothing to send; only the host's soldiers take cover
  (HM-96).

### NPCs that aren't enemies (HM-278)

Everyone and everything alive in chapters 1 to 3 that doesn't fight: the
citizens, the characters of the story (Olga, Russell, Eli, the
vortigaunt), the snark in its jar, the background walkers, and the
animals (pigeons, cats, rats). Besides what each one is and how it is
shared, each says what it does toward "the player": whom it looks at,
talks to, follows or flees from, and what the map checks against the
player around it.

**Evidence used.** The eight maps' entity lumps, templates included
(`tools/entlump.py`, run on 2026-12-14, with `subject`, `target`,
`disposition`, `filterclass`, `filtername`, `damagefilter`, `wakeradius`
and `sleepstate` added to its keys): "map data" below. Measured runs are
[enemies.md](enemies.md)'s "Citizens (HM-97)", "Scripted props and
stand-ins (HM-120)" and "The props a scene's citizens hold (HM-121)", and
HM-191 (the hideout's sustenance actors).

**Only two classes.** The inventory's only non-hostile `npc_` classes in
the batch are the two citizen classes, the one entry below. Every other
character is played by a class that has its own entry: `generic_actor`
and `npc_furniture` ("Map logic and scripted machinery"), `prop_dynamic`
and `xen_flora_animatedmover`. The parts after the citizens add what
those entries don't say about each character, under its name rather than
a class, so the inventory's check reads them as notes, not entries.
Checked against the inventory's blind spots:

- **No `npc_pigeon` and no `npc_vortigaunt`.** Both names are in the map
  data, but no entity has either class: `npc_pigeon` is the class of
  `@filter_pigeon` (a filter in `a1_intro_world`), and the pigeons'
  `FlyAway`, `GagDisable` and relationship outputs (`51_pigeon_rooftop`,
  `pigeon_alley`, `273_3620_npc_pigeon_a`/`_b`, `51_pigeon_roof_1`/`_2`)
  aim at names no entity in the map has, an older version's pigeons. The
  vortigaunt is a `generic_actor` with the model
  `vortigaunt_tunnels.vmdl`.
- **No crows.** No crow model, name or class in the eight maps.
- **The unreadable entities aren't NPCs.** The 16 entities the reader
  can't read (`class=?`) hold, by their text, props (the hanging
  monitors' screens, a carried box, a chair), roll-up door movers,
  `func_brush` door blockers and the flashlight; none is a character.

#### `npc_vr_citizen_male`, `npc_vr_citizen_female`

- **First in:** `a1_intro_world` (26: 16 male, 10 female); 35 in the
  batch: 8 male in `a1_intro_world_2` (the van crash's onlookers, made by
  two templates), 1 in `a2_train_yard` (`citizen_shot`) (map data). Most
  come from templates as the player walks in (`spawner_street_citizens`,
  the bikers', Lamar and Linda's, the patio's).
- **State:** place, facing, walk or run, which scripted sequence and
  scene it is in, where its head and eyes look, clothing (four pieces,
  some tinted), alive or removed. Health 8 (HM-97); they never fight.
  Spawn flags: 4 and 512 (fade corpse) on 32; the two
  `4754_transport_alley_citizen`s also 16384 (ignore the player's push);
  `citizen_shot` also 128 (wait for a script); `patio_guy` and
  `patio_guy_pt_2` only 512.
- **Changed by:** templates (made as the player arrives); 31 scripted
  sequences (map data), started by templates, relays and `trigger_once`s
  the player walks through: walks across the street and courtyard, the
  bikers, the bench, Lamar and Linda at the fridge window
  (`ss_tv_citizens`), the van onlookers, `citizen_gets_shot_by_first_grunt`;
  scenes (their lines and gestures: `lcs_tv_citizens` and the street's);
  removal (`Kill` 47: 20 when their own sequence ends, 24 from relays and
  triggers clearing a street once the player has passed, 3 at a
  sequence's start); `citizen_trigger` removes `walk_05_man` where his
  walk ends (`filter_citizen`, a name filter). Look inputs (below).
- **Toward the player:**
  - **Looks.** Their look-at is part of the character's animation graph,
    and the maps switch it per citizen: `IgnorePlayer` (every `cit_*` and
    `grumpy_bench_guy` at map spawn; the bikers'
    `female_bike_walkoff` and `female_bike_hill`), `DisableLookAt`
    (`cit_pickup_carry_james`, carrying the bakery box),
    `DisableRandomLookAts` and `LookAtIgnoreHands` (the bikers),
    `ForceLookAtTarget` (the two chair sitters at each other), and the
    graph parameter `bLookAt=false` (Lamar and Linda). By the inputs'
    names, a citizen not told otherwise looks at the player, their hands
    and things around them; what exactly it picks is a person-only check.
    Scenes that turn a citizen to the player:
    `lcs_stair_crosser_player_lookat` (the apartment stairs, started by a
    `trigger_once`) and `lcs_courtyard_apartment_lookats`.
  - **Talks to:** "you" (Alyx) in their scenes (`lcs_tv_citizens` for
    Lamar and Linda, the street's and courtyard's). No scene names a
    second player; the lines play for whoever is there.
  - **Follows, flees:** none. No citizen has a relationship, a follow
    goal or a fear: every move is a scripted sequence. Only
    `citizen_shot` is hurt, by a scripted sequence of the train yard's
    first soldier (`logic_relay_combine_turn_around_alerted` starts
    `ss_citizen_shot`); a damage filter (`citizen_damage_prevention`)
    keeps shots off him before it.
  - **What the map checks:** the player's place (the `trigger_once`s that
    start their walks and scenes and later remove them), where the player
    looks (a `trigger_look` among the removers), and nothing on the
    citizen itself: no output from a citizen is wired in the batch.
  - **The player's body:** a citizen without flag 16384 can be pushed by
    the player walking into it (the flag's name); the two the transport
    takes ignore that push.
- **Alone:** no. Their sequences and the triggers that start and remove
  them are host-only logic; before HM-97 a client's own
  `ss_citizen_cautious` removed `citizen_cautious` early in the client's
  game ([enemies.md](enemies.md), "Citizens (HM-97)"). Their look-at and
  scene gestures are drawn by the animation graph, which a script can't
  read (`GetSequence` reads `idle_subtle`, cycle 0), so a client's copy
  can't be posed from what the host's game reads.
- **Need:** Shared, host decides (place, move, sequence, clothing,
  removal, the scripted shot); where its head turns: Needs a decision.
- **Question:** a citizen that looks at "the player" looks at the host's
  player in the host's game. In co-op, should each game's citizens look
  at that game's own player (each game alone, the host's look not
  shared), at the nearest player, or at the host's player in every game?
  The same for a scene that turns a citizen to the player.
- **Question:** a client's player walking into a citizen: should it push
  the host's citizen (a request), or pass through?
- **Built:** partly built: place, movement, scripted sequences, clothing and
  removal come from the host (HM-97, `KINDS`), and the props a scene's
  citizens hold (HM-121). Not built: where the head turns (the graph can't
  be read, and it Needs a decision).

#### Olga (`generic_actor`, `a1_intro_world`)

Two template-made actors, `olga_window` and `olga_alley`
(`olga.vmdl`), in the window and laundry alley scenes. Driven by graph
parameters: `bWindowScene` when made, `bWindowPlayerNear` when
`lcs_hi_window_olga` starts, `bWindowNag` from two nag scenes on a timer
(`timer_nag`, while the player doesn't come to the window),
`bWindowExitEarly` from `trigger_cancel_olga_window` (the player walks on
before she's done, which also kills the alley spawner and her alley
scene), `bAlleyScene`, `bNextScene`, `bCancelAlleyScene`; removed at a
scene's `OnTrigger3` and `OnTrigger16` and by
`trigger_disable_citizen_spawners`. Turned off: `DisableRandomLookAts`,
`LookAtIgnoreHands`, `DisableBlinking`.

- **Toward the player:** she talks to Alyx through the window and in the
  alley; after her intro, `lcs_window_olga_lookat_player` turns her to
  the player (the scene's Question under `logic_choreographed_scene`).
  The map checks the player's place (where the window scene starts, the
  early exit) and time (the nags).
- **Need:** Shared, host decides, as every `generic_actor`.
- **Question:** the nags wait for "the player" to reach the window: with
  two players, does one player at the window end the nags for both, and
  does one walking on early cancel the scene for both (as now, whichever
  trigger the host's game counts)?
- **Built:** partly built: shared as a scene puppet that plays the host's
  sequences (HM-120); her scenes are story cues (HM-51), and the window
  triggers count any player's touch in the host's game (HM-30). A scene's
  gestures and look-at on her are each game's own or not shown ([Shared
  world](../systems/shared-world.md), "Limits").

#### Russell (`generic_actor`, `a1_intro_world_2`)

The actor `russell` (map data: model `lazlo.vmdl`) in his lab, the
pistol and gloves tutorials. Scenes and relays set his graph's
parameters: `bChoreoSafehouse`, `bPlanA`, `bPlanB`, `bMoveToTable`,
`bMoveWindow`, `bLeaveWindow`, `bMoveToVan`, `NAGS` 1 to 3 (random-case
nags), `bPlayerGrabsGun` (the player takes the pistol: the clip template
and his ammo line), `bGiveClip` (when the pistol is chambered),
`bHeadsetGrabbed` and `bHeadSetPutOn` (from `prop_russell_headset`).
`LookAtIgnoreHands`, `DisableRandomLookAts`. Russell's later chapters
are his voice through the headset (`prop_russell_headset`, "Things a
player touches") and scenes such as `a2_train_yard`'s `vcd_russell_exit`.

- **Toward the player:** he reacts to the player's body. Triggers
  parented to him fire on the player's hands (`filter_hand`, class
  `hl_prop_vr_hand`) at his head, back and either hand
  (`bFlinchHead`, `bFlinchBack`, `bFlinchLeftHand`, `bFlinchRightHand`),
  on the player's body near the same spots, on a thrown object
  (`trigger_russell_physics`: `bFlinchPhysics`) and one at the window
  (`bFlinchWindow`); a wave (`logic_handsup_listener` `OnHandsUp`:
  `bReactWave`) and the bird gesture (`listener_gesture_bird`) get a
  reaction; the geiger counter held near him counts towards an
  achievement (`trigger_russell_geiger`, `geiger_counter`).
- **Alone:** no: his scenes and parameters are host-only logic, and the
  triggers fire only for the game's own hands.
- **Need:** Shared, host decides (his scene state and parameters); a
  client's touch is a request if it should count.
- **Question:** a client's player touching, waving at or throwing
  something at Russell: should he flinch or react for everyone, as he
  does for the host's player? And who gets the geiger achievement, each
  player for their own counter?

His drone, `scanner_russell` (`generic_actor`, `scanner_cit_tech.vmdl`),
is made by `spawner_scanner` with `bChoreoDroneEscort` and
`ForceLookAtTarget(!player)`: it faces the player while it escorts
Alyx, carries the headset and fires its beam particles. **Question:**
whom does the drone face and escort with two players, the host's player
in every game, or each game its own?

- **Built:** partly built: his puppet plays the host's sequences (HM-120)
  and his scenes are cues (HM-51); a client's touches, waves and throws
  don't reach his triggers (they fire for each game's own hands, and nothing
  sends them), and his drone faces the host's player.

#### Eli (`generic_actor`, `a1_intro_world` and `a2_train_yard`)

- **`a1_intro_world`:** `eli` (`eli.vmdl`), made by a template at the end
  of the chapter with the hallway soldiers and scanner, posed by
  `ss_hallway`. The soldiers and scanner turn to `!player`
  (`ForceLookAtTarget`); Eli doesn't.
- **`a2_train_yard`:** `eli` with `eli_rescue_hanging_debris` and
  `combine_memory_device`, in the rescue: 8 scenes, `bEliRescueScene`,
  shown and hidden with `Alpha`, `DisableTeleportBuffer` when made. The
  rescue moves on by the player: `eli_pod_look_trigger` (a
  `trigger_look`: the player looking at the pod), `eli_rescue_*`
  `trigger_once`s (the player's place), a gunshot (a game event resumes
  `eli_rescue_4`), and a looping hanging line with random picks
  (`eli_hanging_loop_counter`, a `logic_case`) while the player waits.
- **Toward the player:** he talks to Alyx and waits for her; nothing he
  does aims at a player's place.
- **Need:** Shared, host decides.
- **Question:** which player's look at the pod and which player's shot
  move the rescue on (the `trigger_look` and game event Questions under
  "Triggers and player checks" and `logic_gameevent_listener`)?
- **Built:** partly built: shared as a scene puppet (HM-120), his scenes as
  cues (HM-51); the look at the pod and the rescue's triggers count any
  player (HM-48, HM-30), but the gunshot that resumes `eli_rescue_4` is the
  host's player's only (`logic_gameevent_listener`).

#### The vortigaunt (`generic_actor`, `a2_hideout` and `a2_train_yard`)

- **`a2_hideout`:** `vortigaunt` (`vortigaunt_tunnels.vmdl`, damage filter
  `filter_dmg_vort`). The player rings the bell (`bell`, a
  `prop_animinteractable`: `OnCompletionA_Forward`) to start
  `relay_start_greeting`: the greeting scene, the room's lights, and
  `point_player_speak` silencing the player's own lines until the scene
  ends. Then the card show (`ss_cardshow`, `bLockRightHand`), cooking
  (a headcrab gland parented to his hand, `bAimArm`), `bCardshowPreIdle`,
  `b_InHideoutScene`, and random exit nags (`timer_exit_nags`,
  `case_exit_nags`: `lcs_exit_nag_01` to `05`) while the player stays.
  A thrown object at him (`trigger_phys_flinch`, off until the card show)
  sets `bFlinch`. `trigger_player_jumpdown` removes him when the player
  drops out. `LookAtIgnoreHands`, `DisableRandomLookAts`.
- **The sustenance pair** (HM-191): `template_vortigaunt_sustenance` makes
  `vortigaunt_sustenance` and `headcrab_sustenance` (a headcrab prop
  actor); `ss_part05`'s `OnScriptEvent01` sets the headcrab's health to
  0, and `lcs_northernstar_crab_toss`'s `OnCanceled` removes both. The
  chapter 2 run finds both dead in the host's game and still there in the
  client's (HM-191, open in P-2).
- **`a2_train_yard`:** `vortigaunt` (damage filter `no_damage`), shown
  and hidden by relays (`Alpha` 255 and 0) in the rescue, with its blast
  effect (`vort_blast_fx`).
- **Toward the player:** talks to Alyx, shows her the cards, waits and
  nags while she stays; the map checks the player's hand on the bell,
  a thrown object, and the player's place (the drop out).
- **Need:** Shared, host decides; the bell is a player's grab (Shared, a
  player causes it, `prop_animinteractable`).
- **Question:** the greeting silences "the player": with two players,
  should it silence both players' own lines (`point_player_speak`,
  "The player's own systems")?
- **Built:** partly built: shared as a scene puppet (HM-120), the bell as a
  handle (HM-33), his scenes as cues (HM-51); the sustenance pair stay in a
  client's game (HM-191, open).

#### The snark (`generic_actor`, `a1_intro_world`)

`snark` (`snark.vmdl`) in a jar in the apartment, driven only by six
`trigger_multiple`s around it: tapping the glass (`trigger_tapglass`,
the player's hands: `filter_glasstap`, `hl_prop_vr_hand`) sets
`b_glass_tap`; food dropped in (`trigger_cantouch`, `filter_dogfood`)
and the player near it set `b_hungry`, `b_sleeping` and
`ForceLookAtTarget(!player)`, `DisableRandomLookAts`. Feeding it is an
achievement (`achievement_snark`, under `logic_achievement`).

- **Toward the player:** it watches the player and reacts to a hand on
  the glass and to food.
- **Need:** Shared, host decides (its graph's state); a client's tap or
  food is a request if it should count.
- **Question:** the snark watches `!player`, the host's player: whom
  should it watch in each game, and does a client's tap wake it for
  everyone?
- **Built:** partly built: HM-361: a client's game keeps its own snark,
  drawn and awake (the HM-120 puppet stood upright beside the hidden copy
  and can't run the snark's graph), and its triggers' inputs to it (asleep,
  awake, tapped, fed, the forced look) are story cues from the host's game,
  so feeding it in either game shows in every game. Its triggers run in the
  host's game, where only the host's player's hands pass the hand filters,
  so a client's tap isn't known to count (not tried); in each game it looks
  at that game's own player.

#### Background walkers, scene cops and scanners (`npc_furniture`, `generic_actor`)

The distant crowd and the Combine in the batch's scenes: 27 walkers and
bikers (`npc_furniture` with `background_citizen_male_01.vmdl` and
`background_citizen_female.vmdl`), 14 metrocops (`metrocop_choreo.vmdl`,
with stunsticks), 15 scanners, and soldiers for scenes (`generic_actor`,
17). All are on scripted sequences with no AI. In `a1_intro_world` the
damage filter `prevent_entity_damage_by_player` is on the 27 walkers and
bikers, their 5 bikes, 7 scanners, 4 pigeons and a metrocop, so a
player's shot never touches them. Toward the player: the hallway soldier
and scanner turn to `ForceLookAtTarget(!player)` at the end of chapter
1, where a sequence's script event stuns the player
(`relay_stun_player`). They are covered as `npc_furniture` and
`generic_actor`; what is new here is the look at `!player` (the
Question under the citizens and the snark).

- **Built:** partly built: shared as scene puppets (HM-120); chapter 1's
  striders and flybys still don't play the host's animations in a client's
  game (HM-184, open).

#### Pigeons (`prop_dynamic`, `npc_furniture`, `xen_flora_animatedmover`)

- **First in:** `a1_intro_world`; in the batch 35 `prop_dynamic`
  pigeons (`pigeon_prop.vmdl`: 11 in `a1_intro_world`, 24 in
  `a1_intro_world_2`), 4 `npc_furniture` pigeons (`citizen_pigeon_*`,
  `pigeon.vmdl`, damage filter `prevent_entity_damage_by_player`), 12
  flying on paths (`xen_flora_animatedmover`, `pigeon_simple.vmdl`), and
  particle birds (`particles_birds_evade_dropship`).
- **State:** idling, flying off (a scattering sequence such as
  `intro_world_beer_garden_c` or `intro_world_1_balcony_e_relative`), or
  gone.
- **Changed by:** map logic, set off by the player: `trigger_once` (41
  inputs: walking near), `trigger_look` (10: looking at them), the
  player's hands at the basement window (`@filter_hands`), a thrown object
  (a physics trigger), Olga's window scene (`OnTrigger4`), a door, the
  bread on the table (`pigeon_bread`: `EnableMotion` and a template's
  physics explosion), and a gunshot in `a1_intro_world_2`
  (`13948_pigeon_gunshot_*` relays); each sets the flying sequence and
  removes the pigeon 4.5 to 8.2 s later (`Kill` 22 and 8).
- **Toward the player:** they scatter from the player's place, look,
  hands, throws and shots; nothing follows a player.
- **Alone:** no. The scatter is host-only logic on a `prop_dynamic`
  (sequence, then gone); only their idle loops and the flocks on paths
  are each game's own (the leftovers rules: "idle loops out of phase",
  "scenery on each game's clock").
- **Need:** the scatter Shared, host decides (sequence and removal, as
  `prop_dynamic`); idles and flocks each game alone.
- **Question:** pigeons scattering for one player: should a client's
  player walking near, looking at or shooting near the pigeons scatter
  them for everyone (a request to the host), or only the host's player
  (today's triggers), or each game's pigeons for its own player (each
  game alone, so they differ)?
- **Built:** partly built: a pigeon's removal is the host's (`prop_dynamic`
  in `SHARED` in hlamp_world.lua) and the `npc_furniture` ones are scene
  puppets (HM-120); the scatter sequence a relay sets on a `prop_dynamic`
  pigeon isn't sent, so in a client's game it goes without flying off. Idles
  and flocks need nothing.

#### Cats and rats (`prop_dynamic`, `xen_flora_animatedmover`)

- **Cats:** 6 `prop_dynamic` cats in `a1_intro_world`'s apartments
  (`cl_apt_*`, idle loops) and `cat_startle`, which leaps off its chair
  (`anim_helper_cat_chair`), fades (`Alpha(0)` at 2.8 s) and goes (6 s)
  when a physics-only `trigger_multiple` beside it fires: the chair or
  another object moved into it, by the player's hands; 2 cats walk on
  paths (`xen_flora_animatedmover`, one in each chapter 1 map).
- **Rats:** 8 `prop_dynamic` rats in `a2_quarantine_entrance`
  (`rat.vmdl`), each run off by the player: `trigger_once` (9),
  `trigger_look` (16), a shot near them (`trigger_detect_bullet_fire`,
  23) or a break (`func_breakable`, 7: the crate or bag they hide
  behind), with a sound, then removed. Dead rats are `prop_ragdoll`s
  (`rat_corpse.vmdl`).
- **Toward the player:** both flee the player (place, look, shot, an
  object the player moves) by map logic, never by AI.
- **Need:** as the pigeons: the startle Shared, host decides; idles and
  path walks each game alone.
- **Question:** the pigeons' question, for the cat and the rats.
- **Built:** partly built: as the pigeons: removal is the host's, the
  startle and the run aren't sent; idles and path walks need nothing.

### Things a player touches (HM-273)

Props, doors, handles and wheels, buttons, items and weapons, puzzles, the
constraints that hold touched things, and breakables. Ladders and climbs
are traversal triggers (under "Triggers and player checks"); the player's
own inventory, health and ammo counts are under "The player's own systems".

**Evidence used.** Counts, models, key values and output wiring come from
the eight maps' entity lumps, templates included (`tools/inventory.py`'s
reader, run on 2026-12-14): "map data" below. "Random logic" is
[chapter.md](chapter.md), "Random map logic (HM-63)": a client's game
removes its random pickers and only the host's picks. "Leftovers" are the
m1 compare's differences no rule covers, in [P-7.md](../projects/P-7.md),
"What is meant to differ (HM-270)". The general rule behind most *Alone*
lines: a client's game doesn't run the story (host-only logic: relays,
triggers, templates and random pickers are the host's, [Shared
world](../systems/shared-world.md)), so anything map logic changes stays
the same alone only if nothing but the map's start decides it.

#### `prop_physics`, `prop_physics_override`

- **First in:** `a1_intro_world` (270 `prop_physics`, 16 `_override`);
  every map of the batch, 2,092 `prop_physics` in all, 452 in
  `a2_headcrabs_tunnel`. The most common models are explosive jerricans
  (63) and explosive oil drums (56), bottles, barrels and drums.
  `prop_physics_override`'s 13 `button_1_pusher`s are moving parts of
  buttons that `logic_branch`es animate (`SetAnimation`, 26 inputs); its
  others are tap handles, car trunks and a gate lock.
- **State:** place and angles, moving or at rest, who holds it, whole or
  broken (gibs), its skin and body group (`Skin`, `SetBodyGroup` from map
  logic), whether it can be picked up (`EnablePickup`, `DisablePickup`),
  motion on or off. Explosives also have health and a fuse once lit.
- **Changed by:** a player's hands (grab, glove pull, throw, push), any
  physics touch (enemies, other props, a door), damage (shots, explosions,
  enemies), map logic (49 relays, 19 `logic_case`s, 12 `trigger_multiple`s
  send `Break`, `Wake`, `EnableMotion`, `Kill`, `SetNavIgnore`). Their
  outputs drive logic: `OnBreak` 78, `OnTakeDamage` 72, `OnHealthChanged`
  89, `OnPlayerPickup` 6.
- **Alone:** no. Leftovers: about 170 unnamed `prop_physics` in chapter 1
  and 96 in chapter 2 that one game has and the other doesn't, or that sit
  at different places; physics settles differently from the smallest push.
  Damage outputs feed random pickers (`a2_pistol`'s nailed boards:
  `OnTakeDamage` to a `logic_case` `PickRandom`, random logic), so even the
  same hit can end differently. Also in the leftovers, not explained yet:
  303 (chapter 1) and 409 (chapter 2) props drawn at alpha 127 in the
  host's game and 112 in the client's, from the map's start.
- **Need:** Shared, a player causes it (a grab, throw or hit is a request;
  the holder simulates, rest is the truth), host decides breaks and map
  logic's changes. The physics model already chosen is in
  [puzzles-and-physics.md](puzzles-and-physics.md), "Physics objects" and
  "Recommendation for HM-31"; damage that drives logic follows
  [chapter.md](chapter.md), "Damage and constraint breaks (HM-72)".
- **Question:** two players grab the same prop at once (one wins by the
  ownership epoch today); should one player be able to pull a prop out of
  the other's hand?
- **Built:** built: a grab, pull or throw claims the prop with an epoch and
  the holder's game moves it, rest is the truth, a held prop rides the
  avatar's hand (HM-31, crates/net/src/props.rs); breaks and damage that
  drive logic are the host's (HM-72, `MAP_KEYS.damage`), and so are random
  pickers (HM-63). Two hands on one prop: the first claim wins.

#### `func_physbox`

- **First in:** `a1_intro_world` (`scanner_physics`), 16 in the batch, 7
  of them parented; `a2_hideout`'s `blocker_cardboard_cage`.
- **State:** as a physics prop: place, moving or at rest, whole or broken.
- **Changed by:** hands and physics; map logic (`EnableMotion`, `Wake`,
  `Kill` from relays and a `trigger_once`). None has health in its map, so
  only a knock or damage breaks one.
- **Alone:** no: [chapter.md](chapter.md), "Looks, crates and the
  cardboard cage (HM-48)": a shove broke the client's cage in 2 of 3 runs
  while the host's stayed whole.
- **Need:** Shared, a player causes it (as `prop_physics`); a break by
  anything but a player is the host's.
- **Built:** built: as `prop_physics` (HM-31, `is_prop` in
  crates/net/src/props.rs); HM-48 fixed the cardboard cage a shove broke in
  one game.

#### `prop_ragdoll`

- **First in:** `a1_intro_world` (4); 153 in the batch, most in
  `a2_headcrabs_tunnel` (46) and `a2_hideout` (31): headcrabs (42), zombies
  (24), Combine soldiers (19), hazmat workers (12), hanging headcrabs, and
  5 cardboard boxes. Bodies placed by the map, not enemies that died.
- **State:** each bone's place (the body's pose), whether it exists.
  Several hold things: `info_constraint_anchor`s on the hanging shotgun
  zombie, the flashlight body and `a2_drainage`'s hanging bodies tie the
  shotgun, the flashlight and the bodies themselves to the world.
- **Changed by:** physics (a player's touch, a shot, an explosion, an
  enemy), map logic (`Kill` 3 times), and a held item's constraint
  breaking (the shotgun's `OnPlayerPickup` breaks the zombie's hand
  constraint).
- **Alone:** no once touched: a ragdoll's pose follows every knock.
  Leftovers: "ragdolls in one game only (`dead_zombie_at_train_doors`)".
  Untouched, each game loads the same pose.
- **Need:** Needs a decision. Its existence and the constraints holding it
  are the host's; its pose changes play only where it holds something.
- **Question:** share the pose of every body a player knocks (cost: many
  bones at the prop budget), or only bodies that hold an item or hang from
  a constraint, letting the rest settle in each game?
- **Built:** partly built: listed with the shared classes, so a map body's
  removal is the host's, but its pose isn't sent and every game keeps its
  own new ragdolls (`spawn_shared` in crates/net/src/digest.rs; HM-32,
  HM-45). The decision is open.

#### `prop_door_rotating_physics`

- **First in:** `a1_intro_world` (11); 51 in the batch, 18 in
  `a1_intro_world_2`: industrial and apartment doors, chain-link gates,
  street gates, padlock doors, `@intro_door`, `headcrab_door`,
  `coup_gate`.
- **State:** its angle (open, shut, anywhere between), latched or not,
  locked or not. A script can't read any of it except the angle
  ([chapter.md](chapter.md), "Doors, buttons and triggers (HM-30)").
- **Changed by:** a player's hand (it swings by physics; hand poses send
  `InteractStart`, `InteractStop` from 16 `prop_handpose`s), a push from
  anything physical, map logic (`Unlock` 14, `DisableLatch` 10,
  `OpenAwayFrom` 8, `Lock` 7, `Open` 6, `Close` 5, from 34 relays, 5
  `logic_auto`s and 4 scripted sequences). A few fire outputs
  (`OnFullyOpen` 4, `coup_gate`'s `_OnOpen`).
- **Alone:** no. The logic that unlocks and opens doors is host-only, and
  a hand-swung door's angle is physics. HM-30's runs (chapter.md) showed a
  locked door ignores `Open` and an open one ignores `Open` again, so a
  game that missed a step stays wrong.
- **Need:** Shared, a player causes it (a swing; the host decides locks
  and the map's opens).
- **Question:** two players push the same door from opposite sides: whose
  push wins, and does the other's hand feel the door stop?
- **Built:** built (HM-30; `DOORS` in hlamp_world.lua): open, shut, locked
  and where it rests are the host's, and a client's swing is a request;
  HM-122 fixed a door left 30 degrees apart. Two players pushing one door:
  not tried.

#### `func_door_rotating`

- **First in:** `a2_hideout` (`rotator_door`, turned by the game's own
  `rotate_arbitrary.lua`); `a2_train_yard`'s `exit_platform_rotating` and
  `exit_bridge_rotating` (the bridge parented to the platform).
- **State:** angle, opening or shut.
- **Changed by:** map logic only: `Open` 3, `Close` 1, `SetSpeed` 2, all
  from relays. No player touches it.
- **Alone:** yes once opened the same way, but the relays that open it are
  host-only, and `rotator_door`'s script runs in each game (random logic:
  the script isn't random).
- **Need:** Shared, host decides.
- **Built:** built (HM-30: `func_door` in `DOORS` and `SHARED`): its state
  is the host's.

#### `prop_animinteractable`

- **First in:** `a1_intro_world` (4); 24 in the batch: hand-crank wheels
  (6), the train car doors (4), train yard lever handles, roller doors, the
  vortigaunt's bell and `alyxdoor_door`.
- **State:** how far it is turned or pulled (its completion, 0 to 1), on
  which way, locked or not, enabled, and whether it springs back
  (`returntocompletion`: 12 of 24).
- **Changed by:** a player's hand (turn, pull); map logic (`Unlock` 14,
  `Lock` 11, `Disable` 4, `PlayAnimation` 3, `SetCompletionValue`); another
  interactable or a constraint (12 inputs from other interactables, 8 from
  `phys_constraint`s). Its outputs drive the world: `Position` (17) moves
  a roller door as it turns, `OnCompletionA_Forward` (12) and the other
  completions run the puzzle's logic.
- **Alone:** no: only the turning player's game sees the hand's turn; the
  rest is host-only logic. Leftovers: "the train car doors open in one
  game only".
- **Need:** Shared, a player causes it (a turn). Wheels:
  [puzzles-and-physics.md](puzzles-and-physics.md), "Hand-crank wheels".
- **Question:** two players grab the same wheel or lever: do both turn it,
  does the second hand slip, or is it one player's until let go?
- **Built:** built (HM-33, HM-47, HM-116, HM-117): a client's turn is a
  request and the host's position reaches every game. Two hands on one
  wheel: no ownership yet (HM-240, open); `a2_hideout`'s roller door ends at
  another height (HM-238, open).

#### `func_physical_button`

- **First in:** `a1_intro_world` (13), `a1_intro_world_2` (1),
  `a2_hideout` (16: the winch panel).
- **State:** pushed in or out, locked or not.
- **Changed by:** a player's finger (a physical press), map logic (`Lock`,
  `Unlock`). Its `OnIn` (48 outputs) drives counters, branches and lights.
- **Alone:** no: a press is one player's, and the counters it feeds are
  host-only logic. [puzzles-and-physics.md](puzzles-and-physics.md),
  "Winch button panel": `PressIn` and `SetPosition` don't move a button,
  so another game can replay its `OnIn` but not show it going in.
- **Need:** Shared, a player causes it (the press, replayed in order).
- **Built:** built (HM-30's press replay, `PRESS` in hlamp_world.lua;
  HM-33's winch buttons); the other game sees the result, not the button
  going in.

#### `prop_handpose`

- **First in:** `a1_intro_world` (51); 133 in the batch, 62 parented to
  what they sit on: grab poles (69), pointing (47), box grabs, flat palms,
  knobs.
- **State:** where a hand would be posed, enabled or not; whether a hand is
  posed on it now.
- **Changed by:** a player's hand (`OnHandPosed` 64, `OnHandUnPosed` 25,
  wired to door `InteractStart`, tap `use`, prop `use`); map logic
  (`Enable` 12, `Disable` 10, mostly from `logic_branch`es).
- **Alone:** no: a pose is one player's hand, and its outputs act on
  shared things (map data: door `InteractStart`, prop `use`).
- **Need:** Per player for the pose itself (the hand is that player's);
  its outputs are Shared, a player causes it.
- **Question:** both players pose a hand on the same handle: does the
  second `OnHandPosed` fire, and should its output run twice?
- **Built:** not built: not in `SHARED` in hlamp_world.lua, so a client's
  pose fires its outputs in its own game only (HM-33 shares wheels and
  handles, `prop_animinteractable`, not this class).

#### `point_grabbable`

- **First in:** `a1_intro_world`, once: `205_2724_grabcam`, the grabbable
  camera spot campaign.md names.
- **State:** held by a hand or not.
- **Changed by:** a player's hand only; it has no outputs and nothing
  sends it inputs (map data).
- **Alone:** no: the `point_aimat` beside it turns the tripod camera
  toward a target riding it (map data; probe in HM-361: moving it turned
  the camera).
- **Need:** Shared, a player causes it (where the camera points).
- **Built:** built (HM-361): a puzzle of kind `aim` when a `point_aimat` is
  within 64 units: the aimer's yaw is shared as a handle's turn, set by
  turning the grab point about the aimer; the pitch isn't shared.

#### `func_dry_erase_board`, `prop_dry_erase_marker`

- **First in:** `a1_intro_world` (21 boards, 11 markers: 9 pens and 2
  erasers, which are this class with the eraser model
  `dry_erase_eraser.vmdl`), one board and two pens in `a1_intro_world_2`.
  None is named or wired (map data, HM-359).
- **State:** the strokes drawn on a board; a marker's or eraser's place.
- **Changed by:** a player drawing or erasing with a held marker; the
  marker moves as a physics prop.
- **Alone:** no: each game has only its own player's strokes. Leftovers:
  "a dry-erase marker settling differently".
- **Need:** markers and erasers Shared, a player causes it (as props);
  the drawings Need a decision.
- **Question:** should one player's drawing show on the other's board
  (send each stroke), or does each game keep its own?
- **Built:** partly built: HM-358 shares the markers, pens and erasers
  alike (`prop_dry_erase_marker` in `SHARED`), as physics props, riding
  the holder's avatar hand at the place measured in it; the
  drawings aren't sent, each game keeps its own player's strokes (whether a
  marker riding another player's hand draws in this game is to be seen in
  VR).

#### `prop_russell_headset`

- **First in:** `a1_intro_world_2`: `russell_headset`, twice (map and
  template), parented to `scanner_russell`.
- **State:** on Russell's scanner, held, or put on; gone once worn.
- **Changed by:** a player's hand and head (`OnPlayerPickup`,
  `OnPlayerUse`, `OnPutOnHeadset` to `relay_put_on_headphones`); map logic
  (`Kill` 3, `EnablePickup`).
- **Alone:** no: putting it on starts the host's story relay; the
  leftovers list Russell's headset among things the host's logic makes that
  the client's game lacks.
- **Need:** Needs a decision.
- **Question:** there is one headset and two players: does the first
  player to put it on move the story on for both, and does the other get a
  headset (Russell's voice) of their own?
- **Built:** not built: not in `SHARED` in hlamp_world.lua; only the host's
  player can put it on and move the story on ([campaign.md](campaign.md),
  "Things a player without VR can't do", HM-93).

#### `hlvr_weapon_energygun`

- **First in:** `a1_intro_world_2`, once: `weapon_pistol_fakefire`,
  parented to the pistol on the table, made from a template; relays send it
  `ForceFire`, `SetBodyGroup` and `Kill`.
- **State:** a scripted shot and its look.
- **Changed by:** map logic only.
- **Alone:** no: map data shows only relays and a template drive it, and
  those are host-only logic.
- **Need:** Shared, host decides.
- **Built:** not built: not in `SHARED` in hlamp_world.lua; the fake shot,
  its look and its removal happen in the host's game only.

#### `item_hlvr_weapon_energygun`, `item_hlvr_weapon_shotgun`

- **First in:** the pistol, `a1_intro_world_2` (`weapon_pistol`); the
  shotgun, `a2_headcrabs_tunnel` (`12712_intro_shotgun`, in a hanging
  zombie's hand).
- **State:** lying in the world or taken.
- **Changed by:** a player's pickup or glove pull. `OnPlayerPickup` stops
  Russell's nags and enables the equip listener (pistol); for the shotgun
  it starts music and timers and breaks the zombie's hand constraint;
  `OnGlovePulled` makes the zombie speak.
- **Alone:** no: the pickup is one player's, and its outputs run host-only
  logic (map data, above).
- **Need:** Shared, a player causes it (the pickup); having the weapon is
  Per player.
- **Question:** one weapon, two players: campaign.md records the choice
  made in HM-91 (whoever picks it up, every player gets it). Kept here as
  the rule for later weapons unless the user changes it.
- **Built:** built (HM-91, HM-111; `S.WEAPON` in hlamp_items.lua): a pickup
  is gone for everyone and every player is given the weapon; a player who
  joins after it was found may miss it ([player guide](../guide.md), "Known
  limits").

#### `item_hlvr_clip_energygun`, `item_hlvr_clip_shotgun_single`, `item_hlvr_clip_shotgun_multiple`

- **First in:** pistol clips, `a1_intro_world_2` (5, `interactas
  intro_clip`), 96 in the batch; shotgun shells, single (20) and multiple
  (7), `a2_headcrabs_tunnel`.
- **State:** lying in the world, held, or taken into a player's ammo.
- **Changed by:** a player's hand or glove (`OnPlayerPickup`, 24 wired on
  pistol clips); physics; templates (out-of-ammo hints `ForceSpawn` ammo
  near the player, random logic).
- **Alone:** no: a pickup is one player's; the out-of-ammo templates are
  random pickers that only the host keeps (random logic).
- **Need:** the item Shared, a player causes it; the ammo it gives Per
  player.
- **Question:** a clip one player takes is gone for both. Should ammo
  work like resin with `--resin everyone` (each player gets it), or stay
  first come?
- **Built:** built for the item (`item_` in `SHARED` in hlamp_world.lua,
  HM-31) and the ammo (the taker's); whether ammo should work like resin is
  the open Question.

#### `item_hlvr_grenade_frag`

- **First in:** `a1_intro_world_2`, once: `van_grenade`, made from a
  template and parented by relays (`ArmGrenade`, `SetParent`,
  `SetParentAttachment`); its `OnExplode` triggers `van_crash_relay`.
- **State:** where it is, armed, exploded.
- **Changed by:** map logic (the van scene).
- **Alone:** no: its template and relays are host-only; the leftovers list
  the van crash scene (462 differences).
- **Need:** Shared, host decides. Grenades a player carries and throws come
  later and go under the player's own systems and enemies.
- **Built:** built (HM-113; the van's grenades, HM-108; `item_` in `SHARED`
  in hlamp_world.lua).

#### `item_healthvial`, `item_hlvr_health_station_vial`, `item_healthcharger`

- **First in:** health pens (`item_healthvial`), `a2_pistol` (2), 8 in the
  batch; the station's vials, `a2_pistol`, 6; health stations,
  `a2_quarantine_entrance`, 10 in the batch.
- **State:** a pen or vial's place or gone; a station open or shut, ready
  or not, healing a player or not.
- **Changed by:** a player (pick up a pen and use it, put a vial in, put a
  hand in a station). Station outputs drive radio lines and a hint
  (`OnHealingPlayerStart`, `OnHealingPlayerStop`, `OnStationOpenReady`,
  `OnStationOpenNotReady`); crates drop pens.
- **Alone:** no for pens and vials (a player takes them). Healing is each
  player's own: [puzzles-and-physics.md](puzzles-and-physics.md) lists
  health stations as per player.
- **Need:** pens and vials Shared, a player causes it; healing Per
  player; the station's own state (open, vials in it) Needs a decision.
- **Question:** one station, two players: does a vial one player puts in
  heal only them, and does the station's look follow whoever uses it?
- **Built:** partly built: pens and vials are shared items (`item_`, HM-31)
  and healing is each player's own; the station's own state (open, vials in
  it) isn't shared, only its radio line plays for the player who uses it
  (`S.CUE_OWN` in hlamp_story.lua).

#### `item_hlvr_crafting_currency_small`

- **First in:** `a2_quarantine_entrance` (17); 78 in the batch.
- **State:** lying in the world, held, or stored.
- **Changed by:** a player storing it in the backpack; physics.
- **Alone:** no: storing is one player's (map data: no wiring, so only
  the player's hand changes it).
- **Need:** the item Shared, a player causes it; the count Per player,
  by the rule in [Shared world](../systems/shared-world.md), "Resin".
- **Built:** built (HM-43; crates/net/src/resin.rs).

#### `item_item_crate`

- **First in:** `a2_pistol` (5); 16 in the batch, 2 named; templates make
  some (`crate_ammo_second_car`).
- **State:** whole or broken; the items it drops (its `ItemClass`).
- **Changed by:** damage (a player's hit, a knock: a crate breaks at the
  lightest one), map templates.
- **Alone:** no: [chapter.md](chapter.md), "Looks, crates and the
  cardboard cage (HM-48)": a client's zombie puppet knocked one apart in
  that game only.
- **Need:** Shared, a player causes it (the break); what drops is the
  host's.
- **Built:** built (HM-48: `MAP_KEYS.crates` gives a client's crate the
  host's contents; the break as a prop's, HM-31).

#### `func_breakable`, `func_shatterglass`

- **First in:** `func_breakable`, `a2_quarantine_entrance` (2 rat
  triggers), `a2_drainage` (3, the hanging bodies' pieces); glass,
  `a2_pistol` (85 panes), 104 in the batch.
- **State:** whole or broken; for glass, which part is broken.
- **Changed by:** damage (health 1), shots, thrown things. The
  breakables' `OnBreak` and `OnHealthChanged` kill a rat scene and break
  the hanging bodies' constraints; glass gets `Kill` 6 and `Hit` from map
  logic, and fires `OnBroken` once.
- **Alone:** no: a break happens in the game that saw the hit. Shards are
  each game's own: [puzzles-and-physics.md](puzzles-and-physics.md),
  "Breakables", and the `class:shatterglass_shard` rule (976 lines in
  chapter 2, P-7.md).
- **Need:** the break Shared, a player causes it; the shards Each game
  alone.
- **Built:** built: a client's break is a request and the host's break
  reaches every game (HM-30, HM-72's damage rule, `MAP_KEYS.damage`); the
  shards are each game's own (HM-45).

#### `phys_hinge_local`, `phys_slideconstraint`, `phys_ballsocket`, `phys_constraint`, `phys_hinge`, `phys_ragdollconstraint`, `phys_genericconstraint`, `phys_lengthconstraint`, `phys_spring`, `info_constraint_anchor`

- **First in:** `phys_hinge_local` and `phys_slideconstraint` in
  `a1_intro_world` (128 and 32 in the batch: lids, flaps, drawers, sliding
  panels, the toilet handle); `phys_ballsocket`
  (`carousel_ballsocket`), `phys_constraint`, `phys_hinge` and
  `phys_ragdollconstraint` in `a1_intro_world_2`; `phys_spring` in
  `a2_quarantine_entrance`; `phys_genericconstraint` in `a2_pistol` (97:
  nails and boards); `phys_lengthconstraint` in `a2_hideout`
  (`eye_door_length_constraint`); `info_constraint_anchor` in
  `a2_headcrabs_tunnel` (7, parented to hanging bodies).
- **State:** holding or broken, and what it lets move: a hinge's angle and
  its motor, a slide's place.
- **Changed by:** force past its limit (a pull, a shot, an explosion), map
  logic (`Break` 228 to generic constraints, 39 to local hinges, 14 to
  welds; motors: `SetMotorTargetVelocity`, `TurnMotorTargetAngleOn`;
  `TurnOn`; a slide's `SetVelocity`). Breaks drive logic: `OnBreak` 304
  (generic) and 21 (`phys_constraint`); hinges' `NotifyMaxLimitReached` and
  `NotifyMinLimitReached` (15 each) chain to other hinges. Springs and
  anchors have no wiring.
- **Alone:** no: [chapter.md](chapter.md), "Damage and constraint breaks
  (HM-72)": a shove or a puppet broke a client's rebar constraint and that
  game ran the logic alone.
- **Need:** whether it holds: Shared, host decides (a player's break or
  pull is a request). What it holds follows that prop (tied props,
  [Shared world](../systems/shared-world.md), "Physics props").
- **Built:** built (HM-72, HM-79): tied props are never claimed, a swing is
  sent as where it settled, and only the host's `LOOSE` unties a client's
  copy (`MAP_KEYS.ties` in hlamp_world.lua).

#### `prop_welded_physics_target`, `prop_welded_physics_to_target`

- **First in:** `a2_hideout`, 80 of each: the cardboard pieces
  (`sp_vort_eye_barge*`, `sp_vort_eye_hall*`) that fly together into one
  picture when seen from the right spot; one relay sends `TurnOnWeld`.
- **State:** each piece's place: scattered, flying, or welded to its
  target.
- **Changed by:** map logic (`TurnOnWeld`), then physics pulling each
  piece to its target.
- **Alone:** no: P-7.md's floating-paper example: the host's pieces fly to
  their targets, the client's stay where the map put them (142 to 421
  units apart), one hall piece falls through the world in both games.
- **Need:** Shared, host decides.
- **Built:** not built: a client's pieces stay where the map put them
  (HM-267, open, from RQ-29).

#### `xen_foliage`

- **First in:** `a2_quarantine_entrance` (8), `a2_headcrabs_tunnel` (18):
  tentacles (21) and lamp plants (5). None is named or wired (map data).
- **State:** a plant's reaction (a lamp plant pulling in, a tentacle
  moving).
- **Changed by:** a player close by or touching it.
- **Alone:** no, in looks only: each game's plants react to its own
  player. Nothing reads them (map data: no outputs, no inputs).
- **Need:** Each game alone.
- **Built:** built: nothing to send.

#### `item_hlvr_prop_battery`

- **First in:** `a2_quarantine_entrance` (`battery_for_puzzle`), 4 in the
  batch; `a2_headcrabs_tunnel`'s is made at load near the armored headcrabs.
- **State:** place, held, or in a slot (the slot's trigger kills it:
  `KillHierarchy` from 6 `trigger_multiple`s).
- **Changed by:** a player carrying it, physics, the slot.
- **Alone:** no: carried by one player; map data shows the slot is a
  `trigger_multiple`, host-only logic.
- **Need:** Shared, a player causes it.
  [puzzles-and-physics.md](puzzles-and-physics.md), "Combine console".
- **Built:** built as a shared item (`item_` in `SHARED` in hlamp_world.lua,
  HM-31; the console, HM-33); its slot is a trigger in the host's game.
  `a2_quarantine_entrance`'s console relay can still be used up in a
  client's game (HM-239, open).

#### `item_combine_console`, `item_combine_tank_locker`, `item_hlvr_combine_console_tank`

- **First in:** the console, `a2_quarantine_entrance`
  (`17670_combine_console`) and `a2_train_yard`; tank lockers (6) and a
  console tank, `a2_train_yard`.
- **State:** the console's racks and tanks (`rack0_active` to
  `rack3_active`, `tank0_start_missing` to `tank3_start_missing`), its
  battery, open or done; a locker open or shut; a tank's place, held or in
  a rack.
- **Changed by:** players placing the battery and tanks and turning racks,
  then its hacking plug; outputs `OnCompleted` (8), `OnTankAdded`,
  `OnOpened`, `OnBatteryPlaced` run the map.
- **Alone:** no. Leftovers: "the quarantine console's doors and screens"
  differ, and `item_hlvr_combine_console_tank`'s cycle runs out of phase
  (34 lines).
- **Need:** Shared, a player causes it. [puzzles-and-physics.md](puzzles-and-physics.md),
  "Combine console".
- **Question:** two players working one console's racks at once.
- **Built:** built (HM-33: the console is a puzzle the host owns); its
  fire-once relay is sometimes used up in a client's game (HM-239, open).

#### `info_hlvr_holo_hacking_plug`, `info_hlvr_holo_hacking_spawn_target`

- **First in:** `a2_quarantine_entrance` (2 plugs, 6 spawn targets); 10
  plugs and 53 targets in the batch. Types: 0 sphere trace (lockers), 1
  point search (crafting stations, `a2_train_yard`'s console), 4 point
  match, 5 no puzzle ([campaign.md](campaign.md)).
- **State:** a plug: not hacked, hacking, hacked (`starthacked`: 1 of 10);
  the targets are where the hack's holograms appear.
- **Changed by:** a player with the multitool; map logic (`Disable` 6).
  `OnHackSuccess` (11) opens lockers, spawns ammo, opens doors.
- **Alone:** no: the hack is one player's, and its `OnHackSuccess` runs
  host-only logic (map data; [puzzles-and-physics.md](puzzles-and-physics.md),
  "Holo hacking plugs").
- **Need:** the plug's result Shared, a player causes it; the hack being
  played and its targets Per player. Plugs next to a crafting station are
  per player ([puzzles-and-physics.md](puzzles-and-physics.md), "Holo
  hacking plugs" and "Crafting station").
- **Question:** should the other player see the hack being played?
- **Built:** built (HM-33): the result is shared, the hack is played by one
  player; plugs next to a crafting station stay per player
  (`S.craftingStations` in hlamp_mechanisms.lua).

#### `info_hlvr_toner_port`, `info_hlvr_toner_path`, `info_hlvr_toner_path_node`, `info_hlvr_toner_junction`

- **First in:** `a2_quarantine_entrance` (1 port, 7 paths, 30 nodes, 4
  junctions); again in `a2_headcrabs_tunnel` and `a2_train_yard`.
- **State:** the port powered or not, each path on or off (`OnPowerOn` 26,
  `OnPowerOff` 14), each junction's turn (`junction_orientation`).
- **Changed by:** a player turning junctions with the multitool; map logic
  (`Enable`, `SetPortVisible`, `SetComplete` from triggers). Path nodes are
  fixed points (map data: no inputs).
- **Alone:** no: junction turns are one player's, and map data shows the
  paths' `OnPowerOn` and `OnPowerOff` (40) drive map logic.
- **Need:** port, paths and junctions Shared, a player causes it; nodes
  Each game alone. [puzzles-and-physics.md](puzzles-and-physics.md),
  "Multitool wire puzzle".
- **Built:** built (HM-33): a path's power is the host's state and a
  client's turn is a request (`REACH_PATH`).

#### `prop_hlvr_crafting_station`

- **First in:** `a2_pistol` (`7939_crafting_station`), one each in
  `a2_headcrabs_tunnel` and `a2_train_yard`.
- **State:** locked (until its plug is hacked) or open; an upgrade being
  made.
- **Changed by:** a player's hack and resin. `OnPlayerNear` starts a
  zombie scene in `a2_pistol`.
- **Alone:** no: [puzzles-and-physics.md](puzzles-and-physics.md),
  "Crafting station": the station reads its own plug, and firing the
  plug's `OnHackSuccess` in another game didn't unlock it (run p10); its
  `OnPlayerNear` wiring is host-only logic.
- **Need:** Per player ([puzzles-and-physics.md](puzzles-and-physics.md),
  "Crafting station"); `OnPlayerNear` Shared, host decides.
- **Question:** both players at one station at once.
- **Built:** built: each player upgrades in their own game ([player
  guide](../guide.md), "What stays each player's own"), its plug is per
  player (HM-33); `OnPlayerNear` runs in the host's game only.

#### `func_combine_barrier`

- **First in:** `a1_intro_world` (4); 13 in the batch, 3 of
  `a2_train_yard`'s unnamed; `a2_hideout`'s is the boiling water
  (`filter_boiling_water`).
- **State:** on or off (5 start off).
- **Changed by:** map logic only (`Enable` 9, `Disable` 9, all from
  relays).
- **Alone:** no: the relays are host-only, and a script can't read a
  fence's state ([campaign.md](campaign.md), "Puzzle and world kinds
  chapter 2 never had").
- **Need:** Shared, host decides.
- **Built:** built (HM-92: `MAP_KEYS.fences`; on or off is the host's).

#### `item_hlvr_headcrab_gland`

- **First in:** `a2_hideout`, 7: six `gland_01_kitchen`s and
  `pot_crab_heart`.
- **State:** place, held, squeezed.
- **Changed by:** a player's hand: `OnSqueezed` fires an achievement
  event; `pot_crab_heart`'s `OnPlayerPickup` breaks its constraint.
- **Alone:** no: a squeeze or pickup is one player's (map data: its only
  wiring is those two outputs).
- **Need:** the gland Shared, a player causes it; the achievement Per
  player (see "The player's own systems").
- **Built:** built: a shared item (`item_`, HM-31); achievements are off in
  a session (`logic_achievement`).

#### `item_hlvr_prop_flashlight`

- **First in:** `a2_headcrabs_tunnel`: `flashlight`, tied to a body
  (`flashlight_guy`).
- **State:** on the body, held, or on the player's hand; on or off.
- **Changed by:** a player's pickup or glove pull: `OnAttachedToHand` (10)
  clears its anchor, breaks the zombie's hand constraint, starts the pipe
  hallway and changes the player's lines.
- **Alone:** no: the pickup is one player's, and map data shows its
  `OnAttachedToHand` runs relays and breaks a constraint.
- **Need:** the pickup Shared, a player causes it; the light on a hand
  Per player.
- **Question:** one flashlight: does the second player get one too? The
  dark tunnel after it assumes the player has light.
- **Built:** partly built: the pickup is a shared item (`item_`, HM-31), but
  its `OnAttachedToHand` relays and constraint break run only when the
  host's player takes it; whether the second player gets one is the open
  Question.

#### `item_hlvr_prop_discovery`

- **First in:** `a2_hideout`, once, unnamed: a floppy disk.
- **State:** place, held.
- **Changed by:** a player's hand; physics. No wiring (map data).
- **Alone:** no once touched: a physics prop (leftovers: unnamed props at
  different places in each game).
- **Need:** Shared, a player causes it (as a prop).
- **Built:** built as a physics prop (`item_`, HM-31).

### Map logic and scripted machinery (HM-274)

Relays, timers, counters, branches, templates, trains and paths, movers,
choreographed scenes, scripted sequences, furniture and actors, and the
animated props the logic drives. Each map's one-off scripted entities are
in the inventory's `SCRIPTED` lines.

**Since HM-355** ([background-events.md](background-events.md)) what the
host's logic does to animated props, particles and sparks, wired lights,
`func_brush`, `func_rotating` and `env_shake`, and the 3D skyboxes' own
wiring, are story cues: the "not sent" and "not built" lines below for
those inputs are history. Parenting, trains and idle loops are as below.

**Evidence used.** As for the kinds above: "map data" is the eight maps'
entity lumps, templates included (`tools/inventory.py`'s reader, run on
2026-12-14; counts, key values and which classes send which inputs);
"random logic" is [chapter.md](chapter.md), "Random map logic (HM-63)";
"story cues" is [chapter.md](chapter.md), "Story cues (HM-51)", and
[Shared world](../systems/shared-world.md), "Story cues"
(`tools/storycues.py` names the cue classes: scenes, sounds, music,
speech, fades, `func_movelinear` and `trigger_teleport`); "leftovers" are
the m1 compare's differences in [P-7.md](../projects/P-7.md), "What is meant
to differ (HM-270)" and "The gate's second run (HM-265)". **Rule 4**
([chapter.md](chapter.md), "Doors, buttons and triggers (HM-30)"): a
client's game disables its `trigger_once`, `trigger_multiple`,
`trigger_look`, `trigger_autosave` and `trigger_changelevel`, and removes
its `logic_autosave`, makers, `point_template`s and random pickers. Its
other logic entities stay, but run only when something in that game fires
them: a `logic_auto` at load, a replayed button press (HM-30), a wheel's
`Position` output (HM-33), a story cue the host started (HM-51), the
game's own listeners and sound volumes. So the *Alone* line of most logic
is "no": what fires it runs in the host's game only.

#### `logic_relay`

- **First in:** `a1_intro_world` (112); 645 in the batch, 72 to 115 a map.
  The inventory's timed relays are the ones with a delayed output.
- **State:** enabled or disabled (`Disable` 111 times, `Enable` 31), and
  outputs still waiting on their delay (`CancelPending` 29). Nothing a
  player sees; it is the switchboard: 2,430 `OnTrigger` outputs.
- **Changed by:** map logic. `Trigger` comes from other relays (304),
  constraints breaking (171), `trigger_multiple` (91) and `trigger_once`
  (83), props' damage and break outputs (74), random cases (41), scenes
  (39), looks (31) and zombies' deaths (21). 10 fire `OnSpawn` at load.
- **Alone:** no. Almost everything that fires one is host-only logic
  (rule 4; constraint breaks since HM-72; random cases since HM-63), so a
  client's relay stays still while the host's runs. The leftovers show the
  result: particles, sparks, `func_brush` window blocks and Russell's
  headset that the host's relays make and the client's game lacks. A relay
  fired in both games (an `OnSpawn` one, one behind a replayed press) does
  the same in each.
- **Need:** Shared, host decides. It runs in the host's game; what it
  changes reaches everyone as the state of those entities, or as story
  cues.
- **Built:** built: a client's game doesn't run the story (rule 4, HM-30),
  and what the host's relays change reaches every game as state (HM-30,
  HM-33, HM-72) or cues (HM-51). What a relay changes in a class nothing
  shares (particles, sparks, `func_brush`) doesn't reach a client: see those
  entries.

#### `logic_auto`

- **First in:** `a1_intro_world` (12); in every map, 62 in the batch.
  Outputs: `OnMapSpawn` 97, `OnNewGame` 8, `OnMapTransition` 1.
- **State:** none after it fires.
- **Changed by:** the map loading.
- **Alone:** yes for what it sets once (fog, a branch's start value, a
  template disabled, the gloves' power `SetGrabbityGlovePowerLevel 0` on
  `!player` in both chapter 1 maps). No for what it starts that then runs
  on the game's own clock: `a2_quarantine_entrance`'s sends the train's
  mover `SetPosition 1` 1 s after load, so a game that loads later runs
  its train later (leftovers: `@traincar_movelinear` and the 23
  `train_arrival_props` about 1,490 units apart; RQ-28). Which output
  fires also depends on how the game arrived: `OnNewGame` (a fresh load,
  as a late joiner does) against `OnMapTransition` (a level change);
  `a2_quarantine_entrance`'s `OnNewGame` sets `!player`'s health to 48.
- **Need:** Each game alone for load-time setup. What it starts on a clock
  (a mover, a scene) is a story cue the host times (story cues' "At load"
  column: 18 in the campaign).
- **Built:** partly built: load-time setup runs in each game; a clocked
  start that is a story cue is reported by the host while it is still to
  come (`LOAD_CLASSES` in tools/storycues.py, HM-51). The opening train
  still runs ahead in the host's game (HM-266, open, from RQ-28).

#### `logic_branch`, `logic_branch_listener`, `logic_compare`, `math_counter`

- **First in:** `a1_intro_world` (31 branches, 6 compares, 9 counters);
  `logic_branch_listener` in `a1_intro_world_2` (`carousel_branch_listener`)
  and `a2_train_yard`. In the batch: 61 branches (48 start false), 2
  listeners, 6 compares (all `a1_intro_world`'s radio, `205_4130_station_*`
  min and max), 58 counters (most count to 2 or 3).
- **State:** a value nobody sees that decides later outputs: true or
  false, a number, all branches true.
- **Changed by:** buttons (`func_physical_button` 29 to branches, 18 to
  counters), hand poses (16), animated props' damage (20: the shootable
  car parts' counters), triggers (`trigger_multiple` 27 to counters),
  scenes (16), zombies' deaths (10), a wheel (`prop_animinteractable` sets
  the radio compares), the hands-up listener.
- **Alone:** no. Story cues: `a1_intro_world`'s elevator branch
  `205_8032_button_branch` is set only by the host's `elevator_trigger`,
  so the client's replayed button press found it false and its player
  never rode. HM-30: a client's press the host refuses has already moved
  that game's counters a step ahead.
- **Need:** Shared, host decides. Only the host's values count; a client's
  copies must never decide anything shared.
- **Built:** built: only the host's values decide (rule 4, HM-30); a press
  the host refuses can leave a client's counters a step ahead, and the
  desync repair only logs logic (HM-40).

#### `logic_case`

- **First in:** `a1_intro_world` (14); 66 in the batch.
- **State:** none of its own beyond a shuffle's order; it picks one of up
  to 8 outputs.
- **Changed by:** `PickRandomShuffle` (65) and `PickRandom` (26), from
  scripted sequences (29), timers (19), props' damage (19: the nailed
  boards), counters (12); `InValue` (14) picks by a value.
- **Alone:** no for the random ones (random logic: in `a2_pistol` a board
  broke in one game and fell in the other); an `InValue` case follows what
  sends it.
- **Need:** Shared, host decides: only the host's game picks; a client's
  player's hit that makes one pick is a request (random logic, `feed`).
- **Built:** built (HM-63: `RANDOM_LOGIC` in hlamp_world.lua removes a
  client's random pickers; a `feed` hit is a request).

#### `logic_timer`

- **First in:** `a1_intro_world` (9); 65 in the batch. 57 start disabled;
  41 use a random interval.
- **State:** on or off, time to the next `OnTimer` (143 outputs: nags,
  sparks, the train's shakes, walkers).
- **Changed by:** `Enable` and `Disable` from relays (87), scenes (27),
  triggers (27), the toner puzzle (9).
- **Alone:** no: random intervals differ in each game (random logic), and
  the rest are turned on by host-only logic, each on its own clock.
- **Need:** Shared, host decides: the host's timer; its results arrive as
  state and story cues.
- **Built:** built (HM-63: a client's random timers are removed; the rest
  run in the host's game and their results arrive as state and cues).

#### `logic_choreographed_scene`

- **First in:** `a1_intro_world` (35); 134 in the batch, in
  `a1_intro_world_2` (40), `a2_hideout` (28), `a2_train_yard` (30) and one
  in `a2_quarantine_entrance` (`vcd_arrival`).
- **State:** playing or not and where in it: its actors' lines, gestures
  and looks, and outputs at set moments (`OnStart` 33, `OnCompletion` 45,
  `OnTrigger1` to `13` about 150).
- **Changed by:** `Start` (133) and `Cancel` (48) from relays (93), random
  cases (42: the nags), `trigger_once` (35), looks, a picked-up pistol and
  Russell's headset.
- **Alone:** no. Story cues: before HM-51 a client's own trigger started
  `vcd_arrival` at its own moment; the host's `OnTrigger` outputs then
  stopped the train and turned the teleport on in the host's game only.
- **Need:** Shared, host decides: a story cue (the host starts it, every
  game plays it on its own entity), and its outputs run in the host's
  game only.
- **Question:** an actor that looks at or talks to "the player" (scenes
  such as `lcs_stair_crosser_player_lookat`,
  `lcs_window_olga_lookat_player`) turns to the host's player in the
  host's game. Whom should it face in a client's game: the host's avatar,
  or that game's own player?
- **Built:** built (HM-51: a scene is a story cue, `CUE_CLASSES` in
  tools/storycues.py); whom an actor faces is the open Question (today the
  host's player).

#### `scripted_sequence`, `aiscripted_schedule`

- **First in:** `scripted_sequence` in `a1_intro_world` (128 of the
  batch's 220); `aiscripted_schedule` in `a2_pistol` (`ss_room_headcrab`),
  30 in the batch (dark tunnel zombies, headcrab rushes, manhacks,
  soldiers).
- **State:** an actor's or enemy's scripted move and animation; a
  sequence's script events fire outputs (`OnScriptEvent01` to `08`, about
  100), `OnBeginSequence` 67, `OnEndSequence` 139.
- **Changed by:** `BeginSequence` (145) and `MoveToPosition` (45) from
  relays (64), templates (48), random cases (27), scenes (22), triggers and
  looks; `StartSchedule` (22).
- **Alone:** no. Only the host's actors and enemies follow them
  (leftovers rule: "orders only the host's enemies follow (rule 4)"). Their
  script events change other things in the host's game only: the street
  strider's `ss_strider_enters_street_to_welding_spot` sends
  `SetAnimation` to the `vfx_footstep_animated_object` props (cracked roof
  tiles and concrete) and starts their dust and debris, and the leftovers
  show those props' sequences differing (98 lines in chapter 1).
- **Need:** Shared, host decides. The pose goes out with the enemy or
  actor ([Shared world](../systems/shared-world.md), "Enemies"; "A scene
  puppet shows the host's scripted sequences only"); what its script
  events change must reach everyone as state or cues. Enemies in depth
  are HM-276 and HM-277.
- **Built:** partly built: the pose on an enemy, citizen or scene actor goes
  out with it (HM-55, HM-97, HM-120); what its script events change in other
  entities (the strider's footstep props) isn't sent.

#### `npc_furniture`, `generic_actor`, `ghost_speaker`

- **First in:** `a1_intro_world` (79 of the batch's 88 `npc_furniture`;
  10 `generic_actor`, 2 `ghost_speaker`); 58 `generic_actor`s in the batch,
  36 in `a1_intro_world_2`. Furniture: background citizens (27), scanners
  (15), metrocops (14), bikes, prisoner transports, pigeons, the
  construction striders, a dropship. Actors: Combine soldiers for scenes
  (17), Olga, Eli, the vortigaunt, scanners, `van_animation_prop` and the
  van's crew. `ghost_speaker`: `205_4130_handheld_radio` and
  `heist_monitors`, voices with no body, no wiring.
- **State:** place, animation (sequences, or an animation graph's
  parameters: `SetAnimGraphParameter` 116 times on actors), drawn or not
  (`Alpha`), skin, alive or gone (`Kill` 85 on furniture, 67 of them from
  sequences when a walker reaches its end). 9 actors fire `OnDeath`.
- **Changed by:** scripted sequences and scenes, relays and triggers (all
  host-only), templates that make them.
- **Alone:** no. The leftovers: chapter 1's flybys and striders (HM-184),
  puppets hundreds of units off their host actor (`scanner_04` 1,060,
  `citizen_talking_walker_01` 927), and `a1_intro_world_2`'s van crash
  (462 lines: `van_street_prop`, `van_animation_prop`, the driver and
  soldier). `ghost_speaker`: yes, it has no state; the scene speaking
  through it is the cue.
- **Need:** Shared, host decides (enemy sharing's scene kinds, `is_enemy`
  in [Shared world](../systems/shared-world.md)'s "Limits");
  `ghost_speaker` each game alone.
- **Built:** partly built: shared as scene kinds (HM-120); chapter 1's
  striders and flybys still don't play right in a client's game (HM-184,
  open), nor the strider scene's screens (HM-190, open) or the hideout's
  sustenance pair (HM-191, open). `ghost_speaker` needs nothing.

#### `prop_dynamic`, `prop_dynamic_override`

- **First in:** `a1_intro_world` (152 and 29); 422 and 262 in the batch,
  177 parented. Pigeons (35), the street's weeds and trees, the winch
  panel's 16 buttons, stunsticks, the van's 120 `van_street_prop` pieces,
  the 23 `train_arrival_props`, the tunnel blockers, elevator lights,
  console doors, `balcony_ladder`, the `vfx_footstep_animated_object`s.
- **State:** which animation and where in it, skin, body group, colour,
  drawn or not, parent, there or gone. 60 fire `OnTakeDamage`: the
  shootable cars' tyres, headlights, bonnets and grilles in
  `a1_intro_world`.
- **Changed by:** map logic: `SetAnimation` 202, `Skin` 80, `Kill` 51,
  `SetBodyGroup` 49, `SetDefaultAnimation` 22, `Color` 20, `SetParent`,
  from relays (245), branches (52), triggers (40), counters (28), random
  cases (22), looks (22), sequences' script events, and
  `trigger_detect_bullet_fire` (9: the rats). A player's shot on a
  damage-wired one.
- **Alone:** no where logic drives it. Leftovers: the van scene, the
  opening train's props, the footstep props, the stunsticks and batons
  loose in the client's game, `choreo_bottle` and `choreo_bread`, and
  `balcony_ladder`'s sequence (13 lines): `balcony_ladder_relay` (fired by
  `balcony_ladder_counter`, which a `trigger_once` and the end of a scanner
  scene count) plays its `drone_zap`, and its `OnAnimationDone` turns on
  the climb `balcony_ladder_volume`, so a ladder that never drops in a
  client's game is a climb that never opens there. Yes for the many with
  no wiring; their idle loops are out of phase, which the leftovers rules
  accept (pigeons, rats).
- **Need:** Shared, host decides for every one map logic animates,
  re-skins, parents or kills (sequence and cycle, skin, body group,
  parent, gone); a player's shot on a damage-wired one is a request
  (HM-72's list); unwired idle props each game alone.
- **Built:** partly built: removal and revival are the host's (`SHARED`,
  `revivable` in crates/app/src/desync.rs), a damage-wired one is a request
  (HM-72), the props scenes hand out are shared (HM-121), unnamed ones are
  matched (HM-114); a sequence, skin, body group or parent that map logic
  sets isn't sent (the balcony ladder, the footstep props, the van scene).

#### `func_movelinear`, `func_rotating`, `func_tracktrain`, `path_track`

- **First in:** `a1_intro_world` (7 movers, 4 rotating drums, the
  refuge elevator's `979_328_elev_base_ent`); `path_track` in
  `a1_intro_world_2` (`van_rear_path1` to `4`, for `van_rear_tracktrain`).
  23 movers in the batch: the train world `@traincar_movelinear`, the fake
  elevators' doors, `van_divider`, lockers, vertical doors, the hanging
  zombie and the vortigaunt wheel in `a2_headcrabs_tunnel`. 6
  `func_rotating`: laundry drums (toggled by their `isPowered` branches)
  and two unwired rotators in `a2_hideout`.
- **State:** place along its path, moving or not, speed; a drum spinning
  or not. Movers fire `OnFullyOpen` and `OnFullyClosed` (31).
- **Changed by:** `Open` 17, `SetPosition` 17, `Close` 14 from relays
  (32), wheels (9, `prop_animinteractable`'s `Position`), `logic_auto` (3),
  scenes and timers. In `a2_headcrabs_tunnel`, `hl_vr_accessibility`
  (single-controller mode, a player's own setting; HM-275) sends the
  hanging zombie's and the vortigaunt wheel's movers
  `SetMoveDistanceFromEnd 128`. The van's train
  `StartForward` and `Stop` from relays.
- **Alone:** no. The opening train (RQ-28) and the van (P-7.md) differ in
  the leftovers. A mover driven by a shared wheel follows the same
  `Position` in each game (HM-33) and stays the same.
- **Need:** Shared, host decides: where it is. Movers are a story cue
  today (the host's input replayed); a late joiner needs the place.
- **Question:** single-controller mode is one player's setting; it
  changes movers every player shares. Whose setting counts?
- **Built:** partly built: `func_movelinear` inputs are story cues (HM-51)
  and a wheel's `Position` is the same in each game (HM-33); `func_rotating`
  and `func_tracktrain` are listed and matched but their moves aren't sent,
  and the opening train runs ahead in the host's game (HM-266, open).

#### `func_brush`

- **First in:** `a1_intro_world` (11); 88 in the batch, 14 parented:
  clips that block the way (`elevator_clip_brush`, `teleport_clip`,
  `russell_entry_window_clip`, `traincar_door_clip`), the van's road
  (`van_road_brush`), screen covers (`screen_off_*`), sound blockers
  (`*_snd_*_blocksound`), window blocks (`brush_block_window`,
  `russell_window_glass`).
- **State:** there or gone, solid or not, drawn or not.
- **Changed by:** `Enable` (32), `Disable` (27), `Kill` (18) from relays
  (45), triggers (15), branches (9), sequences, scenes and a console.
- **Alone:** no: what changes them is host-only logic. Leftovers: the
  window blocks are among the things the host's logic changes that the
  client's game lacks (`func_brush` lines in both gate runs).
- **Need:** Shared, host decides. A clip that blocks the way is also a
  player check: it stops every player in its game, so it must be open in
  each game when the host's is.
- **Built:** not built: not in `SHARED` in hlamp_world.lua; a client's
  window blocks and clips stay as the map started them.

#### `point_template`

- **First in:** `a1_intro_world` (53); 268 in the batch.
- **State:** none of its own; `ForceSpawn` (283) makes its entities
  (`OnEntitySpawned` 226): walkers, scanners, ammo, crates, enemies'
  helpers, panels.
- **Changed by:** relays (141), random cases (45), triggers (68), scenes,
  timers, looks.
- **Alone:** no: a client's game removes them (rule 4) and makes the
  host's spawns itself (`hlamp_wspawn`); HM-48's crate showed a spawn
  made with too little.
- **Need:** Shared, host decides.
- **Built:** built (HM-32, HM-48, HM-116, HM-117): a client's templates are
  removed (`CLIENT_REMOVE`) and it makes the host's spawns with their
  template wiring (`hlamp_wspawn`, `MAP_KEYS.wires`).

#### `env_physexplosion`, `phys_thruster`, `phys_ragdollmagnet`, `logic_collision_pair`

- **First in:** `env_physexplosion` in `a1_intro_world` (29 in the batch:
  the `*_explosion_open_door` pushes that knock doors open, the headcrab
  tease boxes, the cardboard, the train wreck); `phys_thruster` in
  `a1_intro_world_2` (3; `a2_headcrabs_tunnel`'s
  `explosion_flashlight_guy_a` and `_b`, fired by a random case);
  `phys_ragdollmagnet` in `a2_pistol` (3: pull a dying zombie's or
  headcrab's body to a spot); `logic_collision_pair` in `a1_intro_world`
  (96, most in `a2_pistol`, `a2_headcrabs_tunnel` and `a2_drainage`).
- **State:** none a player sees; they push props and bodies or let two
  things collide.
- **Changed by:** `Explode` (24, from relays, triggers, sequences),
  `Activate`, `Enable`, `EnableCollisions` (42, 38 of them from a
  constraint's `OnBreak`: a nailed board that comes loose starts to touch
  its frame).
- **Alone:** no: what fires them is host-only, and a push lands
  differently in each game's physics.
- **Need:** Shared, host decides: they run in the host's game, and what
  they move reaches everyone as the props' state (HM-31) or the
  constraint breaks HM-72 shares. `phys_ragdollmagnet`: each game alone,
  since every game keeps its own ragdolls ([Shared
  world](../systems/shared-world.md), "The desync digest").
- **Built:** built: they run in the host's game and what they move arrives
  as the props' state (HM-31); the carousel's thruster (HM-107);
  `phys_ragdollmagnet` needs nothing.

#### `info_target`, `path_corner`, `point_aimat`, `worldspawn`

- **First in:** `a1_intro_world`: 138 `info_target`s (9 parented), 226
  `path_corner`s (the Xen floaters', pigeons' and cats' paths), one
  `point_aimat` (`205_2724_aimcam`, the security camera), one `worldspawn`
  a map.
- **State:** a place, or the map's own settings. A target is where a
  teleport lands, a scene looks or a look trigger points.
- **Changed by:** nothing in play but one `Kill`, and the parent of a
  parented target.
- **Alone:** yes: map data shows nothing in play moves them but one
  `Kill` and their parents.
- **Need:** Each game alone.
- **Built:** built: nothing to send.

#### `logic_gameevent_listener`

- **First in:** `a1_intro_world` (2); 17 in the batch. Events: a gesture
  (`player_gestured`, the bird), `weapon_switch`, `item_pickup` (ammo),
  `player_released_by_barnacle`, `player_shoot_weapon`, the pistol's round
  chambered and clip inserted, the shotgun's, `barnacle_grabbed_zombie`,
  `game_option_changed`.
- **State:** on or off.
- **Changed by:** the game's own player doing the thing; `Enable` (16)
  from relays, triggers and items.
- **Alone:** no. An event is that game's own player's: in the host's game
  only the host's player fires them. They move the tutorials on
  (`pistol_chambered_listener` turns on `gate_ammo_trigger`;
  `ammo_insert_listener` ends a hint and starts Russell's next line), let
  Russell react to a wave of the bird gesture, and in `a2_train_yard` a
  gunshot resumes `eli_rescue_4`. A client's player doing the same fires
  only the client's copy, whose outputs are host-only logic there.
- **Need:** Needs a decision.
- **Question:** whose action moves a tutorial or a scene on: the host's
  player only (today), any player (a client's event sent as a request),
  or every player each their own (hints per player)?
- **Built:** not built: only the host's player's events move the tutorials
  and the rescue on, and a client's copy fires in its own game only; the
  decision is open.

#### `logic_npc_counter_aabb`

- **First in:** `a2_pistol` (3; one in `a2_headcrabs_tunnel`), all named
  `zombie_counter*`.
- **State:** on or off; it counts zombies in a box and reports the
  nearest one's distance to the player (`OnMinPlayerDist1`), which sets the
  music's drums (`snd_opvar_set`).
- **Changed by:** the sound boxes the player walks into
  (`snd_opvar_set_aabb` `OnEnter`, `OnExit`), and the zombies' places.
- **Alone:** no, the player differs in each game, but only the music
  changes.
- **Need:** Per player: each game's music follows its own player.
- **Built:** not built: it is the host's shared logic (`logic_` in `SHARED`
  in hlamp_world.lua), so the music follows the host's player in every game,
  not each game its own.

### Sound and effects (HM-274)

Sounds and soundscapes, particles, lights, fog and post-processing, screens
and world text, fades and shakes. Evidence as for map logic above.

#### `point_soundevent`, `snd_event_point`

- **First in:** `a1_intro_world` (39 and 57); 269 and 469 in the batch.
  Sound names: the breakable boards' strain and nail release (19 each),
  the player's own arm and body foley, roll-up doors, rats; looping hums
  (72), Combine lanterns (36), vents. Music is `snd_music_*`. 22 start on
  spawn.
- **State:** playing or not.
- **Changed by:** `StartSound` (485) and `StopSound` (107) from relays
  (265), constraints breaking (57), random cases, `trigger_once` (73),
  timers, hand poses (22), sound boxes (34), `trigger_changelevel` (8, the
  end of a map).
- **Alone:** yes for loops that start with the map; no for the rest,
  started by host-only logic. Story cues: the host's game started 524
  cues on `chapter2.route` and the client's played all 524, within about
  20 ms.
- **Need:** Shared, host decides when it starts and stops (a story cue);
  each game plays it. Loops that start with the map, each game alone.
- **Built:** built (HM-51: sound and music cues; the client played all 524
  of `chapter2.route`'s).

#### `snd_event_alignedbox`, `snd_event_param`, `snd_opvar_set`, `snd_opvar_set_aabb`, `snd_opvar_set_obb`, `snd_opvar_set_point`, `snd_soundscape`, `env_soundscape`, `snd_stack_save`

- **First in:** `a1_intro_world`, but `snd_opvar_set` in `a2_pistol` and
  `env_soundscape` in `a2_quarantine_entrance`. In the batch: 137 boxes
  that spread a sound (condensers, Combine screens, tree rustle), 17
  params (the radio's music and static levels, `205_4130_param_*`; tree
  rustle), 5 opvar sets (the drums), 23 + 121 + 94 opvar volumes (music
  zones, inside or outside under a skylight), 16 + 14 soundscapes, one
  `snd_stack_save` a map.
- **State:** the mix a listener hears: which soundscape, mixer values,
  sound parameters.
- **Changed by:** where the listener stands (the volumes fire `OnEnter`
  and `OnExit` 60 times, starting sounds and turning the zombie counters
  on); map logic for some: the radio's params from a `logic_case` (16),
  boxes started by relays (41), `SetDisabledValue` from triggers (38).
- **Alone:** no, by design: each game mixes for its own player's place.
  The volumes aren't disabled by rule 4, so their outputs run in each
  game for its own player; they reach only sounds. What map logic sets
  (the radio's stations) follows host-only logic.
- **Need:** Per player for the mix and the volumes; the values map logic
  sets: Shared, host decides (as cues).
- **Built:** partly built: the mix and the volumes are each game's own
  (nothing sent); values map logic sets (`snd_opvar_set`, the radio's
  stations) aren't cues, so a client's stay as the map started them.

#### `env_fade`

- **First in:** `a1_intro_world` (11); 26 in the batch.
- **State:** the player's view fading to a colour and back (0.1 to 8 s,
  held up to 10 s).
- **Changed by:** `Fade` (25) from relays (16), `trigger_multiple` (8),
  a `logic_auto`.
- **Alone:** no: started by host-only logic. Story cues: a fade is a cue,
  so every game fades when the host's does.
- **Need:** Per player (it is in the player's own headset), started by
  the host's cue.
- **Question:** many fades go with a teleport of "the player"
  (`205_2653_elevator_fade_out`, `refuge_fade`, `van_fade`): should a
  fade reach only the players that teleport moves (see `point_teleport`)?
- **Built:** built (HM-51: a fade is a cue in every game); which players a
  fade should reach is the open Question.

#### `env_shake`, `env_spherical_vignette`

- **First in:** `env_spherical_vignette` in `a1_intro_world` (4);
  `env_shake` in `a1_intro_world_2` (11: the train's rumblers and stop
  shake, the train wreck; 72 to 512 units round).
- **State:** the view shaking, the comfort vignette's opacity.
- **Changed by:** `StartShake` (10) from relays and timers (some random:
  `traincar_move_timer`); vignette settings from relays (6).
- **Alone:** no: started by host-only logic, and neither class is a story
  cue, so a client's view doesn't shake or darken.
- **Need:** Per player (the player's own view; a shake only near its
  place), started by the host's logic as a cue.
- **Built:** not built: neither is a cue or shared, so a client's view
  doesn't shake or darken.

#### `info_particle_system`, `info_particle_target`, `env_spark`, `path_particle_rope`

- **First in:** `a1_intro_world` (56 particles, 6 targets, one spark);
  `path_particle_rope` in `a1_intro_world_2`. In the batch: 421 particle
  systems (159 start on), 13 targets, 18 sparks, 48 ropes (cables drawn as
  particles, no wiring). Effects: wood and plaster impacts for the
  boards, drips, leaves, sparks, beams and scans.
- **State:** running or not; a target's parent (`SetParent` from
  sequences: the cable-break beams and the vortigaunt's beam).
- **Changed by:** `Start` (177), `Stop` (33), `StopPlayEndCap` (14) from
  relays (70), templates (58), triggers (37), sequences (27), cases,
  timers; sparks from relays, sequences and timers.
- **Alone:** yes for those that start on and the ropes; no for the rest.
  Leftovers: "Things the host's map logic makes that the client's game
  lacks: `info_particle_system` beams and scans, `env_spark`". HM-30 left
  these local.
- **Need:** Shared, host decides when it starts and stops (a cue), each
  game draws it; those that start on, each game alone.
- **Built:** not built for the ones map logic starts: not cues and not
  shared (HM-30 left them local). Those that start on need nothing.

#### `light_omni`, `light_spot`, `light_ortho`, `light_environment`

- **First in:** `a1_intro_world`; 599 omni, 314 spot, 37 ortho, 7 sun
  lights in the batch.
- **State:** on or off, brightness.
- **Changed by:** `TurnOn`, `TurnOff`, `SetLightEnabled` (about 80) from
  relays (61), timers, scenes, the toner and hacking puzzles, the
  flashlight; the elevators' flicker. Ortho and sun lights: nothing.
- **Alone:** yes for the unwired ones; no for the rest (story cues: the
  elevator's flicker never ran in the client's game before HM-51's
  cues, and lights still aren't cues).
- **Need:** Shared, host decides on or off for wired lights; the rest
  each game alone.
- **Built:** partly built: unwired lights need nothing; on or off from map
  logic isn't sent (lights aren't cues).

#### `env_cubemap_fog`, `env_gradient_fog`, `env_volumetric_fog_controller`, `env_volumetric_fog_volume`, `env_sky`, `env_wind`, `func_precipitation`, `post_processing_volume`, `info_dynamic_shadow_hint`, `info_dynamic_shadow_hint_box`

- **First in:** `a1_intro_world`; `env_wind` in `a1_intro_world_2`,
  `func_precipitation` (the rain) in `a2_quarantine_entrance`,
  `info_dynamic_shadow_hint` in `a2_pistol`. One fog and sky set a map,
  122 fog volumes, 26 post-processing volumes, 56 shadow hints.
- **State:** the look of the air and the picture, applied where the
  viewer's head is.
- **Changed by:** nothing in play, except 7 inputs from relays: the fog
  volume `van_street_volume` parented to the van (`van_animation_prop`),
  and the van and crash blur volumes turned on, off and removed.
- **Alone:** yes, except those 7: map data has no other input to them.
- **Need:** Each game alone (post-processing per player by where the head
  is); the van's and crash's: Shared, host decides.
- **Built:** partly built: the unwired ones need nothing; the van's and the
  crash's 7 aren't sent.

#### `skybox_reference`

- **First in:** `a1_intro_world`; one a map but `a2_headcrabs_tunnel`.
- **State:** where the 3D skybox sits and what it hangs on.
- **Changed by:** `SetParent` (4), `ClearParent`, and `point_teleport`s
  (5) from relays: the skybox rides with the van, the trains and the
  train wreck.
- **Alone:** no. Leftovers: `@skybox_reference` 2,855 units apart before
  the level change into the train, parented to `van_animation_prop` in the
  host's game and nothing in the client's.
- **Need:** Shared, host decides (place and parent).
- **Built:** not built: not in `SHARED` in hlamp_world.lua; its parent and
  place stay as the map started them in a client's game.

#### `func_monitor`, `point_camera`, `info_offscreen_movie_texture`, `info_offscreen_panorama_texture`, `info_hlvr_offscreen_particle_texture`, `point_clientui_world_panel`, `point_worldtext`

- **First in:** `a1_intro_world`; `point_worldtext` in `a2_pistol`. Three
  monitors and four cameras: the security camera in `a1_intro_world`, and
  Russell's lab, where `camera_player` is parented to `hmd_avatar` (the
  player's own headset) and shown on `monitor_player`. 4 movie textures
  (Combine screens), the heist plan panel `panel_heist`, 4 screen-off
  effects, 7 world panels (the subject panels; `a2_train_yard`'s
  mission-fail panels), one world text (`text_zombie_opens_door`, a note
  "zombie busts open door", no wiring).
- **State:** what a screen shows, on or off.
- **Changed by:** relays (CSS classes, `Play`, `Enable`, `Kill`),
  branches, Russell's scenes, the template that makes the lab's camera.
- **Alone:** no for the driven ones (host-only logic); the world text yes.
- **Need:** Shared, host decides what each screen shows; the world text
  each game alone; the lab's player camera per player.
- **Question:** Russell's lab monitor shows the player's own headset
  view: each game its own player (per player), or the host's on every
  screen?
- **Built:** not built for the driven ones: not shared and not cues (the
  strider scene's screens, HM-190, open). The world text needs nothing.

#### `point_entity_fader`, `point_render_attr_curve`

- **First in:** `a1_intro_world` (4 faders, 1 curve: the title logo);
  2 curves in `a2_train_yard` (`12681_160_depressed_attr`,
  `_excited_attr`).
- **State:** a fade or a material value running over time.
- **Changed by:** `Start` from relays.
- **Alone:** no: host-only logic starts them.
- **Need:** Shared, host decides when it starts (a cue); each game runs
  it.
- **Built:** not built: not shared and not cues.

#### `hl_vr_texture_based_animatable`

- **First in:** `a2_hideout` (`star_card_standin`,
  `vort_pod_card_standin`, the cardboard show); `a2_train_yard`
  (`smokestack_dest`, `tunnel_block_dest`: the train wreck's destruction).
- **State:** an animation baked into a texture, played or not, there or
  gone.
- **Changed by:** `Start` from triggers, a scene and
  `train_destruction_relay` (2.2 s and 11 s after it), `Kill`.
- **Alone:** no: host-only logic starts it.
- **Need:** Shared, host decides.
- **Built:** not built: not shared and not a cue.

#### `xen_flora_animatedmover`

- **First in:** `a1_intro_world` (10); 28 in the batch: Xen floaters,
  pigeons and cats on `path_corner`s.
- **State:** place along its path.
- **Changed by:** its own clock; no wiring.
- **Alone:** no, each runs on its own clock; the leftovers rules accept it
  ("scenery on each game's clock").
- **Need:** Each game alone.
- **Built:** built: nothing to send.

### Triggers and player checks (HM-274)

Triggers, filters, teleports and traversal volumes, look and hands-up
listeners, autosaves, landmarks and level changes. Evidence as for map
logic above, with [chapter.md](chapter.md)'s "Doors, buttons and triggers
(HM-30)" for who may set off a trigger (HM-110 for filters and
`!activator`) and [Level changes](../systems/levels.md) for level changes
and saves.

**What "the player" means in the host's game.** The game is single
player: `!player` and every player check (a touch with the "clients"
flag, a look, hands up, a game event) mean that game's own player. In the
host's game that is the host's player. A client's player sets off the
host's touch and look triggers through a request, and the host's
`!activator` is then the client's stand-in (HM-110). But outputs aimed at
`!player` still reach the host's player, whoever set the trigger off. In
this batch: 35 `point_teleport`s (below), `relay_stun_player`'s
`ShockForTime`, `van_crash_relay`'s `SetHealth 48`,
`relay_give_gravity_gloves`'s haptic pulse, `exit_platform_relay`'s
`givevortenergyhint`, and `a2_drainage`'s 88 explosive props whose
`OnHealthChanged` sends `PerformFakeExplosiveDeath` to the player (the
gas-filled room's fail state). The player's own state is HM-275's.

#### `trigger_once`, `trigger_multiple`

- **First in:** `a1_intro_world` (50 and 42); 237 and 277 in the batch, 25
  parented.
- **State:** on or off, gone once fired (`trigger_once`), who is inside.
- **Changed by:** a player walking in (209 `trigger_once`s and 182
  `trigger_multiple`s take only players), physics objects (109 take them,
  76 through a filter: wheels, batteries, ammo, the shotgun's cable jam),
  enemies (14); `Enable`, `Disable` and `Kill` from map logic.
  Outputs: `OnTrigger` 754, `OnStartTouch` 185, `OnEndTouch` 86; 31 aim at
  `!activator` (`Kill` 26).
- **Alone:** no: host-only logic (rule 4). Today a touch by any player
  fires it: the client's player's walk-in is a request, the host checks
  the avatar is inside (16 units spare) and the trigger is on, then fires
  it; a filter that refuses players is refused (HM-110); `!activator`
  outputs go to that client's game alone.
- **Need:** Shared, a player causes it (any player's touch).
- **Question:** a trigger that shuts the way back once the first player
  walks in (a door closed, a clip turned on): should it wait for every
  player, or leave the rest to be moved to the next checkpoint?
- **Built:** built (HM-30, HM-110): any player's touch fires it in the
  host's game, filters are judged from the map data, and `!activator`
  outputs go to that player's game.

#### `trigger_look`

- **First in:** `a1_intro_world` (14); 61 in the batch. Most look for
  0.5 s; 10 time out (`OnTimeout`) after 1.5 to 23 s.
- **State:** on or off, gone once fired.
- **Changed by:** a player inside looking at its target; `Enable`,
  `Disable`, `Kill`. Outputs: `OnTrigger` 72, `OnStartLook` 31: lines,
  relays, sequences, templates.
- **Alone:** no: HM-48 found a client's copy firing and removing itself
  in that game only (`trigger_mural_far`). Since then it is host-only, and
  any player's look is a request.
- **Need:** Shared, a player causes it (any player's look).
- **Built:** built (HM-48: `MAP_KEYS.looks`; a client's look is a request).

#### `point_teleport`

- **First in:** `a1_intro_world` (11); 48 in the batch. 35 move
  `!player`: 21 are the makers' debug and dev skips, and the rest are
  play: `a1_intro_world`'s `elevator_teleport` (a `trigger_multiple`'s
  `OnStartTouch`), `refuge_teleport`, `teleport_player_elevator`,
  `title_crawl_teleport` (at load); `a1_intro_world_2`'s
  `van_start_teleport` and `teleport_van`; `a2_quarantine_entrance`'s
  `traincar_border_teleport` (stepping off the moving car); six
  `teleport_player_away_from_zombie`s (`a2_pistol` 4, `a2_headcrabs_tunnel`,
  `a2_drainage`: a trigger in front of a wall a zombie bursts through puts
  the player back out of its way); `a2_train_yard`'s
  `mission_fail_teleport`. 5 move `@skybox_reference`, 7 move named
  actors (`gary`, `jozef`, the vortigaunt, the background train), one
  puts a reviver into a power unit (`TeleportEntity`).
- **State:** none of its own; it moves its target.
- **Changed by:** `Teleport` from relays (20) and `trigger_multiple`s
  (15), `logic_auto` (2).
- **Alone:** no. It isn't a story cue, so it runs in the host's game
  only, where `!player` is the host's player: a scene's teleport moves
  only the host. When a client's player walks into
  `elevator_clip_trigger` or a `teleport_clip_in_front_of_zombies`
  trigger, the host's game fires it for that client, and by the wiring
  its teleport moves the host's player (not yet seen in a game; suggested
  as RQ-31).
- **Need:** Needs a decision for those that move `!player`; the skybox,
  actor and reviver ones: Shared, host decides.
- **Question:** a teleport the map aims at "the player": move every
  player (the elevator and van rides, the refuge), only the player who set
  it off (out of a zombie's way, off the moving car), or each game its own
  player at load (the title crawl)?
- **Built:** partly built: the six zombie clips' teleports
  (`teleport_player_away_from_zombie`) move only the player who walked in
  (HM-366: the host holds its own teleport and the client's game fires its
  own); every other one runs in the host's game only and moves the host's
  player, `elevator_clip_trigger`'s `elevator_teleport` too when a client's
  player sets it off (question 9).

#### `trigger_teleport`

- **First in:** `a1_intro_world` (`@teleport_elevator_trigger`, the fake
  elevator's ride); `traincar_teleport` in `a1_intro_world_2` and
  `a2_quarantine_entrance`, `teleport_trainwreck_trigger` in
  `a2_train_yard`. 4 in the batch, all taking players and physics.
- **State:** on or off; it moves whoever stands in it to its destination.
- **Changed by:** `Enable` from relays (4).
- **Alone:** the move is each game's own (only that game's player is a
  real player there); turning it on is host-only logic, now a story cue,
  so each game's copy turns on with the host's and moves its own player.
  Story cues: `elevator.route` and `arrival.route` ended both players 6
  to 7 units from the end point.
- **Need:** Per player (each game moves its own player), turned on by the
  host's cue.
- **Question:** a player not standing in the elevator or train car when
  it turns on stays behind. Bring them along, or leave them to the next
  checkpoint?
- **Built:** built (HM-51: turned on and off as a cue, and each game moves
  its own player); a player outside the car stays behind (the open
  Question).

#### `trigger_changelevel`, `trigger_transition`, `info_landmark`

- **First in:** `a1_intro_world_2` (2, 1, 1); 18, 13 and 13 in the batch.
  `a1_intro_world` leaves by a `map` command instead (HM-90).
- **State:** none a player sees; the level change itself. 8
  `OnChangeLevel` outputs play the end-of-map sounds.
- **Changed by:** a player walking in, a relay's `ChangeLevel` (1).
- **Alone:** no. [Level changes](../systems/levels.md): a client's are off
  (rule 4) and its player who walks in waits (`WAITLEVEL`); the host's
  player's level change takes everyone, each arriving where the host's
  player did.
- **Need:** Shared, host decides (the host's player leads); the levels
  page's "Decisions" keep it so.
- **Built:** built (HM-34, HM-46, HM-90): the host leads, a client's player
  waits, everyone arrives together.

#### `logic_autosave`, `trigger_autosave`

- **First in:** `logic_autosave` in `a1_intro_world` (14 in the batch);
  `trigger_autosave` in `a2_quarantine_entrance` (18).
- **State:** a save; it holds nothing a player sees.
- **Changed by:** `Save` (27) and `SaveDangerous` (2) from triggers,
  relays, a console, a counter; a player walking into a
  `trigger_autosave`.
- **Alone:** no: a client's are removed or off (rule 4). [Level
  changes](../systems/levels.md): the host's autosave is the checkpoint,
  and every other player is moved to where the host's player stands.
- **Need:** Shared, host decides.
- **Built:** built (HM-34): the host's autosave is the checkpoint.

#### `trigger_hurt`

- **First in:** `a1_intro_world_2` (`street_hurt_trigger`, 3); 22 in the
  batch, 16 in `a2_train_yard` (`train_fail_hurt_trigger_1` to `6`,
  `mission_fail_hurt_trigger`). 18 deal 500 damage (a kill), most as
  crush; 21 take players, 13 of them NPCs too.
- **State:** on or off.
- **Changed by:** `Enable` (12), `Disable`, `Kill` from relays.
- **Alone:** no. Rule 4 doesn't disable them, so each game's hurts its own
  player, but the relays that turn them on run in the host's game only:
  a start-off one never turns on in a client's game, and a client's
  player walks through the train yard's fail zone unhurt.
- **Need:** Per player (each game hurts its own player); on or off:
  Shared, host decides. With nobody dying ([Level
  changes](../systems/levels.md)), a kill brings the player down and back.
- **Question:** the train yard's mission fail (hurt, `mission_fail_teleport`
  and the fail panels): when one player fails it, does every player
  restart it?
- **Built:** partly built: each game hurts its own player; one that starts
  off and is turned on by the host's relays never turns on in a client's
  game.

#### `trigger_push`, `trigger_lerp_object`

- **First in:** `trigger_push` in `a1_intro_world_2` (5:
  `ammo_push_trigger`, `car_ammo_push_trigger`, `gg_gnome_push_trigger`;
  physics objects only, through filters, speed 400, no wiring);
  `trigger_lerp_object` in `a2_headcrabs_tunnel`
  (`9658_118_powerunit_trigger_battery`, parented: draws an item into the
  power unit's socket, `OnLerpStarted`, `OnLerpFinished`).
- **State:** on or off; what they move.
- **Changed by:** a physics object entering; the lerp's `Enable` and
  `Disable` from the power unit's relays (opened, closed, reviver in or
  out).
- **Alone:** no: each game pushes or pulls its own copy of a shared prop.
- **Need:** Shared: the push follows the host (the pushed prop's state,
  HM-31); the lerp is a player's doing (an item a client's player brings
  is a request, as for `item_hlvr_prop_battery` above).
- **Built:** partly built: a pushed prop's place follows the host's game, as
  for any prop nobody holds (HM-31); a lerp that takes an item a client's
  player brings isn't a request (not tried).

#### `trigger_detect_bullet_fire`

- **First in:** `a1_intro_world_2` (`russell_window_bullet_trigger`); 7 in
  `a2_quarantine_entrance`, the rats (`19551_shoot_scare_rat_*`,
  `_kill_rat_*`).
- **State:** on, or gone once fired.
- **Changed by:** a shot through it (`OnDetectedBulletFire` 24: a rat
  startles or dies, Russell's line at the window).
- **Alone:** no: it runs in every game (HM-30 left it local), and only the
  shooter's game sees the shot.
- **Need:** Shared, a player causes it (a shot into it is a request; the
  host's game fires it).
- **Built:** partly built: it runs in each game for its own player's shots
  and its radio line plays there (`S.CUE_OWN` in hlamp_story.lua); a
  client's shot doesn't fire the host's copy, so its outputs to shared logic
  come only from the host's player's shots.

#### `trigger_player_out_of_ammo`

- **First in:** `a1_intro_world_2` (`gate_ammo_trigger`); 8 in the batch.
- **State:** on or off.
- **Changed by:** the game's own player running out of ammo inside it
  (`OnPlayerOutOfAmmo` 15: a random case spawns an ammo template near the
  player, Russell's line); `Enable` (18), mostly from picked-up clips.
- **Alone:** no: it checks that game's own player; random logic: "A
  client's out-of-ammo hint spawns nothing" (its case and templates are
  removed).
- **Need:** Needs a decision.
- **Question:** when a client's player runs dry there, should the host
  spawn the ammo (and is it for that player only)? Ties to design
  question 26.
- **Built:** partly built: the line plays for each game's own player
  (`S.CUE_OWN`); a client's player running dry gets nothing, since its case
  and templates are removed (HM-63). The decision is open.

#### `trigger_resource_analyzer`

- **First in:** `a2_quarantine_entrance`; 11 in the batch, none named, no
  inputs. One is wired: `a2_pistol`'s `OnStartTouch` spawns a template
  (`4539_point_template_*`). One key the reader can't name; what the game
  reads in it isn't in the map data (by its name, the supplies a player
  carries).
- **State:** on or off.
- **Changed by:** a player entering.
- **Alone:** no for the wired one: it runs in every game (HM-30), but a
  client's template is removed, so only the host's player's entry spawns
  the supplies.
- **Need:** Shared, a player causes it (the wired one: any player's entry
  as a request); the rest per player.
- **Built:** partly built: the per-player ones run in each game
  (`S.CUE_OWN`); the wired one spawns its supplies only for the host's
  player.

#### `trigger_traversal_invalid_spot`, `trigger_traversal_modifier`, `trigger_traversal_no_teleport`, `trigger_traversal_tp_interrupt`, `info_teleport_magnet`, `func_clip_interaction_layer`

- **First in:** `a1_intro_world`; `trigger_traversal_no_teleport` in
  `a2_headcrabs_tunnel`. In the batch: 231 spots a teleport may not land,
  15 climbs (ladders, vents, windows: `balcony_ladder_volume`,
  `563_vent_traversal`, `russell_entry_window_traversal`), 3 no-teleport
  volumes, 8 teleport interrupts (`trigger_prevent_teleport`,
  `trigger_hc_interrupt`), 16 teleport magnets, 44 interaction clips (24
  `ammo_interaction_layer`s in `a1_intro_world_2`,
  `trainyard_console_layer`).
- **State:** on or off; each shapes how the game's own player moves,
  teleports, climbs and reaches.
- **Changed by:** `Enable` and `Disable` (about 12) from triggers,
  relays, a wheel and an animation's end (the balcony ladder); `Kill`;
  `ReleasePlayer` and `OnTPInterrupted` (1).
- **Alone:** yes for the unwired ones; the wired ones follow host-only
  logic (a client's balcony climb stays shut, see `prop_dynamic`). HM-30
  left the interrupts local.
- **Need:** Per player (each game applies them to its own player); on or
  off: Shared, host decides.
- **Built:** partly built: each game applies them to its own player; on or
  off from map logic isn't sent (a client's balcony climb stays shut).

#### `logic_handsup_listener`

- **First in:** `a1_intro_world` (`listener_hands_up`: the hallway, where
  the Combine order hands up; `OnHandsUp` and `OnHandsDown` set the
  `logic_hands_up` branches, which pick `vcd_hands_up_true` or `_false`);
  `a1_intro_world_2` (`listener_wave`: Russell reacts to a wave).
- **State:** on or off; whether the hands are up.
- **Changed by:** the game's own player's hands; `Enable` and `Disable`
  from the hallway's scenes and sequence.
- **Alone:** no: the host's game reads the host's player's hands only.
- **Need:** Needs a decision.
- **Question:** in the hallway, whose hands count: the host's (today),
  any player's, or every player's?
- **Built:** partly built: the host takes a client's `OnHandsUp` as that
  player's doing (HM-93: `action_fits` in crates/app/src/world.rs,
  `hlamp_wout` in hlamp_cause.lua, used by routes without VR), but nothing
  in a client's game reports its own player's raised hands, so in play only
  the host's player's hands count.

#### `filter_activator_class`, `filter_activator_model`, `filter_activator_name`, `filter_damage_type`, `filter_multi`

- **First in:** `a1_intro_world`; 38, 6, 39, 23 and 4 in the batch.
  Classes: VR hands (13), physics props, batteries, ragdolls, the
  headset avatar (`prop_hmd_avatar`), a pigeon. Names: `!player` (3),
  named props and doors. Damage: bullets only (15, most of them the
  padlocks), blast (4).
- **State:** none; each says who may set off a trigger or hurt a thing.
- **Changed by:** nothing in play.
- **Alone:** yes: map data sends filters no input.
- **Need:** Each game alone. A `!player` name filter passes only the
  host's player in the host's game; HM-110 judges a client's touch by the
  filter from the map data (`tools/mapkeys.py` counts `!player` as a
  player).
- **Built:** built (HM-110: `MAP_KEYS.triggers` judges a client's touch by
  the filter in the map data).

### The player's own systems (HM-275)

The classes that set or read the player's own state, then the systems that
aren't one entity: the player's body, health, inventory, resin and ammo,
weapons, gloves and multitool, death, saves and checkpoints, level changes,
the view, voice lines and particles.

**Evidence.** The maps' entity lumps (`tools/entlump.py`, with the equip
and input-modifier keys added by name for this ticket), every input the
batch sends to `!player` or to these classes and what sends it, and the
game's event names the addon listens to (`player_drop_ammo_in_backpack`,
`player_drop_resin_in_backpack`, `player_using_healthstation`,
`game_saved`). What a session does about health, death, saves and level
changes is [Level changes](../systems/levels.md) and the
[player guide](../guide.md) ("What stays each player's own", "When someone
dies"); resin is [Shared world](../systems/shared-world.md)'s "Resin". The
items a player picks up have their entries under "Things a player touches"
above; this part covers what they become once they are the player's.

**One player per game.** As "What 'the player' means in the host's game"
says above, every input aimed at `!player` and every equip, hint, speech
line and proxy input reaches that game's own player only. In this batch the
map gives the player things this way (14 `info_hlvr_equip_player`s, glove
power, teleport, health), takes some away for a while (hands hidden,
teleport off, the hallway shock) and can kill them outright
(`PerformFakeExplosiveDeath`, `trigger_hurt`). Most are fired by map logic
that a single player's action sets off. So the recurring question of this
part: when one player does the thing, does every player get the result?
HM-91 answered it for weapons found in the world (every player gets one).

#### `info_hlvr_equip_player`

- **First in:** `a1_intro_world` (an unnamed one, equips nothing at map
  start: the player begins with empty hands); 14 in the batch, in every
  map. What each gives:
  - In `a1_intro_world_2`: `inventory_gravity_gloves` (the gloves, from
    `relay_give_gravity_gloves` when `math_count_hands_in_machine` hits
    its max: the player's hands in Russell's machine), `backpack_equip`
    (backpack and inventory, from `gate_opened_relay` after the lock
    breaks, or at once in single-controller mode through
    `accessibility_backpack`), `debug_gravity_gloves_equip` (a debug
    relay's), and an empty start one.
  - In `a2_quarantine_entrance`: `multitool_equip` (multitool and wrist
    pockets' holder key `itemholder`, from `multitool_relay`, which
    `toner_trigger` fires when the player walks up to the first toner
    port), and a start one (gloves, backpack, pistol).
  - In `a2_pistol`: `wrist_pocket_equip` (`itemholder`, from
    `wrist_pocket_relay`: a `trigger_once`, or picking up
    `first_health_vial`).
  - One per later map with `equip_on_mapstart` and a starting kit for a
    map loaded directly: pistol, gloves, backpack, multitool from
    `a2_pistol` on; flashlight and shotgun from `a2_drainage`; resin 10,
    15, 20, 25 and 35 and 50 pistol rounds from `a2_pistol` to
    `a2_train_yard`; 8 shotgun shells from `a2_drainage`. None has
    `allow_removal`, so an equip never takes anything away.
- **State:** what the player carries: gloves, backpack, multitool, wrist
  pockets, flashlight, weapons, and on a direct start ammo and resin.
- **Changed by:** `EquipNow` from relays that a player's own doing sets
  off (hands in the machine, a trigger at the toner port, a pickup); map
  start.
- **Alone:** no. Each relay fires in the game where its player did the
  thing; the host's game runs the shared logic (above), so the equip
  reaches the host's player when anyone does it there, and a player who
  never does it in their own game gets nothing. The direct-start kit runs
  in every game at map start, but a player arriving by level change keeps
  what they carried ([Level changes](../systems/levels.md)).
- **Need:** what the player holds is Per player; the moment of equipping
  follows a shared event, so Needs a decision.
- **Question:** when one player puts their hands in the glove machine,
  walks up to the toner port or picks up the first health pen, does every
  player get the gloves, the multitool or the wrist pockets (as HM-91 does
  for weapons), or must each player do it?
- **Built:** partly built: weapons found in the world go to every player
  (HM-91, `S.WEAPON` in hlamp_items.lua); the gloves, the multitool and the
  wrist pockets reach only the player in whose game the relay runs. The
  decision is open.

#### `info_player_start`

- **First in:** `a1_intro_world`; 14 in the batch, one or two per map
  (where the map begins when loaded directly; [campaign.md](campaign.md)
  lists them as `START`).
- **State:** none; a place.
- **Changed by:** nothing; read once at a direct load.
- **Alone:** yes: every game reads the same start. Two players loading a
  map directly start in one spot; a player arriving by level change starts
  at the landmark instead.
- **Need:** Each game alone. Where a second player stands after that is
  the checkpoint's and the arrival's ([Level
  changes](../systems/levels.md)).
- **Built:** built: nothing to send; checkpoints and arrivals place the
  other players (HM-34).

#### `logic_achievement`

- **First in:** `a1_intro_world` (`achievement_snark`); 12 in the batch
  (the van ride, the figurine, catching ammo, the Geiger counter, the
  slide, the quarantine, the barrel darkness, the shotgun, the heart, the
  vort scene, the train wreck).
- **State:** a Steam achievement, outside the game world.
- **Changed by:** `FireEvent` (12) from triggers, relays and a counter.
- **Alone:** no, but nothing in play reads it. Achievements are off in a
  session anyway: HLA-MP turns cheats on ([Level
  changes](../systems/levels.md), "Limits").
- **Need:** Per player; nothing to send.
- **Built:** built: nothing to send; achievements are off in a session
  ([Level changes](../systems/levels.md), "Limits").

#### `logic_playerproxy`

- **First in:** `a1_intro_world` (`@player_proxy`, no inputs there); 6 in
  the batch. What maps send it: `SetFlashlightDisable` and
  `SetFlashlightEnable` (`a2_drainage`, `a2_train_yard`: the flashlight
  goes off in lit places and back in dark ones), `SetMuzzleFlashEmitLightEnable`
  (`a2_headcrabs_tunnel`, 8 trigger volumes: whether a shot lights the
  dark tunnel), `SetPreventSaving` and `SetEnableSaving` (`a2_hideout`'s
  greeting, `a2_train_yard`'s train ride and Eli's rescue search).
- **State:** settings on that game's own player: flashlight allowed, a
  shot's light, saving allowed.
- **Changed by:** triggers a player walks into, relays, a `logic_auto`.
- **Alone:** no: the triggers and relays fire where a player walks or the
  host's logic runs, so a client's player keeps the flashlight setting of
  wherever its own game last set it.
- **Need:** Per player for the flashlight and the shot's light (each
  player's own, set by where that player is); saving is the host's
  (Shared, host decides), since only the host's autosave is a checkpoint.
- **Built:** partly built: saving is the host's (HM-34); each player's
  flashlight setting stays whatever its own game last set.

#### `point_clientcommand`

- **First in:** `a1_intro_world`, once: `command_change_level`, which
  `relay_stun_player` sends `map a1_intro_world_2` 1.5 s after the
  hallway shock.
- **State:** none; the level change it starts.
- **Changed by:** `Command` from that relay.
- **Alone:** no: covered by [Level changes](../systems/levels.md)
  (HM-90, `hlamp_mapcmd`): the host's map command is the level change
  everyone follows; [campaign.md](campaign.md), "Level changes".
- **Need:** Shared, host decides.
- **Built:** built (HM-90: `hlamp_mapcmd`).

#### `point_hlvr_player_input_modifier`

- **First in:** `a1_intro_world` (`player_hide_hands`: hands hidden;
  `player_supress_teleport`: teleport off), for the opening title and
  balcony; 3 in the batch, the third `a2_train_yard`'s
  `mission_fail_suppress_teleport` (both), turned on by
  `mission_fail_start_relay`. `a1_intro_world` also turns teleport on and
  off through `!player.EnableTeleport` (`logic_auto` at a new game,
  `relay_teleported_to_refuge` 15 s after the refuge).
- **State:** that game's own player's hands shown or hidden, teleport on
  or off.
- **Changed by:** `Enable`, `Disable` from relays (`relay_end`, debug
  skips, the mission fail).
- **Alone:** no: started-on ones apply in every game at load, but they end
  by host-only relays; a client's player can stay without hands or
  teleport until its own copy of the relay runs.
- **Need:** Per player (the player's own hands and movement); when it
  ends is Shared, host decides, and applies to every player the scene
  holds.
- **Question:** the train yard's mission fail takes away hands and
  teleport: from every player, or only the one who failed (ties to
  design question 38)?
- **Built:** not built: nothing sends when one ends, so a client's player
  can stay without hands or teleport until its own copy of the relay runs.

#### `point_instructor_event`

- **First in:** `a1_intro_world` (teleport, quick turn, menu, ladder
  hints); 51 in the batch, 17 in `a2_quarantine_entrance` (multitool,
  toner, health station, scavenging, crouch, mantle and jump hints).
- **State:** a hint shown to the player or not.
- **Changed by:** `ShowHint` (51) and `EndHint` (27) from relays (41),
  `trigger_once` (18), `trigger_multiple` (14), game event listeners, a
  toner path, a clip's pickup, a health station; 2
  `SetTargetPlayerToActivator` from `toner_trigger`.
- **Alone:** no: most are started by triggers or relays the host's player
  or host logic sets off. P-1 kept them per player and local (P-1 history,
  "What stays per player"; [chapter.md](chapter.md)), so a client's player
  sees a hint only when its own game's trigger fires.
- **Need:** Per player.
- **Question:** a hint started by the host's logic (the multitool lesson,
  the health station lesson): show it to every player who hasn't done the
  thing yet, or only to the player whose action started it?
- **Built:** partly built: hints stay each game's own (P-1's rule), so a
  client's player sees one only when its own game's trigger or relay fires;
  hints the host's logic starts don't reach clients.

#### `haptic_relay`

- **First in:** `a1_intro_world_2` (`train_feedback_haptic`); 2 in the
  batch, the other in `a2_quarantine_entrance`'s arrival train. Both get
  `OnHandEvent` 0 and 1 (each hand) from `train_haptic_timer`: the
  train's rumble in the controllers. `relay_give_gravity_gloves` also
  sends `!player.ApplyContinuousHapticPulse`.
- **State:** vibration in that game's own player's controllers.
- **Changed by:** a `logic_timer` while the train runs; the gloves' relay.
- **Alone:** no: the timer is started with the train (host logic), the
  pulse by one player's gloves.
- **Need:** Per player, started by the shared ride (Shared, host decides).
- **Built:** not built: the ride's timer runs in the host's game only.

#### `hl_vr_accessibility`

- **First in:** `a1_intro_world_2` (`accessibility_backpack`,
  `accessibility_gg_install`); 3 in the batch. Each asks whether the
  player plays with one controller (`QuerySingleControllerMode`, from
  `ammo_template_relay` and `relay_reveal_gloves`) and, if so, equips the
  backpack early, counts one hand as both in the glove machine
  (`math_count_hands_in_machine SetValue 1`) or, in
  `a2_headcrabs_tunnel`, shortens the hanging zombie's and the vort
  wheel's movers (see `func_movelinear` above).
- **State:** one player's setting; what it changes in the map.
- **Changed by:** the player's own options; queries from relays.
- **Alone:** no: each game answers for its own player, and the answer
  changes shared things.
- **Need:** Needs a decision (design question 48: whose
  setting counts).
- **Built:** not built: each game answers for its own player; the decision
  is open.

#### `point_training_gravity_gloves`

- **First in:** `a1_intro_world_2`, once: `gg_training`, turned on by
  `training_start_relay`; `OnComplete` runs `pistol_give_relay`.
  Before it, both intro maps send `!player.SetGrabbityGlovePowerLevel 0`
  1 s after map spawn (no glove pull before the gloves are installed).
- **State:** the training running and done; what it counts is that
  game's own player's pulls.
- **Changed by:** the player pulling the training's objects with the
  gloves.
- **Alone:** no: one player's pulls. HM-93 made `OnComplete` shared: a
  client's goes to the host, whose game runs it
  ([campaign.md](campaign.md), "Things a player without VR can't do").
- **Need:** Shared, a player causes it (completing it); doing the training
  is Per player.
- **Question:** does the first player to finish move both on, or must
  every player finish it before Russell hands over the pistol?
- **Built:** built (HM-93: a client's `OnComplete` goes to the host; [player
  guide](../guide.md), "What is shared").

#### `point_player_speak`

- **First in:** `a2_quarantine_entrance` (`speech_radio`: Russell on the
  radio); 12 in the batch, in every map from there. Chapter 1's lines are
  scenes instead (`logic_choreographed_scene` above).
- **State:** a line Alyx says or hears on the radio; the response
  contexts it keeps (`player_found_flashlight`).
- **Changed by:** `SpeakConcept` (100, a concept such as
  `speech:first_dead_barnacle`, `speech:alyx_shotgun_struggle`,
  `flashlight_failure`), `AddContext` (8), `RemoveContext` (3),
  `SilencePlayer` (4), from triggers and look triggers (59), relays,
  enemies' deaths (barnacles, zombies, headcrabs), a health station, the
  shotgun's pickup.
- **Alone:** no: started by host logic or by a player's own doing; story
  cues (HM-51) make a line a cue that every game plays when the host's
  does ([chapter.md](chapter.md), "Story cues"). The response system picks
  among a concept's lines in each game, so two games may say different
  variants.
- **Need:** Shared, host decides (when a line plays); the voice is in each
  player's own ears (Per player).
- **Question:** both players are Alyx. Lines a player's own doing starts
  (the shotgun struggle, a first kill): should every player hear them, or
  only the player who did it? And should Russell's radio speak to both?
- **Built:** built (HM-51: a speech cue every game plays when the host's
  does); lines a player's own doing starts, and the variant each game picks,
  are each game's own.

#### The player's body and hands

- **First in:** `a1_intro_world`, from the first frame: a head and two
  hands, hidden during the title (`player_hide_hands` above).
- **State:** where the head and hands are, each hand's pose and what it
  holds; crouching (a hint in `a2_quarantine_entrance`), climbing and
  mantling (`trigger_traversal_*` above).
- **Changed by:** the player's headset and controllers; teleport and
  climbs; map teleports (`point_teleport` above); a barnacle's pull.
- **Alone:** no: each player's body exists only in their own game.
- **Need:** Per player; what others must see of it: the head, the hands,
  what a hand holds, a hand's pose on a handle, a player lifted by a
  barnacle. Maps read it through triggers, look triggers and hands up
  (all under "Triggers and player checks" above).
- **Built:** partly built: the other players see a head and two gloved hands
  (`MODEL_HEAD`, `MODEL_LEFT`, `MODEL_RIGHT` in hlamp_players.lua) and a
  held prop in the hand (`Hold`, HM-31); not the weapon in a hand, a hand's
  pose on a handle, or a player held by a barnacle.

#### Health, damage and healing

- **First in:** `a1_intro_world_2`: `van_crash_relay` sends
  `!player.SetHealth 48` as the van crashes; `a2_quarantine_entrance`'s
  `logic_auto` does the same at a new game there. Damage first comes in
  chapter 2 (zombies, headcrabs, barnacles) and from `trigger_hurt`
  (above). Healing: health stations (`a2_quarantine_entrance`) and health
  pens (`a2_pistol`), entries `item_healthvial`, `item_healthcharger`
  above.
- **State:** that player's health.
- **Changed by:** enemies, hurts, falls and explosions; map logic
  (`SetHealth`); a station or a pen.
- **Alone:** no: health belongs to one game's player, and the `SetHealth`
  relays reach only the host's player.
- **Need:** Per player. Others don't need to see it unless the user wants
  it (below); a map reads it only through the station's outputs.
- **Question:** the van crash leaves Alyx hurt: should every player's
  health drop to 48, or only the host's? And should players see each
  other's health (on the avatar, or not at all)?
- **Built:** partly built: each player's health is their own and the host's
  enemies hurt any player in that player's game (`hlamp_whurt`, HM-32); the
  hits are fixed numbers (RQ-32), the van's health 48 reaches only the
  host's player, and nobody sees another's health.

#### The backpack and inventory

- **First in:** `a1_intro_world_2`, `backpack_equip` when the gate's lock
  breaks (above). It holds ammo (`player_drop_ammo_in_backpack`), resin
  (`player_drop_resin_in_backpack`) and, over the shoulder, grenades and
  health pens.
- **State:** what that player carries.
- **Changed by:** the player's hands (putting in, taking out); level
  changes carry it.
- **Alone:** no: each player's own.
- **Need:** Per player. Others must see what a player takes out (it is
  then a held item, a shared thing), not the backpack's contents.
- **Built:** built for the contents (each game's own, nothing sent); an
  object a player takes out showing in the other games isn't built or tried.

#### The wrist pockets

- **First in:** `a2_pistol`, `wrist_pocket_equip` (above), after the
  multitool's holder key in `a2_quarantine_entrance`.
- **State:** the one or two small items a player keeps on their wrists.
- **Changed by:** the player's hands.
- **Alone:** no: each player's own.
- **Need:** Per player; whether others see what sits on a wrist is a
  person-only check.
- **Built:** built: each player's own, nothing sent; the other players see
  nothing on a wrist.

#### Resin, crafting stations and weapon upgrades

- **First in:** resin in `a2_quarantine_entrance`
  (`item_hlvr_crafting_currency_small` above); the first crafting station
  in `a2_headcrabs_tunnel`, another in `a2_train_yard`
  (`prop_hlvr_crafting_station` above). A map loaded directly sets the
  resin count (10 to 35, `info_hlvr_equip_player` above).
- **State:** that player's resin count; their weapons' upgrades.
- **Changed by:** storing resin; spending it at a station.
- **Alone:** no: by [Shared world](../systems/shared-world.md)'s "Resin",
  the host counts what was found and each game gives its own player the
  rest (`--resin everyone`), and spending stays each player's own. The
  [player guide](../guide.md) says each player upgrades their own weapons.
- **Need:** Per player (the count and the upgrades); finding it is shared
  by that rule.
- **Built:** built (HM-43: `--resin everyone`, crates/net/src/resin.rs);
  upgrades are each player's own.

#### Ammo

- **First in:** `a1_intro_world_2`: pistol clips on the table and the
  balcony (`item_hlvr_clip_energygun` above); shotgun shells in
  `a2_headcrabs_tunnel`. A direct start sets 50 pistol rounds (from
  `a2_pistol`) and 8 shells (from `a2_drainage`).
- **State:** the clip in the weapon, the round in the chamber, what is in
  the backpack.
- **Changed by:** pickups, a reload (a clip from the backpack into the
  pistol, shells into the shotgun), firing;
  `trigger_player_out_of_ammo` (above) reads it.
- **Alone:** no: each player's own.
- **Need:** Per player. Others must see a reload's clip in the hand and the
  shots; the map reads it only in the out-of-ammo triggers.
- **Built:** partly built: each player's own; the others don't see a
  reload's clip (the avatar has no weapon).

#### Each weapon as carried

- **First in:** the pistol in `a1_intro_world_2` (picked up from Russell's
  table after the gloves' training, `item_hlvr_weapon_energygun` above);
  the shotgun in `a2_headcrabs_tunnel` (from the hanging zombie,
  `item_hlvr_weapon_shotgun` above). No other weapon in chapters 1 to 3;
  grenades a player carries and throws come later.
- **State:** which weapons that player has, which is in hand, its
  upgrades, its ammo.
- **Changed by:** the pickup or the equip; the player's hands (switching
  and firing); the crafting station.
- **Alone:** no: each player's own; a shot's effect on the world (a hit
  enemy, a prop, a bullet trigger) is in the other games only when sent
  ([Shared world](../systems/shared-world.md): a shot is a request,
  `REACH_SHOT`).
- **Need:** having it Per player; a shot's result Shared, a player causes
  it. Others must see the weapon in the hand, its muzzle flash and hear
  the shot.
- **Built:** partly built: getting a found weapon (HM-91) and a shot's
  result on enemies, props and breakables (HM-53, HM-72) are built; the
  others don't see the weapon or its flash, or hear the shot
  (hlamp_players.lua draws only a head and hands).

#### The gravity gloves and pulling objects

- **First in:** `a1_intro_world_2`: glove power held at 0 from map spawn,
  the gloves installed by Russell's machine (`inventory_gravity_gloves`),
  then the training (`point_training_gravity_gloves` above).
- **State:** that player's gloves (installed or not); a prop the gloves
  have locked onto or are pulling.
- **Changed by:** the player's hands (point, flick, catch).
- **Alone:** no: the gloves are one player's; a pulled prop is a shared
  thing and its flight is a prop claim by that player ([Shared
  world](../systems/shared-world.md), "Physics props").
- **Need:** the gloves Per player; the pull Shared, a player causes it.
  Others must see the prop fly to the puller's hand.
- **Built:** built: a pull is a prop claim by the puller and the others see
  the prop fly (HM-31); the gloves are each game's own.

#### The multitool

- **First in:** `a2_quarantine_entrance`, `multitool_equip` (above); used
  on the toner ports and the hacks met there and after
  (`info_hlvr_toner_port`, `info_hlvr_holo_hacking_plug` above).
- **State:** that player has it; what it is plugged into.
- **Changed by:** the player's hands.
- **Alone:** no: one player's tool; what it solves is shared by those
  entries.
- **Need:** Per player; the puzzle it works on is Shared, a player causes
  it.
- **Built:** built: each player's own; the wire puzzle and the fences are
  shared (HM-33, HM-92).

#### The flashlight

- **First in:** `a2_headcrabs_tunnel` (`item_hlvr_prop_flashlight`
  above); from `a2_drainage` a direct start gives it. Maps turn it off and
  on with `logic_playerproxy` (above).
- **State:** that player's light on or off.
- **Changed by:** the pickup; the proxy's inputs; the player.
- **Alone:** no: each player's own.
- **Need:** Per player; whether others see its beam is a person-only
  check (design question 31 asks whether the second player gets
  one).
- **Built:** built for the light (each game's own); the others see no beam
  (the avatar carries no light).

#### Death and what follows it

- **First in:** chapter 2's enemies and `trigger_hurt` (kills at 500
  damage from `a1_intro_world_2`). Two ways the map kills outright:
  `trigger_hurt` and `a2_drainage`'s 88 explosive drums and cans
  (`oildrum001_explosive`, `explosive_jerrican_1`) whose first
  `OnHealthChanged` sends `!player.PerformFakeExplosiveDeath` (the
  gas-filled room). A relay that kills its activator can also kill the
  host's player when a route fires it ([campaign.md](campaign.md),
  chapter 3).
- **State:** alive or dead; in the game, a death loads the last save.
- **Changed by:** damage; those inputs.
- **Alone:** no: a death reloads one game and undoes its share of the
  world, so [Level changes](../systems/levels.md) decided nobody dies:
  health stops at 1 and the player comes back at the checkpoint or beside
  another player.
- **Need:** Per player, under that rule.
- **Question:** whose death ends the game: none (today's rule), or should
  a death that the map scripts as a fail (the gas room, the train yard's
  mission fail) restart the scene for every player? And a drum one player
  shoots: does it kill only the host's player (the map's `!player`), the
  shooter, or everyone in the room?
- **Built:** built (HM-34): nobody dies; health stops at 1 and the player
  comes back at the checkpoint or beside another player.

#### Saves and checkpoints

- **First in:** `a1_intro_world` (`logic_autosave` above); `a2_hideout`
  is the first map that stops saving (`SetPreventSaving` in the greeting,
  `SetEnableSaving` after the vort scene), and `a2_train_yard` does it on
  the train ride and Eli's rescue.
- **State:** a save file in each game; the last checkpoint.
- **Changed by:** autosaves, the proxy's saving switch, the player's own
  save.
- **Alone:** no: by [Level changes](../systems/levels.md) the host's
  autosave is the checkpoint and moves every other player to the host's;
  each game saves in a folder of its own ([player guide](../guide.md)).
- **Need:** Shared, host decides.
- **Question:** loading a save with two players: whose save is loaded
  (the host's), and does a client's player keep what it carried or take
  what the host's save says? What does a checkpoint mean for a player who
  is far away or busy (pulled to the host mid-fight)?
- **Built:** built (HM-34): the host's autosave is the checkpoint, and each
  game saves in its own folder.

#### Level changes

- **First in:** `a1_intro_world`'s map command, then the
  `trigger_changelevel`s (both above); [campaign.md](campaign.md)'s
  "Level changes" lists every one in the batch.
- **State:** which map each game is in; what each player carries across.
- **Changed by:** the host's player reaching the end.
- **Alone:** no: [Level changes](../systems/levels.md): the host leads,
  each player keeps their own health, ammo and inventory, everyone arrives
  together.
- **Need:** Shared, host decides; what a player carries is Per player.
- **Built:** built (HM-34, HM-46, HM-90).

#### The player's view and fades

- **First in:** `a1_intro_world`: fades (`env_fade` above), hands hidden
  and teleport off for the title, the hallway shock
  (`relay_stun_player`: `!player.ShockForTime 1.5`, then the level
  change); shakes and the train's vignette (`env_shake`,
  `env_spherical_vignette` above).
- **State:** what that player's headset shows on top of the world.
- **Changed by:** host logic (relays, scenes).
- **Alone:** no: started by host-only logic; fades are story cues, shakes
  and the shock are not.
- **Need:** Per player, started by the host (Shared, host decides when).
- **Built:** partly built: fades are cues (HM-51); shakes, the vignette and
  the shock aren't.

#### Sound and voice lines Alyx hears

- **First in:** chapter 1's scenes (Russell, Alyx), the radio in
  `a1_intro_world`'s apartment (`point_soundevent` above); Russell on the
  radio from `a2_quarantine_entrance` (`point_player_speak` above);
  music (`snd_music_*`).
- **State:** what plays and where.
- **Changed by:** host logic, a player's actions, the player's place
  (soundscapes, sound volumes).
- **Alone:** partly: [chapter.md](chapter.md)'s "Story cues": every game
  plays the host's cues; soundscapes and the player's own sounds are each
  game's own.
- **Need:** cues Shared, host decides; the mix around a player Per player.
- **Built:** built (HM-51): the host's cues play in every game; the mix is
  each game's own.

#### Particles tied to the player

- **First in:** `a1_intro_world_2`: the gloves' install sparks
  (`sound_gg_installed_spark`) and the gloves' pull effects; the pistol's
  muzzle flash and its light (`SetMuzzleFlashEmitLightEnable` above), a
  health station's and a pen's healing (`a2_quarantine_entrance`,
  `a2_pistol`).
- **State:** effects on that player's hands or weapon.
- **Changed by:** the player's own doing.
- **Alone:** no: each game draws them for its own player only.
- **Need:** Per player; others should see a remote player's muzzle flash
  and glove pull (with the weapon and gloves above). Map particles are
  under "Sound and effects" above.
- **Built:** not built: the others see no remote player's muzzle flash or
  glove pull.

### Chapter 1 (HM-279)

Each map's one-off scripted events, one line each: what starts it and its
Need. The wiring, the entities in each event (every one the inventory's
`SCRIPTED` lines name for these maps) and the evidence for *Alone* are in
[campaign.md](campaign.md), "Chapter 1", "What co-op needs here"; each
class is covered by its entry above. Nothing in chapter 1 kills the
player except `a1_intro_world_2`'s `street_hurt_trigger`s
(`trigger_hurt`); its other fail states are blocks (Combine fences, clip
brushes, the hallway's shove back).

**`a1_intro_world`**

- Title sequence: a new game's load, fixed delays. Per player.
  Question: a late-loading client (design question 16 below).
  **Built:** built: each game plays its own.
- Arrival at the refuge (teleport, save, flybys, rooftop striders, intro
  train, citizens): the title's last relay. Shared, host decides; the
  teleport as `point_teleport`. Not alone (HM-184, the compare).
  **Built:** partly built: its scenes, sounds and the train's moves are
  cues (HM-51, `arrival.route`), but the flybys and striders don't play
  the host's animations in a client's game (HM-184, open), and a
  `point_teleport` moves only the host's player.
- Radio and monitor dials: a player's hands. Shared, a player causes it.
  **Built:** not built: the dials turn in the turning player's game only
  ([campaign.md](campaign.md), HM-90's runs).
- The call (`vcd_heist`): a player's place or 30 s, then a player's press
  on `call_button`. Shared, a player causes it (`func_physical_button`);
  the scene as `logic_choreographed_scene`.
  **Built:** built: the press is replayed (HM-30) and the scene is a cue
  (HM-51).
- Refuge switches and the tripod camera: a player's hand; the camera
  aims itself. Shared, a player causes it (`prop_handpose`).
  **Built:** partly built: the switches are hand poses (`prop_handpose`),
  not built; the camera's turn is shared (HM-361, `point_grabbable`).
- Balcony door: a look or a timeout. Shared, host decides (`trigger_look`,
  `prop_animinteractable`).
  **Built:** built (HM-48's looks, HM-33's handles).
- Street strider and the building eater: the first player onto the
  balcony. Shared, host decides (`npc_furniture`, `prop_dynamic_override`).
  Design question 13.
  **Built:** partly built: any player's step counts (HM-30) and the scene
  is a cue, but the strider plays wrong in a client's game (HM-184, open)
  and its screens stand apart (HM-190, open).
- Vista background life: the refuge arrival, random choosers and timers,
  looks. Shared, host decides (`npc_furniture`, `logic_case`).
  **Built:** partly built: random choosers are the host's (HM-63) and the
  puppets play its sequences (HM-120); HM-184 (open).
- Elevator to the basement: a press with a player in the car. Shared, a
  player causes it; who rides needs a decision (`trigger_teleport`).
  **Built:** built: the press and the ride (HM-30, HM-51;
  `elevator.route`); who rides is the open Question.
- Olga at the window: the player's place; random nags. Shared, host
  decides (Olga).
  **Built:** partly built: as Olga.
- Street alarm, metrocops and Combine fences: a scene cue or walking on.
  Shared, host decides (`logic_relay`, `scripted_sequence`).
  **Built:** built: the relays, sequences and fences are the host's
  (HM-30, HM-55, HM-92).
- Olga's alley and the van kidnap: places and looks, a random timer.
  Shared, host decides.
  **Built:** built: places, looks and the random timer are the host's
  (HM-30, HM-48, HM-63); the puppets play its sequences (HM-120).
- Courtyard, garden, TV apartment, patio, snark, cat: places, looks, a
  random timer. Shared, host decides (the snark, cats and rats).
  **Built:** partly built: as the snark, the cats and rats; the TV
  apartment door, HM-122.
- Pigeons: places and looks. Shared, host decides (pigeons). Laundry
  drums: a player's hand. Shared, a player causes it.
  **Built:** partly built: the pigeons as their note; the drums not built
  (hand poses, `prop_handpose`).
- Parked car: a player's shots. Shared, a player causes it.
  **Built:** built: damage-wired props (HM-72, `MAP_KEYS.damage`).
- Eli's capture and the level change (the end): a press, then hands, place
  and cues; random shove-back lines. Shared, host decides; the stun and
  shove as `point_teleport`, the hands as `logic_handsup_listener`, the
  load as `point_clientcommand`. Design question 14.
  **Built:** partly built: the scene, the hands-up lines and the `map`
  command are built (HM-51, HM-90), but the hands are the host's player's
  only (`logic_handsup_listener`) and the stun's `point_teleport` moves
  only the host's player.

**`a1_intro_world_2`**

- Van ride and crash (the start): the load, a look or cue, a timer.
  Shared, host decides; the teleports and health 48 need a decision
  (`point_teleport`, health). Not alone (the compare's van scene and
  `@skybox_reference`). Design question 15.
  **Built:** not built: the van scene and its skybox differ in a client's
  game (P-7.md's compare; `skybox_reference`, `point_teleport`).
- Crashed van, headset and drone: the headset on, random nag timers, the
  player's place and look. Shared, host decides; the headset as
  `prop_russell_headset`.
  **Built:** partly built: the scanner is a scene puppet (HM-120) and the
  nags the host's (HM-63), but the headset only the host's player can put
  on (`prop_russell_headset`).
- Tunnel gate: the player's place. Shared, host decides.
  **Built:** built (HM-30).
- Street soldiers, flybys, drop down, patrol, pigeons, cars, switches:
  places, shots, hands. Shared, host decides (flybys: HM-184); cars and
  switches Shared, a player causes it.
  **Built:** partly built: places, shots and switches as their entries
  (HM-30, HM-72); the flybys HM-184 (open).
- Shed, carousel and ladder: the player's place, a scene's end, physics.
  Shared, host decides (the carousel by P-1's physics rules, HM-107).
  Design question 35.
  **Built:** built: the carousel (HM-107) and the shed's door (HM-30); the
  ladder as `prop_dynamic`.
- Strider on the bridge: the first player's step. Shared, host decides
  (screens: HM-190). Design question 13.
  **Built:** partly built: HM-184 and HM-190 (open).
- Russell's window, locker, cameras, hologram: hands, presses, shots,
  random nags. Shared, host decides; the window, button and figure
  Shared, a player causes it; the monitor as `func_monitor`.
  **Built:** partly built: the window (`solve host russell_entry_window`
  in `chapter1.route`), the button and the figure are shared (HM-30,
  HM-33), Russell as his note; the monitor isn't (`func_monitor`).
- Gravity gloves: both hands in the machine. Per player (the gloves) as
  `info_hlvr_equip_player`.
  **Built:** partly built: the gloves are each player's own, given only
  where the relay runs (`info_hlvr_equip_player`); the training's end is
  shared (HM-93).
- Training, pistol and ammo: the training's end, a clip in (a game
  event). Shared, host decides; whose action as
  `logic_gameevent_listener`.
  **Built:** partly built: the pistol goes to every player (HM-91); a
  client's chambered round or clip moves nothing on
  (`logic_gameevent_listener`).
- Padlock gate: a player's shot; out of ammo. Shared, a player causes it;
  the ammo as `trigger_player_out_of_ammo`.
  **Built:** partly built: the padlock (HM-72); a client's player out of
  ammo gets nothing (`trigger_player_out_of_ammo`).
- Train car and level change (the end): the first player in the car and
  the gate scene's end; random jolt timers. Shared, host decides; who
  rides as `trigger_teleport` (RQ-28: the arriving train).
  **Built:** built: the ride is a cue and the level change the host's
  (HM-51, HM-34); who rides is the open Question.

### Chapter 2 (HM-280)

Each map's one-off scripted events, one line each: what starts it and its
Need. The wiring, the entities in each event (all 203 the inventory's
`SCRIPTED` lines name for these maps) and the evidence for *Alone* are in
[campaign.md](campaign.md), "Chapter 2", "What co-op needs here"; each
class is covered by its entry above. What kills the player here: the
barnacles, the zombies and the headcrabs (their entries); the boiling pot
in `a2_hideout` only burns a hand (`trigger_hurt`). The other fail states
are blocks: the quarantine shield's brush until the console is done, the
battery put back when it falls out of reach, the teleport clips in front
of rising zombies, the boarded passage, the rebar in the train doors, the
roller doors.

**`a2_quarantine_entrance`**

- Opening train ride and arrival (the start): the map's load, the player
  in the car's copy, then fixed delays and the scene's cues. Shared, host
  decides; who is moved into the real car as `trigger_teleport`, the
  copy's border as `point_teleport`. Not alone (RQ-28). Design question 16.
  **Built:** partly built: the scenes and the teleport into the real car
  are cues (HM-51), but the train runs ahead in the host's game (HM-266,
  open).
- First corpses, the drum on the stairs: looks, place, shots. Lines as
  `point_player_speak`; the drum Shared, a player causes it.
  **Built:** built: lines as cues (HM-51), the drum as a prop (HM-31,
  HM-72).
- Two padlocks (and the barnacles' dropped tongues): a player's shot.
  Shared, a player causes it; the ammo check as
  `logic_gameevent_listener`.
  **Built:** built (HM-72; `chapter2.route`).
- Rats: places, looks, shots. Shared, host decides (cats and rats).
  **Built:** partly built: as the cats and rats.
- Multitool and the wire puzzle: the player's place, then a player's
  multitool; random spark timers. Shared, a player causes it
  (`info_hlvr_toner_*`); the equip Per player.
  **Built:** built (HM-33); the equip as `info_hlvr_equip_player`
  (partly).
- Locker hack: a player's hack. Shared, a player causes it
  (`info_hlvr_holo_hacking_plug`).
  **Built:** built (HM-33).
- Console and the quarantine door: places, then a player's battery and
  hands. Shared, a player causes it (`item_combine_console`); the doors,
  screens and battery reset Shared, host decides (RQ-23).
  **Built:** built (HM-33); the console's relay sometimes used up in a
  client's game (HM-239, open).
- Level change (the end): `to_tunnels`, a player walking in. Shared, host
  decides (`trigger_changelevel`).
  **Built:** built (HM-34).

**`a2_pistol`**

- Start: the door shut and locked behind, a line. Shared, host decides.
  **Built:** built (HM-30, HM-51).
- First health vial and wrist pockets: a pickup or place. Per player
  (`info_hlvr_equip_player`).
  **Built:** partly built: as `info_hlvr_equip_player`.
- Zombie behind the fence: place, look, then a player's shot at the
  padlock. Shared, host decides; the padlock Shared, a player causes it;
  `!player` in the enemy finder is the map-relationship question.
  **Built:** built (HM-32, HM-72; `pistol-zombies.route`).
- Boarded passage: place, zombies, shots; random break or fall. Shared,
  host decides (`prop_physics`, constraints).
  **Built:** built (HM-44, HM-63, HM-79).
- Office and crafting station: place, `OnPlayerNear`. The zombie Shared,
  host decides; the station Per player (`prop_hlvr_crafting_station`).
  **Built:** built (HM-32; the station per player).
- Train cars and their zombies: places, shots, damage. Shared, host
  decides (`scripted_sequence`, `npc_zombie`); the teleport clips as
  `point_teleport` (RQ-31).
  **Built:** built: the zombies (HM-32, HM-55); the teleport clips move
  only the player who walked in (HM-366).
- Train doors' rebar: a player's shot or hands. Shared, a player causes
  it (`prop_animinteractable`).
  **Built:** built (HM-72).
- Surprise zombie: place or damage. Shared, host decides.
  **Built:** built (HM-32).
- First headcrabs (vent, pipe, room): a look or place. Shared, host
  decides (`npc_template_maker`, `aiscripted_schedule`).
  **Built:** built (HM-32, HM-55).
- Crank wheel, roller door and level change (the end): a player's hands,
  then `to_hideout`. Shared, a player causes it (`prop_animinteractable`,
  RQ-22); the level change Shared, host decides.
  **Built:** built (HM-33, HM-47, HM-34).

**`a2_hideout`**

- Start: the second crank wheel, the roller door, the roof headcrab:
  hands, place. Shared, a player causes it; the headcrab Shared, host
  decides.
  **Built:** partly built: the wheel (HM-33) and the headcrab (HM-32); the
  roller door ends at another height (HM-238, open).
- Zombie at the glass: a look or place. Shared, host decides
  (`func_shatterglass`).
  **Built:** built (HM-69).
- Barge view puzzle: places, any player's (`trigger_multiple` touch all).
  Shared, host decides (`prop_welded_physics_to_target`). Not alone
  (RQ-29). Design question 36.
  **Built:** not built: the cardboard flies in the host's game only
  (HM-267, open).
- Winch panel and the eye door: a player's presses. Shared, a player
  causes it (`func_physical_button`). Design question 37.
  **Built:** built (HM-30, HM-33).
- Coup gate and the hall of cardboard: hands or place; a random push
  timer. Shared, host decides (RQ-29). Design question 36.
  **Built:** not built: as the barge (HM-267, open).
- Vortigaunt's greeting (saving off from here to the pit): a hand on the
  bell, place. Shared, host decides (the vortigaunt); the bell Shared, a
  player causes it; saving as `logic_playerproxy`.
  **Built:** partly built: the scenes and bell (HM-120, HM-33, HM-51);
  saving off is the host's.
- Kitchen and the boiling pot: a look or timeout, hands; random lines.
  Shared, host decides; eating and burn lines Per player.
  **Built:** built: the scenes and lines as cues (HM-51).
- Cardboard show: the first player into the big room; random nags and
  reactions. Shared, host decides. Design questions 12 and 13.
  **Built:** built (HM-51, HM-63).
- Northern Star and the drop: places. Shared, host decides (HM-191,
  RQ-25). Design question 13.
  **Built:** partly built: the sustenance pair stay in a client's game
  (HM-191, open).
- Level change (the end): `change_level_to_headcrabs_tunnel` at the pit's
  bottom. Shared, host decides.
  **Built:** built (HM-34).

### Chapter 3 (HM-281)

Each map's one-off scripted events, one line each: what starts it and its
Need. The wiring, the entities in each event (all 247 the inventory's
`SCRIPTED` lines name for these maps) and the evidence for *Alone* are in
[campaign.md](campaign.md), "Chapter 3", "What co-op needs here"; each
class is covered by its entry above. What kills the player here: the
headcrabs, zombies, barnacles, manhacks and soldiers (their entries);
`a2_drainage`'s 88 explosive drums and cans, any damage to which kills
"the player" (`PerformFakeExplosiveDeath`, "Death and what follows it");
and in `a2_train_yard` the train (`train_fail_hurt_trigger_*` while it
passes, `train_success_hurt_trigger_*` after the crash), the mission fail
and the drop under the wreck (`trigger_hurt`). The other fail states are
blocks: padlocked and Combine doors, the battery door, Combine fences and
force fields, the barred door, roller doors until a wheel is turned, the
boards, the teleport clips in front of rising zombies, and the doors that
shut behind.

**`a2_headcrabs_tunnel`**

- Start: the drop from `a2_hideout`'s pit; Russell cuts back in: places.
  The level change Shared, host decides; lines Per player.
  **Built:** built (HM-34, HM-51).
- Armored headcrabs at the fence, the padlock: places, then a player's
  shot; a random clip spot. Shared, host decides; the padlock Shared, a
  player causes it.
  **Built:** partly built: the padlock (HM-72); the armored headcrabs as
  their entry.
- Battery and the Combine door: a place, a player's hands. Shared, a
  player causes it (`trigger_lerp_object`); the door Shared, host decides.
  **Built:** partly built: the battery and the door (HM-31, HM-30); the
  lerp of a client's battery isn't tried (`trigger_lerp_object`).
- Shotgun, the bar and the wheel: a player's hands; random foreshadowing.
  The wheel Shared, a player causes it (`prop_animinteractable`); the
  movers Shared, host decides; the shotgun as HM-91.
  **Built:** built (HM-33, HM-91; `chapter3.route`).
- Zombies through the walls: game events (the shotgun), looks, random
  timers. Shared, host decides (`logic_gameevent_listener` Question).
  **Built:** partly built: the zombies (HM-32), but the shotgun's game
  event is the host's player's only (`logic_gameevent_listener`).
- Sewer dangler, dogfight, oil-drum headcrab, leaning zombies: places,
  looks, shots. Shared, host decides (`scripted_sequence`).
  **Built:** built (HM-32, HM-55).
- Wire puzzle and three fences: a player's multitool; random sparks.
  Shared, a player causes it (`info_hlvr_toner_*`); the fences Shared,
  host decides.
  **Built:** built (HM-33, HM-92).
- Two-handed lift and the zombie on the floor: a player's hands. Shared, a
  player causes it; the teleport clip as `point_teleport` (RQ-31).
  **Built:** built: the lift (HM-31); the teleport clip moves only the
  player who walked in (HM-366).
- Flashlight and the swinging body: a place, a player's hands; random
  pushes. The body Shared, host decides; the flashlight design question 31
  (both parts).
  **Built:** partly built: as `item_hlvr_prop_flashlight`.
- Pipe hallway ambush, the far padlock: places, a shot. Shared, host
  decides (`npc_template_maker`); the padlock Shared, a player causes it.
  **Built:** built (HM-32, HM-72).
- Barnacles in the dark, the maze, the boards: places; a random second
  wave; random board breaks. Shared, host decides; the boards Shared, a
  player causes it.
  **Built:** built (HM-32, HM-63, HM-72).
- Level change (the end): `change_level_headcrab_tunnels_to_drainage`.
  Shared, host decides (`trigger_changelevel`).
  **Built:** built (HM-34).

**`a2_drainage`**

- Start: the door behind shut and locked, the flashlight off: load.
  Shared, host decides; the flashlight Per player.
  **Built:** built (HM-30, HM-51); the flashlight per player.
- First dead soldier and the manhack: places, then fixed delays. Shared,
  host decides (`npc_manhack`).
  **Built:** built (HM-95).
- Closet hack: a player's hack. Shared, a player causes it.
  **Built:** built (HM-33).
- Hanging soldiers over the pool: an explosion. Shared, host decides.
  **Built:** built: the explosion runs in the host's game; the props as
  their state (HM-31).
- Manhack fights: places, kills; a random voice delay. Shared, host
  decides; Overwatch's voice Each game alone.
  **Built:** built (HM-95, HM-63).
- Gas-can rooms and their zombies: places, shots; one zombie walks to
  `!player`. Shared, host decides; whose death a can causes is the "Death
  and what follows it" Question.
  **Built:** partly built: the zombies and cans (HM-32, HM-72); whose
  death a can causes is open.
- Barred door and the second crank wheel: a player's hands. Shared, a
  player causes it (RQ-22).
  **Built:** built (HM-33, HM-116).
- Dark pump room: places; a zombie set on the walker. Shared, host
  decides; which player it hunts Needs a decision.
  **Built:** partly built: the zombie (HM-32); it hunts the host's player.
- Two padlocks: a player's shot. Shared, a player causes it.
  **Built:** built (HM-72).
- Exit wheel, the walkie-talkie, level change (the end): hands, place,
  then `to_trainyard`. Shared, a player causes it; the level change
  Shared, host decides.
  **Built:** built (HM-33, HM-34).

**`a2_train_yard`**

- Start: the radio with random static, the flashlight off: place, load.
  The static Each game alone; the flashlight Per player.
  **Built:** built: each game's own.
- Background train: places, the fight. Shared, host decides.
  **Built:** built (HM-51).
- Bridge view, lower-right fight and lower-left patrol: looks, places,
  shots; a random timer. Shared, host decides (HM-277).
  **Built:** built (HM-96, HM-113; `grunts.route`).
- First soldier and the citizen: places, a shot. Shared, host decides;
  the doors shut behind are design question 12.
  **Built:** built (HM-96, HM-97).
- Soldiers versus the zombie, the train leaving: places, fixed delays.
  Shared, host decides.
  **Built:** built (HM-96, HM-51).
- Train cars and the second fight: places, kills. Shared, host decides.
  **Built:** built (HM-96).
- Russell's plan, the nags: kills, places, random nags. Shared, host
  decides (`logic_choreographed_scene`).
  **Built:** built (HM-51, HM-63).
- Train gate's wire puzzle: a player's multitool. Shared, a player causes
  it.
  **Built:** built (HM-33).
- Control station and the console (battery, tank, hack, handle): places,
  a player's hands. Shared, a player causes it (`item_combine_console`);
  the scenes, force field and door Shared, host decides. Design question 18.
  **Built:** built (HM-33, HM-117).
- Train and the lever: a place, then a hand held when the train comes.
  The lever Shared, a player causes it; the result Shared, host decides.
  Design question 38.
  **Built:** partly built: the lever (HM-33); the result as cues (HM-51).
  A client's player holding it: not tried.
- Mission fail: the lever not held. Per player or every player
  (design question 38).
  **Built:** partly built: the fail runs in the host's game only
  (`trigger_hurt`, `point_hlvr_player_input_modifier`).
- Crash, the fade and the move to the wreck: the lever, fixed delays.
  Shared, host decides; who is moved is the `trigger_teleport` Question.
  **Built:** partly built: the fade and teleport turn-on are cues (HM-51);
  the shakes aren't (`env_shake`).
- Advisors' car: a player's hack, hands, look. Shared, a player causes it;
  the scenes Shared, host decides.
  **Built:** partly built: the hack (HM-33); the hatch's hand pose isn't
  (`prop_handpose`).
- Eli's rescue: looks, places, a hand, a gunshot; random nags and shakes.
  Shared, host decides (Eli's Question). Design question 4.
  **Built:** partly built: as Eli.
- Exit platform and the door behind: the blast, a place. Shared, host
  decides; the jump hint Per player.
  **Built:** partly built: the door (HM-30); the blast's particles aren't
  sent.
- Last rooms and the level change (the end): hacks, places; the unnamed
  trigger into `a3_station_street`. Shared, a player causes it (the
  hacks); the level change Shared, host decides.
  **Built:** built (HM-33, HM-34).

### Design questions for chapters 1 to 3

Every **Question:** in this section, gathered and merged where several
entries ask the same thing. Each names the entries and events it touches
and the options seen; none is decided here (the user decides). "Today" is
what the mod does now, from the *Built* lines.

**Which player counts as "the player"**

1. **Which player an enemy goes for:** the nearest (today), the one that
   hurt it, the one it or its squad's enemy finder saw first, or shared
   out between players? Also: the armored headcrabs' leap targets are
   bullseyes by the fence, enough when the client's player stands there?
   (`npc_headcrab` and its three kinds, `npc_zombie`, `npc_manhack`,
   `npc_combine_s`, `npc_enemyfinder`; `a2_drainage`'s pump-room zombie)
2. **Map relationships and outputs aimed at `!player`:** the train yard's
   zombies stay friendly until "the player" hurts one, soldiers "like the
   player until the zombie dies" and turn when "the player" hurts them,
   and `OnFoundPlayer` starts the combat music. Cover every player (any
   player's hit or sighting counts for both), or the host's player only
   (today)? (`ai_relationship`, `npc_zombie`, `npc_combine_s`,
   `npc_enemyfinder`)
3. **Whom an actor looks at:** a citizen, Olga, the snark, Russell's
   drone, the hallway soldiers, or a scene that turns an actor to the
   player. Each game's copy looks at that game's own player, at the
   nearest player, or at the host's player in every game (today)?
   (`npc_vr_citizen_*`, `generic_actor` and its notes,
   `logic_choreographed_scene`, the background walkers)
4. **Whose action moves a tutorial or a scene on** (a chambered round, an
   inserted clip, a wave, a gunshot, a hand reaching Eli): the host's
   player only (today), any player (a client's sent as a request), or
   every player each their own? Can a player without VR reach Eli?
   (`logic_gameevent_listener`, Eli, `a1_intro_world_2`'s training,
   `a2_headcrabs_tunnel`'s zombies through the walls, `a2_train_yard`'s
   rescue)
5. **Hands up in the hallway:** whose hands count, the host's player's
   (today), any player's, or every player's?
   (`logic_handsup_listener`, `a1_intro_world`'s end)
6. **A client's player touching, waving at or throwing something at
   Russell, or tapping and feeding the snark:** should he or it react for
   everyone, as for the host's player? Who gets the geiger and snark
   achievements? (Russell, the snark)
7. **A client's player walking into a citizen:** push the host's citizen
   (a request), or pass through? (`npc_vr_citizen_*`)
8. **Pigeons, the cat and the rats scattering for one player:** does a
   client's player walking near, looking, shooting or moving an object
   scatter them for everyone (a request), only the host's player do so
   (today), or each game's for its own player? (pigeons, cats and rats)

**Moving players, and waiting for them**

9. **A teleport aimed at "the player":** move every player (the elevator
   and van rides, the refuge), only the player who set it off (out of a
   zombie's way, off the moving car), or each game its own player at load
   (the title crawl)? (`point_teleport`)
10. **A player not in the elevator or train car when its teleport turns
    on**, or not near the crashed train: bring them along, or leave them
    to the next checkpoint? (`trigger_teleport`, `a2_train_yard`'s crash)
11. **A fade that goes with a teleport of "the player":** fade only the
    players the teleport moves? (`env_fade`)
12. **A trigger that shuts the way back when the first player walks in**
    (a door closed, a clip turned on, the train yard's doors behind): wait
    for every player, or leave the rest to the next checkpoint?
    (`trigger_once`, `trigger_multiple`)
13. **A scene the first player to arrive starts** (the street strider
    from the balcony, Olga's window, the strider on the bridge, the card
    show with its roller door, the vortigaunt removed when the first
    player jumps into the pit): start it for everyone at once, even if
    another player misses it or is shut out, or wait for every player?
    (`a1_intro_world`, `a1_intro_world_2`, `a2_hideout`)
14. **Eli's capture** starts when the hallway elevator's button is pressed
    with whoever is inside: wait until every player is in the car?
    (`a1_intro_world`'s end)
15. **The van ride:** the van has one seat for Alyx. Where do the other
    players ride, do they wake by the crashed van with her, and does the
    crash set every player's health to 48 or only the host's?
    (`a1_intro_world_2`'s start, health)
16. **A client's game that loads later than the host's:** does the refuge
    begin when the host's title ends, cutting the client's title short,
    or wait for every player? And in `a2_quarantine_entrance`, does a late
    player start in the train car's copy or in the real car with the
    host's? (the title sequence, the opening train)
17. **Olga's nags** wait for "the player" at the window, and walking on
    early cancels her scene: does one player end the nags or cancel the
    scene for both? (Olga)
18. **The control station** shuts its force field and door until 11 s
    after the handle is pulled, so a second player outside is shut out
    for the whole hack: fine, or keep it open for every player?
    (`a2_train_yard`)

**One thing, two players**

19. **Two players grab the same physics prop:** should one be able to
    pull it out of the other's hand (today the first claim wins)?
    (`prop_physics`)
20. **Bodies the map places:** share the pose of every one a player
    knocks, or only those that hold something or hang from a constraint?
    (`prop_ragdoll`)
21. **Two players push one door from opposite sides:** whose push wins,
    and does the other's hand feel the door stop?
    (`prop_door_rotating_physics`)
22. **Two players grab one wheel or lever:** both turn it, the second
    hand slips, or it is one player's until let go (HM-240 proposes the
    last)? (`prop_animinteractable`)
23. **Both players pose a hand on one handle:** does the second
    `OnHandPosed` fire, and should its output run twice? (`prop_handpose`)
24. **Drawings on the whiteboards:** sent stroke by stroke, or each game
    its own? (`func_dry_erase_board`)
25. **Russell's one headset:** does the first player to put it on move
    the story on for both, and does the other get a headset (Russell's
    voice) of their own? (`prop_russell_headset`)
26. **Ammo:** a clip one player takes is gone for both. First come, or
    every player gets it as resin does with `--resin everyone`? And when
    a client's player runs dry at an out-of-ammo spot, should the host
    spawn the ammo, and for whom? (`item_hlvr_clip_*`,
    `trigger_player_out_of_ammo`)
27. **One health station, two players:** whose vial heals whom, and whose
    use does the station show? (`item_healthcharger`)
28. **Two players working one Combine console's racks at once.**
    (`item_combine_console`)
29. **Should the other player see a hack being played?**
    (`info_hlvr_holo_hacking_plug`)
30. **Both players at one crafting station at once.**
    (`prop_hlvr_crafting_station`)
31. **The one flashlight in `a2_headcrabs_tunnel`:** does the second
    player get a light for the dark tunnel? And the pipe hallway ambush,
    the darkness's talk and the save start when the first player takes
    it: does the other player's game start them from that take too?
    (`item_hlvr_prop_flashlight`, the flashlight)
32. **Weapons found in the world:** HM-91's rule (whoever picks one up,
    every player gets it) is kept for later weapons unless the user
    changes it. (`item_hlvr_weapon_*`)
33. **Equipping:** when one player puts their hands in the glove machine,
    walks up to the first toner port or picks up the first health pen,
    does every player get the gloves, the multitool or the wrist pockets,
    or must each player do it? (`info_hlvr_equip_player`)
34. **Gravity-glove training:** does the first player to finish move both
    on (today), or must every player finish before Russell hands over the
    pistol? (`point_training_gravity_gloves`)
35. **The carousel** stops under a player's feet and throws off one who
    rides it while it turns: count every player's feet, as the map counts
    the one player's? (`a1_intro_world_2`)
36. **The floating cardboard** drops while a player stands in the middle
    of the room and flies back when all have left: count every player, as
    the map counts the one? (`a2_hideout`'s barge and hall)
37. **The winch panel** tests any two presses: if two players each press
    one button at once, is that one try? (`a2_hideout`)
38. **The train yard's lever and mission fail:** may any player hold the
    lever, does the train wait while a player is still on the track, and
    when the mission fails (hurt, hands taken, teleport off), is every
    player sent to the fail panels and back, or only the one who failed?
    (`a2_train_yard`, `trigger_hurt`, `point_hlvr_player_input_modifier`)
39. **A manhack held in one player's hand:** what does the other player
    see, can they shoot or take it, and whose game decides it is held
    while the host's AI flies it? Does a client's punch count as the
    host's would? (`npc_manhack`)
40. **A headcrab on a client's player's face:** can only that player pull
    it off, or can the other pull or shoot it off too? Does the bitten
    player alone get a poison bite's slow return? (`npc_headcrab`,
    `npc_headcrab_black`)
41. **A barnacle holding one player:** does the other see them lifted,
    can they free them by shooting it, and can one barnacle hold two
    players? An item on its tongue in one game: can a player in the other
    take it? (`npc_barnacle`, `ai_attached_item_manager`)
42. **A grenade thrown at one player that lands by the other:** does the
    blast hurt both (today the host hurts every avatar in reach)? Can a
    client's player pick up a soldier's grenade and throw it back? (a
    grunt's grenade)

**Each player's own experience**

43. **Alyx's own lines:** both players are Alyx. Lines one player's doing
    starts (the shotgun struggle, a first kill): heard by every player, or
    only the one who did it? Should Russell's radio speak to both, and
    does the vortigaunt's greeting silence both players or only the one
    who rang the bell? (`point_player_speak`, the vortigaunt)
44. **A hint the host's logic starts** (the multitool lesson, the health
    station lesson): show it to every player who hasn't done it yet, or
    only to the player whose action started it? (`point_instructor_event`)
45. **Seeing each other's health:** on the avatar, or not at all? (health)
46. **Death:** nobody dies today. Should a death the map scripts as a
    fail (the gas room, the train yard's mission) restart the scene for
    every player? A drum or can one player shoots: does it kill the
    host's player (the map's `!player`), the shooter, or everyone there?
    (death, `a2_drainage`'s gas-can rooms)
47. **Saves:** loading a save with two players loads the host's; does a
    client's player keep what it carried or take what the host's save
    says? What does a checkpoint mean for a player who is far away or
    mid-fight when the host's game autosaves? (saves and checkpoints)
48. **Settings that change shared things:** single-controller mode and
    the accessibility answers are each player's own setting, but change
    movers and scenes every player shares: whose setting counts?
    (`func_movelinear`, `hl_vr_accessibility`)
49. **Russell's lab monitor** shows the player's own headset view: each
    game its own player, or the host's on every screen? (`func_monitor`)
50. **Difficulty:** health and damage come from the skill files, so whose
    difficulty applies, the host's for everyone? (all enemies)
51. **Ammo balancing** gives out ammo by reading the player's ammo
    (`hlvr_player_ammobal_*`, `sk_*_max_additional_ammo_shots`): whose
    ammo does it read with two players? (all enemies, `item_item_crate`)

### Checks only a person can make

Things only a person in VR can see or feel, in plain words. Two players:
"the host" is the player whose game hosts, "the client" is the other.
Most are done as the client, since the host's game runs the story.

**Bodies, hands and held things**

1. Watch the other player: do you see their head and both hands, what
   a hand holds, and their hand on a door handle or wheel?
2. Watch the other player hold and fire a weapon and reload it: do you
   see the weapon, the muzzle flash and the clip, and hear the shot?
   (Today the avatar has no weapon.)
3. Let the other player pick up, throw and gravity-pull objects: does the
   object ride their hand, fly to it and land where it should?
4. Look at the other player's wrists and, in `a2_headcrabs_tunnel`'s dark
   tunnel, their flashlight: do you see what sits on a wrist and the
   beam, and does it matter that you might not?
5. As the client, swing a door the host is also pushing, and turn a wheel
   the host holds: does it feel solid, does your hand get pulled along,
   and does anything snap back and forth?
6. As the client, put your hand on a handle the host already holds: does
   your hand snap to it?
7. Press a winch-panel button as the host: does the client see it go in
   (a script can't move it)?
8. As the client, walk through Xen plants and tentacles: do they react to
   you in the host's game, and does it matter?
9. Draw on a whiteboard as the client: does your marker look right in the
   host's view, and does the drawing show there?

**Enemies on the client's player**

10. Let a headcrab leap at you as the client: does it land on your face,
    how often, what happens while it is there, and can the host shoot or
    pull it off?
11. Get bitten by a poison headcrab as the client: does health come back
    slowly, and can the bite kill?
12. Shoot an armored headcrab's shell as the client: do the shots bounce
    off as they do for the host?
13. Let a zombie swipe at you as the client: does the hit come when the
    arm meets you, from as far as in single player, and take as much?
14. Knock a zombie down with a thrown object as the client: does it fall
    and get up the same for both players?
15. Get held by a barnacle as the client, and watch the host get held:
    are you lifted, does the other see it, can they shoot you free?
16. Grab a manhack out of the air as the client, and punch one: does it
    stay held and grind, and does the punch knock it away as in single
    player? Let its blades hit you: how much does each hit take, and are
    its eye glow and buzz there?
17. Stand in a soldier's fire as the client: does each hit take what it
    takes in single player (7 on Normal), and does its gun point where it
    shoots?
18. Shoot a soldier in the head as the client: does it take as many shots
    as for the host? (The game counts a head 1.5 times; today a client's
    head shot counts 1.0.)
19. Let a soldier's grenade land by you as the client: the warning, the
    explosion's look and sound, and what it takes.

**Characters**

20. Walk past the street's and courtyard's citizens as the client: do any
    turn their heads to you, to the host, or to no one? (And in single
    player, which citizens look at the player, and when.)
21. Walk into a citizen as the client (and in single player): does it
    step aside, get pushed, or let you through?
22. Touch Russell's head, back and hands as the client, wave at him and
    give him the bird: does he flinch and react as for the host?
23. Tap the snark's jar as the client: does it react?
24. Watch Olga, the citizens and the vortigaunt in their scenes as the
    client: do their lips, faces and gestures play, or do they stand
    still while their lines play?
25. Walk up to the pigeons in the beer garden and on the balconies as the
    client, then as the host: do they fly off for both players, and only
    once?

**Chapter 1**

26. The title sequence as the client: the text, the dossier, the logo,
    then the refuge; and what you see if your game loads after the host's
    title has ended.
27. Turn the refuge's radio and monitor dials as the client: does the
    host hear and see the change?
28. The street strider from the balcony as the client: its walk, the
    street cracking under its feet, the cable lighting the building
    eater.
29. Ride the elevator down from the refuge with both players in the car,
    then with one left outside: where does each end up, and does the fade
    come for both?
30. Eli's capture as the client: the scan, the hands-up lines for your own
    raised hands (and the host's), the shove back when you step out, the
    shock and the load into the next map.
31. The van crash as the client: is the scene and the sky where it should
    be, and where do you wake?
32. Put on Russell's headset as the client.
33. Ride the carousel with both players at once.
34. The train car at the end as the client: the doors closing, the jolts
    and rumble in your controllers, and the fade into
    `a2_quarantine_entrance`, inside the car with the host.

**Chapter 2**

35. The opening train ride as the client: the city going past, the jolts
    and rumble, the stop, the doors opening, and the move into the real
    car beside the host.
36. The wire puzzle as the client: turn a junction with your own
    multitool, and watch the host turn one: does the power flow show in
    both headsets?
37. The quarantine console as the client: the battery, the console's
    fingers and screens, and the quarantine door opening.
38. The barge and hall cardboard from the right spot as the client: does
    the picture form, and does it fall when the other player walks into
    the middle?
39. Press the winch panel's buttons with both players.
40. The vortigaunt as the client: ring the bell, watch the greeting, the
    kitchen, the card show and the star toss; eat a gland and put a hand
    in the pot.
41. In `a2_pistol`'s train cars, step in front of a rising zombie as the
    client: are you moved back, and is the host moved instead? Do the
    drums in the music rise as zombies come near you?

**Chapter 3**

42. The shotgun as the client: pull the bar, turn the wheel, watch the
    zombie lowered, pull the shotgun from its hand; then the zombies
    bursting through the walls in both headsets.
43. The flashlight as the client: the swinging body, taking the light,
    and the dark ambush while the host holds it.
44. The armored headcrabs at the fence as the client, the padlock, and
    carrying the battery to the power unit.
45. In `a2_drainage`, carry a crank wheel to its socket and turn it as the
    client: does the roller door rise for both?
46. In the dark gas-can room, let the other player shoot a can near you.
47. The control station as the client: the tank lockers, the console's
    tank and hack, pulling the handle with the gloves, and the force
    field and door.
48. Hold the switch lever as the train comes, as the client; then the
    crash, the fade and the move to the wreck for both players.
49. Eli's rescue as the client: the look at the pod, your hand to Eli,
    the vortigaunt's blast, the platform and the jump.
50. The advisors' car as the client: the hatch's hand pose and the look
    at the advisor.

**Views, sound and the controllers, all chapters**

51. Fades, shakes and the train tunnel's vignette in the client's
    headset: do they come at the right moment? (Shakes and the vignette
    don't reach a client today.)
52. Sound as the client: the radio's stations in `a1_intro_world`, indoor
    and outdoor mixes under the skylights, Russell's radio and Alyx's
    lines: heard at the right moment, once, and following your own
    place?
53. Climbing, ladders and teleport landing spots as the client: do the
    climbs open when the host's logic opens them (the balcony ladder in
    `a1_intro_world_2`)?
54. The title in `a1_intro_world` as the client: are your hands hidden
    and teleport off until it ends, and do they come back?

**Not measured yet** (a quiet run without VR can do these, see "Where the
game keeps enemy numbers"): each enemy kind's sight distance, field of
view and hearing range; a zombie's swipe reach and walking and sprinting
speeds; a manhack's flying speed; a soldier's gun range.
`manhack_flight_*`, `vr_manhack_deploy_velocity_threshold` and
`combine_eyepos_*` printed nothing in s91 (not readable as cvars).

## Chapters 4 to 6

Chapters 4 (Superweapon), 5 (The Northern Star) and 6 (Arms Race):
`a3_station_street` to `a3_c17_processing_plant`, six maps
(`a3_station_street`; `a3_hotel_lobby_basement`,
`a3_hotel_underground_pit`, `a3_hotel_interior_rooftop`,
`a3_hotel_street`; `a3_c17_processing_plant`). The inventory finds 26
classes first seen here, and 23 variants: old classes with a model or kind
first seen here (`--variants --chapters 4-6 --new`, see "How to check it is
complete"). Everything else in these maps already has its entry under
chapters 1 to 3.

**In short (HM-294).** 52 entries for the 26 new classes and 23
variants (some share one) and the player's own systems, not counting
the part the captain, charger and suppressor share, and 121 one-off
events in the six maps.

- **Needs.** An entry counts once for each value its *Need* names, so the
  numbers overlap: 44 entries need something shared (23 host decides, 28
  a player causes it), 5 name each game alone, 20 per player for at
  least a part, and 1 needs a decision (`trigger_xen_foliage_interaction`;
  the batch's other open choices are Questions on entries whose Need is
  set).
- **Built today.** Entries: 25 built, 19 partly built, 8 not built.
  Events: 31 built, 86 partly built, 4 not built.
- **What is most often missing:** classes nothing shares yet (the
  reviver's heart, bloaters and grenade plants, the piano, the cable
  bolts and their blasts, the substation car's `ghost_actor`, the
  electrified traps, and `prop_handpose` ladders and buttons), movers
  whose moves aren't sent (the `func_tracktrain` elevators, the scissor
  lift's `prop_dynamic`), what the new enemies add to the grunt and the
  headcrab (the charger's shield, the suppressor's sweep, the reviver
  taking a body), and map logic aimed at the host's player.
- **Read, not run.** No chapter route reaches chapters 4 to 6 yet, so
  every *Built* line here comes from the code and the tables generated
  for these maps (`RANDOM_LOGIC` and `MAP_KEYS` in hlamp_world.lua,
  hlamp_storycues.lua), not from a run.
- **Gathered at the end:** 14 new design questions, 26 of chapters 1 to
  3's raised again, and 57 checks only a person in VR can make.

This section adds to chapters 1 to 3's entries and never rewrites them: a
class used here the way its entry already says needs nothing new; one used
in a new way gets a variant entry here, or a line under its old entry
saying what is new, marked with the ticket. Each kind below has a full
entry for each of its new classes and variants (some share one), written
by the ticket named in the kind's heading.

### Enemies and NPCs (HM-288, HM-289)

HM-288 covers the Combine captain, charger and suppressor in depth
(`npc_combine_s` with their own models); HM-289 the reviver, runner
headcrabs, makers, crows and the zombie noise. Both research the same parts
as chapters 1 to 3's enemies.

- `npc_zombie` `revivable=true` `waitforrevival=true`
  (a3_hotel_underground_pit): zombies the reviver can take over; entry
  below (HM-289).
- `npc_headcrab_runner` (a3_hotel_lobby_basement): the reviver; entry
  below (HM-289).
- `npc_crow` (a3_station_street): entry below (HM-289).
- `npc_maker` (a3_hotel_interior_rooftop): entry below (HM-289).
- `point_zombie_noise_generator` (a3_c17_processing_plant): entry below
  (HM-289).

#### The captain, charger and suppressor: what they share (HM-288)

All three are `npc_combine_s`, the grunt's class with another model
(chapters 1 to 3's `npc_combine_s` entry, "the grunt" below). Everything
that entry says holds for them unless an entry here says otherwise. Each
entry below gives only what differs, and says "as the grunt" for the rest.

**Sources.** "skill_hlvr.cfg" with the difficulty files beside it (Story,
Easy, Hard), as in "Where the game keeps enemy numbers". "cvar, s92": the
values no file sets, read one by one in a quiet no-VR game at difficulty 2
(`docs/research/enemies-runs/s92.txt`). "s93", "s94": one of each spawned
alone in `a2_pistol` (as s86 did for a grunt), with health and the
entities it carries read back. "Map data": the six maps' lumps, templates
included, read on 2026-12-14 (25 of the three: 10 captains, 10 chargers, 5
suppressors). "Model": each model's key values, hitboxes and sequences
(`tools/modelseqs.py` and its reader); the sequence names are in
[combine-sequences.txt](combine-sequences.txt). "Talker": the game's
`scripts/talker/npc_combine_*.txt`; "weapon scripts":
`scripts/weapon_*.txt`; "surface properties":
`scripts/surfaceproperties_game.txt` (all in `pak01`). "server.dll": names
only, as before.

- **One class, four kinds.** The game tells them apart by a speech
  context, `combine_class`: `default` (the grunt), `officer` (the captain),
  `charger`, `suppressor` (talker, `npc_combine_criterion.txt`;
  `COMBINE_CLASS_*` in server.dll). `combine_force_spawn_class` is -1 (cvar,
  s92): by its name, the class comes from the model unless forced.
- **What none of the three has:** the grunt's gas tank. The grunt's model
  has two `npc_combine_grunt_gastank` hitboxes (group 11) and a
  `gastank_markup`; the captain's, charger's and suppressor's have neither
  (model). Spawned alone, none of the three carries a frag grenade; a
  grunt spawned the same way does (`item_hlvr_grenade_frag` with its
  handle, s94; s93).
- **Keys the maps set on them:** `additionalequipment` `default`,
  `tacticalvariant` 0, `usemarch` 0, `grenade_proclivity` 1 and spawn flags
  516 (4 and 512, fade corpse) on all 25, except the bridge captain
  (below). `manhack_proclivity` 0.5 to 1 (lower only on captains),
  `initial_manhack_delay` 10 or 20, `nummanhacks` 1 on four (three
  captains and the station's first charger), `min_advance_range_override`
  96 to 500 on eight, and `sentry_position_name` on eight (map data). No
  health, damage or sense key, as for the grunt.
- **Mixed squads** (map data, talker): a squad shares one enemy, as the
  grunt's does. The captain gives orders aloud: its lines are "order
  calls" (`IsOrderCall`) that name the kind answering
  (`ResponderIsCharger`, `ResponderIsSuppressor`, `ResponderIsOfficer`), on
  21 of its concepts (advance, attack the cover, flank by grenade,
  overwatch, suppress, retreat to reload, ...). Grunts and suppressors have
  an `OrderResponse` concept (so does the captain's); the charger has
  none. What an order changes in the squad's AI, beyond speech, isn't in
  the data. The 25 are in 13 squads (`squadname`, map data): a captain
  with a grunt (`squad_interior_1`, `bridge_squad_1`), joined later by a
  charger (`patrol_squad_1`); a captain and a charger, with a grunt and
  two manhacks as reinforcements (`station_exit_squad_1`); a captain, a
  charger and grunts (`street_squad_1`, `resupply_reinforce_squad`); a
  captain, a suppressor and a grunt (`resupply_squad`); a captain, a
  charger and two manhacks (`resupply_return_squad`); a charger and a grunt
  (`station_squad_1`); a charger and a suppressor
  (`courtyard_exit_squad_1`); and three suppressors' own squads, each with
  an enemy finder (`supp_battle_combine_squad_1`, `supp_intro_retreat`,
  `sweep_squad_1`). Five have none (the monitor's captain and charger,
  the charger's first entrance, the toner trap's charger, the officer's
  search).
- **Alone (all three):** no, as the grunt: one AI and squad, run in the
  host's game, and only the host's game makes the templates and runs the
  scripts.
- **Built (all three):** partly built: every `npc_combine_s` is the
  grunt's kind (`KINDS` in hlamp_npcs.lua; HM-96, HM-113): one AI and
  squad in the host's game; place, pose, health, death, gun and carried
  items in every game; a client's shots as requests; fire at the nearest
  player's avatar, 7 a hit. What each of the three adds is not built
  (below). None has been run here (no chapter route reaches chapters 4 to
  6).

#### `npc_combine_s` `model=combine_captain`

- **First in:** `a3_station_street` (2), then `a3_hotel_street` (4) and
  `a3_c17_processing_plant` (4); all from templates (map data). The maps
  call it "officer"; so does the game (`sk_combine_officer_health`,
  `combine_class` `officer`).
- **State:** as the grunt, plus: its manhack (carried, thrown), and on one
  captain a flashlight (below).
- **Changed by:** as the grunt, plus `SetAllowedToDeployManhacks`,
  `SetTacticalVariant`, `LookOn` and `SetPatrolBlind` from the maps (map
  data).
- **Model and animation:** `models/characters/combine_soldier_captain/combine_captain.vmdl`,
  graph `combine_soldier_new_content_procedural` (the grunt's). Its 875
  sequence names are exactly the grunt's, so all six of the grunt puppet's
  names play on it (model; [combine-sequences.txt](combine-sequences.txt)).
  This answers campaign.md's "the captain's model was never read": it is
  under `combine_soldier_captain/`, not `combine_captain/`.
- **Senses:** as the grunt. By server.dll's names it has its own eye and
  gun heights (`combine_eyepos_standing_officer`,
  `combine_eyepos_crouching_officer`, `combine_gunpos_standing_officer`),
  but these are no console variables (`cmd` printed nothing for them, s92)
  and the model's key values give no eye position, so the values aren't
  readable. The bridge captain starts with its looking off (spawn flag
  65536, Half-Life 2's "start LookOff"; the map's relay sends `LookOn`),
  and gagged (flag 2). The squads' enemy finders see all round, 512 to
  1600 units (map data, below).
- **Targets and squads:** as the grunt, and it gives the squad's orders
  aloud (above). Map relationships: one ignores barnacles
  (`officer_relation_ignore_barnacle`); the monitor scene and the bridge
  apply a relationship to `!player`.
- **Movement and behaviour:** as the grunt; it runs slower (run speed 140,
  the grunt's 165; walk 61, injured 70, model's `MovementSettings`). It
  throws a manhack (`SCHED_COMBINE_THROW_MANHACK`, `manhack_deploy_all`,
  server.dll, model): spawned alone it carries an `npc_manhack_attached`
  (s93), `combine_always_throw_manhack` 0, `combine_manhack_throw_zforce`
  200 (cvar, s92), and the maps lower its `manhack_proclivity` (0.5 to 0.8
  on seven). The bridge's script forbids it after the fight
  (`SetAllowedToDeployManhacks` 0).
- **Attacks:**
  - **Its gun** (`weapon_ar2`, s93): 12 a hit (`sk_npc_dmg_ar2`,
    skill_hlvr.cfg; Story 3, Easy 9, Hard 18), clip 30, sound
    `CombineAR.Fire` (weapon scripts). Range isn't in the data. Rate of
    fire and aim as the grunt (the same `combine_firing_*` and
    `combine_aimrefine_*` cvars).
  - **Kick:** 10 (`sk_combine_s_kick`), as the grunt.
  - **Its manhack:** a `npc_manhack` once thrown (chapters 1 to 3's entry).
  - **Grenades:** none carried of its own (s93); one captain gets a frag
    grenade from its item manager (the station exit's, below). Its talker
    has a grenade order (`AnnounceAttack_Grenade`).
- **Health and damage taken:** 80 (`sk_combine_officer_health`,
  skill_hlvr.cfg; Story 28, Easy 56, Hard 90; s93 read 80/80). Its hitboxes
  are the grunt's without the gas tank: head 1.5 times
  (`sk_combine_dmg_head`), the rest 1 (model, skill_hlvr.cfg). It staggers
  as the grunt (`sk_combine_stagger_time` 4.5, cvar, s92, by its name).
- **How the maps script it** (map data):
  - **The monitor** (`a3_station_street`, `monitor_template_1`): a captain,
    a charger and a grunt seen through a screen (`func_monitor`); they walk
    out with forced aim, the captain signals (`call_for_backup`,
    `signal_forward_all`), a relationship to `!player` is applied, and all
    three are removed after 30 s (`monitor_npc_*` `Kill`). Their deaths
    count to 3 (`monitor_counter`).
  - **The station exit** (`station_exit_squad_1`): a captain and a charger
    run a path in combat state (`aiscripted_schedule`, run a path,
    combat); the squad's enemy finder (1024 units, all round) is turned
    off 2 s after they are made and on again by a trigger. A timer
    decides reinforcements: if both die before it ends, a grunt comes
    (`station_exit_soldier_timer_ended_1` `OnFalse`). Triggers switch the
    captain's tactical variant to 3 and back to 0 (a value Half-Life 2
    didn't have; its meaning isn't in the data).
  - **Hotel street, `street_squad_1`:** a charger, the captain and a grunt
    enter by scripted sequences 0, 1.75 and 4 s apart
    (`post_hotel_courtyard_cap` for the captain); script events set its
    graph's `b_ss_aim_on` and `b_firing`, so it fires during the entry.
    Three deaths bring `street_squad_2` 2 s later; the second squad's
    templates turn the squad's finder (1024) on for 5 s; five deaths stop
    the music. `OnFoundEnemy` starts the music.
  - **Hotel street, `patrol_squad_1`:** a captain runs to a spot in
    combat state; when it and its grunt are dead (`OnKilled`, counter 2) a
    charger arrives 1.75 s later through a door (below).
  - **Hotel street, `squad_interior_1`:** a captain and a grunt; the
    captain's entry is `tenements_apartment_cap`; a 600-unit finder is on
    for 3 s, and four headcrab deaths in the next room make a new one.
  - **The bridge** (`bridge_squad_1`): made when a trip mine explodes (an
    `item_hlvr_weapon_tripmine`'s `OnExplode`). The captain and a grunt
    start blind and gagged and shoot at five `npc_bullseye`s (35 health)
    on an apartment; 25 s later the finder (512) turns on. When the player
    reaches the trigger, they `LookOn` and a relationship to `!player`
    applies. At the exit trigger they patrol blind, take tactical variant
    3, may no longer throw manhacks, the relationships revert and the
    nav blocker opens; they retreat to their sentry spots and a trigger
    removes them there (`Kill`, counter 2 kills the finder).
  - **The processing plant's resupply squad** (`resupply_squad`): a grunt
    checks a battery in a scripted sequence; if it notices anything
    (`OnPatrolBlindBroken`, `OnFoundPlayer`, `OnHearCombat`, `OnHearWorld`,
    `OnDamaged`) or the player passes a trigger, the captain and a
    suppressor are made and run in (alert, interruptible only by death).
    The finder (1600) is on from the start and is removed when the
    suppressor dies. Three deaths save the game (`SaveDangerous` 5) and
    Alyx speaks 8 s later.
  - **Reinforcements** (`resupply_reinforce_spawn`): 1 s after a battery
    or a reviver heart goes into the power unit, a charger, a grunt (1 s)
    and a captain (4 s) run in; an upper-left cover node is off until a
    trigger. Three deaths save.
  - **The return squad** (`resupply_return_squad`): when the scanner
    scene ends (`scanner_return_end`, or an earlier trigger), a captain, a
    charger and two manhacks; the captain speaks
    `COMBINESOLDIER_CHOREO_C17PP_BATTERYARENAOFFICER`; its finder (1024)
    goes 3 s after the player first hurts the captain
    (`OnDamagedByPlayer`); a trigger at the sentry spot sets tactical
    variant 3 on entering, 0 on leaving. Four deaths save.
  - **The officer's search** (`officer_intro_npc`, no squad): a captain
    with a flashlight (a `prop_dynamic_override` and a `light_spot`
    parented to it, switched on and off at set times by a relay) searches
    on a scissor lift (`soldier_patrol_scissor_lift_tk06`), blind to
    patrols, ignoring barnacles, speaking `C17PP_SEARCHING` three times. A
    look trigger (or its failsafe) starts it; when its patrol blindness
    breaks or a cancel trigger fires, it retreats running; the sequence's
    end or a trigger removes it with its children (`KillHierarchy`).
  - **Speech:** `SpeakResponseConcept` `COMBINESOLDIER_CHOREO_*` lines from
    templates and relays, `CancelSpeech` on triggers.
- **How it dies:** a ragdoll, as the grunt; its helmet breaks into pieces
  (18 in the model's `break_list`, the grunt's too, faded after 20 s).
  What the maps hang on captains (`ai_attached_item_manager`, `item_1`,
  `item_2`): a manhack on seven, a frag grenade on one, an energy gun clip
  on two, an SMG clip on one, a health vial on one (map data). Spawned alone
  it carries two energy gun clips and a manhack (s93); whether a manager's
  items replace or add to those wasn't measured. What its carried manhack
  does at its death wasn't measured. `OnDeath` to counters, saves and
  finders.
- **Need:** as the grunt (Shared, host decides; a client's shot is a
  request; a hit on a player is Per player, decided by the host); its
  manhack is Shared, host decides from the throw on; its flashlight is
  Shared, host decides (map logic).
- **Built:** partly built: as the grunt (above). Its manhack, once thrown,
  is an `npc_manhack` and shared as one (HM-95), but the throw isn't
  tried; its glove light (`light_spot`) isn't sent (lights aren't,
  `light_omni`'s entry).
- **Question:** a captain's orders name what it sees ("calloutentity"):
  with two players, which one do its lines and the squad's orders follow
  (m2's question 1)? Its manhack throw: at which player? The bridge's
  relationship to `!player` and its trigger: cover every player (m2's
  question 2)? A squad that only reinforces if both die before a timer:
  does a second player's help count for the host's timer (it does, the
  deaths are the host's)?

#### `npc_combine_s` `model=combine_soldier_heavy`

- **First in:** `a3_station_street` (5), then `a3_hotel_street` (2) and
  `a3_c17_processing_plant` (3); all from templates (map data). The game
  calls it the charger (`sk_combine_charger_health`, `combine_class`
  `charger`, `npc_combine_charger` in server.dll); the maps call it
  "charger" and "heavy".
- **State:** as the grunt, plus its shield (up or down) and its baton (in
  hand or not), its melee charge.
- **Changed by:** as the grunt, plus `SetForceShield` from the maps (map
  data).
- **Model and animation:** `models/characters/combine_soldier_heavy/combine_soldier_heavy.vmdl`,
  its own graph `combine_soldier_heavy_bexperiment`, with three parameters
  the grunt's lacks (`b_melee_charge`, `b_melee_mode`,
  `f_injured_turn_speed`) and without `b_suppressor_windingup` and
  `f_crouch` (model). 695 sequences, 339 the grunt's: of the grunt
  puppet's six names it has `motion_match_walk_01` and `stumble_n` only.
  Its own looping ones a puppet could use: `idle_sg_up` and
  `hev_patrol_idle` (idle), `com_heav_stand_idle_aiming_01_finished`
  (aiming), `com_sol_hev_run_sg_combat_cycle_01_n` and `sprint_alt_heavy_n`
  (run), `com_hev_baton_sg_shield_stand_idle_01` and
  `com_hev_baton_sg_shield_run_cycle` (shield and baton), and
  `com_hev_baton_sg_shield_runattack_med_01` (the charge); others:
  `com_hev_aim_sg_shield_deploy_01_to`/`_idle`/`_from` (the shield),
  `shoot_SG_gest`, `com_sol_hev_sg_reload_01`, `explosion_death_n`. It has
  no grenade throw. The full list:
  [combine-sequences.txt](combine-sequences.txt).
- **Senses:** as the grunt; its own eye and gun heights by server.dll's
  names (`combine_eyepos_standing_charger`, `combine_gunpos_*_charger`),
  not readable (s92).
- **Targets and squads:** as the grunt. Of the ten, five are in a squad
  with a captain and one more walks beside one (the monitor), two are
  alone (its first entrance, the toner trap), one is with a grunt and one
  with a suppressor (map data).
- **Movement and behaviour:** slower than the grunt: run 100, walk 54,
  crouch 67, injured 70 (model). Its own schedules: advance behind its
  shield (`SCHED_COMBINE_CHARGER_SHIELD_ADVANCE`) and hold behind it
  (`_SHIELD_STANDOFF`) (server.dll). By the cvar names (s92): it advances
  with the shield within 250 units (`combine_chargershield_advance_distance`),
  keeps it up at least 3 s plus up to 3 more (`_min_time`, `_extra_time`)
  and waits 3 s to raise it again (`_reuse_time`). The shield is a
  `combine_attached_armor_prop` made on it when raised and removed when
  lowered (s94, `SetForceShield` 1 then 0). Its charge: a run with shield
  and baton that ends in a blow or a feint (`..._runattack_far`/`_med`/
  `_short`/`_stand` and `_fake_` versions, model;
  `AE_CHARGER_POUND_IMPACT`, server.dll). It says it is about to charge or
  raise the shield (`PrepareCharge`, `PrepareShield`, talker).
- **Attacks:**
  - **Its gun** (`weapon_shotgun`, s93): 8 pellets of 8 each
    (`sk_npc_dmg_buckshot` and its comment, skill_hlvr.cfg; Story 2, Easy
    5, Hard 10), clip 6 (weapon scripts; `combine_shotgun_maxammo` 6,
    cvar, s92), sound `CombineShotgun.Fire`. `combine_charger_autofire_time`
    1.5 (cvar, s92; by its name, how long it fires on its own). Range
    isn't in the data.
  - **The baton blow:** 100 (`sk_npc_dmg_charger_melee`, cvar, s92),
    within 60 units (`combine_charger_melee_range`); a
    `weapon_charger_melee` with the stun stick's sounds (weapon scripts).
    What it does to a VR player is a person-only check.
  - **The shield's flash:** a raised shield can flash (by the names:
    chance 0.5, `combine_chargershield_flash_chance`, cvar, s92;
    `ChargerShieldFlashBurn`, `Combine.Flashbang*` sounds, server.dll;
    retina-burn particles `npc_combine_charger_shield_retina_burn*`; it
    says whether the flash worked, `FlashSuccess`/`FlashFailed`, talker).
    By those names it blinds the player it flashes for a moment. Not
    measured: a player without VR is ignored (enemies.md, s6).
  - **Kick:** 10 (`sk_combine_s_kick`), as the grunt.
  - **Grenades:** none of its own (s93), no throw animation; the toner
    trap's charger has a grenade from its item manager (map data).
- **Health, armour and damage taken:** 100 (`sk_combine_charger_health`,
  skill_hlvr.cfg; Story 35, Easy 70, Hard 110; s93 read 100/100). Its
  hitboxes add armour: both shoulder pads, the left forearm (the shield
  arm) and the gun hand are `npc_combine_soldier_armor`, hit group 10
  (Half-Life 2's "gear"), and its spine has a second, `kevlar` set (hit
  group 3) (model). The armour surface lets a bullet through with 5% of
  its damage (`bulletPenetrationDamageModifier` 0.05, distance 0.25,
  surface properties); the kevlar surface has no damage setting. The head
  is the grunt's (1.5 times). What a shot on the shield itself does, and
  what group 10 takes, weren't measured: shoot a charger's shoulder pad
  and its chest in a quiet run and read its health (`hle_hp`). Killing it
  with its shield up is an achievement
  (`SKILL_KILL_CHARGER_WHILE_SHIELD_UP`, server.dll).
- **How the maps script it** (map data):
  - **Its first entrance** (`a3_station_street`, `charger_intro_npc`, no
    squad): a trigger makes it; a scripted sequence
    (`first_heavy_encounter`) looks at `!player`, breaks a window and kicks
    a door open (script events 05, 06), sets its graph's `b_ss_aim_on` and
    `b_firing` by script events; when it ends, its shield is forced up for
    6 s (`SetForceShield` 1, then 0).
  - **The toner trap's alarm:** powering the alarm's toner path
    (`OnPowerOn`) makes a charger 2.2 s later that walks to investigate
    (`aiscripted_schedule`, walk, interruptible by damage) speaking
    `CHARGERINVESTIGATES`; its death enables the trap's exit save.
  - **The monitor** and **the station exit** (with the captain, above);
    `patrol_combat_reinforce_template_1` makes another charger with a
    grunt only if the station's patrol dies before a timer.
  - **Hotel street:** first of `street_squad_1` to enter
    (`post_hotel_courtyard_heavy_shield_out`, shield up from 4.55 s to
    6 s); and the `patrol_squad_1` reinforcement, whose script event 03
    unlocks a door and pushes it open with an `env_physexplosion`.
  - **The processing plant:** first of the reinforcements after the power
    unit (above), in the return squad, and the courtyard exit: with a
    suppressor it runs in with forced aim; `OnFoundPlayer` stops its
    schedule, frees its aim and starts the music; its death makes the
    squad's finder.
- **How it dies:** a ragdoll; it has its own explosion deaths
  (`explosion_death_n`, `_e`, `_s`, `_w` and `_absolute_` versions, model;
  `combine_explosive_death_*` forces 10000 to 30000, cvar, s92). Helmet
  pieces as the captain's. Item managers hang a health vial on four (one
  of them a frag grenade too) (map data). Spawned alone it carries
  only its shotgun (s93).
- **Need:** as the grunt; its shield (up, down, the prop) and baton are
  Shared, host decides; the shield's flash on a player is Per player,
  decided by the host; the baton's hit on a player is Per player, decided
  by the host.
- **Built:** partly built: as the grunt (above), with the grunt's numbers:
  its hit on a player is the grunt's 7, not the baton's 100 (`KINDS` in
  hlamp_npcs.lua; RQ-32's fixed hits). Not built: the shield's up and
  down, its flash on a player, and a client's shot stopping on it (`KINDS`
  has no charger parameters).
- **Question:** the charge and the flash aim at one player: which (m2's
  question 1)? Should the flash blind only the player it is aimed at, or
  everyone who looks at the shield? A client's shot on the shield: does
  the host's shield stop it the way it stops the host's player's shots?

#### `npc_combine_s` `model=combine_suppressor`

- **First in:** `a3_c17_processing_plant` (5, all from templates; map
  data). The game calls it the suppressor (`sk_combine_suppressor_health`,
  `combine_class` `suppressor`).
- **State:** as the grunt, plus its gun winding up, firing and winding
  down, and its sentry spot.
- **Changed by:** as the grunt, plus `SetSentryPositionName` and
  `OverrideHealth` from the maps, and `OnHalfHealth` (map data).
- **Model and animation:** `models/characters/combine_suppressor/combine_suppressor.vmdl`,
  graph `combine_suppressor` (no parameter the grunt's graph lacks,
  model). 777
  sequences, 718 the grunt's: of the grunt puppet's six it lacks
  `combatidle` and `sprint_alt_tight_n`. Its own: `suppressor_windup`,
  `suppressor_fireready`, `suppressor_winddown`, `combatidle_to_firing1`
  (looping), `sprint_alt_suppressor_n` (looping run),
  `suppressor_relaod_new` (its reload, spelled so) (model;
  [combine-sequences.txt](combine-sequences.txt)).
- **Senses:** as the grunt; its own eye and gun heights by server.dll's
  names (`combine_eyepos_standing_suppressor`), not readable (s92).
- **Targets and squads:** as the grunt; it can switch targets in the
  middle of a burst (server.dll's debug line "Suppressor switching to new
  enemy midburst"). At its sentry spot it keeps overwatch
  (`SCHED_COMBINE_OVERWATCH_AT_SENTRY_POSITION`, server.dll).
- **Movement and behaviour:** run 140, walk 61 (model). Its stand: it goes
  to a sentry spot the map names (`sentry_position_name` on all five;
  `SCHED_COMBINE_SUPPRESSOR_MOVE_TO_SENTRY`) and sweeps fire across where
  it last saw its enemy (`SCHED_COMBINE_SUPPRESSOR_SPREAD_FIRE_AT_LSP`)
  (server.dll, map data). Its gun winds up for 1 s before firing
  (`combine_suppressor_winduptime`, cvar, s92; `CombineMG.Windup`). Fire
  rate while suppressing is the grunt's 1.4 times
  (`combine_firing_supprofmult`, cvar, s92); the sweep's width and length
  aren't in the data.
- **Attacks:**
  - **Its gun** (`weapon_heavymg`, model `suppressor_weapon`, s93): 15 a
    hit (`sk_npc_dmg_heavymg`, skill_hlvr.cfg; Story 4, Easy 12, Hard 20),
    clip 120, sound `CombineMG.Fire`; the soldier plays the gun's sounds
    itself "due to the windup/down" (the weapon script's comment). Range
    isn't in the data.
  - **Kick:** 10, as the grunt.
  - **Grenades:** none of its own (s93), though its model has the grunt's
    throw (`com_grunt_grenade_throw_all`) and manhack throw.
- **Health and damage taken:** 150 (`sk_combine_suppressor_health`,
  skill_hlvr.cfg; Story 60, Easy 120, Hard 180; s93 read 150/150). Its
  hitboxes are the grunt's without the gas tank (model): head 1.5 times,
  the rest 1. No helmet `break_list` in its model (the game has a separate
  `combine_suppressor_helmet` model).
- **How the maps script it** (map data, `a3_c17_processing_plant`):
  - **Its introduction** (`1517_197_supp_intro`, squad
    `supp_intro_retreat` with a 500-unit finder it kills on retreating): it
    is made
    with 10000 health (`OverrideHealth`) and backs down a hall
    (`combine_hall_zomb_walk_below_backup_*`) fighting three zombies that a
    timer keeps at 10000 health; the zombies are scripted to take it as
    their enemy (`aiscripted_schedule` schedule 3), and relationships to
    it and to `!player` are applied to them. When its sequence ends the zombies drop to 50.
    It retreats, gagged, when the player looks at a spot, passes a
    failsafe, or has hurt it (`OnDamagedByPlayer` sets a branch), and is
    removed on arrival or by a trigger. It can't be killed there by
    design.
  - **The ambush** (`supp_battle`, its own squad with the finder): a
    trigger makes it; on the next
    trigger its scripted sequence surprises the player; two barnacles drop
    their tongues and a relationship toward barnacles is applied to it;
    its finder sees 1000 units.
    Its death frees a barrel's motion, removes the finder and has Alyx say
    `suppressor_finished` 1.25 s later.
  - **The resupply squad** (with the captain, above): sentry
    `ai_overwatch_pos_1`.
  - **The sweep** (`sweep_npc_3`): 1.5 s after the first of two searching
    grunts dies, it is made and speaks `SUPPRESSORENTERARENA`. At half
    health (`OnHalfHealth`) or a trigger it retreats: a jump-down
    sequence, run, its sentry moved to the alley
    (`SetSentryPositionName`), and a fourth grunt is made.
  - **The courtyard exit:** with a charger (above), sentry
    `courtyard_exit_supp_sentry`.
- **How it dies:** a ragdoll, as the grunt. Item managers hang an SMG clip
  on two and a health vial on one (map data). Spawned alone it carries two
  SMG clips (`item_hlvr_clip_rapidfire` with their capsules, s93).
- **Need:** as the grunt; its windup and sweep are part of its shared AI
  (host decides); a client must see and hear the windup and the sweep.
- **Built:** partly built: as the grunt (above). Not built: the windup and
  the sweep; a client's player is hit by the grunt's bursts (7 a hit,
  `KINDS`), not the sweep's 15 a shot, and a client's puppet plays no
  windup sound.
- **Question:** the sweep fires at the last place it saw its enemy: with
  two players, does it sweep at one only (m2's question 1)? The
  introduction's zombies get a relationship to `!player` (m2's question
  2). The
  ambush and the sweep's look and retreat triggers fire for "the player":
  any player?

#### The reviver, the runner headcrab and the heart: one creature (HM-289)

campaign.md's enemy table lists the "runner headcrab"
(`npc_headcrab_runner`) and the "Reviver" (`prop_reviver_heart`) apart.
They are one creature: the reviver *is* `npc_headcrab_runner`, and
`prop_reviver_heart` is the heart it leaves.

- **The class:** `npc_headcrab_runner` is the game's `CRunnerHeadcrab`;
  spawned alone it takes the model
  `models/creatures/headcrab_reviver/headcrab_reviver.vmdl` (s95), and the
  maps give it none of their own. Its sequences are named `rhc_*` and
  `reviver_*` (model), its sounds `Headcrab_Reviver.*`, its effects
  `particles/creatures/reviver/` (server.dll), and its outputs
  `OnReviverInhabit` and `OnReviverEscape` (map data). The maps call it
  "hcr" (headcrab runner: `hcr_intro_combat_unit`) and "reviver"
  (`trailer_reviver_1`, `filter_reviver_alive`).
- **The heart:** `prop_reviver_heart` is `CReviverHeart`, model
  `models/creatures/headcrab_reviver/reviver_heart.vmdl` (server.dll). The
  reviver drops it when it dies (`AE_REVIVER_DROP_HEART`, an animation
  event, server.dll); the heart a map places is only the replacement for
  one lost out of reach (chapters 4 to 6's `prop_reviver_heart` entry).
  It has wrist-pocket models (`wrist_pocket_reviver_heart_icon`,
  `_reflex`), so a player can pocket it.
- **No `npc_reviver` exists.** Two more classes belong to it:
  `npc_reviver_storm` (`CNPC_ReviverStorm`, the lightning a revived zombie
  sends along the ground) and `runner_electric_spit`
  (`CGrenadeRunnerElectricSpit`, its spit) (server.dll). Neither is in any
  map: the game makes them.

**Sources** for the entries below: "skill_hlvr.cfg" with the difficulty
files, as in "Where the game keeps enemy numbers". "cvar, s95": values no
file sets, read one by one in a quiet no-VR game at difficulty 2
(`docs/research/enemies-runs/s95.txt`). "s95", "s96": a reviver, a crow
and a revivable zombie spawned alone in `a2_pistol` and hurt through
VScript's `TakeDamage` (`hle_damage`), with health and class read back.
"Map data": the six maps' lumps, templates included, read on 2026-12-14,
with key names recovered from server.dll's strings. "Model": the model's
key values, hitboxes and sequences (`tools/modelseqs.py`). "server.dll":
names only. Spawn flags are read as Half-Life 2's NPC flags (4 fall to
ground, 2 gag, 512 fade corpse).

#### `npc_headcrab_runner`

- **First in:** `a3_hotel_lobby_basement` (4), then
  `a3_hotel_underground_pit` (2) and `a3_hotel_interior_rooftop` (4); all
  from templates (map data). Of the 10, five are fought: the lobby's
  `hcr_intro_combat_unit`, the pit's `npc_hcr_unit` and `hcr_escape_unit`
  (the same fight, below), and the rooftop's `2_590_rev_arena_npc_3` and
  `_4`. Two only play a scripted scene (the lobby's vent drop and lift
  power-down), two are the rooftop's unkillable introduction, and one
  (`trailer_reviver_1`) is never made: nothing fires its relay.
- **State:** place, facing, animation (idle, sneak, run, hide, flee, spit,
  leap, face bite, smoke cloud, entering or leaving a body, dying),
  health, alive or dead; whether it is inside a zombie, which zombie and
  which place on it (`m_hReviverHeadcrab`, `m_nReviverLocation` on the
  zombie, `e_reviver_node_location` on its graph); hiding or fleeing; the
  time until it may revive again; its enemy.
- **Changed by:** its AI; map logic (templates, scripted sequences,
  `ForceRevive` with a zombie's name, `OverrideHealth`, `Kill`); damage.
  Its key `reviver_group` (`arena` on the pit's `hcr_escape_unit`) matches
  the same key on zombies (below), by its name limiting which bodies it
  may take.
- **Model and animation:** run 45, walk 40, trot 75, injured walk 30
  (model's `MovementSettings`); 88 sequences, the scripted ones named for
  their scenes (`rhc_ss_intro_vent_drop`, `rhc_ss_reviver_disable_elevator`,
  `rhc_ss_reviver_intro_attract`, `rhc_ss_reviver_intro_room_escape`,
  `rhc_ss_vent_enter_pit_arena`, `rhc_ss_apartment_interior_squareoff_*`),
  camouflage (`reviver_camo_*`), and on a body
  (`zombie_reviver_activate_host_infest`, `reviver_abandon_host`). Its
  graph `headcrab_reviver.vanmgrph` has `b_in_host`, `b_host_selected`,
  `b_abandon_host`, `b_hiding`, `b_fleeing`, `b_smokebomb`,
  `b_spit_attack`, `b_hug_player_face`, `b_injured` (model). None is a
  headcrab sequence name.
- **Senses:** no range in the data, as for every enemy; they can be
  measured as "Where the game keeps enemy numbers" says. It has a
  `tail_eyeball` attachment (model). The maps' enemy finders that wake it
  see all round to 2048 units (`hcr_intro_combat_enemyfinder`, whose
  `OnFoundPlayer` ends its waiting sequence; the rooftop's
  `2_590_rev_arena_zombie_enemyfinder` for its squad, on 1 s after the
  arena trigger and off at 8 s) (map data).
- **Targets:** the player; it picks a body by its distance from the player:
  `vr_headcrab_runner_player_min_dist_from_zombie` 128,
  `_max_dist_from_zombie` 2048 (cvar, s95, by their names). The rooftop's
  four are a squad (`reviver_squad`). Which other NPCs it hates isn't in
  the data.
- **Movement and behaviour** (server.dll's schedules and tasks; how far,
  cvar s95): it hides (`SCHED_RUNNER_HIDE`, `_HIDE_LONG`; 256 to 1024
  units away, `vr_headcrab_runner_hide_dist_min`/`_max`), flees the player
  (`SCHED_RUNNER_FLEE_FROM_PLAYER`, cooldown 10 s,
  `vr_headcrab_runner_flee_cooldown`), changes position, and looks for a
  body (`COND_RUNNER_FOUND_REVIVE_TARGET`, `SCHED_RUNNER_ATTEMPT_REVIVE`:
  get a path to it, break into it, prepare, enter, `TASK_RUNNER_ENTER_HOST`;
  `vr_headcrab_runner_entry_offset` 28). Inside a body it moves between
  places on it (`reviver_node_attachment_head`, `_left_arm`, `_right_arm`,
  `_left_leg`, `_right_leg`; `AE_REVIVER_SUBMERGE`, `_EMERGE`,
  `MoveReviverTo`): 3 places (`vr_headcrab_runner_attached_location_count`,
  skill_hlvr.cfg; Story 2), moving every 24 s
  (`vr_headcrab_runner_attached_move_time_min`/`_max`, cvar s95). It
  leaves a body when it must (`SCHED_RUNNER_ABANDON_HOST`,
  `COND_REVIVER_ABANDON_HOST`; `OnReviverEscape`), waits up to 5 s for a
  knocked-down body to get up (`vr_headcrab_runner_unragdoll_timeout`).
  Between revives it waits 30 to 45 s
  (`sk_headcrab_runner_revive_cooldown_min`/`_max`, skill_hlvr.cfg; Story
  60 to 90, Easy 38 to 45). "Through walls and vents" is the maps' doing:
  scripted sequences carry it through vents and doors (below); its own AI
  runs on the nav mesh, and the maps block it with nav blockers
  (`hcr_escape_nav_blocker`, `2_590_rev_arena_reviver_blocker`) and
  brushes (`arena_hcr_blocker`). Hurt alone (s95, s96) it ran 200 to 260
  units off at once.
- **Attacks:**
  - **Its spit** (`SCHED_RUNNER_RANGE_ATTACK1`, `rhc_ability_spit`; a
    `runner_electric_spit`): 5 a hit (`sk_headcrab_runner_spit_damage`;
    Story 2, Hard 10), travelling at 400 (`_spit_speed`), with a shock
    lasting 4 s by its name (`_spit_shocktime`; Story 1, Easy 3)
    (skill_hlvr.cfg); sound `PlayerDamage.Headcrab_Reviver_Ranged`
    (server.dll).
  - **The leap and face bite** (`rhc_aggro_jumpattack`,
    `rhc_aggro_jumpattack_facebite` with `ACT_HEADCRAB_FACE_HUG_PLAYER`,
    `SCHED_RUNNER_DISMOUNT_FACE`): 20 (`sk_headcrab_runner_melee_dmg`,
    cvar s95); on the face at `vr_headcrab_runner_facehug_offset` 12 0 -6
    (cvar). As the headcrab's face hug (chapters 1 to 3's entry).
  - **The smoke cloud** (`rhc_ability_ink_cloud`,
    `SCHED_RUNNER_SMOKE_BOMB`, `reviver_smoke_bomb.vpcf`): when the player
    is nearer than 200 by its name (`vr_headcrab_runner_smokebomb_dist_min`,
    cvar s95). What it does to a player's view isn't in the data: a
    person-only check.
  - **Through the body it takes** (`npc_zombie` `revivable=true` below):
    the revived zombie's zap and storm.
- **Health and damage taken:** 92 (`sk_headcrab_runner_health`,
  skill_hlvr.cfg; Story 50, Easy 75, Hard 100; s95 read 92/92). Below 20 it
  is hurt, by its name (`_health_hurt`; it has an injured walk), and `_health_repeateddmg` 30
  and `sk_headcrab_runner_min_damage_between_revives` 4 (cvar) set, by
  their names, how much damage in a row and between revives counts.
  Buckshot counts a quarter (`sk_headcrab_runner_buckshot_dmgscale` 0.25,
  cvar). One hitbox group: every hit on its body counts the same (model).
  **Inside a body** it has 22 of its own (`vr_headcrab_runner_attached_health`;
  Story 8, Easy 16, Hard 30), hits there count 0.25
  (`_attached_dmg_scale`; Story and Easy 0.5, Hard 0.1) and one hit is
  enough to make it move (`_attached_hit_count` 1, cvar) (skill_hlvr.cfg,
  by their names). **It escapes death:** `sk_headcrab_runner_escapedeath_chance`
  is 1 (skill_hlvr.cfg). **Measured:** damage through VScript didn't
  behave like a gun's. Bullet damage 30 and 200 left one at 92 (s95); 10
  took it to 82 (s96); on another, generic and club 30 did nothing, blast
  30 took 30 and crush 300 took only 43, leaving it alive at 19 (s96). It
  never died, so its heart never appeared (s95, s96). How a player's shots
  hurt it is a person-only check.
- **How the maps script it** (map data):
  - **The vent** (`a3_hotel_lobby_basement`): a trigger makes it and holds
    it at the vent; the next (`hcr_vent_intro_trigger`) drops it through
    (`rhc_ss_intro_vent_drop`), loosens the vent's physics props, makes
    sparks, Alyx is startled, and turns on the heart's pickup listener.
    At the sequence's end this one is removed and `hcr_intro_combat_unit`
    is made in its place.
  - **The first fight** (lobby): it waits in a loop
    (`rhc_scorpion_idle_lookaround_slow_loop`) until its enemy finder sees
    the player. Its death removes the arena's blocking brushes, stops the
    music, saves 2 s later and Alyx speaks (`first_reviver_killed`).
  - **The lift** (lobby): a look trigger (or its failsafe) makes one that
    plays `rhc_ss_reviver_disable_elevator` (a painting falls); it is
    removed at the end and the lift's power-down effects follow 1.5 s
    later.
  - **The attract scene and the pit** (`a3_hotel_underground_pit`):
    `npc_hcr_unit` sits on a "deactivated" zombie (`npc_zombie_unit`) by
    a chair; a look trigger plays the attract sequence and Alyx's
    `second_reviver_encounter`; the next trigger begins the revival:
    `ForceRevive npc_zombie_unit` from a script event, a physics blast
    knocks props over, Alyx speaks, and the zombie starts a scripted
    schedule. A player's hit on it (`OnDamagedByPlayer`) also ends the
    attract scene. When it leaves the body (`OnReviverEscape`) it runs out
    through a door the map blows open (`hcr_door_relay_unlock`), is
    removed at the sequence's end, and the game saves; the arena's items
    and trigger appear. That trigger breaks a vent and `hcr_escape_unit`
    enters the arena through it (`rhc_ss_vent_enter_pit_arena`), with four
    revivable zombies of its group (`reviver_group` `arena`). Its death
    saves, stops the music and Alyx speaks (`second_reviver_killed`).
  - **The rooftop arena** (`a3_hotel_interior_rooftop`): two revivers are
    made with 9999 health (`OverrideHealth`), squaring off at the player
    (`rhc_ss_apartment_interior_squareoff_*`); a look, a hit
    (`OnDamaged`) or a trigger makes them retreat
    (`rhc_scorpion_idle`), and they are removed 8 s later or at a trigger.
    Then the arena's two are made; a counter counts revivers inside bodies
    (`2_590_revivers_reviving_count`, music while above 0), and two deaths
    (`rev_arena_all_revivers_dead`) save (`SaveDangerous` 5), stop the
    music and Alyx speaks (`third_reviver_killed`).
  - **Ammo help:** in the pit and the rooftop, `trigger_player_out_of_ammo`
    makes ammo (energy gun clips in the pit; in the rooftop one of two sets
    at random, `logic_case`); picking up those clips (pit) or the heart
    (rooftop) re-arms the triggers.
  - **Music:** `OnReviverInhabit` and `OnReviverEscape` start and stop
    the reviving music on all but the lobby's.
- **How it dies:** `rhc_die`, then it dissolves (`AE_REVIVER_DISSOLVE`,
  `reviver_dissolve_death.vpcf`) and drops its heart
  (`AE_REVIVER_DROP_HEART`) (server.dll, model); seen in no run. The maps'
  `OnDeath` outputs go to saves, music and Alyx's lines. Spawn flag 512
  (fade corpse) is on all but the lobby's vent, fight and trailer ones.
- **Alone:** no: one AI with its body, run in the host's game; its
  templates, scripted scenes and `ForceRevive` are host-only logic
  (leftovers rule 4).
- **Need:** Shared, host decides: the reviver, its place, its health,
  which body it is in and where on it, its leaving and its death; the
  heart it drops is Shared, a player causes what happens to it next
  (`prop_reviver_heart`). A client's shot is a request (as every enemy's).
  Its spit, bite and smoke on a player are Per player, decided by the
  host.
- **Question:** it picks a body by its distance from "the player" (128 to
  2048) and flees "the player": which player (m2's question 1)? Its face
  bite on a client's player (m2's question 40). The attract scene's look
  trigger and `OnDamagedByPlayer`: any player's look or hit (m2's question
  4)? Alyx's reviver lines (m2's question 43). The out-of-ammo help reads
  the host's player's ammo (m2's question 51).
- **Built:** partly built: shared as the classic headcrab's kind by its
  prefix only (`npc_headcrab` in `KINDS`, hlamp_npcs.lua;
  tools/campaign.py prints it as `UNTRIED` for the three hotel maps): one
  AI in the host's game, its place, health and death in every game, a
  client's shots as requests. Not built: which body it is in and where on
  it (the revivable zombie's entry below), its spit, bite and smoke on a
  client's player, and its heart (`prop_reviver_heart` isn't shared). Not
  tried (no chapter route reaches chapters 4 to 6).

#### `npc_zombie` `revivable=true`, `npc_zombie` `waitforrevival=true`

As chapters 1 to 3's `npc_zombie`; only what is new here.

- **First in:** `a3_hotel_underground_pit` (5 revivable, one of them also
  `waitforrevival`), then `a3_hotel_interior_rooftop` (6 revivable); all
  from templates (map data). No zombie in the lobby is revivable, so the
  lobby's reviver fights without a body to take.
- **What the keys do:** `revivable` (`m_bIsRevivable`): a reviver may take
  the body. In s95 a revivable zombie killed (500 damage) while two
  revivers were in the map stayed an `npc_zombie` at 1 health in its
  ragdoll pose, and a reviver was on it 20 s later (on the body, sequence
  `node_idle`). In s96, killed before any reviver existed, it became a
  `prop_ragdoll` like any zombie, and the reviver spawned 2 s later never
  went to it. `waitforrevival` (`m_bSpawnWaitForRevival`): it starts
  dead, waiting for a reviver (the pit's `basement_zombie_2`).
- **Also new on them:** a stored ragdoll pose (a key server.dll's strings
  don't name, a list of bones and places) on four: they start lying in that
  pose, and three get up when a trigger or a player's hit fires
  `StopTemporaryRagdollAndSetEnemy !player` (the fourth waits for
  revival); the output `OnDeathCanRevive`
  (it died where a reviver may take it) removes that relay. `reviver_group`
  `arena` on the pit's four (as the reviver's). `sprint_proclivity` 2 and
  1.5 in the pit (above chapters 1 to 3's highest, 1), 0 on all six in the
  rooftop. Looks: `zombie_style` `citizen_jacket`, `citizen_shirtless`,
  `citizen_shirt` and `SOLO_hazmat_male`. Spawn flag 131072 on most (its
  meaning isn't in the data). The pit's act-busy goal turns on and off
  with `OnFoundEnemy`/`OnLostEnemy`.
- **State (added):** revived or not, which reviver is in it and where
  (head, an arm, a leg), its intro state (`m_bInReviverIntroBehavior`).
- **Revived** (server.dll, by names): its graph gains `b_reviver_infested`,
  `b_reviver_enter_host`, `b_reviver_abandon`, `b_reviver_zap`; the
  reviver's light shows where it sits (`reviver_node_zombie_fx_*`,
  `reviver_zombie_fx_*` between places). It **zaps** what comes near: 5
  (`sk_zombie_reviver_zap_damage`, skill_hlvr.cfg; Story 1, Hard 8) within
  100 units (`hl_zombie_reviver_zap_radius`, cvar s95); and sends **the
  storm** (`npc_reviver_storm`, `AE_REVIVER_TELEGRAPH_STORM`,
  `_LAUNCH_STORM`): 48 (`sk_reviver_storm_dmg`; Story 12, Hard 60), speed
  300 (Story 500, Hard 200), shock 4 s (Story 1, Easy 3) (skill_hlvr.cfg),
  radius 40, segments of 16 (`sk_reviver_storm_radius`,
  `reviver_storm_max_segment`, cvar s95). It leaps away when the reviver
  moves (`hl_zombie_reviver_leap_away` 1, cvar s95). Its health once
  revived wasn't measured: s95's run, left longer, can read it with
  `hle_info` once the reviver is on the body.
- **Alone:** no, as the zombie.
- **Need:** as the zombie (Shared, host decides), plus: revived or not,
  the reviver's place on it and its light are Shared, host decides; the
  storm is a shared NPC the host's game makes (its path and where it
  strikes); a zap or storm on a player is Per player, decided by the host.
- **Question:** a body a client's player shot down: may the host's
  reviver take it (it is the host's zombie)? A zombie lying in a pose gets
  up and sets "the player" as its enemy (`!player`) when a trigger fires:
  which player (m2's question 2)?
- **Built:** partly built: a shared zombie (`npc_zombie`'s entry; HM-32,
  HM-65). Not built: revived or not, the reviver's place on it and its
  light, and the storm (nothing in hlamp_npcs.lua sends them).

#### `npc_maker`

- **First in:** `a3_hotel_interior_rooftop`: 37, every one making a
  poison headcrab (`npctype` `npc_headcrab_black`) (map data). Chapters 1
  to 3 had `npc_template_maker` (its entry); `npc_maker` makes an NPC by
  class name (`npctype`, `NPCTargetname`, `NPCSquadname`,
  `additionalequipment` 0), not from a template.
- **What they are:** all start off (`startdisabled`). Spawn radius 256,
  one live child each. The groups:
  - **The nest** (`blackcrabarea_nestcrab*`, 4): on at two triggers, a
    crab every 40 or 100 s (`SpawnFrequency`), at least 64 units away
    (`minspawndistance`), retrying every 3 or 5 s, up to 100
    (`maxnpccount`), not where it can be seen (spawn flag 128, Half-Life
    2's "don't spawn while visible"); each crab starts a scripted schedule.
    Triggers raise it to 3 live crabs (`SetMaxChildren`), and so do 16
    `trigger_traversal_invalid_spot`s (a player trying to teleport where
    the map forbids); `blackcrabarea_killall_relay` turns them off.
  - **The elevator shaft** (`elevshaft_crab_*`, 15, flag 32: endless): two
    relays spawn from them 36 times over 18 s, each crab with 25 health
    (`SetHealth`) climbing the shaft (`headcrabblack_elevator_climb_*`);
    the relays retrigger themselves every 25 s until a stop relay, with a
    pause and resume relay between.
  - **One-off spawns** by trigger or relay (`Spawn`), each starting a
    sequence: the toilet crab (`toiletcrab_1`, on touching its trigger;
    the toilet breaking removes the maker), wall holes, ceiling holes,
    rafters, a door frame, the bed, jumps through a door and off a ledge,
    creeping crabs on a look trigger, two that fall as ragdolls when
    boards break (`BecomeRagdoll`); throwing the circuit breaker spawns
    the nest once more.
  - **On spawn** (`OnSpawnNPC`): `Alpha` 0 then 255 on `!activator` (so a
    crab doesn't pop in mid-sequence), the crab's sequence or schedule,
    and on some `SetHealth` 20 or 25 (50 is a poison headcrab's,
    `sk_headcrab_poison_health`, skill_hlvr.cfg).
- **State:** on or off, live and total children, time to the next spawn.
- **Changed by:** map logic (`Spawn`, `Enable`, `Disable`,
  `SetMaxChildren`, `Kill`); the death of its child.
- **Alone:** no: host-only logic (leftovers rule 4), and "don't spawn
  while visible" tests that game's own player's view.
- **Need:** the maker runs only in the host's game, which owns everything
  it makes: each crab is a shared NPC (Shared, host decides), as chapters
  1 to 3's `npc_headcrab_black`. The maker itself needs nothing sent.
- **Question:** "Don't spawn while visible" and the 64-unit minimum use
  the host's player only: should the nest also hold back while a client's
  player looks at it? And the 16 teleport-refusal triggers that raise the
  nest to 3: any player's refused teleport?
- **Built:** built: a client's game removes its makers (`CLIENT_REMOVE` in
  hlamp_world.lua) and makes the host's crabs from the host's spawns
  (HM-32, `hlamp_wspawn`), as for `npc_template_maker`. Not tried with
  `npc_maker` (no chapter route reaches chapters 4 to 6).

#### `point_zombie_noise_generator`

- **First in:** `a3_c17_processing_plant`: one,
  `254_14994_17_clam_cluster_noise_gen_b`, in a cluster of Xen clams
  (`xen_foliage` `model=xen_v2_clam` with two
  `trigger_xen_foliage_interaction` volumes, HM-287) about 280 units from
  the level change to `a3_distillery` (map data).
- **What it does:** it makes noise for zombies to hear. Its keys: `delay`
  2, `suppresstime` 5, `accumulate` false, `accumulatelevel` 12. It is
  `CZombieNoiseGenerator`, part of the zombie noise system (with
  `CBlindZombieNoiseGameSystem`), and `hl_noise_generator_accumulate_time`
  3, `hl_blind_zombie_noise_reject_distance` 60,
  `_compressor_time` 3, `_compressor_offset` 0.2, `_min_filter` 0.3,
  `_event_suppress_time` 1.5 (server.dll; cvar s95) belong to it. That is
  how Jeff (`npc_zombie_blind`) finds the player: `a3_distillery`
  (chapter 7) has Jeff and 61 of these. Here nothing fires it, it has no
  outputs, and the map has no blind zombie: it is part of the clam
  cluster prefab, and whether ordinary zombies hear it isn't in the data
  (their own noise interest is 5 s, `hl_zombie_noise_interest_time`).
- **State:** none worth sending (when it last made noise).
- **Alone:** no: the noise is for the AI, which runs in the host's game.
- **Need:** host only: the host's game runs it, and nothing in chapter 6
  is changed by it, so nothing is sent. Chapter 7 decides how noise a
  client's player makes reaches the host's noise system.
- **Built:** built: nothing to send. It is in no shared list (`SHARED` in
  hlamp_world.lua), only the host's zombies act on noise, and a client's
  zombies are puppets (HM-32).

#### `npc_crow`

- **First in:** `a3_station_street` (3), then `a3_hotel_interior_rooftop`
  (4) and `a3_c17_processing_plant` (3); all from templates a player
  trigger makes (map data). Model `models/creatures/crow/crow.vmdl`
  (s95): idle, walk, run, eat, hop, take off, soar, land (model), no
  hitboxes.
- **State:** place, on the ground or flying, alive or gone.
- **Changed by:** its AI (server.dll: walk and hop about, walk, run, hop
  or fly away when an enemy is too close, `COND_CROW_ENEMY_TOO_CLOSE`,
  `_WAY_TOO_CLOSE`; fly to a hint; a barnacle can take it); map logic;
  damage.
- **Health:** 1 (`sk_crow_health`, cvar s95; s95 read 1/1). One hit kills
  it, and it is gone at once (s95: 100 damage, no body left).
- **How the maps script it:** at the station and the plant (squads
  `hotel_birds`, `crow_tactical_alpha_bravo_bird_squad`), a second
  trigger starts a 1 s timer that sends each crow to an air hint
  (`FlyToHint`, hint type 700); a trigger there filtered to crows removes
  each that arrives; a counter of 3 stops the timer, but it counts deaths
  (`OnDeath` and `OnKilled`, both, so one shot crow counts 2). The
  rooftop's four ledge crows are deaf (`deaf` 1) and like the player (an
  `ai_relationship`, disposition 3, applied when their template is made),
  so they don't flee on their own; a trigger flies them off one by one
  (0.1 to 1 s apart), a counter of 4 at the far trigger stops the timer.
  Two `trigger_traversal_modifier_to_line`s in `a3_hotel_underground_pit`
  also name that relay, which isn't in that map.
- **Toward the player:** the station's and plant's crows flee the player
  that comes near by their own AI; the rooftop's only fly when the map
  says. The triggers that make them, and the station's and rooftop's
  fly-away triggers, are the player's (spawn flag 1); the plant's
  fly-away trigger is for NPCs (flag 2), so its crows leave when an NPC
  walks in.
- **Alone:** no: one AI in the host's game; templates and triggers are
  host-only logic.
- **Need:** Shared, host decides (place, flight, death); a client's shot
  is a request.
- **Question:** as the pigeons (m2's question 8): the host's crows flee
  only the host's player by their AI (a client's avatar isn't a player to
  them), and the map's triggers fire for the host's player. Should they
  scatter for either player?
- **Built:** partly built: `npc_` is in `SHARED` (hlamp_world.lua), so a
  crow's removal and death are the host's, and the templates that make
  them are removed in a client's game and made from the host's spawns
  (`CLIENT_REMOVE`, HM-32). But it isn't an enemy kind (`ENEMIES` in
  crates/net/src/enemies.rs), so each game's crow flies on its own AI, as
  the barnacle does (its entry): its place and flight aren't sent.

#### Headcrabs and zombies used in new ways (HM-289)

HM-285's variant list has no new headcrab key in chapters 4 to 6: every
headcrab here is a class chapters 1 to 3 already have (`npc_headcrab` 7,
`npc_headcrab_armored` 2, `npc_headcrab_black` 24 placed or templated
plus the 37 makers above), and chapters 1 to 3's entries hold. What is new
is how they arrive (map data):

- **Poison headcrabs from makers** (`npc_maker` above) and new scripted
  spawns: out of a toilet (`headcrabblack_spawn_toilet_to_ground`, with the
  toilet's own `headcrab_infestation_toilet_prop_*` on a separate actor),
  wall and ceiling holes, rafters, a door frame, a window, the bed
  (`infestation_intro_bedcrab`), through a door, off a ledge, up the
  elevator shaft, and the nest's scripted schedules
  (`a3_hotel_interior_rooftop`); and in `a3_hotel_street`'s stairwell
  (falling from the ceiling, through a door).
- **A classic headcrab on a mannequin** (`a3_hotel_street`,
  `headcrab_classic_mannequin_massage`).
- **Zombies' new scripted poses** (as chapters 1 to 3's act-busy
  sequences): opening a door, dropping from the ceiling, a wall gap,
  tripping over a railing, a slow get-up, leaning on walls
  (`a3_hotel_lobby_basement`, `a3_hotel_interior_rooftop`,
  `a3_c17_processing_plant`).

Each is a `scripted_sequence` or `aiscripted_schedule` on a shared NPC:
**Need** Shared, host decides, as chapters 1 to 3's scripted zombies and
headcrabs (the sequence must play in every game). No new question beyond
m2's question 1. **Built:** partly built: a pose a scripted sequence sets
goes out with the NPC (HM-55, HM-60, HM-120), and the makers and templates
are the host's (HM-32); the NPCs as their own entries.

### Things a player touches (HM-286)

The classes new in chapters 4 to 6 that a player picks up, presses, pulls
or shoots, and the old ones used in a new way (variants). Each adds to an
entry under chapters 1 to 3's "Things a player touches", which still holds
for it; only what is new is written here.

**Evidence used.** The six maps' entity lumps, templates included
(`tools/inventory.py`'s reader, run on 2026-12-14, with the key names the
equip, crate, carry and explosion keys need added by name): "map data"
below. "Random logic" is `tools/randomlogic.py` on the six maps and
[chapter.md](chapter.md), "Random map logic (HM-63)": a client's game
removes its random pickers and only the host's picks. "Game files" are the
names in the game's file index (`pak01_dir.vpk`). The general rule from
chapters 1 to 3 holds: a client's game doesn't run the story, so anything
map logic changes stays the same alone only if nothing but the map's start
decides it. No pair run was needed: every *Alone* line below is decided by
map data (a player's own action, or host-only logic) before any run.

#### `item_hlvr_weapon_rapidfire`

- **First in:** `a3_hotel_interior_rooftop` (chapter 5), once:
  `rapidfiregun1`, the SMG, lying in the control room's gun crate with two
  clips (`controlroom_smg_clips`). The only one in the campaign so far.
- **State:** lying in the world or taken.
- **Changed by:** a player's pickup or glove pull. `OnPlayerPickup` (once)
  adds 1 to `rapidfiregun1_pickup_counter` and fires the achievement
  (`rapidfiregun1_achieve`). The counter's other 1 comes from
  `rapidfire_crate_ammogone_trigger` (`OnEndTouchAll`, filtered to the
  crate's clips): only once the gun and every clip have left the crate does
  `rapidfiregun1_pickup_relay` shut the control room's door and drop the
  table and the crate (`EnableMotion`): the black headcrab ambush.
- **Alone:** no: the pickup is one player's, and the counter, the trigger
  and the relay are host-only logic (map data).
- **Need:** Shared, a player causes it (the pickup); having the SMG is Per
  player, by HM-91's rule (Question 32: whoever picks it up, every player
  gets it).
- **Question:** the ambush waits for the gun *and* the clips to leave the
  crate. When one player takes the gun and the other the clips, the host's
  trigger must see a client's clips leave; a clip in a client's hand rides
  that player's avatar in the host's game, so it should, but nothing has
  tried it. Is it right that the door shuts on both players, whoever
  is inside the control room?
- **Built:** built (HM-91: `S.WEAPON` in hlamp_items.lua lists
  `item_hlvr_weapon_rapidfire`): a pickup is gone for everyone and every
  player is given the SMG. Not tried (no chapter route reaches chapters 4
  to 6).

#### `item_hlvr_clip_rapidfire`

- **First in:** `a3_hotel_interior_rooftop` (17, the first two in the gun
  crate); 39 in the batch (11 in `a3_hotel_street`, 11 in
  `a3_c17_processing_plant`), and 4 more as crate drops (`item_item_crate`
  `itemclass=item_hlvr_clip_rapidfire` below).
- **State:** lying in the world, held, or taken into a player's ammo.
- **Changed by:** a player's hand or glove; physics. Only the gun crate's
  clips are wired: the trigger above reads them by name
  (`filter_smg_clips`).
- **Alone:** no: a pickup is one player's (as the pistol clips' entry).
- **Need:** as `item_hlvr_clip_energygun`'s entry: the item Shared, a
  player causes it; the ammo Per player. Question 26 (ammo first come, or
  like resin) covers it.
- **Built:** built for the item (`item_` in `SHARED` in hlamp_world.lua,
  HM-31) and the ammo (the taker's); Question 26 is open.

#### `item_hlvr_clip_energygun_multiple`

- **First in:** `a3_hotel_lobby_basement`, once:
  `base_dropdown_barnacle_2_ammo`, a pack of several pistol clips by a
  barnacle at the basement's drop. Nothing wired.
- **State, Changed by, Alone, Need:** as `item_hlvr_clip_energygun`'s
  entry (a shared item; the ammo it gives is the taker's). Alone: no, the
  pickup is one player's (map data: no wiring, so only a hand moves it).
  Question 26 covers who gets it.
- **Built:** built for the item (`item_` in `SHARED` in hlamp_world.lua,
  HM-31) and the ammo (the taker's); Question 26 is open.

#### `item_hlvr_weapon_tripmine`

- **First in:** `a3_hotel_street` (7); 17 in the batch (10 in
  `a3_c17_processing_plant`). All start armed (`startactivated`), each with
  a hack difficulty for the multitool (`hackdifficultyname`: `first` and
  `easy` for the two that teach it in `a3_hotel_street`, `Medium` for the
  rest). Carried trip mines are under "The player's own systems" below.
- **State:** armed (its beam across a way), hacked and harmless, held,
  stuck to a surface again, or exploded.
- **Changed by:** anything crossing its beam (a player, an enemy, a
  thrown prop) or a shot sets it off; a player's multitool hack disarms
  it. `OnExplode` drives the map: in `a3_hotel_street` it shatters a
  balcony's glass, blows a door open with physics explosions
  (`trip_door_phys_explode_1`, `_2`), swaps the door's glass and spawns
  the bridge squad (`bridge_squad_relay_spawn`); in both maps it ends the
  multitool hints. In `a3_c17_processing_plant`'s trap room five mines
  (and 21 explosive cans and drums, when hurt) fire
  `270_trip_fake_explosive_death` (HM-293 counted them), which sends `!player`
  `PerformFakeExplosiveDeath` unless the player has walked out
  (`270_trip_fake_explosive_death_trigger_disable`).
- **Alone:** no: a hack is one player's, the beam is crossed in one game,
  and every `OnExplode` output is host-only logic (map data). The fake
  death reaches only the host's player.
- **Need:** Shared, host decides: the host's mine decides when it
  explodes and what the blast hits (enemies, props and each player's
  damage), since its beam and its blast run in the host's game; a client's
  hack and a client's shot are requests (Shared, a player causes it). Each
  player's own damage is Per player.
- **Question:** a client's player crossing a beam: should the host's mine
  go off when the client's avatar crosses it in the host's game, or when
  the client's own copy sees it crossed (a request)? And in the trap room,
  which player does the fake death take: the one who set it off, everyone
  in the room, or only the host's (Question 46 on deaths)?
- **Built:** partly built: a shared item (`item_` in `SHARED`, HM-31), so
  where it lies and its removal are the host's. Not built: its hack, its
  beam and when it goes off run in each game for itself; nothing sends
  them.

#### `hlvr_piano`

- **First in:** `a3_hotel_lobby_basement`, once, in the lobby (unnamed).
- **State:** which keys are down and the notes sounding.
- **Changed by:** a player's fingers on the keys (the game files hold a
  model per key and a sound per note, `piano_a0` and so on).
  `OnPlayerStartPlayingPiano` fires `piano_played_first_time` (Alyx's
  line `use_piano` to Russell, once); `OnPlayerPlayingPiano` the
  follow-up line (`use_piano_followup`) in a 4.8 to 20 s window.
- **Alone:** no: a note is one player's touch, and the lines run from
  host-only relays (map data).
- **Need:** the notes Shared, a player causes it (others hear what a
  player plays); the radio lines follow the story cues (Question 43 on
  Alyx's own lines).
- **Question:** should a player hear the other player's notes, and may
  both play at once?
- **Built:** not built: not in `SHARED` (hlamp_world.lua;
  tools/campaign.py prints it as `UNSHARED`), so the notes play only in
  the playing player's own game. The radio lines are cues (HM-51).

#### `func_button`

- **First in:** `a3_hotel_underground_pit` (2:
  `2_203_elev_button_floor_1` on the floor and `2_203_elev_button_elevator`
  in the Combine elevator car, parented to it); `a3_hotel_street` (1,
  `elev_button_elevator`, parented to the elevator's door).
- **State:** pressed or up, locked or not (the car's door locks it while
  open: `Lock`, `Unlock` from the `combine_elevator_car` interactable
  below).
- **Changed by:** a player's hand; map logic (`Lock`, `Unlock`).
  `OnPressed` starts the elevator once its power is checked
  (`_isPoweredCheck`, `_door_is_powered` branches), enables a crush hurt
  under it, switches the car's lights and, in `a3_hotel_street`, starts
  the radio after the vortigaunt (`player_radio_post_vort_begin`).
- **Alone:** no: the press is one player's, and everything it starts is
  host-only logic (map data).
- **Need:** Shared, a player causes it (the press).
- **Question:** the elevator leaves when one player presses; Question 10
  (a player not in the elevator when it goes) covers the other player.
- **Built:** built: in `SHARED` and `PRESS` (`func_button` `OnPressed`,
  hlamp_world.lua), so a client's press is replayed in the host's game
  (HM-30). The car it sends is `func_tracktrain`'s entry (its moves aren't
  sent).

#### `prop_animating_breakable`

- **First in:** `a3_station_street` (5); 15 in the batch, 5 each in
  `a3_hotel_underground_pit` and `a3_hotel_street`. All are
  `cable_explode_bolt`s: the bolt of a Combine power cable, behind a
  shield (`cable_exploder_shield`, a `prop_dynamic` the map opens and
  closes).
- **State:** whole, breaking (it animates as it takes hits), broken.
- **Changed by:** damage, once map logic has opened its shield
  (`_relay_open`). `OnFinalBreak` fires `_relay_ondestroy`: the light goes
  out, sparks and a build-up sound, and 3 s later an explosion and a
  gravity trigger; it also fires one of the `hose_a_release` to
  `hose_e_release` `logic_case`s, which picks a hose to burst at random
  (`PickRandomShuffle`).
- **Alone:** no: the shot is one player's, and the hose is picked at
  random (random logic: `randomlogic.py` lists each map's five
  `relay_ondestroy` feeding a `hose_*_release` picker).
- **Need:** Shared, a player causes it (the shot is a request); the host
  decides the break and which hose bursts.
- **Built:** not built: not in `SHARED` (hlamp_world.lua) and no bolt is
  on `MAP_KEYS.damage`, so a client's shot breaks the bolt in its own game
  only, and the host's break doesn't reach a client. Its blast
  (`env_explosion`) isn't sent either.

#### `xen_foliage_bloater`

- **First in:** `a3_hotel_lobby_basement` (17); 26 in the batch (9 in
  `a3_hotel_interior_rooftop`). Two sizes: `explosion_magnitude` 40 with
  `explosion_radius` 96, or 80 with 160. Six fire `OnBloaterExplode` to
  kill the intro's look trigger (`bloater_intro_trigger_look`); the rest
  have no wiring.
- **State:** whole or burst (its explosion and the cloud it leaves).
- **Changed by:** a shot or a blow (a player's, an enemy's, a thrown
  prop), another explosion nearby; it hurts players and enemies inside its
  radius and pushes props.
- **Alone:** no: what bursts it is one player's shot or the host's
  physics and enemies; the hint it ends is host-only logic (map data).
- **Need:** Shared, host decides: the host's game bursts it and decides
  what the blast hits (enemies and props there, and each player's damage
  from where their avatar stands); a client's shot is a request (Shared, a
  player causes it). The damage taken is Per player.
- **Question:** a bloater one player bursts next to the other: should it
  hurt the other player as much as its own? Question 42 (a grenade that
  lands by the other player) asks the same of grenades; one answer can
  cover both.
- **Built:** not built: not in `SHARED` (tools/campaign.py prints it as
  `UNSHARED`), so each game's bloater bursts by itself and a client's shot
  bursts only its own copy. The intro's look triggers are a client's
  requests (HM-48, `MAP_KEYS.looks`).

#### `xen_foliage_grenade_spawner`

- **First in:** `a3_hotel_lobby_basement` (2); 5 in the batch (1 in
  `a3_hotel_underground_pit`, 2 in `a3_hotel_interior_rooftop`). A plant
  that grows a Xen grenade (game files: `xen_grenade`, armed and blip
  sounds and an explosion of its own). Nothing wired.
- **State:** its grenade grown, picked or gone; the grenade once picked
  is a held, then thrown and armed, item.
- **Changed by:** a player picking the grenade (hand or gloves).
- **Alone:** no: picking is one player's (map data: no inputs or
  outputs, so only a hand changes it).
- **Need:** Shared, a player causes it (the picking and the throw);
  where it explodes and what it hits, Shared, host decides (as a frag
  grenade); carrying it is under "The player's own systems".
- **Built:** not built: not in `SHARED` (tools/campaign.py prints it as
  `UNSHARED`); nothing makes the plant or its grenade the host's.

#### `prop_reviver_heart`

- **First in:** `a3_hotel_lobby_basement`, `a3_hotel_underground_pit`,
  `a3_hotel_interior_rooftop`: one each, all named
  `hcr_heart_invalid_pos_item` and made by a template. The heart a player
  carries comes out of the reviver itself (HM-289's entry); the map's own
  one is the replacement: when the heart falls where nobody can reach it
  (`hcr_heart_invalid_pos_trigger`, filtered to the class), the trigger
  kills it and `hcr_heart_invalid_pos_template` makes a new one in reach.
  Two exit triggers kill a heart carried out of the area.
- **State:** where it is, held, in a power unit's socket
  (`SetAttachedToSocket`), gone.
- **Changed by:** a player's hands; the power units: seven in the batch
  (two in `a3_hotel_lobby_basement`, one in `a3_hotel_underground_pit`,
  three in `a3_hotel_interior_rooftop`, one in `a3_c17_processing_plant`),
  each with a `trigger_multiple` filtered to `prop_reviver_heart` beside
  its battery slot. Putting the heart in (`OnStartTouch`) fires
  `_relay_reviver_inserted`: the socket takes it, the unit's light and
  sound come on and the battery slot shuts; taking it out (`OnEndTouch`)
  fires `_relay_reviver_removed` and the power goes off again. Map logic
  (game events `prop_reviver_heart` picked up and dropped, HM-287) sets
  the radio's context.
- **Alone:** no: the heart is carried by one player, and the socket's
  triggers and relays are host-only logic (map data).
- **Need:** Shared, a player causes it (carry, socket, take out); the
  power it gives is the host's.
- **Question:** a heart one player takes out of a socket switches off
  what it powers for both. May any player take it out, or only the one who
  put it in?
- **Built:** not built: not in `SHARED` (tools/campaign.py prints it as
  `UNSHARED`), so a heart one player carries or sockets is in that game
  only. Its replacement template is the host's (`point_template`, HM-32);
  each power unit's `*_powerunit_teleport_point_reviver` is a
  `point_teleport` (its entry: not built).

#### `info_hlvr_holo_hacking_spawn_target` `model=holo_hacking_sphere_prop_editor`

- **First in:** `a3_station_street` (4): the targets of
  `2_11128_cshield_station_hack_plug`, the switch box of the Combine shield
  station. Its plug is the batch's only `puzzletype` 5, a hack with no
  puzzle: `OnHackSuccess` opens the switch box
  (`SetAnimation combine_switch_box_anim`).
- **State, Changed by, Alone, Need:** as the hacking entry of chapters 1
  to 3 (`info_hlvr_holo_hacking_plug`): the result Shared, a player causes
  it; the targets, where the hologram shows, Per player. Alone: no, the
  hack is one player's and `OnHackSuccess` is host-only logic (map data).
  Question 29 (seeing another's hack) covers it.
- **Built:** built (HM-33): the result is shared; the hack is played by
  one player.

#### `prop_physics` `interactas=keycard_special`

- **First in:** `a3_station_street` (2): the keycard
  (`control_door_1_key_prop`, made at map spawn by
  `control_door_1_key_template`) and a second one whose pickup only makes
  Alyx speak (`keycard_excuse_me`).
- **State:** where it is, held, in the reader at `control_door_1` (a
  trigger filtered to its name opens the door).
- **Changed by:** a player's hand. `OnPlayerPickup` starts the vault's
  radio line, a save trigger, the conversation trigger and
  `keycard_return_spawn_trigger` (the headcrabs that drop through the
  ceiling tiles on the way back). Three `_key_trigger_illegal_pos`
  triggers make a new card at the template when it falls out of reach.
- **Alone:** no: the pickup is one player's and its outputs host-only
  logic (map data).
- **Need:** Shared, a player causes it (as `prop_physics`).
- **Question:** the ambush on the way back starts when one player picks
  the card up; Question 4 (whose action moves a scene on) covers it.
- **Built:** partly built: the card moves as a shared prop
  (`prop_physics`, HM-31). Whether a client's pickup fires its
  `OnPlayerPickup` (the line, the ambush) in the host's game isn't tried.

#### `item_hlvr_prop_battery` `interactas=lobby_battery`

- **First in:** `a3_hotel_lobby_basement` (2):
  `lobby_bar_combine_battery_1`, by a dead Combine soldier in the bar (a
  template; motion off until `lobby_bar_combine_battery_trigger_enable`
  turns it on), and `lobby_bar_combine_battery_replace`, the template's
  new one when the first falls into
  `lobby_bar_combine_battery_replace_trigger`.
- **State, Changed by, Alone, Need:** as `item_hlvr_prop_battery`'s entry
  (Shared, a player causes it), with the power unit's slot
  (`trigger_lerp_object`) taking it; new is only the hand's hold
  (`interactas`) and the replacement. Alone: no, carried by one player,
  and the `EnableMotion` trigger, the slot and the replacement template
  are host-only logic (map data).
- **Built:** built as a shared item (`item_` in `SHARED`, HM-31), its
  replacement template the host's (HM-32). The slot is
  `trigger_lerp_object`'s (partly built: a client's battery isn't tried).

#### `prop_physics_override` `carrytype_override=carry_type_1h_rigid`

- **First in:** `a3_hotel_lobby_basement`, once:
  `door_handle_break_prop_1`, the clown door's knob, which comes off in
  the player's hand (`OnMotionEnabled`: a break sound and Alyx's
  `clown_door_knob` line).
- **State, Changed by, Alone, Need:** as `prop_physics`'s entry; the
  knob coming off is map logic, the host's. Alone: no, pulled by one
  player's hand, and its `OnMotionEnabled` outputs are host-only logic
  (map data). Shared, a player causes it.
- **Built:** built: a shared prop (`prop_physics`, HM-31); its
  `OnMotionEnabled` outputs run in the host's game.

#### `prop_physics_override` `carrytype_override=carry_type_1h_constrained`

- **First in:** `a3_hotel_underground_pit` (2); 7 in the batch: cabinet
  drawers and doors (`1563_drawer1`, `1308_2905_drawer1` to `_3`,
  `_door1`) held on their slide and hinge constraints, pulled with one
  hand.
- **State, Changed by, Alone, Need:** as `prop_physics`'s entry for a
  tied prop ([Shared world](../systems/shared-world.md), "Physics props":
  tied props are never claimed; a pull is sent as where it settled).
  Alone: no, pulled by one player's hand; physics settles them (map data:
  no wiring). Shared, a player causes it.
- **Built:** built (HM-72, HM-79): tied props are never claimed, and a
  pull is sent as where it settled.

#### `prop_animinteractable` `model=combine_elevator_car`

- **First in:** `a3_hotel_underground_pit` (`2_203_elev_anim_door`) and
  `a3_hotel_street` (`elev_anim_door`): the Combine elevator car's door,
  locked at start.
- **State:** how far open, locked or not.
- **Changed by:** a player's hand; map logic (`Unlock` once powered).
  Fully open (`OnCompletionA_Forward`) locks the car's `func_button`,
  sets `_door_is_open` and the inside button's look; shut again does the
  opposite. In `a3_hotel_street` shutting it also fires
  `relay_vort_substation_exit` and `OnInteractStart` tests whether it is
  still locked.
- **Alone:** no (as `prop_animinteractable`'s entry).
- **Need:** Shared, a player causes it. Question 22 (two hands on one
  handle).
- **Built:** built for the door (HM-33, `prop_animinteractable`'s entry):
  a client's turn is a request, and the host's position reaches every
  game. The car it rides is `func_tracktrain`'s or `ghost_actor`'s (not
  sent).

#### `prop_animinteractable` `model=frankenswitch`

- **First in:** `a3_hotel_interior_rooftop`, once:
  `room1_lights_circuitbreaker_switch`, the control room's circuit
  breaker. It springs back until pulled 85% of the way.
- **State:** how far pulled; locked once done.
- **Changed by:** a player's hand. `OnInteractStart` **saves the game**
  (`auto_save.Save`); `OnCompletionB` fires
  `controlroom_circuitbreaker_relay` (the lights) and locks it.
- **Alone:** no (as `prop_animinteractable`'s entry).
- **Need:** Shared, a player causes it; the save is the host's
  (Question 47 on saves).
- **Built:** built (HM-33, `prop_animinteractable`'s entry); the save is
  the host's (HM-34).

#### `prop_animinteractable` `model=combine_switch_pulltwist_alt`

- **First in:** `a3_hotel_street`, once: `console_selector_interact`, a
  knob on the console by the vortigaunt's pod. Turning it moves a brush
  (`console_selector_interact_hack`) through five indicator triggers,
  which pick what the console's slide handle (`lever_main_slide`, next)
  will open, and force the slide handle out of the player's hand when the
  pick changes (`ForcePlayerRelease`).
- **State:** which of the five it points at.
- **Changed by:** a player's hand; `OnInteractStart` counts toward the
  controls hint.
- **Alone:** no (as `prop_animinteractable`'s entry; the indicator
  triggers are host-only logic).
- **Need:** Shared, a player causes it.
- **Question:** one player turns the knob while the other holds the slide
  handle: the handle is torn from the other's hand. Is that what should
  happen (Question 22 for two different handles of one console)?
- **Built:** built (HM-33): a client's turn is a request. The
  `ForcePlayerRelease` it sends acts in the host's game, on the host's
  player only.

#### `prop_animinteractable` `model=combine_vort_pod`

- **First in:** `a3_hotel_street`, once: `@pod_shell`, the shell of the
  vortigaunt's pod.
- **State:** shut, being pried, open (locked once open).
- **Changed by:** a player's hands. `OnCompletionA` opens it: the pod's
  animation, the vortigaunt's sequence and its friendship
  (`EnableIsFriendlyNPC`), Russell's reaction scene, sparks, and
  `substation_player_proxy.SetPreventSaving`.
- **Alone:** no (as `prop_animinteractable`'s entry; all its outputs are
  host-only logic).
- **Need:** Shared, a player causes it.
- **Question:** a story scene that one player's pull starts (Question 4).
- **Built:** built (HM-33, `prop_animinteractable`'s entry); the scene it
  starts is a cue (HM-51).

#### `prop_animinteractable` `model=lever_main_slide`

- **First in:** `a3_hotel_street`, once:
  `console_opener_prop_handle_interact`, the console's slide handle,
  springing back. Pulled (`OnCompletionA`) it tests the five
  `console_opener_logic_isSelected_*` branches and opens what the knob
  picks; let go (`OnCompletionExitA`) it tests the `_isOpen_*` ones.
- **State, Changed by, Alone, Need:** as the knob above. Alone: no, pulled
  by one player, and the branches it tests are host-only logic (map
  data). Shared, a player causes it.
- **Built:** built (HM-33, `prop_animinteractable`'s entry).

#### `prop_animinteractable` `model=desk_lever02`

- **First in:** `a3_c17_processing_plant` (4): two unpowered pallet levers
  (`pallet_lever_unpowered`, only a sound), and the two that replace them
  once the panel has power (`pallet_lever_template`, from
  `pallet_panel_power_on`, which kills the unpowered ones):
  `pallet_lever` (extend, stop, retract the pallet) and
  `pallet_lever_vertical` (raise, stop, lower), each through relays.
  Springs back.
- **State:** which way it is pushed (A, B or C).
- **Changed by:** a player's hand; the template.
- **Alone:** no (as `prop_animinteractable`'s entry; the template and
  relays are host-only).
- **Need:** Shared, a player causes it.
- **Built:** built (HM-33); the template's levers get the host's wiring
  (`MAP_KEYS.wires` in hlamp_world.lua, HM-116: `pallet_lever`,
  `pallet_lever_vertical`).

#### `item_item_crate` `itemclass=item_hlvr_clip_rapidfire`, `item_item_crate` `itemclass=item_hlvr_grenade_frag`

- **First in:** `a3_c17_processing_plant`: 4 crates with SMG clips and 1
  with a frag grenade.
- **State, Changed by, Alone, Need:** as `item_item_crate`'s entry; only
  what drops is new. Alone: no, a hit or knock breaks it in one game
  ([chapter.md](chapter.md), "Looks, crates and the cardboard cage
  (HM-48)"). Shared, a player causes it (the break); what drops is the
  host's.
- **Built:** built (HM-48: `MAP_KEYS.crates` gives a client's crate the
  host's contents; the break as a prop's, HM-31).

#### `xen_foliage` `model=xen_v2_clam`

- **First in:** `a3_c17_processing_plant` (15): Xen clams on the walls,
  10 placed and 5 (`shack_xen_foliage_clam_1`) made by
  `shack_xen_foliage_template_1` in the shack.
- **State, Changed by, Alone, Need:** as `xen_foliage`'s entry: they
  react to a player near them, nothing reads them (map data: no outputs
  or inputs). Alone: no in looks only, each game's react to its own
  player. Each game alone; the template that makes five of them is the host's
  (`point_template`'s entry).
- **Built:** built: nothing to send, as `xen_foliage`; the shack's
  template is the host's (HM-32).

### Map logic and scripted machinery (HM-287)

The logic classes new in chapters 4 to 6, and the game-event listeners
that listen for something new. Chapters 1 to 3's entries for this kind
still hold, rule 4 included: a client's game doesn't run the story.

**Evidence used.** The six maps' entity lumps, templates included
(`tools/inventory.py`'s reader, run on 2026-12-14, with the keys the reader
can't name matched by their hashes: `entitytemplate`, `postspawnspeed`,
`postspawndirectionvariance`, `start_enabled`, `damagetype`,
`iMagnitude`, ...): "map data" below. Spawnflags are read as the reader
prints them (`t37:` then the flag bytes, lowest first: `10000000` is 16).
What today's mod does to a class on a client is cited from
hlamp_world.lua only where an *Alone* line needs it (`CLIENT_REMOVE`). No
pair run was needed: every *Alone* line below is decided by map data.

#### `env_entity_maker`

- **First in:** `a3_station_street` (chapter 4), once:
  `locker_grenade_maker`, the grenade locker by the wandering zombie's
  room. Also `a3_c17_processing_plant` (3: `dumpster_bhc_debris_maker_1`
  to `_3`). 4 in the batch.
- **State:** none of its own; `ForceSpawn` makes a copy of its template's
  entities at the maker's place, and can fling them (`postspawnspeed`). The locker's has spawnflag 16 ("don't spawn while
  the player is looking"); the dumpster's have none.
- **Changed by:** map logic. The locker: `wander_zombie_trigger_setup_room`
  (`trigger_once`) spawns its 5 grenades once through
  `locker_grenade_template` directly; when they have all left the locker
  (`locker_grenade_trigger`, `OnEndTouchAll`), `locker_grenade_timer_attempt_spawn`
  sends `ForceSpawn` every 0.5 s until the maker manages one
  (`OnEntitySpawned` turns the timer off), so the locker refills itself,
  each time out of the player's sight, until breaking the shield's
  padlock (`cshield_access_relay_start`) kills the maker and the timer.
  The dumpster: `dumpster_bhc_relay_begin_emerge` (fired by a
  `trigger_once`) has all three makers spawn the same template
  (`dumpster_bhc_debris_template_1`, one prop), flung at 150, 96 and 115
  units a second, as the black headcrabs climb out.
- **Alone:** no: map data shows every `ForceSpawn` comes from host-only
  logic (a `trigger_once`, a relay, a timer a trigger starts), and the
  locker's "not while looking" reads that game's own player's view. A
  client's game removes its makers (`CLIENT_REMOVE` in hlamp_world.lua,
  rule 4).
- **Need:** Shared, host decides. **Which game spawns:** only the host's;
  a maker is a `point_template` spawn at another place, so a client's game
  must get the host's spawns as for a template (`point_template`'s entry),
  but at the maker's place and with its fling. **Who owns the result:**
  the host's game, as any prop nobody holds (Shared world, "Physics
  props"); a grenade from the locker becomes a player's when they take it.
  Two things a client's copy must cope with: one template spawned several
  times gives several entities of one name (the dumpster's three, and a
  new set of the locker's 5 grenades each refill), and "not while the
  player is looking" means the host's player only.
- **Question:** the locker refills while the host's player looks away,
  so a client's player watching it may see 5 grenades appear. Should the
  maker wait until no player looks (every avatar's view), or is the host's
  enough?
- **Built:** built: in `SHARED` and `CLIENT_REMOVE` (hlamp_world.lua), so
  only the host's game spawns, and a client makes the host's spawns
  (HM-32, `hlamp_wspawn`). Not tried: a refill's five new grenades of one
  name (no chapter route reaches chapters 4 to 6); "not while visible"
  follows the host's player (the Question).

#### `ghost_actor`

- **First in:** `a3_hotel_street` (chapter 5), once: `elevator_choreo_anim`,
  an unseen actor (`models/props/choreo/ghost_actor.vmdl`) that carries the
  substation's elevator car. The car's door (`elev_anim_door`,
  `prop_animinteractable` `model=combine_elevator_car` above) is parented
  to it.
- **State:** its place and animation, and so the car's: waiting below
  (`substation_2019_blocking_elevator_raise_pre_idle`), rising, at the top
  (`_post_idle`).
- **Changed by:** `ss_elevator_move` (`scripted_sequence`, playing
  `substation_elevator_raise_full` on it), which
  `relay_vort_substation_catwalk` begins 41.5 s after it fires (map data;
  a `_debug` relay does the same after 1 s).
- **Alone:** no: the sequence is begun by a timed host-only relay, so a
  client's car would stay below with its player in it (map data; the
  same as chapters 1 to 3's scripted actors, `npc_furniture`'s entry).
- **Need:** Shared, host decides: the host's sequence, played on every
  game's copy at the host's time (as a scene kind). The players in the car
  ride it in each game, so the car must move in each game, not be set to
  the host's place now and then. Question 10 (a player not in the
  elevator when it goes) applies.
- **Built:** not built: not in `SHARED` or `KINDS` (hlamp_world.lua,
  hlamp_npcs.lua), so a client's car doesn't play the host's sequence.

#### `logic_gameevent_listener` `gameeventitem=player_grabbed_by_barnacle`

- **First in:** `a3_hotel_lobby_basement` (chapter 5), once:
  `listener_lobby_barnacle`, starting on (`start_enabled`, the only one of
  the batch's 7 listeners that does). Its event name is empty and its item
  names the event: the map's makers put `player_grabbed_by_barnacle` in
  the wrong key. `OnEventFired` sends `CancelSpeech` to `player_radio_lobby`
  (Alyx's lobby lines); the lobby's barnacle dying (`OnKilled`) kills it.
- **State:** on, or gone.
- **Changed by:** the game's own player being grabbed (if the event
  matches at all, see the check below); the barnacle's death.
- **Alone:** no: an event is that game's own player's (chapters 1 to 3's
  entry); the line it cuts is a story cue the host's game plays. Map data
  can't say whether an empty event name with this item ever fires.
- **Need:** Per player: a line cut short because a barnacle grabbed the
  player belongs to that player's own lines (Question 43).
- **Built:** partly built: the host's copy hears only the host's player's
  grab (`logic_gameevent_listener`'s entry); a client's copy may cut its
  own game's line (not tried; whether it fires at all is a check below).

#### `logic_gameevent_listener` `gameeventitem=prop_reviver_heart`

- **First in:** `a3_hotel_lobby_basement` (chapter 5): `listener_heart_pickup`
  (`item_pickup`) and `listener_heart_drop` (`item_released`), both for the
  reviver's heart (`prop_reviver_heart` above). Pickup adds the context
  `player_picked_up_heart:1` to `player_radio_reviver`, drop removes it, so
  Alyx's lines about the reviver know whether she holds its heart. Both
  start off; `hcr_vent_intro_trigger` turns on the pickup one, and nothing
  turns on the drop one (map data), so once set the context stays.
- **State:** on or off.
- **Changed by:** the game's own player picking up or letting go of the
  heart; the vent intro's trigger.
- **Alone:** no: only that game's own player's pickup fires it, and the
  trigger that turns it on is host-only logic (rule 4), so in a client's
  game it stays off (map data).
- **Need:** Per player: the context belongs to the player whose lines
  read it (Question 43). Which player holds the heart is the heart's own
  entry.
- **Built:** partly built: the host's copy hears only the host's player's
  pickups, so the context follows the host's player in every game's lines
  (cues, HM-51).

**Also new in the batch (no variant key):** four more listeners hear
events first used here, each moving a line of Alyx's on:
`a3_station_street`'s `barnacle_grabbed_grenade`,
`barnacle_killed_by_grenade` (turned on when a player first takes a
grenade, `listener_barnacle_grenade_enable`) and `zombie_killed_by_grenade`;
`a3_hotel_lobby_basement`'s `steal_xen_grenade` (Alyx's `snatch_grenade`
line, then it kills itself). They are as chapters 1 to 3's entry says:
the game's own player's, so in the host's game only the host's player's
grenade counts. Question 4 (whose action moves a tutorial on) and 43
(Alyx's own lines) cover them.

### Sound and effects (HM-287)

The effect classes new in chapters 4 to 6. Evidence as for map logic above.

#### `env_explosion`

- **First in:** `a3_station_street` (chapter 4); 15 in the batch, 5 each
  in `a3_station_street`, `a3_hotel_underground_pit` and `a3_hotel_street`.
  Every one is a power cable's `*_exp_connect` (the cable exploder with
  `prop_animating_breakable` above): spawnflags 1 (no damage), magnitude
  100, a custom effect (`particles/environment/substation_explosion.vpcf`)
  and sound (`Destruction_Smokestack.Impact_Flavor`).
- **State:** none; `Explode` shows a flash and plays a sound once.
- **Changed by:** `*_relay_ondestroy`, 3 s after the bolt breaks (map
  data), with `env_physexplosion` (`*_phys_exp`) pushing props at the same
  moment.
- **Alone:** no: the relay is host-only logic (map data: fired only by the
  bolt's `OnFinalBreak`), so a client's never goes off. It hurts nothing
  (spawnflags 1), so only what a player sees and hears is missing.
- **Need:** Shared, host decides: the host's relay fires it, and every
  game shows the flash and hears the blast (as a story cue or a particle).
- **Built:** not built: not in `SHARED` and not a cue (`CUE_CLASSES` in
  tools/storycues.py), so a client sees no flash and hears no blast.

#### `point_lightmodifier`

- **First in:** `a3_hotel_lobby_basement` (chapter 5, 12); 21 in the batch
  (4 in `a3_hotel_underground_pit`, 5 in `a3_hotel_interior_rooftop`).
  Each names a light (`lift_powerdown_fx_light_1`,
  `basement_arena_light_1`, `rev_arena_light_1`, ...), a distance (96 to
  250) and a filter: 20 `filter_reviver`, one
  `lift_powerdown_fx_filter_reviver`. When the reviver comes that close,
  the light flickers; most also name an arc to it
  (`reviver_room_elec_discharge.vpcf`, `Headcrab_Reviver.Electric_Bolt`):
  the reviver drawing power from the lights. (Its keys' names are hashed;
  read by their values.)
- **State:** the light's flicker and the arc while the reviver is near.
- **Changed by:** the reviver's place. Outputs: `OnActivatorEnter` and
  `OnActivatorLeave` start and stop a hum (`*_snd_hum`, 18 of the 21;
  one also a zap). One is switched by map logic
  (`basement_arena_light_controller_3`: off at load, on when the arena's
  vent breaks).
- **Alone:** no for the hums: tools/storycues.py lists their
  `OnActivatorEnter` and `OnActivatorLeave` as sound cues, so the host's
  game plays them. The flicker itself follows where the reviver is in each
  game: the host's thinks, a client's is a hidden copy moved with its
  puppet ([Shared world](../systems/shared-world.md), "Enemies"); map data
  can't say whether the filter passes that copy.
- **Need:** Each game alone for the flicker, as long as every game's
  reviver is at the host's place (it reads the reviver, not a player);
  the hums Shared, host decides (story cues); the one switched on and off,
  Shared, host decides.
- **Built:** partly built: every game's reviver is at the host's place (a
  puppet, with a hidden copy of the same class bone merged onto it,
  hlamp_npcs.lua), so each game's modifier can read it (not tried); the
  hums are cues (HM-51). Not built: the one map logic switches on and off
  (not in `SHARED`).

#### `env_gunfire`

- **First in:** `a3_c17_processing_plant` (chapter 6), once, and never
  used: its name is `//scanner_return_gunfire`, written off by the map's
  makers. It starts off, and the scene `scanner_return_choreo_return`
  sends `Start` to `scanner_return_gunfire`, which is an
  `info_particle_system` (map data): the shots at the returning scanner
  are that particle, with `scanner_return_gunfire_snd`.
- **State:** none in play.
- **Changed by:** nothing (map data: no input reaches its name).
- **Alone:** yes: nothing turns it on in any game (map data: it starts
  off and no output names it).
- **Need:** Each game alone (nothing to send). The particle and sound it
  was replaced by are `info_particle_system`'s and the story cues'
  entries, fired by the host's scene.
- **Built:** built: nothing to send. What replaced it are
  `info_particle_system`'s (not built when map logic starts one) and the
  cues' (HM-51).

### Triggers and player checks (HM-287)

The trigger classes new in chapters 4 to 6, and the new hurt kind.
Evidence as for map logic above, with chapters 1 to 3's "What 'the
player' means in the host's game": a volume with the "clients" flag
(spawnflags 1) sees only its own game's player. For each one: who sets it
off today, and who should. Rule 4 disables only `trigger_once`,
`trigger_multiple`, `trigger_look`, `trigger_autosave` and
`trigger_changelevel` in a client's game; every class below runs in every
game.

#### `filter_vr_grenade`

- **First in:** `a3_station_street` (chapter 4), twice: `grenade_filter`
  and `grenade_filter_push`, which differ in one key the reader can't name
  (true on the push one). Used by the grenade lesson at the vent
  (`gvent_*`): `grenade_drop_trigger_vo` (`trigger_once`: Alyx's
  `zombie_grenade_drop` line), `gvent_throw_trigger_miss`,
  `_miss_disable` and `_success` (`trigger_multiple`: the miss and
  `grenade_toss_success` lines), and two `trigger_push`es (speeds 400 and
  100) that carry a grenade down the vent.
- **State:** none: it says which grenades may set off a trigger.
- **Changed by:** nothing in play (map data: no inputs).
- **Alone:** yes for the filter itself (map data). Who passes it: the
  activator is the grenade, not a player.
  - **Today:** the lines' triggers are disabled in a client's game (rule
    4), so only the host's copies count. A client's thrown grenade is the
    thrower's prop until it rests (Shared world, "Physics props"); in the
    host's game it is played back, not thrown, so whether the host's
    filter passes it (a held or armed grenade may be what the unnamed keys
    test) is a person-only check. The push triggers run in each game, and
    in the thrower's game they push the thrower's own grenade, whose
    motion the others follow, so the push should already work for any
    player's grenade.
  - **Should be:** any player's grenade.
- **Need:** Each game alone (the filter); what it lets fire, Shared, a
  player causes it (the triggers' entries). Question 4 (whose action moves
  a lesson on).
- **Built:** partly built: the triggers run in the host's game (`trigger_`
  in `SHARED`) and see a grenade there; a client's thrown grenade is moved
  by the thrower's game (HM-31), so whether the host's triggers see it go
  down the vent isn't tried.

#### `trigger_physics`

- **First in:** `a3_station_street` (chapter 4, 5); 15 in the batch, 5 each
  in `a3_hotel_underground_pit` and `a3_hotel_street`. Every one is a
  power cable's `*_grav_trigger`: off at start; `*_relay_ondestroy` turns
  it on when the bolt breaks and off 3 s later, while the sparks build up
  to the explosion. Spawnflags 5,192 (physics objects, everything, debris,
  mass); its keys, which the reader can't name, set how things inside
  move.
- **State:** on or off; the props inside it while it is on.
- **Changed by:** the cable's relay (map data); the props entering.
- **Alone:** no: it is turned on only by the host's relay (map data:
  `*_relay_ondestroy` is fired by the bolt's `OnFinalBreak` alone).
  - **Who:** not a player check; it acts on physics objects. In a client's
    game it never turns on; the props it moves in the host's game reach
    the client as their state (Shared world, "Physics props"), and a prop
    a client's player holds there isn't moved by it.
- **Need:** Shared, host decides.
- **Built:** built: `trigger_` is in `SHARED`, so only the host's game
  turns it on, and what it moves arrives as the props' state (HM-31).

#### `trigger_xen_foliage_interaction`

- **First in:** `a3_hotel_lobby_basement` (chapter 5, 10); 20 in the batch
  (1 in `a3_hotel_underground_pit`, 6 in `a3_hotel_interior_rooftop`, 3 in
  `a3_c17_processing_plant`). No inputs or outputs; instead a Xen plant
  names the volume it reacts to: all 26 `xen_foliage_bloater`s, the 5
  `xen_foliage_grenade_spawner`s, and the clams (`xen_foliage`
  `model=xen_v2_clam` above) by `*_clam_cluster_volume` in
  `a3_c17_processing_plant` (map data). All take players only (spawnflags
  4,097: clients). The plant reacts while a player is inside; how each
  reacts isn't in the map data (a person-only check).
- **State:** who is inside; the plant's reaction.
- **Changed by:** a player walking in or out.
- **Alone:** no: each game's volume sees its own game's player only (map
  data: spawnflags 4,097, the clients flag), so a plant reacts in the game of the player near it and
  not in the other player's.
  - **Today:** each game for its own player. **Should be:** a plant reacts
    to any player near it, in every game.
- **Need:** Each game alone, if every game's volume also counts the other
  player's avatar; otherwise Shared, a player causes it (the plant's
  reaction as state). Which one depends on whether a reaction changes play
  (a shut clam or a closed grenade plant that can't be picked): a
  person-only check.
- **Question:** does a plant's reaction to one player need to show in the
  other player's game, or is it only a look?
- **Built:** partly built: each game's volume counts only its own player
  (an avatar isn't a player to it), so a plant reacts to the other player
  in neither game. Whether that matters is a check below.

#### `trigger_traversal_modifier_to_line`

- **First in:** `a3_hotel_underground_pit` (chapter 5, 2); 8 in the batch
  (5 in `a3_hotel_interior_rooftop`, 1 in `a3_c17_processing_plant`). Each
  holds two points (a line, from 8 to 200 units long); a teleport landing
  inside lands on that line instead: narrow beams and ledges. Players only
  (spawnflags 4,097). The pit's two fire `OnTrigger` to
  `ledgecrows_flyaway_timer` and `_relay`, names that exist only in
  `a3_hotel_interior_rooftop` (map data): leftovers that reach nothing.
- **State:** on (none is switched); each shapes how its game's own player
  lands.
- **Changed by:** nothing in play (map data: no inputs).
- **Alone:** yes: map data sends them no input, and each game applies them
  to its own player.
  - **Who:** each game's own player, today and as it should be.
- **Need:** Per player, as chapters 1 to 3's traversal entry.
- **Built:** built: each game applies it to its own player; nothing
  switches it on or off.

#### `trigger_detect_explosion`

- **First in:** `a3_hotel_interior_rooftop` (chapter 5), once:
  `zombieparty_explosion_detect`. Any explosion inside it
  (`OnDetectedExplosion`) sets the three zombies at the door
  (`1308_3253_zombie_open_door` to `_3255`) to 0 health, 0.1 to 0.25 s
  apart: blow up the room and they die. On from the start; no inputs.
- **State:** on.
- **Changed by:** an explosion in its volume: a grenade, a bloater, a trip
  mine (whatever explodes in that game).
- **Alone:** no: an explosion is in the game where it happens (map data:
  no input turns it on or off, so whatever explodes in a game sets off
  that game's copy); the host's game sees the blasts its physics makes (Question 42 for one a client's
  player throws).
  - **Today:** it runs in every game (rule 4 doesn't disable it). In the
    host's game any explosion there counts; in a client's game its own
    copy would also fire on a blast there, setting its hidden zombie
    copies to 0 health, which the client's game must never do on its own
    (Shared world, "Enemies": a client's copy is kept far above the host's
    health). Not tried.
  - **Should be:** only the host's copy decides; any player's explosion
    that happens in the host's game counts.
- **Need:** Shared, host decides.
- **Built:** built: it runs in the host's game (`trigger_` in `SHARED`),
  and the zombies' health is the host's (HM-32). A client's grenade counts
  only if it goes off in the host's game ("Grenades as carried"): since
  HM-339 the host's game makes each client grenade's blast where it went
  off (its own frag grenade, set off at once), so it should count here;
  not tried on this map.

#### `func_electrified_volume`

- **First in:** `a3_hotel_street` (chapter 5, 2: `trap_spark_effect_1`
  and `_2`); 1 more in `a3_c17_processing_plant` (`trap_spark_effect_1`).
  Not water: each is the live part of a wire puzzle's trap. While power
  runs through certain paths of the multitool's wire puzzle, a box by the
  wires goes live: a hand inside shows electricity
  (`particles/environment/player_hand_electricity.vpcf`) and the
  `trigger_hurt` beside it (below) shocks the hand. Off at start. A third key names the particle the sparks come
  from (`trap_spark_fx_2`, `electrical_panel_1_explode_fx`,
  `shack_path_8_spark_1`).
- **State:** on or off; a hand inside it.
- **Changed by:** the wire puzzle's paths (map data): in `a3_hotel_street`
  `toner_path_12` and `_13`'s `OnPowerOn` turn traps 1 and 2 on through
  `trap_spark_timer_*_enable` relays, `OnPowerOff` off, and
  `toner_path_11` powering (the solution) turns both off; in
  `a3_c17_processing_plant` `shack_path_8`'s `OnPowerOn` and `OnPowerOff`
  switch it directly.
- **Alone:** no: what turns it on is the puzzle's power, which is the
  host's state (`info_hlvr_toner_path`'s entry); map data can't say
  whether a client's path, set to the host's power, fires its own
  `OnPowerOn` there.
  - **Who:** each game's own player's hands. **Today:** the host's player
    for certain; a client's only if its game's copy turns on. **Should
    be:** each player's own hands, with on and off from the host.
- **Need:** on or off: Shared, host decides; the shock and the hand's
  sparks: Per player.
- **Built:** not built: not in `SHARED` (tools/campaign.py prints it as
  `UNSHARED` for `a3_hotel_street` and `a3_c17_processing_plant`), so the
  host's relays turning it on don't reach a client's copy, and a client's
  hand shows no sparks.

#### `trigger_hurt` `damagetype=256`

- **First in:** `a3_hotel_street` (chapter 5, 2: `trap_spark_trigger_hurt_1`
  and `_2`); 1 more in `a3_c17_processing_plant`
  (`shack_path_trap_trigger_hurt_1`). Damage type 256 is shock. The hurt
  half of each electrified trap above: hands only (`filter_hand`),
  starting at 1 and doubling (`damagemodel` 1) up to 35
  (`a3_hotel_street`) or 3 (`a3_c17_processing_plant`), no push. Off at start, switched with its
  `func_electrified_volume` by the same relays and paths.
- **State, Changed by:** as `func_electrified_volume` above.
- **Alone:** no, as `trigger_hurt`'s entry: each game hurts its own player,
  but what turns it on is the host's puzzle state (map data).
  - **Who:** today the host's player's hands for certain, a client's only
    if its game's copy turns on (as above). **Should be:** each player's
    own hands.
- **Need:** Per player (each game hurts its own player's hand); on or off:
  Shared, host decides.
- **Built:** partly built: each game hurts its own player
  (`trigger_hurt`'s entry), but one the host's relays turn on never turns
  on in a client's game, so a client's hand isn't shocked.

### The player's own systems (HM-286)

What is new about the player's own state in chapters 4 to 6: the SMG and
trip mines as carried, grenades a player carries for the first time, the
SMG's upgrades, and the direct-start kit. Each adds to chapters 1 to 3's
entries under "The player's own systems", which still hold. Evidence as for
"Things a player touches" above (map data, with the equip keys read by
name and the unnamed ones matched by their values).

#### `info_hlvr_equip_player` `rapidfire=true`

- **First in:** `a3_hotel_street` (chapter 5); also
  `a3_c17_processing_plant`. Every map of the batch has one unnamed or
  `_player_equp` equip for a map loaded directly (all with `backpack`,
  `inventory`, `itemholder`, gloves, flashlight, multitool, pistol and
  shotgun); from `a3_hotel_street` on it also gives the SMG and 90 SMG
  rounds. Resin goes 40, 45, 60, 65, 80 and 85 from `a3_station_street`
  to `a3_c17_processing_plant`; pistol rounds stay 50 and shells 8. None
  is fired by a relay: all are the map's start kit.
- **State, Changed by:** as `info_hlvr_equip_player`'s entry: the kit of a
  player whose game loads the map directly.
- **Alone:** yes at a direct start (each game gives its own player the
  same kit from the same map data); a player arriving by level change
  keeps what they carried ([Level changes](../systems/levels.md)).
- **Need:** Per player. Nothing new to decide: the batch has no equip a
  player's action fires, so Question 33 doesn't come up again.
- **Built:** built: each game equips its own player when the map is loaded
  directly; no relay fires one.

#### The SMG as carried

- **First in:** `a3_hotel_interior_rooftop`, from the control room's gun
  crate (`item_hlvr_weapon_rapidfire` above). The third weapon.
- **State:** having it, in hand or not, its clip, its upgrades.
- **Changed by:** the pickup (or a direct start from `a3_hotel_street`),
  the player's hands (switching, firing, reloading with
  `item_hlvr_clip_rapidfire`), the crafting station.
- **Alone:** no: each player's own, as "Each weapon as carried"; a shot's
  effect on the world is in the other games only when sent (a shot is a
  request).
- **Need:** as "Each weapon as carried": having it Per player; a shot's
  result Shared, a player causes it; others must see it in the hand, its
  flash and hear it, as for the pistol and shotgun.
- **Built:** partly built: getting it (HM-91, `S.WEAPON` in
  hlamp_items.lua) and a client's shot's damage (`GUNS` in hlamp_npcs.lua
  names `hlvr_weapon_rapidfire`) are built. Not built: the others don't
  see it or its flash, or hear it (hlamp_players.lua draws only a head and
  hands).

#### Trip mines as carried

- **First in:** `a3_hotel_street`, the first mines a player hacks
  (`item_hlvr_weapon_tripmine` above). A hacked mine can be taken and
  stuck to a surface, where it arms again: the class is a weapon item
  and the game files hold its attach sounds
  (`wpn_tripmine_attach_01`, `_attach_confirm_beeps_01`); whether a player
  can keep one in the backpack is a person-only check.
- **State:** a mine in a player's hand; once placed, an armed mine in the
  world again (with its beam).
- **Changed by:** the player's hands (take, place); then as a map's mine.
- **Alone:** no: taken and placed by one player; once placed it is the
  host's to set off.
- **Need:** held, Shared, a player causes it (a held item, as a prop
  claim); placed, Shared, host decides (as `item_hlvr_weapon_tripmine`).
- **Question:** a mine one player places goes off when anything crosses
  its beam: should it go off for the other player too (and hurt them)?
  The same answer as for bloaters and Question 42.
- **Built:** partly built: a held or placed mine moves as a shared item
  (`item_`, HM-31). Not built: its hack, re-arming and beam are each
  game's own.

#### Grenades as carried

- **First in:** `a3_station_street` (chapter 4): the first frag grenades
  a player keeps (31 there, 49 in the batch; chapters 1 to 3 have only the
  van's, which the map throws). Three of the first fire `OnPlayerPickup`
  (once): Alyx's `open_grenades` line and
  `listener_barnacle_grenade_enable` (feeding a grenade to a barnacle,
  HM-287's game events). Xen grenades from the grenade plants come in
  `a3_hotel_lobby_basement`.
- **State:** how many that player carries (over the shoulder, with the
  health pens); one held, armed, thrown, exploded.
- **Changed by:** the player's hands (take, arm, throw); then the fuse,
  physics and the blast.
- **Alone:** no: carried by one player; a thrown grenade is a prop in the
  world and its blast hits what is in the host's game.
- **Need:** the count Per player; a thrown grenade Shared, a player
  causes it (the throw is the thrower's claim), its blast Shared, host
  decides (what it hits, as an enemy's grenade). Question 42 covers one
  landing by the other player.
- **Built:** partly built: the count is each player's own; a thrown
  grenade is a shared item moved by the thrower's claim (`item_`, HM-31),
  and a soldier's grenade's blast hits each player (HM-113). HM-339: a
  client's grenade goes off in its thrower's game, which asks the host
  for its blast; the host's game sets off its own frag grenade there (75
  to none at 175, the world in the way stopping it), so it hurts the host's
  enemies as the host's own grenade does (`pair --hits`). A grenade from
  the backpack exists only in its thrower's game, so the others see its
  explosion only in the host's game, and nobody sees it in a hand. Its
  blast hurts no other player (question 42, m4). Not tried: a real VR
  throw (whether the game's own fuse and arming read as the probe's).

#### Weapon upgrades first offered here

- **First in:** the SMG's upgrades, at the first crafting stations a
  player can reach with the SMG: `a3_hotel_street` (2 stations), then
  `a3_c17_processing_plant` (2). The stations themselves are
  `prop_hlvr_crafting_station`'s entry (chapter 3); `a3_station_street`
  and `a3_hotel_underground_pit` have one each, for the pistol and the
  shotgun.
- **State, Changed by, Alone, Need:** as "Resin, crafting stations and
  weapon upgrades": each player's own (Per player), spending their own
  resin. Alone: no, upgrades are bought by one player at a station (map
  data: the stations have no outputs that read them). Question 30 (both players at one station) covers a station.
- **Built:** built: each player upgrades in their own game ([player
  guide](../guide.md), "What stays each player's own"); the stations as
  `prop_hlvr_crafting_station`'s entry.

#### Health, ammo and resin

- **Health:** nothing new about health itself. New ways to lose it are
  other entries: the trip mine trap's `PerformFakeExplosiveDeath` (above),
  bloaters, the electrified wire traps (`func_electrified_volume`,
  `trigger_hurt` `damagetype=256`, HM-287). Healing is the same stations and pens.
- **Ammo:** a third kind, SMG rounds (`item_hlvr_clip_rapidfire`, crates
  that drop them), and the pistol's multi-clip pack; both Per player once
  taken, as "Ammo". `a3_hotel_interior_rooftop`'s two
  `trigger_player_out_of_ammo`s feed random pickers (`hcr_noammo_pick_random_1`,
  `_2`, random logic), as chapter 1 to 3's out-of-ammo templates do.
- **Resin:** nothing new beyond the direct-start counts above; found and
  spent as "Resin, crafting stations and weapon upgrades".
- **Built:** partly built: as chapters 1 to 3's "Health, damage and
  healing" (fixed hits, RQ-32), "Ammo" and "Resin, crafting stations and
  weapon upgrades" (built, HM-43). The trap room's
  `PerformFakeExplosiveDeath` is aimed at `!player`, the host's player
  (Question 46).

### Chapter 4 (HM-290)

Each one-off scripted event in `a3_station_street`, one line each: what
starts it and its Need. The wiring, the entities in each event (all 151
the inventory's `SCRIPTED` lines name for this map) and the evidence for
*Alone* are in [campaign.md](campaign.md), "Chapter 4", "What co-op needs
here"; each class is covered by its entry above (chapters 1 to 3's, or
this batch's). **Built** (HM-294) ends each line. What kills the player here:
the zombies, headcrabs, barnacles, manhacks, grunts, captains and chargers
(their entries); the charger's door kick (`charger_door_prop_trigger_hurt`,
a `trigger_hurt` on for 0.2 s); and explosions (the vent room's two
explosive drums, a propane canister, a player's own grenades; none sends
`PerformFakeExplosiveDeath` as `a2_drainage`'s do). The other fail states
are blocks: the two keycard doors, the padlocked door by the vent until a
blast, the Combine fence until the shield station, the Combine door until
the toner puzzle, the boards, the street elevator that doesn't work, and
the way back to `a2_train_yard` (its `trigger_changelevel` starts off and
nothing turns it on).

**`a3_station_street`**

- Start: from `a2_train_yard`, relative to `@landmark_a2_train_yard`; the
  vault's pulse sound and Russell's first line: places. The level change
  Shared, host decides; the sounds Each game alone; lines Per player
  (Question 43).
  **Built:** built: the level change (HM-34, HM-46, HM-90); the pulse
  sound and Russell's line are cues (HM-51).
- Platform barnacles, the control room's barnacle hall, body and armored
  headcrab: places. Shared, host decides.
  **Built:** partly built: barnacles keep their own AI in each game
  (`npc_barnacle`'s entry); the body and the armored headcrab as their
  entries.
- Mantle hints, Russell's pep talk: places, a look. Per player
  (`point_instructor_event`).
  **Built:** partly built: hints are each game's own
  (`point_instructor_event`'s entry); the pep talk is a cue (HM-51).
- The elevator: a player's press on any of four buttons; the car leaves
  1 s later and anchors whoever is inside. The car, doors and clip Shared,
  host decides (`func_tracktrain`); the press Shared, a player causes it
  (`func_physical_button`); being carried, the shake and haptics Per
  player. **Question (new):** leave with whoever is inside, or wait for
  both?
  **Built:** partly built: a press is replayed (`PRESS` in
  hlamp_world.lua) and the trigger counts any player (HM-30), but the
  car's moves aren't sent (`func_tracktrain`'s entry), so a client's car
  isn't known to carry its player (not tried: no chapter route reaches
  chapters 4 to 6); the shake isn't sent (`env_shake`) and the haptics are
  the host's (`haptic_relay`).
- First keycard and the vault view: a player's hands, places, looks. The
  card Shared, a player causes it (`prop_physics` `interactas=keycard_special`);
  the ceiling tile Shared, a player causes it; lines Per player; the cable
  glow Each game alone.
  **Built:** built: the card and the ceiling tile are shared props
  (HM-31), the looks are a client's requests (HM-48), the lines are cues
  (HM-51); the glow as `info_particle_system`'s entry.
- Ceiling headcrabs on the way back: a place, after the card's pickup.
  Shared, host decides; Question 4.
  **Built:** partly built: the touch counts any player (HM-30); the crabs
  as `npc_headcrab`'s entry.
- Keycard doors: a card in its reader. The cards Shared, a player causes
  it; the doors Shared, host decides (`prop_door_rotating_physics`).
  **Built:** built: a card rides its holder's avatar in the host's game
  (HM-31), where the reader's trigger runs, and the doors are the host's
  (HM-30). Not tried with a client's card (no chapter route reaches
  chapters 4 to 6).
- Zombies behind the second door: the door opening. Shared, host decides;
  Russell's repeated line Per player.
  **Built:** partly built: the zombies as their entry; the line is a cue
  (HM-51).
- Grenade lockers and the barnacle grenade lines: a player's hack or
  pickup. Shared, a player causes it (`info_hlvr_holo_hacking_plug`,
  Question 29); the listeners as `logic_gameevent_listener` (Question 4).
  **Built:** partly built: the hacks are shared (HM-33) and the grenades
  are shared items (HM-113); the barnacle listeners hear only the host's
  player (`logic_gameevent_listener`'s entry).
- Wandering zombies: places; set on `!player`. Shared, host decides;
  Question 2.
  **Built:** partly built: `!player` is the host's player
  (`ai_relationship`'s entry); the zombies as their entry.
- Five boards: a shot or a push; random break or fall. Shared, a player
  causes it (`prop_physics`, constraints).
  **Built:** built (HM-63: the host's `RANDOM_LOGIC` picks break or fall;
  a client's hit is a `feed` request).
- The vent grenade lesson (drums, padlock, door, the zombie behind it,
  the refilling locker): a player's grenade. The grenade Shared, a player
  causes it ("Grenades as carried"); the drums, padlock, door and locker
  Shared, host decides (`env_entity_maker`, `filter_vr_grenade`); lines Per
  player; Question 4.
  **Built:** partly built: the drums, padlock and door are the host's
  (HM-72, HM-30) and the locker's maker is removed in a client's game
  (`env_entity_maker`'s entry); whether a client's grenade sets off the
  host's triggers and drums isn't tried (`filter_vr_grenade`, "Grenades as
  carried").
- Vent headcrab: a player's look. Shared, host decides (`trigger_look`).
  **Built:** partly built: a client's look is a request (HM-48); the crab
  as its entry.
- Monitor and Overwatch after the grenade: a place. The soldiers Shared,
  host decides (the captain's entry); the screen as `func_monitor` (a
  fixed camera, the same picture for both); the scene's start Shared, host
  decides, its voice Each game alone (`ghost_speaker`).
  **Built:** partly built: the soldiers as the captain's entry; the scene
  and its voice are cues (HM-51); a screen map logic turns on isn't sent
  (`func_monitor`'s entry).
- Combine shield station: a player's hack, then a finger on its button.
  Shared, a player causes it (`prop_handpose`, Question 29); the fence
  Shared, host decides (`func_combine_barrier`).
  **Built:** partly built: the hack is shared (HM-33) and the fence is the
  host's (HM-92), but the button is a `prop_handpose` (not shared), so a
  client's finger fires it in its own game only.
- Charger's entrance (window, door kick, shield): a place. Shared, host
  decides (`npc_combine_s` `model=combine_soldier_heavy`); Question 3; the
  kick's hurt as `trigger_hurt`.
  **Built:** partly built: the charger as its entry; its sounds and music
  are cues (HM-51); the kick's `trigger_hurt`, which the host's relays
  turn on, never turns on in a client's game (`trigger_hurt`'s entry).
- Toner puzzle and the Combine door: a player's multitool; random sparks.
  Shared, a player causes it (`info_hlvr_toner_*`); the door Shared, host
  decides.
  **Built:** built (HM-33: a path's power is the host's, a client's turn a
  request; the door is the host's, HM-30); the random sparks aren't sent
  (the host's timer picks, HM-63, and particles aren't shared).
- Toner alarm (a charger investigates, the exit save held): a player's
  multitool. The path Shared, a player causes it; the alarm and charger
  Shared, host decides.
  **Built:** partly built: the path as above; the charger as its entry.
- Patrol room (blind grunts, reinforcements if both die before a timer):
  places, a soldier seeing a player. Shared, host decides; Question 1.
  **Built:** partly built: the soldiers as their entries; the timer and
  the deaths are the host's, and a client's kills count (shots are
  requests, HM-53).
- Station exit (manhacks, then a captain and a charger, a grunt if they
  die before a timer): places, kills. Shared, host decides; music Each
  game alone.
  **Built:** partly built: the enemies as their entries; the music is a
  cue (HM-51).
- Street cables' idle and pulse: places, then a timer. The cables Shared,
  host decides (`npc_furniture`); sounds and particles Each game alone.
  **Built:** partly built: the cables are scene puppets (`npc_furniture`,
  HM-120) and the sounds cues (HM-51); particles map logic starts aren't
  sent.
- The substation copy: not reached in this map (its shields only open
  from a debug relay). None here; chapter 5 covers `a3_hotel_street`'s.
  **Built:** built: nothing runs here.
- Russell on the street (hotel, substation, the elevator hint): places,
  looks, a timer; the `playerat:` contexts. Per player (Question 43).
  **Built:** built: speech cues (HM-51); the `playerat:` contexts read the
  host's player (Question 43 open).
- Crows: places, then a timer; they fly to hints. Shared, host decides
  (`npc_crow`); Question 8.
  **Built:** partly built (`npc_crow`'s entry).
- Wrecked cars and the van: a player's shot (glass, lights, grilles,
  bonnets, tyres) or flat palm (horns, held). Shared, a player causes it
  (`prop_dynamic`, `prop_physics`, `prop_handpose`).
  **Built:** partly built: glass and props are shared (HM-30, HM-31,
  HM-72); a `prop_dynamic` part's skin or sequence map logic sets isn't
  sent (`prop_dynamic`'s entry), and the horns are `prop_handpose`s (not
  shared).
- Hotel window, the achievement and the level change (the end): a
  player's hand on the window, then the unnamed `trigger_changelevel` into
  `a3_hotel_lobby_basement` (landmark inside: stand). The window Shared, a
  player causes it (`func_physbox`); the level change Shared, host decides
  (`trigger_changelevel`); the achievement Per player (`logic_achievement`).
  **Built:** built: the window as `func_physbox` (HM-31), the level change
  (HM-34, HM-46, HM-90); achievements are off in a session.

### Chapter 5 (HM-291, HM-292)

Each one-off scripted event in `a3_hotel_lobby_basement` and
`a3_hotel_underground_pit` (HM-291), one line each: what starts it and
its Need. The wiring, the entities in each event (all 42 and 114 names the
inventory's `SCRIPTED` lines give for these maps) and the evidence for
*Alone* are in [campaign.md](campaign.md), "Chapter 5", "What co-op needs
here"; each class is covered by its entry above (chapters 1 to 3's, or
this batch's). **Built** (HM-294) ends each line. What kills the player here:
the zombies, poison headcrabs, barnacles and revivers (their entries),
the lobby's Xen bloaters (`xen_foliage_bloater`), the pit elevator's
crush (`2_203_elev_trigger_hurt_crush`, a `trigger_hurt` on the car while
it comes down) and falls into the pit. The other fail states are blocks:
the lobby elevator until the wire puzzle powers it, the shaft's ladder,
the basement arena's blockers until its reviver dies, the two
power-unit doors and lifts (a battery or a reviver's heart), the pit's
reviver door, Xen grenade door, ledge door and gate, and the pit blocker
once the car has gone up. Neither map's way back can be used (the lobby's
has no touch and nothing fires it; the pit's starts off and nothing turns
it on). The second half (`a3_hotel_interior_rooftop`, `a3_hotel_street`)
is HM-292's.

**`a3_hotel_lobby_basement`**

- Start: from `a3_station_street`'s window, relative to
  `landmark_hotel_street_entrance`; the interior cable pulse 15 s after
  the window. The level change Shared, host decides; the pulse Each game
  alone.
  **Built:** built: the level change (HM-34, HM-46, HM-90); the pulse is a
  cue (HM-51).
- Lobby entrance (barnacle, the dead soldier with the battery, the bar
  headcrab, a save): a place. Shared, host decides.
  **Built:** partly built: the touch counts any player (HM-30) and the
  save is the host's (HM-34); the barnacle keeps its own AI and the
  headcrab as its entry.
- Bar headcrab's climb: a look, or a place. Shared, host decides;
  Question 4.
  **Built:** partly built: a client's look is a request (HM-48); the crab
  as its entry.
- Bar battery and its replacement: a place, a player's hands. Shared, a
  player causes it (`item_hlvr_prop_battery` `interactas=lobby_battery`).
  **Built:** built: a shared item and the host's template (HM-31, HM-32;
  the variant's entry).
- Lift power-down (a reviver disables the elevator, lights out, debris):
  a look, or a place. Shared, host decides; the searching sound Each game
  alone (random); Question 4.
  **Built:** partly built: the look (HM-48), the sounds (cues, HM-51) and
  the searching timer (the host's, HM-63) are built; lights map logic
  switches aren't sent (`light_omni`'s entry), and the reviver as its
  entry.
- Seated zombie stands, the breaker-box nag: places, a 120 s delay.
  Shared, host decides; the nag Per player (Question 43).
  **Built:** partly built: the zombie as its entry; the nag is a cue
  (HM-51).
- Railing zombie: its template is never made. None.
  **Built:** built: nothing runs.
- Piano and its two lines: a player's hands. Shared, a player causes it
  (`hlvr_piano`); lines Per player.
  **Built:** not built (`hlvr_piano`'s entry); the lines are cues (HM-51).
- Breaker room (door, panels, Combine locker): a player's hands and hack.
  Shared, a player causes it (Question 29).
  **Built:** built: the door (HM-30), the hack and the locker (HM-33).
- Breaker room's power unit (battery or heart powers the first port):
  a player's hands. Shared, a player causes it (`trigger_lerp_object`,
  `prop_reviver_heart`); the hint sparks Each game alone (random).
  **Built:** partly built: the battery is a shared item and the slot runs
  in the host's game (`trigger_lerp_object`: a client's battery not
  tried); the heart isn't shared (`prop_reviver_heart`), and the hint
  sparks aren't sent (the host's timer, HM-63).
- Wire puzzle (eight paths: lights, outlet sparks, the breaker room
  solved, the lift powered; the painting over the second port): a
  player's multitool. Shared, a player causes it (`info_hlvr_toner_*`);
  the lights Shared, host decides; random sparks Each game alone.
  **Built:** partly built: the paths are shared (HM-33); lights and sparks
  map logic switches aren't sent (`light_omni`'s and
  `info_particle_system`'s entries).
- Elevator's fall (empty but for a body; the door opens after): a
  player's press. The car Shared, host decides (`func_tracktrain`); the
  press Shared, a player causes it (`func_physical_button`).
  **Built:** partly built: the press is replayed (`PRESS`), but the car's
  moves aren't sent (`func_tracktrain`'s entry).
- Shaft ladder (hand holds and traversal on at the foot, off at the top),
  the jump hint, the top's save: places, a look. Shared, host decides;
  the hint Per player. **Question (new):** the first player up turns the
  ladder off for the other.
  **Built:** partly built: the touches and the save are the host's (HM-30,
  HM-34), but the hand holds are `prop_handpose`s and the traversal
  modifiers' on and off isn't sent, so a client's ladder stays as the map
  started it (not tried: no chapter route reaches chapters 4 to 6); the
  hint is each game's own.
- Upstairs Xen floor (looks, touches, the clown door's knob): looks,
  hands, places. Lines Per player; the knob Shared, a player causes it.
  **Built:** built: the looks are requests (HM-48), the lines cues
  (HM-51), the knob a shared prop (HM-31).
- Ceiling headcrabs and Alyx's line when both die: a place, kills.
  Shared, host decides; the line Per player.
  **Built:** partly built: the crabs as their entry; the line is a cue
  (HM-51).
- Drop to the basement (barnacles, the grenade-snatch line, the
  reviver's calls, a save): places. Shared, host decides; the calls Each
  game alone (random); Question 12 (one way down).
  **Built:** partly built: the barnacles keep their own AI; the lines and
  calls are cues and the host's timers (HM-51, HM-63); the save is the
  host's (HM-34).
- Reviver in the vent (an invisible mover: dents, covers falling, crawl
  sounds): places. The start and the covers Shared, host decides; sounds,
  particles and dents Each game alone.
  **Built:** partly built: the start and the covers are the host's (HM-30,
  HM-31) and the sounds cues (HM-51); the dents and particles map logic
  starts aren't sent.
- First reviver (drops from the vent, then fights; blockers go at its
  death): places, a player seen. Shared, host decides
  (`npc_headcrab_runner`, `npc_enemyfinder`); Question 1.
  **Built:** partly built: `npc_headcrab_runner`'s entry; the enemy finder
  sees only the host's player (`npc_enemyfinder`'s entry), and the
  blockers are `func_brush`es (not shared).
- Exit door's power unit, the door and the level change (the end): a
  battery or the heart in the unit, then the unnamed `trigger_changelevel`
  into `a3_hotel_underground_pit` (landmark outside: stand in its box).
  The unit Shared, a player causes it; the door Shared, host decides; the
  health station Question 27; the achievement Per player
  (`logic_achievement`). **Question (new):** taking the heart back out
  shuts the door on a player beyond it.
  **Built:** partly built: the battery and slot as the breaker room's, the
  heart not shared, the door the host's (HM-30), the level change (HM-34,
  HM-46, HM-90); achievements are off in a session.
- The trailer shot's relays and templates: nothing fires them. None.
  **Built:** built: nothing runs.

**`a3_hotel_underground_pit`**

- Start: from the lobby, relative to `landmark_hotel_lobbybasement_pit`;
  a trigger save; the substation's cables made at load. The level change
  Shared, host decides.
  **Built:** built: the level change and the save (HM-34, HM-46, HM-90);
  the cables come from the host's spawns (HM-32).
- Basement zombies (searching, one lying until stood up, one pounding a
  door): places, a player seen or a hit. Shared, host decides;
  Questions 1 and 2 (`SetEnemy` `!player`).
  **Built:** partly built: the zombies as their entry; `SetEnemy`
  `!player` is the host's player (`ai_relationship`'s entry).
- Hanging zombie (tiles and a constraint; a grenade on it): a player's
  shot or hands. The wake Shared, a player causes it; the body each
  game's physics.
  **Built:** partly built: a client's hit is a request (HM-53) and the
  tiles' ties are the host's (HM-72, HM-79); the zombie as its entry.
- Xen grenade door: two props broken. Shared, a player causes it;
  Question 4.
  **Built:** partly built: the two props' breaks are the host's (HM-72),
  but the Xen grenade that breaks them isn't shared
  (`xen_foliage_grenade_spawner`'s entry).
- Lockers (one starts open): a player's hack. Shared, a player causes it
  (Question 29).
  **Built:** built (HM-33).
- Ledge door and the pit gate (18 grates in a ripple): a player's hack.
  The hack Shared, a player causes it; the grates Shared, host decides.
  **Built:** partly built: the hack is shared (HM-33); the grates are
  `prop_dynamic`s whose sequences map logic sets, not sent
  (`prop_dynamic`'s entry).
- Reviver and the zombie in the chair (the revive, the escape through
  the door, the vent): a place, a look or a player's hit, a place.
  Shared, host decides (`npc_zombie` `revivable=true`,
  `npc_headcrab_runner`); its calls Each game alone (random); Questions 4
  and 13.
  **Built:** partly built: the reviver and the revivable zombie as their
  entries; the look is a request (HM-48); the calls are the host's timer
  and cues (HM-63, HM-51).
- Arena (the reviver out of the vent; clips when a player's ammo runs
  out): a place, a player's ammo. Shared, host decides; Questions 26 and
  51 (`trigger_player_out_of_ammo`).
  **Built:** partly built: the enemies as their entries; the clips read
  only the host's player's ammo (`trigger_player_out_of_ammo`'s entry).
- Poison headcrab room: a place, a player's hand on the door. Shared,
  host decides.
  **Built:** partly built: the touch and the door are any player's
  (HM-30); the crabs as their entry.
- Elevator's power unit: a battery or the heart. Shared, a player causes
  it. **Question (new):** the heart taken out stops the car mid-ride.
  **Built:** partly built: the battery and slot as the lobby's; the heart
  isn't shared (`prop_reviver_heart`).
- Elevator (call box, door by hand, inside button, anchored ride, the
  convo and achievement): a player's presses and hands. The car Shared,
  host decides (`func_tracktrain`); buttons and door Shared, a player
  causes it (`prop_animinteractable` `model=combine_elevator_car`);
  being carried Per player; the random sparks Each game alone; chapter
  4's elevator question (it never comes back down).
  **Built:** partly built: the buttons are replayed (`PRESS`,
  `func_button`) and the door is shared (HM-33), but the car's moves
  aren't sent (`func_tracktrain`'s entry); the conversation is a cue
  (HM-51); achievements are off in a session.
- Pit blocker (grates shut, a wall under the car): the rising car's
  place. Shared, host decides; Question 12.
  **Built:** partly built: the grates as above; the wall under the car is
  a `func_brush` (not shared).
- Substation cables seen from below (idle and pulse loops): places, then
  a timer. The cables Shared, host decides (`npc_furniture`); sounds and
  effects Each game alone.
  **Built:** partly built: the cables are scene puppets (HM-120) and the
  sounds cues (HM-51); effects map logic starts aren't sent.
- Substation's top (Russell's arrival lines, items): places, a look.
  Lines Per player. Its cable shields only open from a debug relay, so
  the cutting isn't reached here; HM-292 covers `a3_hotel_street`'s.
  **Built:** built: the lines are cues (HM-51); the items are shared
  (HM-31).
- Back into the hotel (a thrown zombie, a headcrab through a door, the
  crafting station, a door hack, a save): places, a look, hacks. Shared,
  host decides; the station Question 30; the hack Question 29.
  **Built:** partly built: the enemies as their entries, the hack (HM-33),
  the save (HM-34); the station is each player's own.
- Level change (the end): two unnamed `trigger_changelevel`s into
  `a3_hotel_interior_rooftop` (landmark outside: stand in a box). Shared,
  host decides.
  **Built:** built (HM-34, HM-46, HM-90).

The second half (HM-292): each one-off scripted event in
`a3_hotel_interior_rooftop` and `a3_hotel_street`, one line each. The
wiring, the entities in each event (all 110 and 147 names the inventory's
`SCRIPTED` lines give for these maps) and the evidence for *Alone* are in
[campaign.md](campaign.md), "Chapter 5", "What co-op needs here (HM-292)".
**Built** (HM-294) ends each line. What kills the player here: the zombies,
poison headcrabs (37 makers of one each, and templates), barnacles,
revivers, Combine soldiers, manhacks and headcrabs (their entries), the
Xen bloaters, the placed trip mines (`item_hlvr_weapon_tripmine`), the
street's spark traps while their wires carry power (`trigger_hurt`
filtered to hands, `func_electrified_volume`), the ledge's fall
(`ledge_fall_trigger`) and two unnamed `trigger_hurt`s on from load. The
other fail states are blocks: the shaft ladder, the infestation's entrance
door (locked behind the players at the lights out) and exit door (locked
once a player is past it), the upper Combine fence until the lights go
out, the padlocked gate, the two power doors (hearts), and in the street
the substation's shields, pod and elevator in turn, the barriers until the
fight starts, a Combine fence nothing turns off, a trip-mined door and a
return block. Both maps' ways back start off and nothing turns them on.

**`a3_hotel_interior_rooftop`**

- Start: from the pit, relative to `landmark_pit_hotel_interior`; music
  and the interior pulse at load. The level change Shared, host decides;
  the pulse Each game alone.
  **Built:** built: the level change (HM-34, HM-46, HM-90); the music and
  pulse are cues (HM-51).
- Ground floor Xen growth (touch and look lines, bloaters): hands, looks.
  Lines Per player (Question 43); bloaters their entry.
  **Built:** partly built: the looks are requests (HM-48) and the lines
  cues (HM-51); the bloaters aren't shared (their entry).
- Hall headcrabs from the ceiling, Russell's line when both die: a place,
  kills. Shared, host decides; the line Per player.
  **Built:** partly built: the crabs as their entry; the line is a cue
  (HM-51).
- Shaft ladder (hand holds on at the foot, off at the top): places. Shared,
  host decides; HM-291's ladder question.
  **Built:** not built: the hand holds are `prop_handpose`s (not shared),
  switched by the host's logic only, so a client's ladder stays as the map
  started it (not tried: no chapter route reaches chapters 4 to 6).
- Stair zombie and barnacles: a place. Shared, host decides; Question 41.
  **Built:** partly built: the zombie and barnacles as their entries.
- Window ledge crows (made to like `!player`, fly off on a timer), the
  ledge's fall: places. Shared, host decides (`npc_crow`); Question 2;
  Question 46.
  **Built:** partly built: the crows as their entry; the ledge's fall is
  each game's own (Question 46).
- Zombie party (the toilet zombie, three zombies through a boarded door,
  a blast kills them; the boards break or fall at random; the sliding
  window): a place, a hit, a blast, hands. Shared, host decides (the
  boards' pick the host's); the window Shared, a player causes it
  (`func_physbox`); its accessibility setting Question 48.
  **Built:** partly built: the boards are the host's pick (HM-63), the
  window a shared prop (HM-31), and the blast's kill runs in the host's
  game (`trigger_detect_explosion`); the zombies as their entry.
- Infestation's way in (scurrying crabs, the clown door, nests turned
  on): a place or a look. Shared, host decides; Questions 2 and 4.
  **Built:** partly built: the touches and looks count any player (HM-30,
  HM-48), the makers are the host's (`npc_maker`) and the nests' scripted
  poses go out (HM-55); the crabs as their entry.
- Poison headcrab area (nests, the basement crab kill, flashlight
  flickers, Russell's fence line): places, a look. Shared, host decides;
  the flashlight Per player (`logic_playerproxy`). **Question (new):** the
  basement branch follows the last player to enter or leave, so crabs turn
  neutral and die while the other player is still down there.
  **Built:** partly built: the branch and the crabs are the host's
  (HM-30); the flashlight setting reaches only the host's player
  (`logic_playerproxy`'s entry).
- Toilet crab: a place, a shot. Shared, host decides.
  **Built:** partly built: a client's shot is a request (HM-53); the crab
  as its entry.
- Control room and the SMG (look line, pickup drops the table, clip when
  out of ammo, a locker): hands, a look, ammo. The SMG Shared, a player
  causes it (Question 32); the achievement Per player; Questions 26 and
  51; the locker Question 29.
  **Built:** partly built: the SMG (HM-91) and the locker's hack (HM-33)
  are built, and a client's pickup fires the table's drop as the host's
  would (HM-91's rule); the clip reads only the host's player's ammo
  (`trigger_player_out_of_ammo`); achievements are off in a session.
- Caged zombies and the padlocked gate: a place, a shot. Shared, a player
  causes it; Questions 1 and 2.
  **Built:** partly built: a client's shot on the padlock is a request
  (HM-72); the zombies as their entry.
- Lights out (the circuit breaker: lights, fence, doors, the elevator
  `func_movelinear`, the shaft crabs, the flashlight allowed): a player's
  hands. Shared, a player causes it (`prop_animinteractable`
  `model=frankenswitch`); the rest Shared, host decides; the flashlight Per
  player (Question 31); Question 12 (the entrance door locks out a player
  outside).
  **Built:** partly built: the breaker is shared (HM-33), the fence
  (HM-92), the doors (HM-30) and the elevator's `func_movelinear` (a cue,
  HM-51); lights map logic switches aren't sent (`light_omni`'s entry),
  and the flashlight is allowed only for the host's player
  (`logic_playerproxy`).
- Escape (crabs from walls, doors, ceilings and the shaft on a 25 s loop,
  the board break, the exit door's lock and kill-all): places, looks,
  timers. Shared, host decides; Question 12 (the lock and the kill-all
  with a player still inside).
  **Built:** partly built: the doors, the lock and the kill-all are the
  host's (HM-30), the crabs' spawns too (HM-32); the crabs as their entry.
- Reviver arena (ragdoll zombies sent at `!player`, two intro revivers that
  retreat at a look or a hit, four zombies and two revivers that fight,
  a random clip when out of ammo, a save and a line when both die):
  places, a look or a hit, ammo. Shared, host decides (the clip's pick the
  host's); the searching sound Each game alone (random); Questions 1, 2,
  4, 26 and 51.
  **Built:** partly built: `!player` is the host's player
  (`ai_relationship`), the revivers and zombies as their entries, and the
  clip's pick is the host's (HM-63) but reads only the host's player's
  ammo.
- Power doors (three units, two doors, no battery: the two hearts moved
  between units; a lost heart remade): a player's hands. Shared, a player
  causes it (`trigger_lerp_object`, `prop_reviver_heart`); the doors
  Shared, host decides; HM-291's heart question.
  **Built:** not built: the hearts aren't shared (`prop_reviver_heart`),
  nor is the units' `point_teleport`; only the doors are the host's
  (HM-30).
- Lockers and the pool table (ten pocketed balls make resin): hacks,
  hands. Shared, a player causes it (Questions 19 and 29).
  **Built:** built: the hacks (HM-33), the balls are shared props (HM-31)
  the pockets count in the host's game, the resin (HM-43). Not tried (no
  chapter route reaches chapters 4 to 6).
- Level change (the end): an unnamed `trigger_changelevel` into
  `a3_hotel_street` (landmark inside: a touch). Shared, host decides.
  **Built:** built (HM-34, HM-46, HM-90).

**`a3_hotel_street`**

- Start: from the rooftop, relative to `landmark_hotel_to_street`; the
  substation's cables made at load. The level change Shared, host decides;
  the cables Shared, host decides (`npc_furniture`).
  **Built:** built: the level change (HM-34, HM-46, HM-90); the cables are
  scene puppets from the host's spawns (HM-120, HM-32).
- Substation's top (Russell's lines, the cable pulse, a locker, a health
  station): places, a look, a timer. Lines Per player; sounds and effects
  Each game alone; the station Question 27.
  **Built:** partly built: the lines and sounds are cues (HM-51) and the
  locker's hack is shared (HM-33); effects map logic starts aren't sent,
  and the station's own state isn't shared (`item_healthcharger`'s entry).
- Console and the five cables (a knob picks, a lever opens a shield, a shot
  bolt cuts; hoses burst at random; five cut lower the pod): hands, shots.
  The controls Shared, a player causes it (Question 22); shields, cables
  and pod Shared, host decides; the hoses Each game alone.
  **Built:** partly built: the knob and the slide handle are shared
  (HM-33); not built: the shields (`prop_dynamic` sequences), the bolts
  (`prop_animating_breakable`), their blasts (`env_explosion`) and the
  hoses (`path_particle_rope`, the host's random pick, HM-63).
- Vortigaunt's pod (opened by hand; freed scene, Russell's reaction,
  saving off until the street, nags every 15 to 30 s at random): a
  player's hands. Shared, a player causes it; scenes and the nag's pick
  Shared, host decides; Questions 13 and 47.
  **Built:** partly built: the shell is shared (HM-33), the scenes are
  cues (HM-51) and the nag's pick is the host's (HM-63);
  `teleport_player_freed_vort` is a `point_teleport`, which moves only the
  host's player (its entry).
- Catwalk and the elevator scene (the vortigaunt raises the car, leaves,
  an achievement): a place. Shared, host decides (`logic_choreographed_scene`,
  `ghost_actor`); the achievement Per player; Question 13.
  **Built:** partly built: the scene is a cue (HM-51), but the car's
  `ghost_actor` isn't shared (its entry); achievements are off in a
  session.
- Substation elevator (door shut by hand, button, anchored ride down,
  returns when everyone has left): hands, a press. The car Shared, host
  decides (`func_tracktrain`); door and button Shared, a player causes it;
  being carried Per player; chapter 4's elevator question.
  **Built:** partly built: the button is replayed (`PRESS`, `func_button`)
  and the door is shared (HM-33), but the car's moves aren't sent
  (`ghost_actor`, `func_tracktrain`).
- Street fight (manhacks, a charger, captain and grunt walking in, the
  barriers opening, two grunts when three die, Russell's line when all
  die): a place, deaths. Shared, host decides; Questions 1 and 2.
  **Built:** partly built: the enemies as their entries; the line is a cue
  (HM-51).
- Laundry room wire puzzle and spark traps (sparks at random while a wire
  carries power, the panel blows, the station turns on; objects pushed
  in make `!player` drop them): the multitool. Shared, a player causes it;
  traps Shared, host decides; sparks Each game alone; Question 2; the
  station Question 30.
  **Built:** partly built: the paths are shared (HM-33); not built: the
  traps (`func_electrified_volume`, `trigger_hurt` `damagetype=256`) and
  the sparks (the host's timers, particles not sent).
- Laundry drums: their buttons test a branch nothing sets. None.
  **Built:** built: nothing runs.
- Courtyard patrol (a captain and grunt, a charger kicks a door when both
  die, Russell's lines): places, deaths. Shared, host decides; Questions 1
  and 2.
  **Built:** partly built: the enemies as their entries; the lines are
  cues (HM-51).
- Apartment building (a squad and headcrabs, the stairwell crabs, a
  trip-mined door, a return block): places, a look, mines. Shared, host
  decides; Questions 4 and 12.
  **Built:** partly built: the enemies and the mine as their entries.
- Trip-mine lesson and the bridge squad (two hints, a mine that opens the
  door and brings a squad firing at `npc_bullseye`s for 25 s, a
  relationship to `!player`): places, mines. Shared, host decides; the
  hints Question 44; Question 2.
  **Built:** partly built: the bullseyes are the host's (`npc_bullseye`),
  the hints each game's own, the mine as its entry, and `!player` is the
  host's player (`ai_relationship`).
- Mannequin headcrab: a place or a look, a hit. Shared, host decides;
  Question 4.
  **Built:** partly built: the look is a request (HM-48); the crab as its
  entry.
- Cars (glass, lights, grilles, tyres, horns): shots, hands. Shared, a
  player causes it.
  **Built:** partly built, as chapter 4's cars.
- Second crafting station and its random sparks: the station Question 30;
  sparks Each game alone.
  **Built:** partly built: the station is each player's own
  (`prop_hlvr_crafting_station`); the sparks aren't sent (the host's
  timer, HM-63), so a client sees none.
- Level change (the end): `landmark_tenement_entrance_trigger` into
  `a3_c17_processing_plant` (landmark inside: a touch). Shared, host
  decides.
  **Built:** built (HM-34, HM-46, HM-90).

### Chapter 6 (HM-293)

Each one-off scripted event in `a3_c17_processing_plant`, one line each:
what starts it and its Need. The wiring, the entities in each event (all
115 the inventory's `SCRIPTED` lines name for this map) and the evidence
for *Alone* are in [campaign.md](campaign.md), "Chapter 6", "What co-op
needs here"; each class is covered by its entry above. **Built** (HM-294) ends each line. What kills the player here: the zombies, poison headcrabs,
barnacles, grunts, captains, chargers, suppressors and manhacks (their
entries); the trap room's fake explosive death
(`270_trip_fake_explosive_death`: `!player` `PerformFakeExplosiveDeath`
when one of its five mines or 21 cans and drums goes off while it is on);
trip mines and explosive cans; and the shed's wire trap
(`shack_path_trap_trigger_hurt_1`, hands only, with `trap_spark_effect_1`)
while its path carries power. The other fail states are blocks: the
scissor lift, doors locked until a place, three padlocked doors, five
boards, the trap room's two-hand door, its doors shut behind the players
at the yard, the shed's padlock, a Combine fence nothing turns off, the
scanner scene's clips and the yard's puzzle. The way back
(`landmark_tenement_apt1_entrance_trigger`) starts off and nothing turns
it on.

**`a3_c17_processing_plant`**

- Start: from `a3_hotel_street`, relative to `landmark_hotel_warehouse`;
  the pod music, the lift's reset and the accessibility query at load. The
  level change Shared, host decides; music Each game alone; Question 48.
  **Built:** built: the level change (HM-34, HM-46, HM-90), the music (a
  cue, HM-51); the accessibility query is each game's own
  (`hl_vr_accessibility`, Question 48 open).
- Mantle, jump, stand and crouch hints: only the jump hints are wired
  (places). Question 44.
  **Built:** partly built (`point_instructor_event`'s entry).
- Officer's search (a captain with a glove light, lines and light on fixed
  delays, runs when he sees a player): a place, a look. Shared, host
  decides; Questions 1 and 4.
  **Built:** partly built: the captain as its entry, the sounds are cues
  (HM-51) and the look a request (HM-48); the glove light isn't sent.
- Suppressor's introduction (unkillable, backs down a hall fighting three
  held zombies, retreats; random distant sounds): places, a look, a
  player's shot. Shared, host decides; sounds Each game alone; Questions
  1, 2 and 4.
  **Built:** partly built: the suppressor and zombies as their entries;
  the distant sounds are the host's pick and cues (HM-63, HM-51).
- Scissor lift (a `prop_dynamic` played up and down; the `func_tracktrain`
  and `func_rotating` never move): a player's hands on the hoist box and
  its buttons. The platform Shared, host decides; box and buttons Shared,
  a player causes it (Question 19); being carried Per player; chapter 4's
  elevator question; Questions 2 and 48.
  **Built:** not built: the platform is a `prop_dynamic` whose sequences
  map logic plays (not sent, `prop_dynamic`'s entry), so a client's lift
  isn't known to move (not tried: no chapter route reaches chapters 4 to
  6).
- First crafting station and its random sparks: the station Question 30;
  sparks Each game alone.
  **Built:** partly built: the station is each player's own; the sparks
  aren't sent (the host's timer, HM-63).
- Vista (Russell, the substation's removal sound; the sky explosions never
  run) and the balcony door: places. Sounds Each game alone; line Per
  player; door Shared, host decides.
  **Built:** built: the sounds and the line are cues (HM-51), the door the
  host's (HM-30).
- Control room zombie (a ragdoll that wakes on `!player`, barnacles): a
  place, a hit. Shared, host decides; Questions 2 and 41.
  **Built:** partly built: the zombie and barnacles as their entries; a
  ragdoll's pose isn't sent (`prop_ragdoll`'s entry).
- Factory and alley doors' padlocks: shots. Shared, a player causes it.
  **Built:** built (HM-72: a client's shot on a damage-wired prop is a
  request).
- Suppressor ambush (roll from cover, barnacles; a later place unlocks the
  blocked doors and removes it if alive): places. Shared, host decides;
  Question 3. **Question (new):** one player walking on removes the
  suppressor the other may be fighting.
  **Built:** partly built: the suppressor as its entry; the doors and its
  removal are the host's (HM-30).
- Five boards: a shot or a push; random break or fall. Shared, a player
  causes it (the host's pick).
  **Built:** built (HM-63).
- Construction rooms (ragdoll zombies woken on `!activator` or `!player`,
  a hanging body, the hardware zombie, two poison headcrab entrances):
  places, a look, hands, hits. Shared, host decides; the body Shared, a
  player causes it; Questions 2 and 4.
  **Built:** partly built: the zombies as their entry, woken on the host's
  player (`!player`); the hanging body's pose isn't sent (`prop_ragdoll`).
- Hallway zombies (three posed, random breaths, all three move when a door
  opens): a place, a door. Shared, host decides; breaths Each game alone.
  **Built:** partly built: the zombies as their entry; the breaths are the
  host's pick and cues (HM-63, HM-51).
- Small courtyard crows (fly off when an NPC walks in): places. Shared,
  host decides (`npc_crow`).
  **Built:** partly built (`npc_crow`'s entry).
- Sweep (two searching grunts, a suppressor after the first death that
  retreats at half health, a fourth grunt): places, a soldier finding a
  player, deaths. Shared, host decides; Questions 1, 3 and 4.
  **Built:** partly built: the soldiers as their entries; the enemy finder
  sees only the host's player.
- Dumpster headcrabs and the courtyard exit squad: places. Shared, host
  decides; Questions 1 and 4.
  **Built:** partly built: the debris maker is the host's
  (`env_entity_maker`); the crabs and squad as their entries.
- Trap room (the mine hints, the trap zombie and window bullseye, the
  two-hand door, five mines and 21 cans, the fake death and its on and off
  triggers, the achievement, the padlocked gate): places, a look, two
  hands, mines, shots. The door and mines Shared, a player causes it
  (Question 23); the fake death Question 46; the achievement Per player;
  hints Question 44. **Question (new):** the trap's on and off follows the
  last player to cross its triggers.
  **Built:** partly built: the door is shared (HM-33), the mines and cans
  are shared items and props (HM-31), the music a cue (HM-51), the
  triggers any player's (HM-30); the fake death is aimed at the host's
  player (`!player`), the hints are each game's own, and achievements are
  off in a session.
- Tunnel barnacles: places. Shared, host decides; Question 41.
  **Built:** partly built: they keep their own AI (`npc_barnacle`'s
  entry).
- Yard and the resupply squad (a grunt checks the power unit; a captain
  and a suppressor when he notices; the trap room's doors shut behind):
  places, soldiers noticing, deaths. Shared, host decides; Questions 1, 3
  and 12.
  **Built:** partly built: the soldiers as their entries; the doors are
  the host's (HM-30).
- Power unit (a battery or a heart; sparks, the charger, the shed's port
  and station, three reinforcements 1 s later; a lost battery remade in
  the shed): a player's hands. The battery Shared, a player causes it
  (`item_hlvr_prop_battery`); unit and reinforcements Shared, host
  decides; the charger Question 27; HM-291's heart question.
  **Built:** partly built: the battery is a shared item and the slot runs
  in the host's game (`trigger_lerp_object`: a client's battery not
  tried), the reinforcements are the host's (HM-32); the heart isn't
  shared, the sparks aren't sent, and the charger's own state isn't shared
  (`item_healthcharger`).
- Shed (the padlocked door and its headcrab, the wire paths, the wire trap,
  the second crafting station, random sparks): a shot, the multitool, a
  hack. Paths Shared, a player causes it (`info_hlvr_toner_*`); door and
  trap Shared, host decides; sparks Each game alone; the station Question
  30.
  **Built:** partly built: the padlock (HM-72), the paths and the hack
  (HM-33) are built; the trap (`func_electrified_volume`, `trigger_hurt`
  `damagetype=256`) and the sparks aren't.
- Pallet mover (two powered levers move the pallet and the crane
  platform): a player's hand. Levers Shared, a player causes it (Question
  22); pallet and platform Shared, host decides (`func_movelinear`,
  `phys_slideconstraint`).
  **Built:** built: the levers are shared (HM-33; the template's wiring,
  `MAP_KEYS.wires`, HM-116), the movers' inputs are cues
  (`func_movelinear`, HM-51) and the slide is a tied prop (HM-72, HM-79).
  Not tried (no chapter route reaches chapters 4 to 6).
- Scanner's return (after the shed locker's hack: three scenes on looks,
  the drone shot down, the return squad, which comes at once if a player
  walks ahead): a hack, looks, places. Shared, host decides
  (`generic_actor`, `logic_choreographed_scene`); Questions 2, 4 and 13.
  **Built:** partly built: the hack (HM-33), the looks (HM-48), the scenes
  (cues, HM-51) and the actor (a scene puppet, HM-120) are built; the
  gunfire particle isn't sent, and the squad as its entries.
- Way out (the clam cluster's zombie noise, the fence, a line to an entity
  not in the map): places. The noise host only; the rest None.
  **Built:** built: nothing to send.
- Level change (the end): `landmark_processing_to_distillery_trigger` into
  `a3_distillery` (on from load: a touch). Shared, host decides.
  **Built:** built (HM-34, HM-46, HM-90).

### Design questions for chapters 4 to 6

Every **Question:** in this section, gathered and merged where several
entries or events ask the same thing. New questions are numbered here;
a question chapters 1 to 3 already ask is named by its number in "Design
questions for chapters 1 to 3" below the new ones, not repeated. Each names
the entries and events it touches and the options seen; none is decided
here (the user decides). "Today" is what the mod does now, from the
*Built* lines. None of chapters 1 to 3's questions is answered yet: HM-284,
which asks the user to decide them, was still waiting in Needs testing
with no answer when this list was gathered.

**Enemies**

1. **The charger's shield:** should its flash blind only the player it is
   aimed at, or everyone who looks at the shield? Should a client's shot
   stop on the host's shield as the host's player's shots do (today no
   shield is modelled, so it doesn't)? Which player it charges and flashes
   is chapters 1 to 3's question 1.
   (`npc_combine_s` `model=combine_soldier_heavy`)
2. **A body a client's player shot down:** may the host's reviver take
   it, as in single player (it is the host's zombie either way), or only
   bodies the host's player made?
   (`npc_zombie` `revivable=true`, `npc_headcrab_runner`)
3. **Spawning out of sight:** the poison headcrab nests don't spawn while
   "visible" or within 64 units, and the grenade locker refills while the
   player looks away; both test the host's player only (today). Should
   they also wait while a client's player looks (every avatar's view)?
   And the 16 teleport-refusal triggers that raise a nest to 3: any
   player's refused teleport, or the host's only (today)?
   (`npc_maker`, `env_entity_maker`; `a3_station_street`'s grenade
   locker, `a3_hotel_interior_rooftop`'s infestation)
4. **A suppressor removed while it is fought:** in
   `a3_c17_processing_plant`'s ambush, a later place unlocks the doors and
   removes the suppressor if it is alive, so one player walking on removes
   the one the other is fighting. Keep the map's rule, wait until no
   player is near it, or wait until both players have passed?
   (`npc_combine_s` `model=combine_suppressor`, chapter 6's suppressor
   ambush)

**Moving players, and waiting for them**

5. **Elevators that leave on one press:** the station elevator, the
   lobby's fall, the pit and substation elevators and the scissor lift
   leave when one player presses, carrying whoever is inside; the pit's
   car never comes back down. Leave with whoever is inside, or wait until
   both players are in? Extends chapters 1 to 3's question 10.
   (`func_tracktrain`, `func_button`, `ghost_actor`; the elevator events
   of all three chapters)
6. **The shaft ladder:** the first player at the top turns the ladder's
   hand holds and traversal off, so the second can't climb. Turn it off
   only when both are up, leave it on, or move the second player up?
   (`a3_hotel_lobby_basement`, `a3_hotel_interior_rooftop`)
7. **Map logic that follows the last player through a trigger:** the
   poison headcrab area's basement branch (its crabs turn neutral and die
   while the other player is still down there) and the trap room's fake
   death switched on and off by its triggers. Follow the last player
   (today, as in single player), stay on while any player is inside, or
   work for each player on their own?
   (`a3_hotel_interior_rooftop`'s poison headcrab area,
   `a3_c17_processing_plant`'s trap room)

**One thing, two players**

8. **The reviver's heart in a power unit:** a heart taken out of a socket
   switches off what it powers for both players: the lobby's exit door
   shuts on a player beyond it, the pit elevator stops mid-ride, the
   rooftop's power doors shut. May any player take it out, only the one
   who put it in, or nobody while a player is beyond the door or in the
   car? (`prop_reviver_heart`, `trigger_lerp_object`; the power-unit
   events of chapters 5 and 6)
9. **The console's knob and slide handle:** turning the knob tears the
   slide handle from the other player's hand (`ForcePlayerRelease`). Keep
   that, or have the knob wait while a hand is on the handle? Extends
   chapters 1 to 3's question 22.
   (`prop_animinteractable` `model=combine_switch_pulltwist_alt` and
   `model=lever_main_slide`, `a3_hotel_street`'s console)
10. **The SMG ambush:** the control room's door shuts once the gun and its
    clips have left the crate. Shut it on both players whoever is inside,
    or wait until both are in? (Who gets the SMG is chapters 1 to 3's
    question 32.) (`item_hlvr_weapon_rapidfire`,
    `a3_hotel_interior_rooftop`'s control room)
11. **The piano:** should a player hear the other player's notes, and may
    both play at once? (`hlvr_piano`)
12. **A trip mine's beam:** should the host's mine go off when a client's
    avatar crosses it in the host's game, or when the client's own copy
    sees it crossed (sent as a request)? (`item_hlvr_weapon_tripmine`)
13. **Blasts next to the other player:** a bloater one player bursts, or
    a mine one player places, going off by the other player: should it
    hurt them as much as its own player? One answer can cover chapters 1
    to 3's question 42 on grenades. (`xen_foliage_bloater`,
    `item_hlvr_weapon_tripmine`, "Trip mines as carried")
14. **Xen plants reacting to a player:** should a plant's reaction to one
    player show in the other player's game, or is it only a look? The
    answer decides whether `trigger_xen_foliage_interaction`'s Need is
    Each game alone or Shared, a player causes it (a check below asks
    what a reaction does). (`trigger_xen_foliage_interaction`,
    `xen_foliage_bloater`, `xen_foliage_grenade_spawner`, `xen_foliage`
    `model=xen_v2_clam`)

**Chapters 1 to 3's questions, raised again here**

By their number in "Design questions for chapters 1 to 3", with what they
touch in this batch:

- **1, which player an enemy goes for:** the captain's callouts and
  manhack throw, the charger's charge and flash, the suppressor's sweep,
  the reviver's choice of body and its flight; the patrol room, the
  first reviver, the reviver arena, the street fight, the courtyard
  patrol, the officer's search, the sweep, the dumpster squad and the
  yard.
- **2, map relationships and outputs aimed at `!player`:** the captain's
  bridge relationship, the suppressor's introduction, zombies lying in a
  pose that wake onto `!player`, the ledge crows, the bridge squad, the
  wandering and basement zombies, the reviver arena, the laundry room's
  drop and the construction rooms.
- **3, whom an actor looks at:** cited by the charger's entrance and
  chapter 6's suppressor ambush, sweep and yard.
- **4, whose action moves a tutorial or a scene on:** the keycard
  ambush, the vent grenade lesson (`filter_vr_grenade`), the barnacle
  grenade lines, the bar headcrab, the lift power-down, the chair
  reviver and the reviver's attract look, the Xen grenade door, the
  infestation, the reviver arena, the mannequin crab, the apartment, the
  vortigaunt's pod, the officer's search, the construction rooms, the
  sweep, the dumpster headcrabs and the scanner's return.
- **8, animals scattering for one player:** `npc_crow` at the station,
  the ledge and the small courtyard.
- **10, a player not in the elevator:** question 5 above.
- **12, a trigger that shuts the way back:** the drop to the basement,
  the pit blocker, the lights out's entrance door, the escape's lock and
  kill-all, the apartment's return block and the yard's doors.
- **13, a scene the first player to arrive starts:** the chair reviver,
  the vortigaunt's pod, the catwalk scene and the scanner's return.
- **19, two players grab one physics prop:** the scissor lift's hoist
  box and the pool table.
- **22, two players grab one wheel or lever:** the Combine elevator
  car's door, the console's controls (question 9 above) and the pallet
  levers.
- **23, both players pose a hand on one handle:** the trap room's
  two-hand door.
- **26, ammo:** the SMG clips and the pistol's multi-clip pack.
- **27, one health station, two players:** the lobby's exit, the
  substation's top and the plant's power unit.
- **29, seeing a hack:** the lockers, the grenade lockers and the shield
  station (its hacking targets).
- **30, one crafting station:** the four stations of the batch.
- **31, the one flashlight:** the lights out.
- **32, weapons found in the world:** the SMG.
- **40, a headcrab on a client's player's face:** the reviver's bite.
- **41, a barnacle holding a player:** the stair, control room and tunnel
  barnacles.
- **42, a grenade that lands by the other player:** "Grenades as
  carried"; question 13 above.
- **43, Alyx's own lines:** Russell's and Alyx's lines in every map, the
  piano's lines and the two `logic_gameevent_listener` variants.
- **44, a hint the host's logic starts:** the mantle and jump hints, the
  trap room's mine hints and the trip-mine lesson.
- **46, death:** the trap room's fake explosive death (which player it
  takes: the one who set it off, everyone in the room, or the host's
  only, today), the ledge's fall, and question 7 above.
- **47, saves:** the circuit breaker's save and saving switched off at
  the pod.
- **48, settings that change shared things:** the sliding window's
  accessibility setting, chapter 6's accessibility query at load and the
  scissor lift.
- **51, ammo balancing:** the reviver's out-of-ammo help, the basement
  arena's clips and the control room's clip.

### Checks only a person can make (chapters 4 to 6)

Things only a person in VR can see or feel, in plain words, from HM-286 to
HM-293. Two players: "the host" is the player whose game hosts, "the
client" is the other. Most are done as the client, since the host's game
runs the story. None could be measured without VR: no player without a
headset is attacked, and no chapter route reaches chapters 4 to 6 yet, so
nothing here has been run.

**Enemies**

1. A charger's baton blow (100, `sk_npc_dmg_charger_melee`): what does it
   do to a VR player, and does the hit player see and feel it?
2. A charger's shield flash: does it blind the player it flashes, and only
   that player? Does the other player see the shield go up and flash?
3. A charger's shield against a client's shots: do they stop on the shield
   as the host's player's do?
4. A suppressor's windup and sweep: does the client's player hear the
   windup in time, and see the sweep come across where they were?
5. A captain throwing its manhack at the client's player: does the manhack
   come for that player?
6. The shotgun (8 pellets of 8), the pulse rifle (12) and the suppressor's
   gun (15) on a VR player: what does each player take, at what range?
7. Shooting a reviver alone and on a zombie's body: does every shot count,
   and does it die and drop its heart where both players see it?
8. The reviver's spit (its 4 s shock): what does it do to a VR player's
   hands or weapon, and does the other player see it hit?
9. The reviver's face bite: does it hold on like a headcrab, and can the
   other player shoot it off?
10. The reviver's smoke cloud: does it cloud the view of the near player
    only, and does the other player see the cloud?
11. A revived zombie's zap and lightning along the ground: does a client's
    player take them, and see the reviver's light move on the body?
12. The crows at the station: do they fly off when the client's player
    walks up to them, or only for the host's player?

**Things a player touches and carries**

13. The piano: do the keys sound under a player's fingers, and does the
    other player hear them?
14. A hacked trip mine: can a player put it in the backpack or a wrist
    pocket, and does it arm again when stuck to a wall?
15. The Xen grenade plant: does it grow a new grenade after one is picked?
16. The reviver's heart in a power unit: does the socket hold it when a
    player lets go near it, and can a player pull it out again by hand?
17. The cabinet drawers and doors held with one hand
    (`carry_type_1h_constrained`) and the clown door's knob
    (`carry_type_1h_rigid`): does the other player see them move with the
    hand?

**Map logic, triggers and effects**

18. The grenade lesson at the vent (`a3_station_street`): when the
    client's player throws a grenade into the vent, do Alyx's miss and
    success lines play, and does the grenade slide down the vent in both
    games?
19. The grenade locker: after the grenades are taken, do new ones appear
    while the client's player is looking at the locker?
20. The substation elevator (`a3_hotel_street`): does the car rise with
    the client's player in it, in the client's headset?
21. The lobby barnacle (`a3_hotel_lobby_basement`): does Alyx's line stop
    when a barnacle grabs her (the listener's event name is empty in the
    map)?
22. Xen plants with a reaction volume: how does a bloater, a clam and a
    grenade plant react when a player comes near, and can a reacting plant
    still be picked or shot?
23. The electrified wire traps (`a3_hotel_street`,
    `a3_c17_processing_plant`): does a client's player's hand get shocked
    and show sparks when the trap is live?
24. The reviver near the lights: does each player see the lights flicker
    and arc to it?
25. The zombies at the door (`a3_hotel_interior_rooftop`): does a blast in
    the room kill them in both games, and does a grenade the client's
    player throws count?

**Chapter 4: `a3_station_street`**

26. The station elevator with only the client's player inside: does the
    car carry them smoothly in their headset, and do they feel its shake
    and haptic pulse?
27. The elevator called from the other floor while a player rides it: does
    each player see the car and its doors in the same place?
28. The keycards: when the client's player puts a card in its reader, does
    the door unlock in both games and the reader light turn green for
    both?
29. The vent grenade: when the client's player throws it, do the drums
    explode, the padlock break and the door swing open in both games?
30. The Combine shield station: can the client's player press the button
    after the hack, and does the fence go down in both games?
31. The charger's door kick: does a client's player standing behind the
    door get hurt and pushed, as the host's player would?
32. The cars' horns and the shot-up glass, lights and tyres: does the
    other player hear the horn and see each part break?
33. The hotel window: can the client's player slide it open and climb
    through, and does the other player see it open?

**Chapter 5: the hotel and the street**

34. The lobby elevator's fall: when the client's player presses the
    button, does the car fall in both games, and does each player see the
    body and the door open where it should?
35. The shaft ladder: when the host's player reaches the top first, can
    the client's player still climb it?
36. The breaker room's power unit and the exit door's: when the client's
    player puts the battery or the heart in, does the unit take it and the
    port or door come on in both games? When they take the heart out, does
    the door shut for both?
37. The reviver in the vent: does the client's player hear it crawl and
    see the dents and the falling vent covers in the same places as the
    host's?
38. The reviver and the zombie in the chair: when the client's player
    looks at it or shoots it first, does the revive and the escape through
    the door play in both games?
39. The hanging zombie: when the client's player takes its grenade, does
    it fall in both games?
40. The arena's spare clips: when the client's player runs out of ammo
    there, do clips appear, and where?
41. The pit elevator with only the client's player inside: does the car
    carry them smoothly, and what happens to the host's player left below
    when the grates shut?
42. The circuit breaker: when the client's player pulls it, do the lights
    go out, the fence drop and the elevator open in both games, and does
    each player's flashlight come on?
43. The infestation's doors: when one player is beyond the exit door and
    it shuts, what happens to the other player still in the area (locked
    in, and the kill-all volumes)?
44. The SMG on the control room table: when the client's player takes it,
    does it go to them, and does the table fall in both games?
45. The rooftop's power doors: when the client's player moves a heart from
    one unit to another, does the door shut and open in both games, and
    can a player be shut on the far side?
46. The window ledge crows: do they fly off for the client's player too,
    and does a client's player who falls off the ledge get hurt?
47. The substation console: can the client's player turn the knob and pull
    the lever, and does the shield open in both games? When they shoot a
    bolt, is the cable cut in both?
48. The vortigaunt's pod: when the client's player opens it, does the
    scene play in both games, and does the client's player hear the
    vortigaunt and Russell?
49. The substation elevator after the scene: when one player stays on the
    catwalk, does the car wait, and does it go back up once both have
    stepped off?
50. The laundry room's spark traps: does the client's player's hand get
    hurt in the sparks, and do they stop for both when the last wire is
    done?

**Chapter 6: `a3_c17_processing_plant`**

51. The scissor lift: when the client's player holds the hoist box and
    presses up, does the platform rise in both games, and does a player
    standing on it ride smoothly in their own headset?
52. The hoist box: if the client's player carries it too far, does it drop
    from their hand, or from the host's player's?
53. The trap room's lift door: can the client's player lift it with both
    hands and does it stay up for both? Can two players lift it together?
54. The trap room's mines: when a mine or a can goes off near the client's
    player, what happens to them, and to the host's player elsewhere?
55. The power unit: when the client's player puts the battery in, does the
    unit take it, and do the sparks, the health charger and the shed's
    port come on in both games?
56. The pallet levers: when the client's player pulls one, does the pallet
    or the crane platform move in both games?
57. The scanner's return: when the client's player hacks the shed's locker
    and looks at the drone, do the three scenes play in both games, and
    does the client's player hear Russell?

## Chapters 7 to 11

Chapters 7 (Jeff), 8 (Captivity), 9 (Revelations), 10 (Breaking and
Entering) and 11 (Point Extraction): `a3_distillery` to `a5_ending`, seven
maps (`a3_distillery`; `a4_c17_zoo`; `a4_c17_tanker_yard`;
`a4_c17_water_tower`, `a4_c17_parking_garage`; `a5_vault`, `a5_ending`).
The inventory finds 23 classes first seen here (10 enemies, NPCs and the
AI around them, 5 things a player touches, 1 logic, 4 effects, 2 triggers,
1 of the player's own systems, none editor-only) and 44 variants: old
classes with a model or kind first seen here (`--variants --chapters 7-11
--new`, see "How to check it is complete"). Everything else in these maps
already has its entry under chapters 1 to 3 or 4 to 6.

**In short (HM-316).** 52 entries for the 23 new classes, the 44
variants (the 19 debris groups share one entry, with a line each) and
the player's own systems, and 146 one-off events in the seven maps.

- **Needs.** An entry counts once for each value its *Need* names, so the
  numbers overlap: 44 entries need something shared (28 host decides, 34
  a player causes it), 4 name each game alone, 11 per player for at
  least a part, 3 need a decision (Jeff, his wander areas and the
  background antlion walkers) and 1 needs nothing (`logic_navigation`).
- **Built today.** Entries: 21 built, 23 partly built, 8 not built; the
  debris groups' 19 lines: 2 built, 17 partly built. Events: 34 built, 99
  partly built, 13 not built.
- **What is most often missing:** enemies with no puppet kind (the
  antlions, the floor turrets and the strider each run their own AI in
  every game, and Jeff is drawn as an ordinary zombie), a client's noises
  and coughs never reaching the host's Jeff, classes nothing shares yet
  (the tractor beam console, welded props, the hearing flowers and spore
  fungus, the energy nodes, the weapon strip, the exposure flashes, hand
  poses), movers whose moves aren't sent (the `func_tracktrain`
  elevators, the vault's energy train), and inputs aimed at the player
  that reach only the host's player (the gloves' energy, the strips,
  health set by the map, the ending's teleports).
- **Read, not run.** No chapter route reaches chapters 7 to 11 yet, so
  every *Built* line here comes from the code and the tables generated
  for these maps (`RANDOM_LOGIC` and `MAP_KEYS` in hlamp_world.lua,
  hlamp_storycues.lua) and `tools/campaign.py`'s `UNSHARED` and `UNTRIED`
  lines, not from a run.
- **Gathered at the end:** 28 new design questions, 32 of chapters 1 to
  3's and 9 of chapters 4 to 6's raised again, and 31 checks only a
  person in VR can make.

This section adds to the earlier batches' entries and never rewrites them:
a class used here the way its entry already says needs nothing new; one
used in a new way gets a variant entry here, or a line under its old entry
saying what is new, marked with the ticket. Each kind below has one entry
for each of its new classes and variants (some share one), researched by
the ticket named with it.

**Kinds of the new classes (HM-304).** The variants list names new values
of old classes only; a class first seen here has one entry, and that entry
covers every kind it comes in. The inventory isn't changed to list those
kinds, because the ones that play differently are mostly not a key a list
could name (the antlion spitters differ by spawn flags), and each class
has a single ticket that reads all of its entities anyway. The kinds the
maps hold, read with `tools/entlump.py` and the key names hashed from the
game's `server.dll` (the inventory's `key_value`), for those tickets to
cover each:

- Antlions (`npc_antlion`, 92 in chapters 8 to 10): 10 start burrowed
  (`startburrowed`); most come from templates and `npc_antlion_portal`
  makers placed at `info_npc_spawn_destination` points (44 of them, with
  `reusedelay` and `renamenpc`); `a4_c17_tanker_yard`'s three
  `antlion_tanker_spitter_*` and `spitting_burrowed_antlion` are the
  spitters (the game's code calls them workers: `AE_ANTLION_WORKER_SPIT`),
  each held to an area by `navrestrictionvolume`. The spitters share spawn
  flag bits `0x600` with three ordinary antlions, so which flag makes one
  a spitter is HM-308's to find.
- Floor turrets (`npc_turret_floor`, 6 in `a4_c17_zoo` and
  `a4_c17_water_tower`): two have
  `keepupright` set and four don't, so some can be knocked over and some
  can't.
- The strider (`npc_strider`, `a4_c17_parking_garage`), Jeff
  (`npc_zombie_blind`, `a3_distillery`), `combine_attached_armor_prop`
  and `logic_navigation`: one entity each, so no kinds.

**The vault's debris layers (HM-304).** 17 of the 44 variants are
`a5_vault`'s `prop_physics` and `prop_physics_override` with an
`interactas` that names a group, not a keycard or a socket: `debris1a`,
`corridor2_objects`, `updownapt_evac_objects` and so on, each a set of
planks, bricks, cushions and rubble set up for one stretch of the vault
(the falling corridors, the upside-down apartment). `a4_c17_parking_garage`'s
`ufo_beam_debris` (14 props under the tractor beam) and `a5_ending`'s
`innervault_ashtray` (one prop) are the same kind of group. They are one
thing in play, told apart only by the stretch they belong to and what the
map does to them there, so they share one entry under "Things a player
touches", with one list item per variant so the check counts each. They
don't go to "Nothing to replicate": they are physics props a player can
pick up and throw, and the map spawns some of them partway through (a
`trigger_once` force-spawns `lobby_fallingdebris1a_template`), so whether
both games see the same debris is a real question for HM-305.

### Enemies and NPCs (HM-307, HM-308, HM-309)

HM-307 covers Jeff (`npc_zombie_blind`), the hearing flowers and the blind
zombie's areas in depth; HM-308 the antlions, their spawn points and the
floor turrets; HM-309 the strider, the Combine armour piece and
`logic_navigation`. Each researches the same parts as chapters 1 to 3's
enemies.

- `npc_zombie_blind` (a3_distillery): Jeff. Below (HM-307).
- `xen_hearing_flower` (a3_distillery): below (HM-307).
- `trigger_blind_zombie_sound_area` (a3_distillery): below (HM-307).
- `trigger_blind_zombie_wander_area` (a3_distillery): below (HM-307).
- `npc_antlion` (a4_c17_zoo): below (HM-308), every kind in one entry.
- `info_npc_spawn_destination` (a4_c17_zoo): where a maker puts what it
  makes. Below (HM-308).
- `npc_turret_floor` (a4_c17_zoo): below (HM-308).
- `npc_headcrab_black` `startburrowed=true` (a4_c17_parking_garage): a
  poison headcrab that starts underground. Below (HM-307, as its ticket
  asked); HM-308 adds what the burrowed antlions share with it.
- `npc_strider` (a4_c17_parking_garage): the strider of the garage
  fight. Below (HM-309).
- `combine_attached_armor_prop` (a4_c17_parking_garage): the Combine
  armour piece, here a shield on the truck gun. Below (HM-309).
- `logic_navigation` (a4_c17_parking_garage): below (HM-309); it does
  nothing in this map.
- The vault's and the water tower's Combine soldiers (`npc_combine_s`,
  earlier kinds): what these maps do with them that is new. Below
  (HM-309).

#### Jeff's sources (HM-307)

Jeff is the one enemy in the campaign that hunts by sound alone, and
nearly everything about him is code, not data. The sources, as in "Where
the game keeps enemy numbers" (chapters 1 to 3):

- **Map data:** `a3_distillery`'s lumps, templates included, read with
  `tools/entlump.py` on 2026-12-14. The keys the reader doesn't name were
  named by hashing every word in the game's `server.dll` (and the other
  game DLLs) and matching: that names `target_sound_entity_name`,
  `fire_output_immediately` and `companion_trigger`; Jeff's
  `freezer_target_name` (value `barricade_exit_ss`) was found by hashing
  guesses. Cited as "map data".
- **No skill file sets anything for him:** `skill*.cfg` has no line with
  "blind" in it. His numbers are cvars in `server.dll`, read one by one
  in a quiet no-VR game at difficulty 2 (Normal), probe `s144` in
  `docs/research/enemies-runs/`. Cited as "cvar, s144". They are read by
  their names: no file says what each does.
- **server.dll names:** the class names (`CBlindZombie`,
  `CBlindZombieNoiseGameSystem`, `CBlindZombieSoundAreaTrigger`,
  `CBlindZombieWanderTrigger`, `CXenHearingFlower`,
  `CZombieNoiseGenerator`), his schedules, tasks, conditions, animation
  events, inputs, outputs and fields. They say what he can do, never how
  much.
- **Probes:** `s144` (the cvars; a second blind zombie spawned and hurt),
  `s145` (the map's own Jeff hurt with five damage types; a hearing
  flower's model and health) and `s146` (the garage's burrowed poison
  headcrab), all on 2026-12-14 in a quiet no-VR game, cheats on, through
  the research probe `hlamp_enemies.lua` (enemies.md, "Re-running").
- **Models:** `tools/modelseqs.py` on his model and the flower's: every
  sequence and graph parameter is listed in
  [blind-zombie-sequences.txt](blind-zombie-sequences.txt).
- **What was already known:** [campaign.md](campaign.md), "Chapter 7:
  Jeff" (the map's counts) and its enemy table (Jeff is "puppet by
  prefix only"); chapters 4 to 6's `point_zombie_noise_generator` entry
  (HM-289); this batch's freezer door, ladders, roll-up door and spore
  fungus entries (HM-305) and `logic_distance_autosave` (HM-306).
  [enemies.md](enemies.md) has nothing on Jeff beyond the look note.

**What a quiet game can't show.** In a game without VR, Jeff stands still
at his first spot (s145: the same place 5 s apart, his walk animation
set): the map keeps him deaf and held (`SetDeafState 1`,
`SetSuppressMovement 1` and `GagEnable` from a `logic_auto` at 1 to 1.2 s)
until a player lifts the roll-up door, and a player without VR makes no
noise he hears. So ranges and choices below that no cvar gives say how
they could be measured: the debug cvars the game has for him
(`hl_blind_zombie_noise_debug`, `_sound_debug`, `_wander_debug`,
`_touch_debug`, `_debug_info`, `hl_noise_generator_debug`) draw or print
what he hears and where he goes, so a run that fires a noise generator
(`GenerateNoise`) or `hl_blind_zombie_generate_sound` at set distances
from him after the roll-up door's outputs have freed him would measure
them without a player. What a player's own body makes him hear (steps,
a cough, a dropped bottle) needs a person in VR.

#### `npc_zombie_blind`

- **First in:** `a3_distillery` (chapter 7), and nowhere else. One Jeff,
  `@blind_zombie`, in the template `@point_template_blind_zombie`; at load
  he is already there (s145: at 26, 87, 258). The map removes and remakes
  him to move him between stretches: 16 `env_entity_maker`s make him from
  that template (10 in play: the intro, the roll-up door, the basement,
  the elevator, the headcrab hallway, the hallway trap, the cellar
  entrance, the trailer's headcrab hallway, the compactor, the
  compactor's death; 6 named `debug`), each after a `Kill` of the old
  one (map data: 14 `Kill`, 4 `kill`). The game allows one: a second
  blind zombie prints "Too many blind zombies" every think (s144).
- **Kind:** blind, covered in Xen fungus (his model has spore and light
  attachments, and the spore animations `blind_zombie_additive_spores_*`),
  `models/creatures/zombie_blind/zombie_blind.vmdl`; a second model,
  `blind_zombie_crushed`, is his squashed body (pak01). His key values
  are a zombie's (`sleepstate` 0, `wakeradius` 0, `physdamagescale` 1,
  not revivable) plus `freezer_target_name` `barricade_exit_ss`, the
  scripted sequence he breaks out of the freezer with (map data).
- **State:** place, facing, animation (wander, aware, sniff, noise react,
  the kill, the scripted scenes), wandering or hunting a sound, the sound
  he is after, deaf or not, held in place or not, gagged or not, shut in
  (the freezer, the compactor), which stretch's flags are set (headed to
  the elevator, in it, outside it, headed to the console, near it,
  headed to the freezer door); alive or squashed. His health shows
  45 of 45 and never changes (below).
- **Changed by:** what he hears (any game's noises reach only his own
  game's noise system); his AI; map logic: 149 outputs aim at him (map
  data): `SetDeafState` 37 (28 off, 9 on), `SetSuppressMovement` 18,
  `ClearSounds` 14, `SetInLockIn` 14, `HitMark` 11 (walk to a scripted
  sequence and play it), `Kill` 18, `SetHeadedToFreezerDoor` 6,
  `SetAnimGraphParameter` 7, `GagEnable`/`GagDisable` 6,
  `SetHeadedToConsole` 4, `SetFling` 3, `SetInElevator` 3,
  `SetOutsideElevator` 3, `SetHeadedToElevator` 2, `SetNearConsole` 2,
  `WalkTowardsTarget` 1; and his wander and sound areas (below).
  A player touching him (`COND_BLIND_ZOMBIE_TOUCHED_BY_PLAYER`).
- **Senses:** hearing and touch only; no sight (his graph has no
  `b_can_see_enemy`; none of his conditions is a sight one). He hears
  through the game's zombie noise system (`CBlindZombieNoiseGameSystem`,
  `GenerateBlindZombieSound`):
  - **What makes a noise:** the map's 61 `point_zombie_noise_generator`s
    (map data: `GenerateNoise` with 1, 4 or 9, by its name a loudness, 33
    times; doors, cranks, the ladders, the carts passing `path_track`s,
    bloaters bursting, falling planks, a smashed window, the pigeons,
    Larry's bottle and his ladder); the player's cough (`Cough`,
    `OnPlayerCoughed`, `COND_BLIND_ZOMBIE_PLAYER_COUGHING`; the spores'
    `!player.cough()`, HM-305); breaking glass (`hl_blind_zombie_shard_distance`
    48, `_shard_height` 72, cvar s144: by their names how near and high a
    glass shard must land to count); and what the zombie hearing of the
    older code hears (`COND_HEAR_*`: combat, bullet impacts, physics
    objects, glass, danger; chapters 1 to 3's "What no file gives"). What
    a player's steps, a thrown bottle or a shot make him hear, and how
    loud, isn't in the data; teleporting doesn't draw him
    (`hlvr_teleport_attract_blind_zombie_enable` 0, cvar s144).
  - **How he weighs them** (cvar s144, by their names): noises within
    60 units are rejected, of what isn't said
    (`hl_blind_zombie_noise_reject_distance` 60), a noise's loudness is
    smoothed over 3 s (`_noise_compressor_time` 3, `_offset` 0.2) and
    anything under 0.3 ignored (`_noise_min_filter`), one source counts
    once per 1.5 s (`_noise_event_suppress_time`), the same sound again
    within 4 s isn't new (`_repeat_sound_timeout`), a generator adds up
    its noises over 3 s (`hl_noise_generator_accumulate_time`); each
    generator waits 5 s between noises (`suppresstime` 5 on all 61), 29
    wait 2 s before making one (`delay`), and 2 add up their noises
    (`accumulate`, level 1; the rest level 12, off) (map data).
  - **Touch:** a player who touches him gives himself away
    (`hl_blind_zombie_touch_window` 2, `_touch_cooldown` 5,
    `_high_fidelity_touch` 1, cvar s144, by their names).
  - **Range:** no hearing range is in the data; how far a noise of each
    loudness carries is measurable as above.
- **Targets:** a sound, not a creature. He goes to where he last heard
  something (`SCHED_BLIND_ZOMBIE_INVESTIGATE_SOUND`, `_ATTACK_SOUND`,
  `_ATTACK_SOUND_CLOSE`), and attacks the player only once he is on him
  (`SCHED_BLIND_ZOMBIE_ATTACK_PLAYER`, `b_close_sound`,
  `b_melee_player`). Whether he picks the loudest or the latest of two
  noises isn't in the data; the noise system's smoothing suggests the
  loudest over the last 3 s. He fights headcrabs only in scripts: three
  scripted sequences have him tussle with and eat one
  (`blind_zombie_ss_elevator_05_headcrab_tussle` twice,
  `blind_zombie_ss_rollerdoor_headcrab_breadbowl_zombie`;
  `AE_BLIND_ZOMBIE_FIGHT_HEADCRAB`, the particle
  `blind_zombie_vomit_kill_headcrab`). Whether he goes for citizens,
  Combine or other zombies on his own isn't in the data; chapter 7 has
  none near him but headcrabs, 5 barnacles and 2 bloaters
  (campaign.md).
- **Movement and behaviour** (server.dll; cvar s144):
  - **Wandering:** inside his wander areas (below), waiting 1.5 to 10 s
    between walks (`hl_blind_zombie_wander_min_wait`, `_max_wait`), with
    idles (`blind_zombie_wander_idle_*`: darting head, yawn).
  - **Investigating:** turns to a noise (`blind_zombie_noise_react_*`,
    `_shortreact_*`), becomes aware (`blind_zombie_wander_to_aware_*`),
    walks to it and sniffs for 3 s (`hl_blind_zombie_sniff_time`,
    `ACT_ZOMBIE_BLIND_SNIFF_STARTLE`), then calms back to wandering
    (`blind_zombie_aware_to_wander_*`). Interest in a noise lasts 5 s
    (`hl_zombie_noise_interest_time`).
  - **Obstacles:** he smashes breakables within 36 units in his way
    (`hl_blind_zombie_breakable_distance` 36,
    `TASK_BLIND_ZOMBIE_MOVE_FAIL_BREAKABLE_CRUSH`, `b_attack_breakable`)
    and stops at others (`ACT_ZOMBIE_BLIND_OBSTACLE_STOP`).
  - **Scripted moves** (map data): the **roll-up door** at the start
    holds him deaf and still until a player lifts it, then
    `relay_bz_showtime` ungags him and sends him to
    `noise_gen_bz_showtime` (`WanderTo`); the **elevator**: he munches
    the panel, waits, beats on the car (`OnElevatorBeat` picks a random
    bash and sparks), rides it (`blind_zombie_ss_elevator_04_ride_begin`)
    and is remade above it 13.3 s into the ride
    (`@blind_zombie_spawn_elevator`); the **freezer**: the map flags him
    headed to the freezer door, and once a player shuts him in
    (`SetInLockIn`, HM-305's freezer door) he slams inside it
    (`freezer_blind_zombie_slam_*`) until he flings the door open
    (`SetFling`, `OnFling` → `barricade_fling`, a noise 1.25 s later) and
    breaks out (`blind_zombie_ss_freezer_door_break_out`;
    `hl_blind_zombie_freezer_time` 5, cvar s144, by its name how long he
    stays shut in); the **console**: he bashes the plug console
    (`HitMark` `combine_console_bz_bash_ss`); the **control room and
    the barricade**: he breaks out through the wall
    (`blind_zombie_ss_control_room_breakout`, `barricade_exit_ss`);
    **Larry's bottles**: Larry's scene throws a bottle that makes a
    noise (`noise_gen_larry_bottle`), and a gunshot (a game event
    listener) breaks it; **the compactor** at the end: shut in with its
    door (`bz_compactor_lockin_listener` → `WalkTowardsTarget`), the
    elevator button down squashes him (below), or he is let out
    (`relay_bz_freed`). Deaf spells: 9 `SetDeafState 1` during his
    scripted sequences and scenes, then `ClearSounds` so old noises
    don't pull him after.
  - **How the map holds and frees him:** deaf, held still
    (`SetSuppressMovement`), gagged (`GagEnable`: by its name no kill
    while gagged), shut in (`SetInLockIn` with a sequence to leave by),
    and moved by being remade elsewhere when a `logic_branch` finds he
    didn't reach a spot (`branch_bz_in_hc_hallway`,
    `logic_branch_bz_made_it_to_cellar`).
- **Attacks:** **the kill:** when he reaches the player he grabs and
  kills them (`AE_BLIND_ZOMBIE_KILL_PLAYER`, `b_kill_player`,
  `Finished_Blind_Zombie_Kill_Player`, the particle
  `blind_zombie_vomit_kill_player`; sequences
  `blind_zombie_kill_player_0`, `_45_l`, `_45_r`, `_90_l`, `_90_r`,
  `_180_l`, `_180_r` by the side he is on, and `zombie_blind_kill_player`).
  No damage number exists in any file or cvar: the kill is a scripted
  death, not a hit. `hl_blind_zombie_attack_chance` 1.0 (every chance
  taken), `hl_blind_zombie_cooldown` 4 s (cvar s144, by their names).
  `hl_blind_zombie_cough_kill` 1 (cvar s144): by its name a cough close
  to him kills. No other attack; his "melee" (`b_melee`,
  `temp_object_melee`) is breaking things.
- **Health and damage taken:** 45 (s144, s145: `GetHealth` on the map's
  Jeff and a spawned one; the same as `sk_zombie_health`, whether it
  reads that value isn't known). **Nothing hurts him:** bullet (type 2:
  100, then 5000), crush (1), club (128), blast (64) and burn (8), 100
  each, left him at 45, `TakeDamage` returning 0 (s144, s145). His
  wounds close by themselves (`hl_blind_zombie_wound_heal_blood` 0.2,
  `_height` 0.4, cvar s144: by their names, a look). How a player's
  shots look on him is a person-only check.
- **How the map scripts him:** as above: 16 makers, 11 hit marks (the
  console 4 times, the elevator, its door twice, the post-elevator mark
  twice, one a test, the headcrab hallway, one with no sequence), 14 scripted
  sequences on him (`m_iszentity` `@blind_zombie`), 43 wander and 26
  sound areas, and 3 distance autosaves that wait until he is far
  (HM-306). His outputs: `OnHeardNoise` (to every hearing flower group,
  below), `OnFling`, `OnHitMark`, `OnElevatorBeat`, `OnUser1` (his breath
  on a window), `OnPatrolBlindBroken` (in server.dll, unused here).
- **How he dies:** only in the compactor. When he is shut in it
  (`bz_compactor_lockin_listener`) and a player presses its elevator
  button down, `relay_bz_gets_squished` removes him, makes him again at
  `@blind_zombie_spawn_trash_compactor_death` (gagged, held), spawns his
  squashed body 18 s later (`point_template_bz_squished_body`) and picks
  Larry's goodbye for a dead Jeff; if he is let out
  (`relay_bz_freed`), Larry's "Jeff lived" goodbye plays instead
  (`ss_larry_goodbye_jeff_alive`) (map data). The game's console line
  "Blind Zombie killed by %s" and the achievement
  `CAchievementHLVRCloseToBlindZombie` (`close_to_blindzombie`) are in
  server.dll.
- **Alone:** no. One Jeff, run by one game's AI; he hears only noises
  made in his own game, so in the host's game a client's player is
  silent to him, and touching or coughing near the host's Jeff does
  nothing from a client's game. The map's holds, flags and remakes are
  host-only logic (rule 4), and a client's game would remake its own
  copy from the same makers (map data). The addon shared him as an
  ordinary zombie by class prefix until HM-369 gave him a kind of his own
  (RQ-36; "Built" below).
- **Need:** Shared, host decides: one Jeff, his place, animation, state
  and the map's holds. A noise a client's player makes (a cough, a
  thrown or dropped object, a shot, a door, a touch) is Shared, a player
  causes it: it must reach the host's noise system as if made there.
  His kill of a player is Per player, decided by the host. How two
  players' noises combine Needs a decision (below).
- **Built:** partly built: `npc_` is in `SHARED` (hlamp_world.lua), so a
  client's game keeps a sleeping copy and only the host's Jeff thinks
  (HM-32), and his makers and template are the host's (`env_entity_maker`
  and `point_template` in `CLIENT_REMOVE`), so his remakes reach a client
  as spawns. HM-369: he has a kind of his own (`npc_zombie_blind` in
  `KINDS`, hlamp_npcs.lua, before the zombie's): passive, so the addon
  never sends him after an avatar or plays a zombie's swipe on him;
  `unhurt`, so a client's shot is never dealt to him; and a client's
  puppet plays his model's own names (wander idle and walk, aware idle
  and walk, `blind_zombie_kill_player_0` while `b_kill_player` is set,
  `temp_object_melee` while `b_melee` is), with no flinch. Not built: a
  client's noises, coughs and
  touches never reach the host's noise system (nothing sends them), and
  his kill of a client's player.
- **Question (new):** two players making two noises at once: Jeff goes
  where the game's noise system sends him (by the cvars, the loudest
  over the last 3 s). Should a client's noises count exactly as the
  host's, so he may turn from one player to the other, or should he keep
  to the first player he is after until he loses them?
- **Question (new):** one player covers their mouth in the spores while
  the other coughs: the cough is Per player (HM-305's fungus entry), and
  Jeff hears whoever coughs. Should a cough near him kill only the
  player who coughed (`hl_blind_zombie_cough_kill`), and should the
  coughing player's position be the noise he goes to, not the host's
  player's?
- **Question (new):** which game hears a sound: the host's Jeff can only
  hear noises in the host's game. Should a client's game send every
  noise its own player makes (steps, objects, shots, coughs) to the host,
  or only the ones the map or the game marks as noise (generators,
  coughs, breaking glass), the rest staying silent?
- **Question:** his kill: chapters 1 to 3's Question 46 (a death the map
  scripts) covers what happens to a player he kills while the other
  lives; Question 1 (which player an enemy goes for) covers whom he
  attacks when both are close. The freezer with a player inside is
  HM-305's freezer door question, his saves HM-306's
  `logic_distance_autosave` question, and the elevator ride he is remade
  above is Question 9 (a teleport aimed at "the player").
- **Sequence names** for a puppet: [blind-zombie-sequences.txt](blind-zombie-sequences.txt)
  (129; none of the zombie puppet's 7, so the zombie kind can't draw him).

#### `xen_hearing_flower`

- **First in:** `a3_distillery`, 185, all from templates, in 9 groups by
  name: `_basement` 54, `_cellar` 42, `_start` 33, `_intro` 23,
  `_headcrab_hallway` 11, `_trench_bottom` 9, `_cougher_intro` 7,
  `_cellar_start` 3, `_tank_room` 3 (map data). Each group is its own
  `point_template` (`@point_template_cellar_ears` and so on). Model
  `models/props/xen/xen_coralear03.vmdl`, a Xen "coral ear" (s145).
- **State:** closed, open or reacting (`idle_closed`, `idle_open`,
  `transition_closed_to_open`, `_open_to_closed`, `action_noise`, its
  five sequences); health 5 (s144, s145).
- **Changed by:** Jeff hearing a noise: his `OnHeardNoise` sends
  `HeardNoise` to all 9 groups (map data); and once, a timer during the
  plug console (`timer_console_plug_timer` → the `_cougher_intro`
  group). They react to noises from 50 to 500 units away after 0 to 1 s
  (`xen_hearing_flower_min_range` 50, `_max_range` 500, `_min_delay` 0,
  `_max_delay` 1, cvar s144, by their names): they show the player what
  Jeff heard and where. They have no outputs (map data) and don't steer
  him.
- **Can a player hurt it:** 10 bullet damage left one at 5 (s145,
  `TakeDamage` returned 0). Whether a player can knock or grab one is a
  person-only check.
- **Alone:** no: they react to the host's Jeff's hearing, which only the
  host's game has.
- **Need:** Shared, host decides: the host's game sends each reaction
  (or `HeardNoise` and the noise's place) so every player sees the same
  flowers open; cheap, since they don't move.
- **Built:** not built: `xen_` is not in `SHARED` (hlamp_world.lua) and
  nothing sends `HeardNoise`, so each game's flowers follow its own Jeff,
  and a client's Jeff is a sleeping copy that hears nothing (HM-32). The
  templates that make them are the host's (`point_template` in
  `CLIENT_REMOVE`), and a class nothing shares isn't sent as a spawn
  (`hlamp_wspawn` sends listed classes only), so whether a client's game
  has the flowers at all depends on whether its templates spawned them
  before it joined the shared world: not tried.
- **Question:** none new: they follow whatever Jeff hears (the questions
  above).

#### `trigger_blind_zombie_wander_area`

- **First in:** `a3_distillery`, 43 (map data): 8 main areas (the intro
  trench twice, the intro alcove, the freezer room twice, the main
  cellar, the plug room, the hallway before the headcrab) and 35
  "companions" that join one (`companion_trigger` names the main area:
  `wander_area_cellar_main` 8, `@freezer_room_wander` and `_b` 7 each,
  the trench 8, the pre-hallway 3, the others 1). 18 start on and 25 off;
  the map turns them on 14 times and off 14 (with the sound areas, from
  relays, triggers, the freezer door, the roll-up door, the plug, scenes
  and a counter). Spawn
  flag 1: a player sets it off.
- **What it does:** where Jeff wanders. By the class's fields
  (`m_hWanderTriggers`, `m_hCompanionWanderTrigger`, `m_vWanderLocation`,
  `WanderTo`) the area a player stands in, with its companions, is where
  he picks his next spot; exactly how is measurable with
  `hl_blind_zombie_wander_debug` (above).
- **State:** on or off; which player is in it.
- **Changed by:** map logic (on, off); a player walking in.
- **Alone:** no: it steers the host's Jeff from the host's player's
  place; a client's player standing in one counts for nothing.
- **Need:** Shared, host decides (on or off). **Which player:** Needs a
  decision.
- **Built:** partly built: it is listed (`trigger_` in `SHARED`,
  hlamp_world.lua) and only the host's Jeff reads it, so the host's map
  logic decides; a trigger's on or off isn't sent (only fences and wire
  paths carry `WF_ON`, hlamp_mechanisms.lua), and only the host's player
  counts in it (a client's touch requests are for `trigger_once`,
  `trigger_multiple` and `trigger_look`, `TOUCH` in hlamp_world.lua).
- **Question (new):** the two players stand in two different wander
  areas: which area does Jeff wander in, the host's player's, the
  nearest player's, or the area of the player he last heard?

#### `trigger_blind_zombie_sound_area`

- **First in:** `a3_distillery`, 26 (map data), 19 on at the start, 7
  off, turned on 10 times and off 11; each names a noise generator (`target_sound_entity_name`: six
  "post-elevator safe spots", the freezer door frame, the freezer cage,
  the elevator alcove, the basement, the cellar entrance, the tank room
  hallway and others) and `fire_output_immediately` false on all; one is
  `sound_area_prevent_bz_basement_backtrack`. No outputs. Spawn flag 1:
  a player sets it off.
- **What it does** (read from the names; the class isn't documented): a
  noise made by a player inside it is heard as coming from the named
  generator instead, so the map can keep Jeff off a safe spot or stop
  him going back. Measurable with `hl_blind_zombie_sound_debug`
  (above).
- **State:** on or off; who is in it.
- **Changed by:** map logic; a player walking in.
- **Alone:** no: it moves only noises made in the host's game.
- **Need:** Shared, host decides (on or off); it must count a client's
  player in it once a client's noises reach the host (Question above).
- **Built:** partly built: as the wander area: listed and read only by the
  host's Jeff, on or off not sent, and no client's noise reaches the host
  for it to move (Jeff's entry).
- **Question (new):** a player hiding in a safe spot while the other
  stays out: should the safe spot hide only the player in it, as it
  would alone? (It does if the host's noise system knows where each
  noise came from; the questions under Jeff decide that.)

#### `npc_headcrab_black` `startburrowed=true`

- **First in:** `a4_c17_parking_garage` (chapter 10), once:
  `headcrab_black_underground_01` in `template_spawn_black_headcrabs_01`.
  A `trigger_once` by the garage's entrance spawns it (and wakes a
  Combine soldier from its ragdoll with `StopTemporaryRagdollAndSetEnemy
  !activator`), and the template's `OnEntitySpawned` sends it `Unburrow`.
  The same template output sends `Unburrow` to `_02` 2 s later, and
  another trigger sends `BurrowImmediate` to `_03`: neither exists in
  the map (map data).
- **Kind:** the poison headcrab, as `npc_headcrab_black`'s entry
  (chapters 1 to 3), starting under the ground (`startburrowed` true).
  The game's burrowing (server.dll: `SCHED_HEADCRAB_BURROW_IN`,
  `_OUT`, `_WAIT`, `Unburrow`, `OnUnBurrowed`) is the classic
  headcrab's: the classic's graph has `b_burrow_in`, `b_burrow_out`,
  `b_burrowed`, but the poison headcrab's model and graph have no burrow
  animation or parameter (`tools/modelseqs.py`). Spawned burrowed where
  the template puts it, it had 50 health and full alpha, played
  `idle_ref`, and `Unburrow` moved it by 0.1 units (s146): what a player
  sees as it comes up is a person-only check.
- **State, changed by, senses, targets, attacks, health:** as
  `npc_headcrab_black`; plus burrowed or not.
- **Alone:** no (as the poison headcrab); the spawn and `Unburrow` are
  host-only logic.
- **Need:** as the poison headcrab: Shared, host decides, with burrowed
  or not as part of its state.
- **Built:** partly built: as `npc_headcrab_black`'s entry (HM-94,
  `KINDS`); the spawn is the host's template's, sent to a client as a
  spawn (`point_template` in `CLIENT_REMOVE`, HM-32). Burrowed or not
  isn't a state the addon sends; the poison headcrab has no burrow
  animation for a puppet to play anyway (above). Not tried (no chapter
  route reaches chapters 7 to 11).
- **Question:** the trigger is the first player to walk in: chapters 1
  to 3's Question 13 (a scene the first player to arrive starts) covers
  it; whom it then attacks is Question 1.
- **What the burrowed antlions share with it (HM-308):** the same keys and
  inputs (`startburrowed`, `Unburrow`, `BurrowAway`, the output
  `OnUnBurrowed`), so both are one more state, burrowed or not, that the
  host decides. Unlike the poison headcrab, the antlion's graph has the
  parameters (`b_burrowed`, `b_burrow_startburrowed`) and its model the
  animations (`digin01`, `digout01`, the `*_unburrow_entry` sequences), so
  a puppet can show the antlion coming up (below).

#### Antlion sources (HM-308)

Antlions and floor turrets fill chapters 8 to 10 (`a4_c17_zoo`,
`a4_c17_tanker_yard`, `a4_c17_water_tower`; none in `a4_c17_parking_garage`
or later). The sources, as in "Where the game keeps enemy numbers"
(chapters 1 to 3):

- **Map data:** the three maps' lumps, templates included, read with the
  inventory's reader on 2026-12-14; the keys it doesn't name were named by
  hashing every word in the game's DLLs (as HM-307 did). Every key on an
  antlion, turret, maker and spawn destination is named that way except
  one value-0 key on every antlion (`#3d4e1f40`, never anything but 0).
  Spawn flags are read with Half-Life 2's flag names (the doc's rule), and
  one of them is proved by a probe (the worker flag, s147). Cited as "map
  data".
- **Skill files:** `skill.cfg` (Half-Life 2's antlion), `skill_episodic.cfg`
  (Episode 2's worker and air attack) and `skill_hlvr.cfg` with the
  difficulty files. Cited by file. Nothing in any skill file names the
  floor turret.
- **Cvars:** the antlion's, the worker's and the turret's, read one by one
  in a quiet no-VR game at difficulty 2 (Normal), probe `s147` in
  `docs/research/enemies-runs/`. Cited as "cvar, s147". Most are read by
  their names: the cvars with a help text in `server.dll` are quoted.
- **server.dll names:** the classes (`CNPC_Antlion`,
  `CAntlionTemplateMaker`, `CAntlionMakerManager`, `CNPCSpawnDestination`,
  `CNPC_FloorTurret`, `CTurretTipController`), schedules, tasks,
  conditions, animation events, sounds and particles. They say what a kind
  can do, never how much.
- **Probes:** `s147` (the cvars; the tanker yard's antlions at load; an
  ordinary antlion and a worker spawned, hurt with four damage types and
  killed), `s148` (the zoo's turrets: health, damage, `SelfDestruct`, the
  map's own turret-against-antlion setup), `s149` (a turret against a
  spawned antlion) and `s150` (what a worker's death does around it), all
  on 2026-12-14 in a quiet no-VR game, cheats on, through the research
  probe `hlamp_enemies.lua` (enemies.md, "Re-running").
- **Models:** `tools/modelseqs.py` on the antlion's, the worker's and the
  turret's models and the antlion's animgraph: all in
  [antlion-turret-sequences.txt](antlion-turret-sequences.txt).
- **What was already known:** [campaign.md](campaign.md), chapters 8 to
  10 (the maps' counts) and its enemy table (antlions and turrets are not
  shared: "no"); [enemies.md](enemies.md), "Shots a client fires": a
  floor turret dealt no damage to a target in s30 and s31; HM-304's kinds
  (above); [Shared world](../systems/shared-world.md), "Limits": only
  listed classes are shared, and neither class is listed.

**What a quiet game can't show.** A player without VR is ignored by
enemies (enemies.md, s6), so no antlion here attacked anyone, and nothing
measured how far an antlion sees or hears, how often it leaps or spits, or
how hard a turret's bullet hits a player. Each such number below says how
it could be measured: the stand-in method of chapters 1 to 3's "What no
file gives" (an NPC the antlion already hates, such as a Combine soldier,
at set distances; P-8's stand-in probes s97 to s101 do the same for
zombies) and the antlion's debug cvars (`g_debug_antlion`,
`g_debug_antlion_worker`, `g_debug_antlionmaker`, `g_debug_turret`).
What a player's own shots do to the shell, legs and belly needs a person
in VR.

#### `npc_antlion`

- **First in:** `a4_c17_zoo` (chapter 8); then `a4_c17_tanker_yard`
  (chapter 9) and `a4_c17_water_tower` (chapter 10). 92 in the maps'
  lumps (map data), nearly all in templates: at load only 2 exist in the
  zoo (s148) and 4 in the tanker yard (s147). By what the maps do with
  them:

  | Kind | Zoo | Tanker yard | Water tower | How it comes |
  | --- | --- | --- | --- | --- |
  | Emerging ("portal") | 7 | 23 | 2 | a maker at its own place, then a scripted sequence out of a mound, wall or ceiling |
  | Background walkers ("crafted walk") | 8 | 26 | 0 | an endless maker; digs out, walks a path, digs in and is removed |
  | Spitters (workers held to an area) | 0 | 4 | 0 | start burrowed; three placed, one from a maker |
  | Burrowed fighters | 3 | 1 | 0 | start burrowed; a maker or a relay sends `Unburrow` |
  | Skylight and mound runners | 7 | 4 | 0 | scripted runs; any damage ragdolls them |
  | Turret targets ("antlion actor") | 1 | 0 | 2 | a maker beside a floor turret (below) |
  | One-off scripted | 2 | 1 | 1 | the ground burst, the "stunt man" thrown through glass, the rooftop worker, the water tower's grenade kill |

- **Kind:** two models. The **ordinary antlion**
  (`models/creatures/antlion/antlion.vmdl`, 95 health) and the **worker**
  (`antlion_worker.vmdl`, 400 health), the one that spits. The worker is
  Half-Life 2's spawn flag `0x40000` (`SF_ANTLION_WORKER`): an
  `npc_antlion` spawned with that flag alone came out with the worker's
  model and 400 health (s147), and the tanker yard's three
  `antlion_tanker_spitter_*` have the same model and health at load
  (s147). This answers HM-304's question (the `0x600` it saw was the raw
  bytes of the flags): 10 antlions have the flag, the 4 spitters,
  `@rooftop_antlion`, the waste dump's three (`19_5801`, `19_5821`,
  `19_5822`) and the water tower's two pit antlions (map data). The other
  flags, by Half-Life 2's names: `0x4` fall to ground (all), `0x80` wait
  for a script (the emerging, walking and scripted kinds), `0x200` fade the corpse,
  `0x800` a template, `0x10` efficient (the walkers and runners),
  `0x20000` ground checks (the spitters, the zoo's wave attacker and the
  waste dump's). Key values (map data): `startburrowed` on 10, a
  `navrestrictionvolume` (a `func_hlvr_nav_markup`) on the three tanker
  spitters, `squadname` (`antlions`, `panopticon`, one squad per spitter),
  `defaultanim` (the emerge animation), `hull_name` `MEDIUM_HULL` on two;
  the same everywhere: `radius` 256, `eludedist` 1024, `ignorebugbait`
  false, `unburroweffects` false, `wakeradius` 0, `sleepstate` 0.
- **State:** place, facing, animation (graph parameters: walking,
  pouncing, the jump, scuttling with its direction, the hiss, spitting and
  the spit mode, wings out, flipped, zapped, stunned, the flinches, the
  ragdoll recovery, an animated or explosive death; 35 in all, in the
  sequence file), burrowed or not, which legs are left
  (`antlion_mesh_leg_fl`, `_fr`, `_rl`, `_rr`, `ANTLION_BLOWN_OFF_*`), the
  belly's armour (`antlion_mesh_abdomen_armored_state`), the wings
  (`antlion_mesh_wings`), health, its squad and enemy; a worker or not;
  shown or not (the makers set `Alpha` 0, then 255 after 0.25 to 0.3 s,
  so the pop-in isn't seen; map data).
- **Changed by:** its AI and squad; damage (a leg shot off, a flip, a
  flinch); map logic. The inputs the maps aim at antlions (map data):
  `BecomeRagdoll` 43 (most from the antlion's own `OnDeath` or
  `OnDamaged`, below), `Kill` 27, `SetAnimGraphParameter` 10
  (the tanker yard's termite mound antlions: looking and slope off when
  made, `b_burrowed` true when hurt; 3 spawn destinations also set
  `b_bypass_leaps_and_jumps` true on what they make), `BurrowAway` 6,
  `Unburrow` 3 (plus 9 from spawn destinations), `Burrow` 2,
  `DisableFacing` and `DisableLookAt` 2 each, `KillHierarchy` 2,
  `SetHealth` and `FullyVulnerable` once (the water tower's
  `antlion_topside_01`, killed by a grenade 3 s after it is made); and
  the scripted sequences that play the emerging (73 makers and their
  sequences, below). `aiscripted_schedule`s set a spitter's enemy
  (below).
- **Senses** (server.dll; cvar s147):
  - **Sight:** it fights what it sees (`OnFoundPlayer`, `OnLostPlayer` on
    the spitters); no sight range or field of view is in the data. The
    maps' enemy finders that give antlion squads their enemies look 2048
    units all round (`maxsearchdist` 2048, `fieldofview` -1:
    `enemyfinder_antlion_tanker_spitter_01` to `_03`,
    `finder_roof_antlion_squad`, `enemyfinder_antlion_tanker_squad`,
    `npc_finder_exhibit_b` in the zoo; map data).
  - **Hearing:** Half-Life 2's thumper and bug bait (`COND_HEAR_THUMPER`,
    `COND_HEAR_BUGBAIT`, `bugbait_hear_radius` 2500, `bugbait_radius` 512,
    `bugbait_distract_time` 5, cvar s147); no thumper or bug bait exists
    in Half-Life: Alyx's maps, so these never fire. The hearing every NPC
    has is chapters 1 to 3's `COND_HEAR_*`.
  - **Range:** measurable with a stand-in (above); the hiss before an
    attack waits at least 4 s between hisses
    (`hlvr_antlion_hiss_warning_min_time` 4).
- **Targets and hostility:** the player, Combine soldiers and the
  bullseyes the maps give it; the maps turn many of these on and off as a
  fight goes. Their `ai_relationship`s (map data; "applied" means a relay
  turns it on):
  - **Combine soldiers:** in the zoo soldiers hate antlions once applied
    (rank 10), and the end of a puzzle makes some soldiers like them; in
    the tanker yard antlions like soldiers from the start in the alley
    (`relationship_combine_antlion_alley`) and the two are made neutral
    when applied; in the water tower soldiers and antlions hate each other
    from the start (`relationship_combine_hate_antlions`,
    `relationship_topside_antlion_combine` rank 1000; a neutral one is on
    too).
  - **Zombies, barnacles, manhacks:** made neutral to antlions when
    applied (zombies and barnacles in the zoo, zombies in the water tower,
    manhacks in the tanker yard); the tanker yard's walkway antlions like
    one zombie (`zombie_waste_dumping_pit`).
  - **The player and bullseyes:** the tanker spitters hate their own
    sliding bullseye (rank 0) and the player (rank 1 for `_01`, 0 for the
    others), both applied; the waste dump's three workers hate the player
    once applied (`19_58xx_intro_relationship`); the rooftop worker is
    given two bullseyes to hate (ranks 2 and 3) and made to like the
    player; the zoo's fodder antlions hate `antlion_bullseye` (rank 100);
    the water tower's antlions hate `bullseye_chasm_spit_boards` (rank 1),
    something to spit at; the turret targets (below) like the player.
  - **By default:** with no map relationship, the floor turret shot a
    spawned antlion (s149), so Combine and antlions are enemies; that
    antlions hate the player by default is Half-Life 2's and isn't tested
    here (a player without VR is ignored).
- **Movement and behaviour** (server.dll; cvar s147, by their names):
  - **Burrowing:** an antlion that starts burrowed waits under the ground
    (`SCHED_ANTLION_WAIT_UNBORROW`, `_WAIT_FOR_UNBORROW_TRIGGER`,
    `_WAIT_FOR_CLEAR_UNBORROW`) until `Unburrow`, then digs out
    (`AE_ANTLION_BURROW_OUT`, `NPC_Antlion.BurrowOut`, the sequence
    `digout01`); `BurrowAway` digs it in and removes it (`TASK_ANTLION_VANISH`,
    `digin01`). The game warns when one is placed "where it can't
    unburrow" (server.dll). Burrowing to chase (`SCHED_ANTLION_CHASE_ENEMY_BURROW`,
    `SF_ANTLION_BURROW_ON_ELUDED`) is Half-Life 2's: no antlion here has
    that flag (map data).
  - **Leaping:** jumps 210 forward and 180 high
    (`hlvr_antlion_jump_forward`, `_jump_height`); after a jump the next
    comes in 2 to 4 s with chance 0.4, scaled 0.25 when close and 2.5 after
    a jump (`hlvr_antlion_next_jump_min` 2, `_max` 4, `_chance` 0.4,
    `_close_scalar`, `_jumped_scalar`); pounces (`SCHED_ANTLION_POUNCE`,
    `_POUNCE_MOVING`); `b_bypass_leaps_and_jumps` turns jumping off (set
    by three spawn destinations, map data).
  - **Scuttling and strafing:** it dodges backwards (`hlvr_antlion_scuttle_back_chance`
    1, `_forward_chance` 0, `_side_chance` 0), more often close (chance
    0.4 within 128 units and within 1024, 0.2 within 2048), testing each
    1 to 3.5 s; it strafes within 2048 and flanks
    (`hlvr_antlion_strafe_distance` 2048, `hlvr_antlion_flanking_enabled`
    1, `SCHED_ANTLION_RADIAL_FLANK`). **Turtling:** within 45 units of its
    enemy it may curl up, chance 0.5, at most every 10 s
    (`hlvr_antlion_turtle_*`, `SQUAD_SLOT_ANTLION_TURTLE`).
  - **Flipping on its back:** `SCHED_ANTLION_FLIP`, `COND_ANTLION_FLIPPED`,
    `b_flip`, the `modal_flinched_flip` sequences, and a flip from an
    electric zap (`SCHED_ANTLION_ZAP_FLIP`, `b_zapped`,
    `NPC_Antlion.ZappedFlip`); what flips one (a blast, a shotgun shot, a
    thrown object) isn't in the data and is a person check; how it gets
    back up is too (its graph has `b_ragdoll_recovery`).
  - **Losing legs:** a front leg has 16 health and a rear leg 24 (Normal;
    `skill_hlvr.cfg` `hlvr_antlion_front_leg_health`, `_rear_leg_health`;
    Story 6 and 8, Hard 24 and 32); a leg shot off falls as a ragdoll
    (`ANTLION_BLOWN_OFF_FL` and the others, `antlion_ragdoll_leg.vmdl`)
    and it flinches back or forward (`SCHED_ANTLION_FLINCH_LEG_BACK`,
    `_FRONT`). NPCs' hits take a leg off with chance 0.05
    (`hlvr_antlion_legs_npc_cheat_prob`).
  - **The spitters (workers):** spit from 240 to 1800 units, every 2 to
    4 s (Normal; `sk_antlion_worker_spit_mindist`, `_maxdist`,
    `_interval_min`, `_interval_max`, cvar s147; Story 8 to 10 s and Easy
    4 to 6 s, `skill_hlvr0.cfg`, `skill_hlvr1.cfg`), a glob flying at 600
    (`sk_antlion_worker_spit_speed`, `skill_episodic.cfg`), aimed 24 units
    above (`_jumpoffset`), one squad member at a time
    (`SQUAD_SLOT_ANTLION_WORKER_FIRE`); they run and flank at random
    between spits (`SCHED_ANTLION_WORKER_RUN_RANDOM`, `_FLANK_RANDOM`);
    the spit sequences hover (`attack_spitting_hover_*`). The three tanker
    spitters are held to an area by a nav markup until their relay
    disables it.
  - **Where they come from** (map data; `info_npc_spawn_destination` and
    the makers, below): **emerging** antlions are made at their maker's
    own place (no destination group), teleported to a scripted sequence
    (`m_fmoveto` 4) and play an emerge animation: out of a termite mound
    (`antlion_spawn_termite_mound_*`), a ceiling (`antlions_spawn_c17_canal_bridge_drop_down`,
    the `ceiling_cling_and_drop` relays), a wall, a skylight, a pipe or a
    window. Each such relay also sends `Spawn_Portal` and `Despawn_Portal`
    to a `*_portal` entity that exists in no map's lumps (17 names, map
    data): the input goes nowhere. **Burrowed** ones come up at a spawn
    destination picked by the maker, which sends `Unburrow` 0.05 to 0.5 s
    after.
- **Attacks** (Normal; skill file or cvar s147):
  - **Swipe:** 20 (`sk_antlion_swipe_damage`, `skill_hlvr.cfg`; Story 4,
    Hard 35); single or double (`AE_ANTLION_MELEE_HIT1`, `_HIT2`,
    `NPC_Antlion.MeleeAttackSingle`, `_Double`).
  - **Pounce and jump:** `sk_antlion_jump_damage` 5 (`skill.cfg`, Half-Life
    2's) and `sk_antlion_air_attack_dmg` 10 (`skill_episodic.cfg`); which
    of them Half-Life: Alyx's pounce uses isn't in the data (measurable on
    a stand-in).
  - **The worker's spit:** 20 a glob (`sk_antlion_worker_spit_grenade_dmg`,
    cvar s147; Story 5, Easy 10), within 40 units of where it lands
    (`_radius`), 30% of it as poison "which regenerates" (`_poison_ratio`
    0.3, help text in server.dll; `PlayerDamage.Antlion_Poison`). Its
    range is above. A vital vortigaunt takes a fifth of it
    (`sk_vortigaunt_vital_antlion_worker_dmg` 0.2; none here).
  - None of these hit anything in a quiet game (no target attacked);
    rates on a player are a person check.
- **Health, armour and damage taken:** 95 (Normal, `sk_antlion_health`,
  `skill_hlvr.cfg`; Story 20, Hard 95, Easy 95 as it sets nothing), the
  worker 400 (`sk_antlion_worker_health`, `skill_episodic.cfg`; s147).
  Damage aimed at the body's centre took 10 for 10 of bullet, club, blast
  and crush alike (s147): no type is scaled there. The armour is by
  hit place, not type: the shell rings off bullets
  (`PhysBullet.Antlion_Armor`), a hit on the belly counts
  (`NPC_Antlion.Abdomen_Hit_Success`, `b_abdomen_flinch`; scale 1,
  `hlvr_antlion_abdomen_damage_scale`), the legs have their own health
  (above), and `antlion_easycrush` 0 "stops one shot kills with crowbar"
  (`skill_hlvr.cfg`). Which places take how much is measurable with traced
  hits on the hitboxes (HM-53's method in enemies.md) and is a person
  check in VR. The water tower makes one `FullyVulnerable` (map data), by
  its name armour off.
- **How chapters 8 to 10's maps script them** (map data):
  - **Waves by counters:** antlion deaths add to `math_counter`s, whose
    `OnHitMax` starts the next wave, a save, a line or the music's end. The
    zoo: `counter_first_antlion_combat` (5; stops the music and the
    background walkers), `antlion_wave1_counter` (3; starts wave 2),
    `counter_second_antlion_combat` (5; an autosave),
    `counter_spawn_second_antlions` (2), `counter_eli_prison_vo` (2; Eli's
    line and `SaveDangerous`). The tanker yard: `counter_antlion_tanker_wave_1`
    (2) → wave 2 (2) → wave 3, `counter_antlion_tanker_wave_3_spawn_condition`
    (3, the three spitters among them), `counter_antlion_tanker_all_deaths`
    (12; ends the arena: wall crawlers off, music off, Alyx's radio line),
    `@antlion_death_counter` (7; opens the alley's nav blocker),
    `antlion_alley_wave2_counter` (3), `counter_waste_dump_deaths` (4).
    The water tower: `counter_antlions_bucket_area` (2; a save, a clip
    off), `counter_backup_crowbar_convo` (3). Each wave's makers are
    enabled by the last counter or a relay, 1 to 9.7 s after it fires.
  - **Makers:** 73 make antlions (zoo 19, tanker yard 50, water tower 4;
    below). The zoo's canal **fodder** maker (`fodder_antlion_maker`,
    Half-Life 2's flag `0x20` infinite children, 2 alive at once) feeds
    antlions to fight the Combine (they hate `antlion_bullseye`) until a
    trigger kills it; its `OnAllSpawnedDead` ends the fight
    (`end_combine_vs_antlions_relay`).
  - **The spitters:** a relay unburrows each, turns on its enemy finder,
    applies its relationships and starts an `aiscripted_schedule`
    (`schedule` 3, by Half-Life 2's name "set enemy to goal entity"):
    when it loses the player its enemy becomes a bullseye on a
    `func_movelinear` sliding back and forth (speed 50, turning back 3 s
    after it reaches the end), so it keeps spitting at the tanker; `OnFoundPlayer` sets its enemy to
    `!player` again. Its death turns the finder off, removes the bullseye
    and adds to two counters. `spitting_burrowed_antlion`'s death makes
    the second canal spitter (`relay_spawn_second_spitter`).
  - **One-hit ragdolls:** the background walkers' and the runners' own
    `OnDeath` or `OnDamaged` sends `BecomeRagdoll` to themselves (43),
    so any hit drops them at once; the walkers remove themselves at the
    end of their path (`OnScriptEvent01` → `!activator.Kill`).
  - **Ends of a fight:** `BurrowAway` from the turrets' `OnTipped`
    (below), relays that disable the background makers
    (`relay_despawn_intro_alley_antlions`) and `trigger_debug_kill_antlions`.
- **How it dies and what it drops:** by damage, then it bursts into stunt
  ragdolls: an ordinary antlion into torso, two wings, a leg and a front
  leg (`antlion_torso_ragdoll_stunt.vmdl` and the others, s147), a worker
  into its own (`antlion_spitter_*_ragdoll_stunt.vmdl`, s147, s150); an
  animated death plays 70% of the time (`hlvr_antlion_animated_death_chance`
  0.7). The worker has a burst (`NPC_Antlion.PoisonBurstScream`,
  `antlion_worker_death_xplosion.vpcf`), but killed by bullet damage it
  hurt neither an antlion 60 units away nor a player 100 units away
  (s150); whether it bursts on every death, and how it looks, is a person
  check. It drops nothing: no antlion has an item key (map data). Deaths fire
  `OnDeath` and `OnKilled` (a counter's `Add`), and a hurt one
  `OnDamagedByPlayer` (8 in the zoo, 23 in the tanker yard: mostly a
  `ceiling_cling_and_drop` relay that drops a clinging antlion when shot).
- **Alone:** no. Each game's AI runs its own antlions, makers and
  counters; the makers pick a destination at random among free ones
  (criteria "don't care", below), and the AI's leaps, scuttles and flips
  are random (the chances above), so two games part at once. Antlions
  aren't shared today: each game keeps its own (campaign.md's table;
  Shared world, "Limits").
- **Need:** Shared, host decides: every antlion's place, animation,
  burrowed or not, legs, flip, health and death, the maker and counter
  logic, and each emerge as the host's scripted sequence. A client's
  player's hit is Shared, a player causes it (as the shot rule today), and
  it must count on the host's counters. The spit glob is Shared, host
  decides, its damage on a player Per player. The background walkers Need
  a decision (below).
- **Built:** partly built: `npc_` is in `SHARED` (hlamp_world.lua), so its
  health and death are the host's, and only the host's makers make them
  (`npc_template_maker` in `CLIENT_REMOVE`), a client making the host's
  spawns (`hlamp_wspawn`, HM-32). Not built: there is no antlion kind in
  `KINDS` (hlamp_npcs.lua; tools/campaign.py prints `npc_antlion` as
  `UNSHARED` for the zoo, the tanker yard and the water tower), so a
  client's copy is awake and runs its own AI, isn't moved by the host's
  samples and isn't sent after a client's player; burrowing, legs, flips,
  the spit and the emerge sequences aren't sent; a client's shot lands on
  its own copy, whose health change goes out as a player's (HM-41), not
  on a puppet's hitboxes (HM-53). Not tried (no chapter route reaches
  chapters 7 to 11).
- **Question (new):** the background walkers (34 makers, one walker
- **Question (new):** the background walkers (34 makers, one walker
  each, made without end while their stretch is on) are scenery a player
  can shoot. Share them as enemies, so both see the same walker fall, or
  let each game make its own and send only a client's kill of one?
- **Question (new):** a spitter's spit at one player landing by the
  other: should the 40-unit glob hurt both? One answer can cover chapters
  4 to 6's Question 13 (blasts next to the other player) and chapters 1
  to 3's Question 42 (grenades). And its poison (30%, regenerating): is
  each player's own?
- **Question:** which player an antlion goes for, and whose sighting
  turns a spitter from its bullseye to "the player", are chapters 1 to
  3's Question 1 and Question 2 (relationships and outputs aimed at
  `!player`: the spitters' `OnFoundPlayer`, the rooftop worker's
  relationships); whose difficulty sets the numbers is Question 50.
- **Sequence names** for a puppet: [antlion-turret-sequences.txt](antlion-turret-sequences.txt)
  (374 on the antlion; the worker has the same less two); no puppet kind
  exists for antlions today.

#### `info_npc_spawn_destination`

- **First in:** `a4_c17_zoo` (chapter 8). 44 (zoo 14, tanker yard 28,
  water tower 2), all for antlions (map data). The maker class beside them
  is chapters 1 to 3's `npc_template_maker` (server.dll also has
  `npc_antlion_template_maker`, `CAntlionTemplateMaker`; no map uses it).
- **Kind:** a point a maker's `destinationgroup` names; a group is every
  destination with that name: `canal_antlion_spawn_destination` (3),
  `567_782_halla_spawn_destination` (2), `lower_canal_spitter_spawn_destination`
  (2), and 37 groups of one (a background walker's start, a turret
  target's start). Keys (map data): `reusedelay` (2 s for the groups,
  1 s for the walkers' and the water tower's, 0 for the zoo's turret
  target) and `renamenpc` on the three turret targets' (the made antlion
  takes the name `*_antlion_actor`).
- **How a maker picks one** (map data, Half-Life 2's key names): all 73
  antlion makers have `criterionvisibility` 2 and `criteriondistance` 2,
  both "don't care", and `minspawndistance` 0, so the maker takes any
  destination in the group not used within its `reusedelay`; none waits
  for a player not to look. `hullcheckmode` 1 (no hull check) on the
  walkers' and the fodder maker. Each maker's count: the walkers' 500
  with one alive, the emerging ones 1 or 2, the arena's 2 alive, the
  fodder's endless with 2 alive.
- **State:** none a player sees; used or not for `reusedelay`. A point
  with no model: no senses, targets, attacks or health of its own.
- **Changed by:** its maker's spawn.
- **What it does on a spawn** (map data, `OnSpawnNPC`): `Unburrow` on the
  new antlion (9, 0.05 to 0.5 s after), `b_bypass_leaps_and_jumps` true (3), a walker's path
  sequence (`MoveToPosition`, `BeginSequence`, 34), and the turret
  targets' bullseye parented to the antlion's belly (`SetParent`,
  `SetParentAttachment abdomen`).
- **Alone:** no: the pick is random among free destinations, so two
  games' makers put their antlions in different places.
- **Need:** Shared, host decides (host-only logic, rule 4): only the
  host's makers pick, and the antlion goes out as the host's.
- **Built:** built for the pick: a client's makers are removed
  (`npc_template_maker` in `CLIENT_REMOVE`, hlamp_world.lua), so only the
  host's game picks a destination and a client makes the host's antlion
  where it was made (`hlamp_wspawn`, HM-32). What the spawn's outputs do to
  the antlion after that is the antlion's (not built, above). Not tried
  (no chapter route reaches chapters 7 to 11).
- **Question:** none new: no destination tests a player (the criteria
  are "don't care"), unlike the poison headcrab nests of chapters 4 to
  6's Question 3.

#### `npc_turret_floor`

- **First in:** `a4_c17_zoo` (chapter 8): 4; `a4_c17_water_tower`
  (chapter 10): 2 (map data). Model `models/combine_turrets/floor_turret.vmdl`
  (s148).
- **Kind:** the Combine floor turret, here always on the player's side
  against antlions. All six have spawn flag `0x40` (Half-Life 2's "start
  inactive") and `skinnumber` 0; `keepupright` true on the zoo's two
  `14_2827_combine_turret` (they can't be knocked over) and false on the
  four others (map data). They come in two setups:
  - **Turret and antlion actor** (`14_7844` in the zoo, `11571_976` and
    `_977` in the water tower): a trigger's relay sends `Enable` to the
    turret(s) and to a maker that makes one antlion actor at a time
    (`renamenpc`) dropping from above with a bullseye on its belly. The
    turret hates that bullseye (rank 1000) and likes the player; the
    actor likes the player. Each turret's `OnTipped` sends `SelfDestruct`
    to every turret of its name, `BurrowAway` to the actor and `Disable`
    to the maker: knocking a turret over ends the show. The water tower's
    two are removed with their actors by a `trigger_once`
    (`KillHierarchy`, map data).
  - **The "stunt man"** (`14_2827` in the zoo): two upright turrets hate
    a bullseye and like the player; a scripted antlion unburrows and
    leaps through a pane of glass; the sequence's event disables the
    turrets 5 s later and removes them 10 s later (map data).
- **State:** place and angle (it can be tipped), deployed or retracted
  (`deploy`, `retract`, `idlealert`), aim (`aim_*` pose sequences), its
  eye light (`TURRET_EYE_*`: dormant, seeking, sees a target, alarm,
  disabled, dead), firing, enabled or not, tipped, held, counting down to
  blow up, ammo (`DepleteAmmo`, `RestoreAmmo`, `Turret.LowAmmo`,
  `Turret.NoAmmo`); health shows 100 and never changes (below).
- **Changed by:** its AI (`AutoSearchThink`, `SuppressThink`,
  `InactiveThink`, `SelfDestructThink`); physics: a push, a blast or a
  player's hands can tip it (`CTurretTipController`,
  `floorturret_tipcontroller`); map logic: `Enable` 4, `SelfDestruct` 4,
  `KillHierarchy` 2, `Disable` 1, `Kill` 1 (map data).
- **Senses:** sight from its `eyes` attachment; no range or field of view
  in the data (measurable as an antlion's, with a spawned antlion at set
  distances in front of an enabled turret, as s149 did at one distance).
  A sleeping antlion 250 units in front of it was never shot in 10 s; an
  awake one there was hit once within 5 s (s149).
- **Targets:** antlions (by default: s149's antlion had no map
  relationship) and the bullseyes the maps give it; it likes the player
  (every turret here: `disposition` 3 to `!player`, map data).
- **Movement and behaviour:** it doesn't walk. Enabled, it deploys and
  sweeps (`auto_leftright`, `auto_updown`), aims and fires
  (`ACT_FLOOR_TURRET_FIRE`); disabled it retracts (`OnDeploy`,
  `OnRetire`). **Tipping over:** knocked onto its side it fires
  `OnTipped`; `keepupright` holds it up. In s148 a turret given
  `SelfDestruct` blew up about 4 s later (gone; the alarm and
  `NPC_FloorTurret.Destruct` sounds by name), and its blast hurt and
  tipped the turret 70 units away 1 s after that (`OnDamaged` and
  `OnTipped` from `npc_turret_floor`). **Being carried:** its model has a
  `carry_pose` sequence, by its name the pose while a player holds it;
  whether the gloves lift it is a person check.
- **Attacks:** bullets. The damage isn't in the data: no skill file names
  the turret, and `sk_npc_dmg_turret`, `sk_plr_dmg_turret` and
  `sk_max_turret` are 0 (cvar s147). In s149 one hit on an awake antlion
  took 1 health; in s30 and s31 (enemies.md) a turret dealt no damage to a
  zombie. Its damage per bullet and rate on an antlion are measurable with
  a longer run like s149 (the antlion awake, its `OnDamaged` counted for
  a minute); on a player it never fires here (it likes the player).
- **Health and damage taken:** 100 (s148, `GetHealth`). Bullet (10, then
  100) and blast (100) damage left it at 100 while firing `OnDamaged`
  (s148): damage doesn't hurt it. It ends by `SelfDestruct` (the maps' on
  tipping) or `Kill`.
- **How the maps script it:** as above: a trigger and relay `Enable` it,
  `OnTipped` ends its show, and the stunt man's sequence removes it.
- **How it dies and what it drops:** `SelfDestruct` beeps, then explodes
  (`explosion_turret_break.vpcf`, server.dll; s148: the turret was gone
  6 s after the input, with no entity of it left within 96 units). It drops nothing.
- **Alone:** no. Its AI, aim and firing run in each game; tipping is
  physics, and a player's push or hold happens in that player's game
  only. Not shared today (campaign.md's table).
- **Need:** Shared, host decides: place, angle, deployed, aim, firing,
  tipped, the countdown and the blast. Tipping or holding it is Shared, a
  player causes it: a client's push or grab goes to the host as a
  request, as for chapters 1 to 3's physics props.
- **Built:** partly built: `npc_` is in `SHARED` (hlamp_world.lua), so its
  removal (the self-destruct, the stunt man's `Kill`) is the host's. Not
  built: no turret kind in `KINDS` (hlamp_npcs.lua; tools/campaign.py
  prints `npc_turret_floor` as `UNSHARED` for the zoo and the water
  tower), so each game's turret aims, fires and deploys by itself; it
  isn't a prop the addon moves (`MOVING` is `prop_physics`,
  `func_physbox` and `item_`), so a tip or a hold stays in that player's
  game, and the host's `OnTipped` runs only on the host's player's push.
- **Question (new):** a turret one player holds or knocks over: the
  turret likes "the player" and shoots antlions. Should a turret a client
  holds keep shooting the antlions near either player, and should a
  client's player tipping it (which ends the show and blows it up) count
  as the host's would? Chapters 1 to 3's Question 39 (a manhack held in
  one player's hand) asks the same of a held enemy.
- **Question:** its `!player` relationship is Question 2: a turret that
  likes only the host's player would shoot a client's player if it
  hated players at all; here it hates only antlions and bullseyes, so the
  answer matters only if a map made it hate the player.
- **Sequence names:** 15, in [antlion-turret-sequences.txt](antlion-turret-sequences.txt)
  (no animgraph: activities and pose sequences).

#### The strider's sources (HM-309)

The strider is in one map, `a4_c17_parking_garage` (chapter 10), and
there it is the one enemy of the campaign whose every move is a
scripted scene. It isn't chapter 1's strider: that one is an
`npc_furniture` actor (chapters 1 to 3, "Scripted actors"; HM-120,
HM-279), and this is the class `npc_strider`, with its own AI. The
sources, as for the antlions:

- **Map data:** the garage's lumps, templates included, read with
  `tools/entlump.py` and the inventory's reader on 2026-12-14, keys it
  doesn't name hashed from the words in the game's DLLs (as HM-307 and
  HM-308 did). The fight is one prefab (Hammer ids `187:*`, 116 entities).
  Spawn flags by Half-Life 2's names. Cited as "map data".
- **Skill files:** `skill_hlvr.cfg` sets `sk_strider_health` 8000; Half-Life
  2's `skill.cfg` sets 350 and the missile counts. No skill file names its
  gun's damage.
- **Cvars:** read one by one in a quiet no-VR game at difficulty 2
  (Normal), probe `s151` in `docs/research/enemies-runs/`. Cited as "cvar,
  s151".
- **server.dll names:** `CNPC_Strider`, `CStriderMinigun`,
  `CAttachedArmorProp`, `CLogicNavigation`, the strider's schedules, tasks,
  conditions, animation events, inputs and sounds, and the truck gun's
  `TruckGun.ProjectileExplo_HitStrider`. They say what it can do, never
  how much.
- **Probes:** `s151` (the cvars; the strider, the armour piece and
  `logic_navigation` at load; five damage types on the strider; the armour
  piece hurt), `s152` (the map's shortcut to the last fight, then truck-gun
  bombs spawned at the gun and at the strider) and `s153` (the strider woken
  by its own relay with a player in the elevator above it, god mode off),
  all on 2026-12-14, cheats on, through `hlamp_enemies.lua` (enemies.md,
  "Re-running").
- **Models:** `tools/modelseqs.py` on the strider's model and animgraph:
  all in [strider-sequences.txt](strider-sequences.txt).
- **What was already known:** [campaign.md](campaign.md), chapter 10 (the
  garage holds the strider and 14 soldiers) and its enemy table (the
  strider is not shared: "no"); under chapters 7 to 11 here, the truck gun
  (`prop_animinteractable` `model=combine_truck_gun01_interactable`), its
  bomb (`item_hlvr_grenade_bomb`), the cannon's kill volume (`trigger_hurt`
  `damagetype=1024`) and the UFO beam's debris (Debris groups).

**What a quiet game can't show.** A player without VR is ignored by
enemies (enemies.md, s6), and only the truck gun's bomb hurts the strider,
which only a hand on the gun fires at it. So no run here hurt it, saw its
gun fire, or played the fight through: how many hits it takes, what its
gun does to a player and how it dies are measured below only as far as the
data goes, and the rest is in the person-only checks.

#### `npc_strider`

- **First in:** `a4_c17_parking_garage` (chapter 10), once: `strider`
  (map data). Model `models/creatures/strider/combine_strider.vmdl`,
  animgraph `animgraphs/combine_strider.vanmgrph` (s151, model).
- **Kind:** one. Spawn flag `0x200` (Half-Life 2's "fade corpse"), light
  group `strider_lights`, `strider_feet_not_dangerous` false (map data).
- **State:** place and pose: which of the map's 12 scripted scenes it is
  in, and where in it (all its moves here are scenes, below); its
  animgraph parameters, which the map sets by name: `b_breathing`,
  `b_minigun_firing`, `bLookAt`, `b_enable_procedural_hit_node` (hits
  move its body), `b_big_flinch`, `b_explosive_flinch`, and by the graph's
  list also `b_animate_death`, `b_walk`, `b_turn_left`/`_right` and the
  hit parameters (`f_Hit_Strength`, `v_Hit_Direction`, `i_Hit_Bone`,
  model); what it looks at and aims its gun at; health (8000, s151);
  alive or dead; whether the player collides with it.
- **Changed by:** map logic, almost all of it: 12 `scripted_sequence`s
  chained by `m_isznextscript`, the triggers and relays that start and
  cancel them, and inputs straight to it: `SetAnimGraphParameter` 14,
  `ForceLookAtTarget` (`!player`), `EnableLookAt`, `DisableLookAt`,
  `DisableRandomLookAts`, `SetMinigunTarget` (`!player`),
  `ForcePlayerAsEnemy` (map data). Its own AI only between and under the
  scenes (looking, flinching). Damage: the truck gun's bomb (below).
- **Senses:** sight, from the `eyes`, `eyes_head` and `eyes_biggun`
  attachments (model). By the cvar names (s151): what it knows of an
  enemy it can't see lasts 0.5 s (`strider_free_knowledge`); it keeps
  line of sight 1 s after losing it (`strider_los_grace_period`) and
  waits 4 s for a hidden target (`strider_los_hide_period`); it peeks
  for 0.75 s (`strider_peek_time`, 4 s after damage). Its "free pass"
  (Half-Life 2's grace for a player in cover) starts after 3 s and
  lasts 2 s (`strider_free_pass_start_time`, `_duration`), within 120
  units of cover (`_cover_dist`). No sight range is in the data; here the
  map tells it whom to see (`ForcePlayerAsEnemy`), so range barely
  matters. Measurable only with a target it fights on its own (it never
  did in a quiet game, s153).
- **Targets:** "the player": at map spawn `SetMinigunTarget !player`;
  when it wakes, `ForcePlayerAsEnemy`; whenever a scene's fifth script
  event fires, `ForceLookAtTarget !player` (map data). It is Combine, so
  it hates players by default; no relationship entity names it (map
  data).
- **Movement and behaviour:** it never walks on its own here. Every move
  is a scene (`scripted_sequence`, map data; the names in
  [strider-sequences.txt](strider-sequences.txt)), in this order:
  1. **Under the elevator** (`ss_first_view_of_strider_under_elevator`,
     moved into place at map spawn): collapsed under a tarp
     (`strider_tarp`), not breathing.
  2. **It wakes** (`logic_relay_strider_first_seen`, 3.5 s after the
     elevator call, `relay_call_elevator`): recovers and shoots up at the
     player in the shaft (`..._recover`, `..._recovered_shooting_at_player`).
  3. **It pins the elevator** (`logic_relay_Elevator_pinning_strider_moved_up`,
     3 s after `relay_elevator_raise`): the chase begins (`..._chase`).
  4. **It follows the player round the garage** on three `trigger_once`s:
     far side, near side, and through the bathroom wall
     (`ss_strider_bathroom_bash`: the wall's animation, a couch blown up,
     effects); `trigger_strider_turns_to_face_player_on_pillar` ends the
     bash.
  5. **The two-hand lift** (`twohander`, a `prop_animinteractable`) done:
     it climbs out towards the arena
     (`ss_strider_collapsed_recover_exit`), its cannon brings the bridge
     down (below), and 5 s later the apartment's soldiers come.
  6. **The arena:** the player's one-way drop
     (`trigger_player_one_way_drop_into_arena`) has it climb from the pit
     and look for the player; a trigger has it aim at the upper deck; a
     trigger by the rock has it kick the cover away
     (`ss_strider_arena_cover_crack`).
  7. **The truck gun:** walking onto the truck
     (`trigger_player_entered_heli_activate_strider`) starts the gun fight
     (`ss_strider_arena_heli_entered`, hits move its body from here).
  8. **A quarter health:** the kill scene (below), then death.

  Four of the scenes teleport it to their start (`m_fmoveto` 4); the
  rest begin where the last ended. **Crouch and stand:** the AI has them
  (`SCHED_STRIDER_CROUCH`, `_STAND`, `COND_STRIDER_SHOULD_CROUCH`,
  server.dll; `strider_pct_height_no_crouch_move` 90,
  `npc_strider_height_adj` 0, cvar s151; `idle_high` and `idle_low`
  sequences, model), but here every height comes from the scenes'
  animations. `cheat_code_relay` and `cheat_code_heli_fight_relay` jump
  to scene 5 or 7 (s152 used the second: the strider stood at the heli
  spot, 1262 508 1385, 4 s later).
- **Attacks:**
  - **Its gun** (the minigun, `CStriderMinigun`): the scenes turn it on
    and off (script events 3 and 4 → `b_minigun_firing`), aimed at
    `!player`. Its damage per bullet isn't in the data: no skill value
    (`sk_npc_dmg_strider` doesn't exist, s151); the wind-up is 1 s
    (`strider_minigun_windup_delay`, cvar s151). In s153 (woken, a
    player above it, god mode off) it never fired: `b_minigun_firing`
    stayed false and `OnMinigunDisabled` fired twice; the player lost 2
    health once with no attacker (world, `attacker=0`), not shown to be
    the strider. Measurable only with the scenes run through in VR.
  - **Its cannon** (the warp cannon): scripted here, three times (map
    data):
    - the bridge: scene 5's eighth event fires `relay_collapse_bridge`:
      the bridge prefab collapses, the ion-blast wall effect and sound
      play, and it turns on `trigger_player_hurt_by_warp_cannon` for
      0.5 s, which the map doesn't have: the blast hurts nobody;
    - the kill shot at a quarter health: 200 energy damage to a player
      in the truck spot (`trigger_player_killed_by_strider`; its entry,
      `trigger_hurt` `damagetype=1024`);
    - `relay_strider_cannon_explosion` (scene 5's seventh event) is
      another name the map doesn't have.
    By the cvar names, `strider_ar2_altfire_dmg` 25 and
    `strider_immolate` 0 belong to Half-Life 2's cannon; nothing here
    shows them used.
  - **Stomp and flick:** the AI has them (`SCHED_STRIDER_STOMPL`/`R`,
    `_FLICKL`/`R`, `AE_STRIDER_STOMPHITL`, server.dll; `strider_anim_stomp`,
    `_flick_left`, `_bigstomp_lt`, model), but no scene here uses them.
    The nearest is the **kick**: scene 6's rock crack fires
    `rock_break_relay`, which turns on `hurt_strider_kick_fire` 2 s
    later: 10 burn damage (type 8), capped at 20, in the fire it leaves
    (map data). It also turns off `block_player` and `block_bullets`,
    two more names the map doesn't have.
- **Health and damage taken:** 8000 (`sk_strider_health`,
  skill_hlvr.cfg; s151 `GetHealth` 8000/8000). In s151 damage from the
  player did nothing to it: bullet, club, crush and energy left it at
  8000 (bullet, crush and energy fired `OnAttackedByPlayerNoDamage`),
  and blast damage of 10, 100 and 10000 fired `OnDamaged` and
  `OnDamagedByPlayer` but left it at 8000. **Only the truck gun's bomb
  hurts it:** by the names, `TruckGun.ProjectileExplo_HitStrider` (the
  bomb's sound on a hit) and `npc_strider_bomb_dmg` 1200 (cvar s151).
  At 1200 a bomb, 7 bombs bring it from 8000 to nothing (8000 / 1200 is
  6.7); Half-Life 2's own rule (a hit takes the health divided by
  `sk_strider_num_missiles`, 7 at Normal, cvar s151) also gives 7. The
  count isn't proved: bombs spawned in s152 hurt nothing (at the muzzle
  each was gone within 1 s, before it could be thrown; at the strider
  two were gone within 3 s with no hurt event, and one fell about 1,550 units
  into the pit), and the gun's own relay fired by hand missed. How many
  bombs the fight takes is a person-only check. **The health marks:** at
  three quarters and a half it fires `logic_relay_strider_hurt_by_minigun`,
  which the map doesn't have (nothing happens; the model's
  `..._arena_heli_hurt_by_mini_gun` sequence is never asked for); at a
  quarter, the kill scene.
- **Wasted shots:** 8 s after the elevator reaches the bottom
  (`elev_path_2`'s `OnPass`) `relay_strider_attackedbyplayernodamage`
  turns on; each shot that does nothing
  (`OnAttackedByPlayerNoDamage`) adds 1 to `counter_stop_wasting_ammo`,
  and at 4 Alyx says `strider_shot_at` (map data). The first damage says
  `gun_first_hit` (map data).
- **How the fight ends:** at a quarter health
  (`OnQuarterHealth`, once) `logic_relay_strider_heli_kill_player` starts
  `ss_strider_arena_heli_kill_player` (big flinch, then
  `..._heli_kill_player_enter` and `_execute`): its eighth event turns on
  the 200-damage volume at the truck and spawns the cannon blast. The
  player has that long to finish it. Its death (`OnDeath`, map data):
  the music, a save 0.25 s later (`@autosave`), the "fell in the pit"
  effects at 3.7 s, Alyx's `strider_dies` at 8 s, and at 20 s
  `relay_ufo_beam_surge`, which starts the tractor beam's debris (Debris
  groups, under "Things a player touches").
- **How it dies and what it drops:** the model has
  `strider_parking_garage_arena_heli_strider_death` and its post-idle,
  and the graph `b_animate_death`, so the fall is by its names an
  animation, not a ragdoll; no run killed it (10000 blast left it at
  8000, s151). It drops nothing. How it falls is a person-only check.
- **Unused targets:** eight output targets in the fight's prefab name
  entities the map doesn't have (`logic_relay_strider_hurt_by_minigun`,
  `logic_relay_strider_hurt_by_explosive`, `relay_strider_cannon_explosion`,
  `trigger_player_hurt_by_warp_cannon`, `button_strider_escapes_elevator_shaft`,
  `block_player`, `block_bullets`, `tessst`; map data). They do nothing in
  any game, so they need nothing.
- **Alone:** no. Every scene is started by a trigger, a relay or a
  player's hands (the elevator, the two-hand lift, the gun), all map logic
  the host runs (map data), and its health changes only by a bomb from a
  gun one player fires. Two games given the same inputs would run the
  same scenes, but their inputs are one player's. Not shared today
  (campaign.md's table: "no").
- **Need:** Shared, host decides: which scene it is in and where, its
  animgraph parameters, its look and gun target, its health, the health
  marks and its death. A client's bomb hitting it is Shared, a player
  causes it (the gun and its bomb's entries). The kill volume is per
  player (its entry).
- **Built:** partly built: `npc_` is in `SHARED` (hlamp_world.lua), so its
  health and death are the host's, and the scenes' triggers fire only in
  the host's game (HM-30). Not built: no strider kind in `KINDS`
  (hlamp_npcs.lua; tools/campaign.py prints `npc_strider` as `UNSHARED`
  for the garage): a client's strider isn't a puppet of the host's, so
  its place, pose, scene, look and gun follow only what its own game's
  map logic and AI do; its gun's fire on a client's player and the
  health marks' scenes aren't sent. Not tried (no chapter route reaches
  chapters 7 to 11).
- **Question (new):** two players and the strider's fire: the map aims
  its gun, its look and its enemy at `!player`, one player. Should it
  shoot at whichever player the map's scene faces, at the nearer, or
  split its fire, and should a player hiding (its "free pass") count for
  both? Chapters 1 to 3's Questions 1 (which player an enemy goes for)
  and 2 (relationships aimed at `!player`) ask the general case; this is
  the case of an enemy whose aim the map, not its AI, sets.
- **Question (new):** who decides it is beaten: its health is the host's,
  and only the truck gun hurts it, which one player holds (the gun's
  Question 22 asks about two hands). Should a client's bomb count as the
  host's (a request the host checks), and should the kill scene at a
  quarter health wait for whoever holds the gun?
- **Question:** the scenes follow one player round the garage on
  `trigger_once`s (the drop into the arena is one way): chapters 4 to 6's
  Question 7 (map logic that follows the last player through a trigger)
  and chapters 1 to 3's Question 12 (a trigger that shuts the way back)
  cover a second player left behind.
- **Question:** the "stop wasting ammo" line counts shots that do
  nothing: whose shots count is chapters 1 to 3's Question 43 (Alyx's
  own lines).
- **Sequence names:** 167, with the 30 of the garage's scenes and the
  animgraph's 17 parameters, in [strider-sequences.txt](strider-sequences.txt).

#### `combine_attached_armor_prop`

- **First in:** `a4_c17_parking_garage` (chapter 10), once:
  `combine_armor` (map data). It isn't new in play: it is the class the
  charger makes when it raises its shield (chapters 4 to 6, `npc_combine_s`
  `model=combine_soldier_heavy`, s94); this is the one map placement of it.
  Model `models/characters/combine_soldier_heavy/combine_hand_shield.vmdl`
  (s151), no sequences (modelseqs.py lists none).
- **What it is attached to:** `combine_gun_mechanical`, the truck gun's
  moving part, at its `shield` attachment (`parentname`,
  `parentattachmentname`), with `subtleeffects` true (map data). The gun
  part follows `combine_gun_interact`, which `aim_gun` turns toward the
  hand on the gun, so the shield turns with the gun in front of the player
  at it, against the strider's fire. An `info_target`
  (`target_gun_shield_01`) sits at the same spot, and nothing names it.
  In single-controller mode the gun's pump is removed and the gun part
  re-parented to `aim_gun`; the shield stays on the gun part (map data).
- **State:** place and angle (from the gun); there or gone. Health shows
  0 of 1 (s151 `GetHealth`).
- **Changed by:** the gun's aim (its parent). Nothing in the map names
  it (map data: no output targets `combine_armor`). In s151, 100 bullet
  damage left it at 0 of 1 and in place.
- **What removes it:** nothing here: no input reaches it and damage
  didn't (s151). It stays all fight.
- **What changes when it's gone:** never gone here. By its place, it
  stops the strider's bullets reaching the player at the gun; whether it
  does, and what the "subtle effects" are (by its name, the shield's
  hit effects), are person-only checks.
- **Alone:** yes, given the gun's aim: it is a child of the gun and
  changes only with it.
- **Need:** Shared through its parent (the gun's aim: Shared, a player
  causes it); nothing of its own to send.
- **Built:** built as far as its parent: nothing of its own is sent (not
  in `SHARED`; tools/campaign.py prints it as `UNSHARED`, which it needs
  nothing more than), and it follows the gun's aim, built as far as
  `prop_animinteractable` `model=combine_truck_gun01_interactable`'s
  entry says.
- **Question:** a shield that covers the player at the gun: with two
  players, it covers whoever stands behind it in each game, since each
  game's strider bullets stop at its own copy; it needs a decision only if
  the strider's fire isn't shared (the strider's first question above).

#### `logic_navigation`

- **First in:** `a4_c17_parking_garage` (chapter 10), once, nameless, in
  the instance `18918_4826` (one of the garage's soldier groups, whose
  soldier is `18918_4826_combine_soldier_spawned`, a charger) (map data;
  s151 found it at load).
- **What it does:** in Half-Life 2 it sets a navigation property on the
  entity it targets: `navprop` `Ignore` makes NPCs path through it as if
  it weren't there, while on (`CLogicNavigation`, `NAV_IGNORE`,
  server.dll). This one starts on (spawn flag `0x1`), but its `target` is
  the editor's unfilled help text, `18918_4826_Name of the entity to set
  navigation properties on.`, which no entity is called, and it has no
  name, so no input can turn it on or off (map data). It does nothing.
- **What it turns on or off:** nothing, so nothing in the strider's or
  the soldiers' movement depends on it.
- **State:** on (and nothing to act on).
- **Changed by:** nothing.
- **Alone:** yes: it does nothing in any game.
- **Need:** nothing to replicate (it could stand in "Nothing to
  replicate"; it is kept here because the inventory counts it among the
  AI's entities).
- **Built:** built: nothing to send (`logic_` is in `SHARED`, so it is
  listed and matched, and nothing about it changes).

#### The vault's and the water tower's Combine soldiers (HM-309)

The vault's soldiers (`a5_vault`, 23: 20 grunts, a charger and 2
suppressors, campaign.md chapter 11) and the water tower's (`a4_c17_water_tower`,
14 of four kinds) are the grunt family's kinds (chapters 1 to 3's
`npc_combine_s`; chapters 4 to 6's captain, charger and suppressor). What
these maps do with them that the earlier maps don't (map data, with the
damage filters' keys hashed from the DLLs' words):

- **Unkillable on the way in (vault):** `soldier_group2_01` and `_02`
  spawn with `damagefilter` `filter_nodamage`, a
  `filter_activator_name` that passes only an entity called `null`, which
  doesn't exist: no damage reaches them while they run to their
  positions (scripted sequences, `SetForceWalkRun 2`). A `trigger_once`,
  or the first group's three deaths (`soldier_group1_alldead_counter`),
  cancels their run and swaps their filter to the vault's usual one.
- **No friendly fire, no crushing (vault):** 17 of the 23 start with
  `filter_no_accidentaldamage`, a `filter_multi` (both must pass) of "not
  crush damage" (`filter_no_physicsdamage`, damage type 1, negated) and "not
  from a Combine soldier" (`filter_no_soldierdamage`, class `npc_combine_s`,
  negated): falling debris and other soldiers' shots don't hurt them; a
  player's do.
- **Lower health (vault):** `OverrideHealth` 30 (4), 40 (8) and 50 (1)
  from the templates as they spawn, against a grunt's 70.
- **New inputs:** `SetMinAdvanceRange` (vault 15, values 50 to 300;
  water tower 1, 60), `SetForceAim` (vault 3, one of them `!player`;
  water tower 4) and `ClearForcedLookAtTarget` (vault 3, water tower 2).
  By their names, how far a soldier keeps from its enemy as it advances,
  and an aim forced on a target. 5 vault soldiers have spawn flag `0x80`
  (wait for script).
- **Need:** as their entries (Shared, host decides); the filters and
  health are the host's, and a client's shot reaching them is a request
  the host's filter checks (a client's player passes "not a soldier").
- **Built:** partly built: as their kinds (the grunt's, `KINDS` in
  hlamp_npcs.lua; the captain's, charger's and suppressor's entries):
  the filters, `OverrideHealth`, `SetMinAdvanceRange` and `SetForceAim`
  act on the host's soldier, whose health and place every game gets
  (HM-32), and a client's shot is a request the host applies (HM-53).
  Whether the host's filter passes a client's hit (applied in the host's
  game, not by the client's player) isn't tried (no chapter route
  reaches chapters 7 to 11); `SetForceAim !player` aims at the host's
  player.
- **Question:** `SetForceAim !player` aims a soldier at one player:
  chapters 1 to 3's Question 2.

### Things a player touches (HM-305)

What is new to touch in chapters 7 to 11: five new classes and the new
kinds of old ones. Each adds to the earlier batches' entries, which still
hold. Evidence is the map data, read with `tools/entlump.py` (outputs) and
the inventory's `key_value` (hashed keys, such as a strip's delays);
`hlvr_vault_tractor_beam_console` and `point_hlvr_strip_player` are code
entities, so what they do is read from the names in the game's
`server.dll` as well. *Built* is marked by HM-316.

#### `func_door`

- **First in:** `a4_c17_zoo`, once: `589_vertical_door`, a vertical shutter
  (speed 30) at the end of a wire puzzle. The batch's only one.
- **State:** shut, opening, open, closing.
- **Changed by:** map logic only: `589_path_unlock_door` (an
  `info_hlvr_toner_path`) `OnPowerOn` fires `589_vertical_door_relay_open`
  (`Open`, the headcrabs behind it from `589_vertical_door_hc_template_1`,
  lights, an autosave) and `OnPowerOff` the close relay (speed 60). Fully
  shut and fully open block and unblock its `func_nav_blocker`; `OnOpen`
  saves once.
- **Alone:** no: nothing a player does reaches it directly, and the power
  path, relays and template that move it are host-only logic (map data).
- **Need:** Shared, host decides (from the wire puzzle's power, which a
  player causes).
- **Built:** built (HM-30: `func_door` in `DOORS` and `SHARED`,
  hlamp_world.lua): its state is the host's; the wire puzzle's power is
  the host's too (HM-33, `info_hlvr_toner_path`). Not tried (no chapter
  route reaches chapters 7 to 11).

#### `hlvr_vault_tractor_beam_console`

- **First in:** `a4_c17_water_tower`, once: `tractor_beam_console`, the
  console that pulls the vault in. A code entity: it makes its own levers
  (`hlvr_vault_tractor_beam_console_lever` in `server.dll`), so they have
  no place in the map data.
- **State:** started or not; which levers are deployed, locked or clamped;
  the step it is on (first to fourth lever); whether the next step is
  allowed (`AllowNextSequence`).
- **Changed by:** a player's hands on its levers: `OnConsoleStarted` runs
  `relay_engage_docking_mode` (the vault's mover animation, the gangway,
  the platform door shutting, `ClampUnlockedLevers`); the gangway's
  `OnAnimationDone` runs `relay_deploy_switch_array` (`DeployAllLevers`
  after 9.5 s, the next step allowed after 17 s). The first three levers
  are wrong ones (Russell and Alyx lines, music), each allowing the next
  step 2.5 to 5.5 s later; `OnFourthLeverActivated` runs
  `relay_engage_overdrive_mode`, which starts `relay_vault_crash` (the
  vault's crash, HM-313).
- **Alone:** no: the levers are pulled by one player, and every output is
  host-only logic (map data).
- **Need:** Shared, a player causes it (each lever); what it starts,
  Shared, host decides. The levers are made by the console's code in each
  game, not by the map, so they need the console's own state sent, not a
  map entity's.
- **Built:** not built: not in `SHARED` (hlamp_world.lua;
  tools/campaign.py prints it as `UNSHARED` for the water tower), and its
  levers are made by its code, so nothing lists them: a client's pull
  moves only its own game's console, and its outputs run in no other
  game.
- **Question:** the platform door shuts behind whoever started the
  console: if one player starts it while the other is outside, are they
  left out? Chapters 4 to 6's Question 5 (leave with whoever is inside)
  covers it. Two players at its levers: Question 22.
- What a client's player sees of the levers deploying is a person-only
  check.

#### `item_hlvr_grenade_bomb`

- **First in:** `a4_c17_parking_garage`, once: `prop_bomb`, in
  `template_gun`, which `maker_bomb` (an `env_entity_maker` on the truck
  gun) makes each time the gun fires, thrown at speed 1200 from the
  muzzle. It is what the player shoots at the strider (HM-309).
- **State:** flying, exploded.
- **Changed by:** the truck gun's firing (`relay_shoot_gun`, below);
  physics; its blast.
- **Alone:** no: the gun is fired by one player, and the maker is map
  logic (map data: `relay_shoot_gun` fires `maker_bomb`); a client's game makes its own bomb only if the fire reaches it.
- **Need:** Shared, a player causes it (the shot); its flight and blast
  Shared, host decides (what it hits, as a grenade's blast). Chapters 4 to
  6's Question 13 covers a blast by the other player.
- **Built:** partly built: `item_` is in `SHARED` and `MOVING` and the
  maker in `CLIENT_REMOVE` (hlamp_world.lua), so only the host's game
  makes the bomb and every game sees it fly (HM-31, HM-32); the host's
  shot follows the gun's pump, a client's pump being a request (the
  gun's entry). Not built: the gun's aim follows only the host's hand
  (the gun's entry), and whether a client's copy of the bomb blows up
  where the host's does isn't tried (no chapter route reaches chapters 7
  to 11).

#### `phys_keepupright`

- **First in:** `a4_c17_parking_garage` (2), the truck gun's mount: one on
  `gun_arm` and one on `gun_base` (`attach1`, angular limit 0), both
  `prop_dynamic_override` parented to `aim_gun_yaw`.
- **State:** none of its own: it holds its prop level.
- **Changed by:** nothing: no input or output (map data).
- **Alone:** yes (map data: no input or output): each game's copy holds
  its own part of the gun level;
  where the gun points is the gun's (`point_aimat`, below).
- **Need:** Each game alone.
- **Built:** built: nothing to send.

#### `prop_welded_physics`

- **First in:** `a5_vault` (82): `firstcorridor_boards` (32 boards, bricks
  and pipes, `interactas=firstcorridor_boards_layer`) and
  `upsidedownapt_cutlery` (50, the upside-down kitchen's cutlery, motion
  off). Each is a set of props welded into one body until the map turns
  the weld off.
- **State:** welded or not; each piece's place.
- **Changed by:** map logic: `firstcorridor_looktrigger_relay` (a
  `trigger_look`, the player looking down the corridor) fires
  `firstcorridor_boards_relay`, which explodes the boards apart, pushes
  them (`firstcorridor_physics`, a `trigger_physics`) and turns the weld
  off and on four times over 15 s; `kitchen_cutlery_trigger` enables the
  cutlery's motion and its relays float it (`upsidedownapt_cutlery_phystrigger`)
  and weld and unweld it on timers, again 17 s later;
  `kitchen_cleanup_relay` removes it. A player's hands once free.
- **Alone:** no: the welds are turned by host-only relays on timers, and
  explosions and pushes make each game's pieces land differently (map
  data: the relays and their delays above).
- **Need:** Shared, host decides (the weld and the pushes); each piece as
  a prop once loose, Shared, a player causes it when held. See "Debris
  groups" below for who runs many at once.
- **Built:** not built: `prop_welded_physics` is not in `SHARED` (the
  `prop_physics` prefix doesn't take it, hlamp_world.lua), so the host's
  relays that blow it apart and turn its weld off and on reach no
  client's copy, and its pieces' places aren't sent.

#### `item_hlvr_prop_battery` `interactas=cellar_battery`

- **First in:** `a3_distillery` (3): `@barnacle_battery` (held by a
  barnacle), `@crank_battery` and `@clam_battery`, the cellar's batteries.
  `@crank_battery`'s pickup turns on `cellar_crank_battery_push` (a
  `trigger_push`) for 4 s; each `OnPlayerUse` saves once
  (`@autosave_bz.SaveDangerous`); each has a respawn trigger that kills it
  and makes it again when it falls out of reach.
- **State, Changed by:** as `item_hlvr_prop_battery`'s entry: where it is,
  held, in a power unit. The three power units each add one to
  `exit_counter` (battery or reviver heart); at 3 it unlocks the plug
  console's slide lever (below) and moves Jeff's wander areas.
- **Alone:** no: carried by one player; the push, saves, respawns and
  counter are host-only logic (map data).
- **Need:** Shared, a player causes it. The save is the host's (Question
  47).
- **Built:** built as `item_hlvr_prop_battery`'s entry: a shared item
  (`item_` in `SHARED`, HM-31), its slot a trigger in the host's game; the
  respawns are the host's templates (`point_template` in `CLIENT_REMOVE`)
  and the save the host's (HM-34). Not tried (no chapter route reaches
  chapters 7 to 11).

#### `item_hlvr_prop_battery` `interactas=introbattery`

- **First in:** `a4_c17_zoo`, once: `vet_battery`, in
  `template_vet_battery`, made when the player first walks into the vet
  building (a `trigger_once`) and made again by six fall triggers when it
  drops out of reach. It goes in power unit `295_469`.
- **State, Changed by, Alone, Need:** as `item_hlvr_prop_battery`'s entry.
  Alone: no, carried by one player, and its template and fall triggers
  are host-only logic (map data). Shared, a player causes it.
- **Built:** built as `interactas=cellar_battery` above. Not tried.

#### `prop_animinteractable` `model=combine_switch_slide`

- **First in:** `a3_distillery`, once: `plug_console_starter_lever`, the
  slide that starts the antlion plug console, locked until the three
  power units are filled (`exit_counter`).
- **State:** how far pulled; locked.
- **Changed by:** a player's hand. `OnCompletionB_Forward` fires
  `relay_plug_console_timer_starts`: a 26 s countdown with beeps that get
  faster; the plug's first stage; the first pull-twist handle unlocks
  4.2 s later. When the time runs out, `relay_plug_console_timer_ends`
  tears the arc lever out of the player's hand (`ForcePlayerRelease`) and
  `relay_plug_console_reset` puts every handle back.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the countdown and
  resets are host-only logic).
- **Need:** Shared, a player causes it; the countdown Shared, host decides.
- **Built:** built (HM-33, `prop_animinteractable`'s entry): a client's
  turn is a request and the host's position reaches every game; the
  countdown and resets run in the host's game. Two hands on one handle:
  no ownership yet (HM-240, open). Not tried with this model (no chapter
  route reaches chapters 7 to 11).
- **Question:** the console has four handles and a countdown, and two
  players can work them together, one pulling while the other twists.
  Chapters 4 to 6's Question 9 (two handles of one console) and Question
  22 cover it; nothing new to ask.

#### `prop_animinteractable` `model=combine_switch_pulltwist`

- **First in:** `a3_distillery` (2): `11578_2420_181_antlion_plug_crank_a`
  and `11578_2420_183_antlion_plug_crank_a`, the plug console's two
  pull-and-twist handles, locked until their turn in the countdown.
- **State:** how far pulled and twisted (five stops, A to E), locked.
- **Changed by:** a player's hand; the countdown's unlock relays. Each
  changes its own resistance as it goes, and at C locks itself, tears
  itself out of the hand (`ForcePlayerRelease`), moves the plug to its
  next stage and lights its console light. The first's C unlocks the
  second 4.2 s later; the second's C tests whether Jeff is locked in the
  freezer (`@branch_bz_locked_up`), which unlocks the arc lever.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the unlocks and
  stages are host-only logic).
- **Need:** Shared, a player causes it. As the slide above.
- **Built:** built, as the slide above. Not tried with this model.

#### `prop_animinteractable` `model=combine_switch_arclever`

- **First in:** `a3_distillery`, once: `antlion_plug_crank_c`, the plug
  console's last handle, locked until both twists are done and Jeff is
  shut in the freezer (or dead: `@branch_is_bz_dead_console_lock_check`).
- **State:** how far pulled (five stops), locked.
- **Changed by:** a player's hand. `OnCompletionC_Forward` fires
  `relay_open_the_plug`: the plug opens (the way into the antlion tunnels),
  the console locks, a dangerous autosave, Russell's line, the cave
  effects. The countdown running out releases and resets it.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; all its outputs are
  host-only logic).
- **Need:** Shared, a player causes it; the save the host's (Question 47).
- **Built:** built, as the slide above; the save is the host's (HM-34).
  Not tried with this model.

#### `prop_animinteractable` `model=industrial_freezer_door`

- **First in:** `a3_distillery` (3): `barricade_door` (the freezer where
  Jeff is trapped for the plug puzzle) and two more
  (`11578_2547_barricade_door`, `5628_2901_barricade_door`) wired the same
  way. Each has a `prop_dynamic` stand-in (`_broken`) for Jeff breaking
  out.
- **State:** how far shut; held by its hook; broken.
- **Changed by:** a player's hands; its hook (next); Jeff. Shut (A) arms
  the lock relay; past C it enables `trigger_bz_door_fling` (Jeff flings
  it open) and tests whether Jeff is inside. `bz_barricaded_listener`
  (door and hook shut with Jeff inside) locks Jeff in
  (`SetInLockIn`), blocks the nav and plays Alyx's relieved line;
  `barricade_break_relay` (Jeff breaking out) tears both handles from the
  hands, kills the door and plays the broken door's animation.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the listener, the
  fling trigger and the break are host-only logic).
- **Need:** Shared, a player causes it; whether Jeff is shut in Shared,
  host decides.
- **Built:** partly built: the door is built, as the slide above (HM-33);
  whether Jeff is shut in is the host's Jeff's, whose state isn't sent
  beyond his place (`npc_zombie_blind`'s entry). Not tried with this
  model.
- **Question (new):** a player shut in the freezer with Jeff: the door
  and its hook can be shut by one player while the other is still inside.
  Should the door wait until no player is inside, or is that the
  players' own lookout?

#### `prop_animinteractable` `model=industrial_freezer_door_hook`

- **First in:** `a3_distillery` (3): each freezer door's hook
  (`barricade_door_hook` and the two others).
- **State:** up or down; locked.
- **Changed by:** a player's hand. Down (A) fires the lock relay (the
  door held shut at its limit, the hook locked); up again unlocks the
  door. Taking hold unlocks it (`OnInteractStart`).
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry).
- **Need:** Shared, a player causes it. As the door above; Question 22
  for one player on the door and the other on the hook.
- **Built:** built, as the slide above (HM-33); two hands: HM-240, open.
  Not tried with this model.

#### `prop_animinteractable` `model=ladder_larry`

- **First in:** `a3_distillery`, once: `larry_ladder`, the ladder Larry
  kicks down from the catwalk. Locked until his scene
  (`vcd_larry_drop_01`) kicks it (`larry_kick`) and sets it partway.
- **State:** how far lowered; locked; done.
- **Changed by:** Larry's scene; then a player's hand. Pulled to C it is
  down: it tears itself from the hand, plays its sound, makes a noise
  Jeff hears (`noise_gen_larry_ladder`), drops the blocker at its top and
  turns its interaction off for good; past A, 2.25 s later, Larry is moved
  to the catwalk (`relay_larry_catwalk_prep`).
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the scene and relays
  are host-only logic).
- **Need:** Shared, a player causes it. Once down, both players climb it
  (`pull_larry_ladder_volume`); nothing turns the climbing off again, so
  chapters 4 to 6's Question 6 (the shaft ladder) doesn't come up.
- **Built:** built for the pull, as the slide above (HM-33); the climb
  volume is each game's own once its relay turns it on, as
  `trigger_traversal_modifier`'s entry. Not tried with this model.

#### `prop_animinteractable` `model=ladder_sliding`

- **First in:** `a3_distillery`, once: `cellar_ladder`, a sliding ladder
  pulled down into the cellar.
- **State:** up or down; done.
- **Changed by:** a player's hand. Down (A) enables `pull_ladder_volume`
  (a `trigger_traversal_modifier`: the climb), makes a noise Jeff hears
  (`noise_gen_drop_ladder`, 4), turns on its hand poses and turns its own
  interaction off.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry).
- **Need:** Shared, a player causes it; the noise as Jeff's hearing
  (HM-307).
- **Built:** partly built: the pull, as the slide above (HM-33). The
  noise reaches Jeff only through the host's game's generator, and a
  client's pull is replayed there (HM-33's state), so whether the
  generator fires there isn't tried (no chapter route reaches chapters 7
  to 11).
- Whether a client's player can climb the ladder once the host's game
  pulled it down is a person-only check.

#### `prop_animinteractable` `model=twohandlift_no_move_singlehand`

- **First in:** `a3_distillery`, once: `intro_rollup_door`, the
  Xen-crusted roll-up door at the chapter's start, lifted with one hand.
- **State:** how far up (stops A to F), the crust broken in stages.
- **Changed by:** a player's hand. Taking hold breaks the crust and
  clears Jeff's sounds; C to E break more crust and change its
  resistance; fully up (A) tears it from the hand, explodes the Xen growth
  (`template_door_xen_explode`), frees Jeff to move
  (`SetSuppressMovement 0`), starts his scene (`ss_relay`) and music, and
  opens his wander areas.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; all its outputs are
  host-only logic).
- **Need:** Shared, a player causes it.
- **Built:** built (HM-33, HM-118: the two-handed lift settles where its
  own outputs say in a client's copy). Not tried with this model.
- **Question:** one player's lift starts Jeff's first scene; Question 4
  (whose action moves a scene on) covers it.

#### `prop_animinteractable` `model=citizen_switch_slide`

- **First in:** `a4_c17_tanker_yard`, once: `plug_console_starter_lever`,
  the slide that runs the portable-toilet elevator (`@elevator_train`, a
  `func_tracktrain`).
- **State:** where pushed (B up, C down).
- **Changed by:** a player's hand. B sends the elevator up
  (`StartForward`, a dangerous save once); C sends it down and turns on
  `elev_trigger_player_inside`, whose touch parents the activator to the
  car (`!activator.SetAnchorParent`), starts it and turns teleport off for
  `!player`.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the car and its
  triggers are host-only logic).
- **Need:** Shared, a player causes it; the car Shared, host decides.
- **Built:** partly built: the slide, as the slide above (HM-33). The car
  is a `func_tracktrain`, listed but its moves aren't sent
  (`func_movelinear`'s entry), and its trigger anchors only the player
  it touches in that player's game (`trigger_once`'s entry: `!activator`
  outputs go to that player's game, HM-110); the teleport turned off for
  `!player` is the host's player's.
- **Question:** the car leaves when one player steps in; chapters 4 to 6's
  Question 5 (elevators that leave on one press) covers it, and Question 9
  the teleport turned off for "the player" only.

#### `prop_animinteractable` `model=combine_barrel_arm_winch`

- **First in:** `a4_c17_tanker_yard`, once: `bridge_crank`, the winch that
  swings the barrel arm over the waste pit as a bridge.
- **State:** how far wound; locked once done.
- **Changed by:** a player's hand. While held it drives
  `driven_bridge`'s animation and the machine's sounds; A makes the bridge
  solid (`drawbridge_brush`); B locks it and starts Alyx's concern timer.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the bridge follows
  the host's winch).
- **Need:** Shared, a player causes it; the bridge's swing Shared, host
  decides.
- **Built:** built for the winch (HM-33: its `Position` output drives
  `driven_bridge` in every game, as a wheel's drives its door); the
  bridge brush made solid is a `func_brush`, not shared (its entry). Not
  tried with this model.
- Whether the bridge's swing follows a client's winding smoothly in the
  client's game is a person-only check.

#### `prop_animinteractable` `model=desk_lever`

- **First in:** `a4_c17_water_tower` (2), both unnamed and springing back:
  one runs the chasm crane (`relay_chasm_crane_up`, `_down`, `_stop`, which
  move `mover_crane_2`; a second copy of each relay, enabled later, also
  breaks the walkway's crust), the other `mover_crane_1` (forward, back,
  stop).
- **State:** which way it is pushed (A, B or C).
- **Changed by:** a player's hand.
- **Alone:** no: worked by one player's hand (map data: its outputs; as
  `prop_animinteractable`'s entry; the relays and movers
  are host-only logic).
- **Need:** Shared, a player causes it; the cranes Shared, host decides.
  Question 22.
- **Built:** partly built: the lever, as the slide above (HM-33); the
  cranes are `func_movelinear`s whose inputs are story cues (HM-51,
  `func_movelinear`'s entry). It springs back (HM-118), so a held push is
  what counts: not tried with this model.

#### `prop_animinteractable` `model=combine_truck_gun01_interactable`

- **First in:** `a4_c17_parking_garage`, once: `combine_gun_interact`, the
  pump of the Combine truck gun used against the strider. The gun is aimed
  by a `point_grabbable` (`grab_gun`): two `point_aimat`s
  (`aim_gun`, `aim_gun_yaw`) turn it toward the hand holding it.
- **State:** how far pumped (A fires, B loads, C to E the load sounds);
  where the gun points; held or not.
- **Changed by:** a player's hands. Pumped to B loads it; back to A fires
  `relay_shoot_gun` (the bomb from `maker_bomb`, the flash, a shake and a
  haptic pulse on `!player`). Grabbing `grab_gun` the first time spawns the
  pit's manhacks 5 s later. In single-controller mode
  (`relay_single_controller_gun`, from the `accessibility` query) the pump
  is removed and a timer fires while the gun is held.
- **Alone:** no: aimed and fired by one player; every output is host-only
  logic (map data).
- **Need:** Shared, a player causes it (the aim and the shot); others see
  where it points.
- **Built:** partly built: the pump is shared as `prop_animinteractable`
  (HM-33), so a client's load and fire are requests the host replays.
  Not built: the aim. `grab_gun` is a `point_grabbable`, which HM-361
  shares as an aim (the yaw of the nearest `point_aimat` within 64 units),
  but the gun has two aimers (`aim_gun`, `aim_gun_yaw`) and a pitch, which
  that doesn't cover. Not tried (no chapter route reaches chapters 7 to
  11).
- **Question (new):** the gun turns toward `grab_gun`, which only a hand in
  that game can hold, so in the host's game it follows only the host's
  hand: a client's aim needs a new kind of request (a hand that steers a
  map entity). Question 22 covers two hands
  on it; Question 48 the single-controller mode chosen by one player.
- Whether a client can aim and fire it is a person-only check.

#### `prop_physics` `interactas=cellar_crank`

- **First in:** `a3_distillery`, once: `@tutorial_wheel_physics`, a loose
  crank wheel. Put on its shaft (`math_count_wheel_installment` hits 2),
  `@relay_installCrank` kills it and makes the working wheel from a
  template, with a save and Russell's line. `@trigger_crank_respawn` and
  eight more triggers kill it when it falls out of reach (it is made
  again).
- **State, Changed by:** as `prop_physics`'s entry: where it is, held,
  installed.
- **Alone:** no: carried by one player, and the install and respawns are
  host-only logic (map data).
- **Need:** Shared, a player causes it; the installed wheel as
  `prop_animinteractable`'s entry.
- **Built:** built: a shared prop (HM-31); the install, kill and
  respawns are the host's (`math_` in `SHARED`, `point_template` in
  `CLIENT_REMOVE`), sent as the prop's removal and the wheel's spawn
  (HM-32, HM-116: the template wiring). Not tried.

#### `prop_physics` `interactas=larry_ladder_crate`

- **First in:** `a3_distillery`, once: an unnamed plastic crate by Larry's
  ladder, asleep at start. No wiring (map data).
- **State, Changed by, Alone, Need:** as `prop_physics`'s entry. Alone:
  no, moved by one player's hands (map data: no wiring, so physics alone
  moves it). Shared, a player causes it.
- **Built:** built as `prop_physics`'s entry (HM-31).

#### `prop_physics` `interactas=crane_control`

- **First in:** `a4_c17_water_tower`, once: `lift_button_box`, a hanging
  hoist control with two buttons (`lift_button_up`, `_down`,
  `func_physical_button`), motion off until a `trigger_once` frees it.
- **State:** held or not; where it is; each button in or out.
- **Changed by:** a player's hand. Picked up (`OnPhysGunPickup`), both
  buttons unlock and their hand poses turn on; dropped, they lock again.
  A button pushed in runs `mover_crane_3` up or down; let out, it stops.
  The first pickup also frees `hidden_board`. In single-controller mode
  (`accessibility`) its motion is turned off and the buttons stay
  unlocked.
- **Alone:** no: held by one player, and the locks and the crane are
  host-only logic (map data).
- **Need:** Shared, a player causes it (the hold and the presses); the
  crane Shared, host decides.
- **Built:** partly built: the box is a shared prop (HM-31) and the
  buttons' presses are replayed (`PRESS` in hlamp_world.lua). Not built:
  a client's pickup fires `OnPhysGunPickup` only in its own game, so the
  host's buttons stay locked while a client holds the box (the box rides
  the client's avatar in the host's game, HM-31); the crane as
  `func_movelinear`'s entry.
- **Question:** the buttons work only while the box is held: may the
  other player press them while the first holds it? Question 22 (two
  hands on one control) and Question 48 (single-controller mode) cover
  it.
- Whether a client's finger can press a button the host's game unlocked
  is a person-only check.

#### `prop_physics` `interactas=hanging_pipe`

- **First in:** `a4_c17_water_tower`, once: `hanging_pipe`, a pipe hanging
  from the chasm crane on a `phys_ballsocket`, with chains parented to it.
  While it is inside its trigger the crane is stuck
  (`relay_chasm_crane_stuck`); moved out, it is free
  (`relay_chasm_crane_free`). Relays from two `trigger_once`s turn its
  motion on and off (with two hanging boards).
- **State:** where it hangs and swings; motion on or off.
- **Changed by:** a player's hands; the crane; the relays.
- **Alone:** no: pulled by one player, and it swings on a constraint
  (map data).
- **Need:** Shared, a player causes it (a tied prop, [Shared
  world](../systems/shared-world.md), "Physics props"); the stuck crane
  Shared, host decides.
- **Built:** built (HM-72, HM-79): a tied prop is never claimed, and a
  pull is sent as where it settled, which the host's trigger then sees;
  the crane's relays are the host's. Not tried.

#### `prop_physics` `interactas=falling_door`

- **First in:** `a4_c17_parking_garage`, once: `falling_cabinet_door`, a
  big cabinet door on a hinge, held up by two ropes. Its hand poses
  `Use` it. Calling the elevator (`relay_call_elevator`) fires
  `relay_close_falling_cabinet_door`: the ropes and blockers go, the door
  is killed and a fallen one made from a template, with player blockers,
  a shake and dust: the way back is shut.
- **State:** hanging, swung, fallen.
- **Changed by:** a player's hands (a swing on its hinge); the elevator
  call.
- **Alone:** no: swung by one player's hand, and the fall is host-only
  logic (map data).
- **Need:** Shared, a player causes it (a tied prop); the fall Shared,
  host decides.
- **Built:** partly built: the swing as a tied prop (HM-72, HM-79); the
  fall's kill and the template's fallen door are the host's and sent
  (HM-32). Not built: the shake (`env_shake`'s entry) and the player
  blockers if they are brushes (`func_brush`'s entry).
- **Question:** the fallen door shuts the way back when one player calls
  the elevator; Question 12 (a trigger that shuts the way back) covers it.

#### `prop_physics_override` `interactas=cabinet_door`

- **First in:** `a4_c17_parking_garage` (2): `electrical_cabinet_door_04`
  and `_07`, electrical cabinet doors on `phys_hinge_local` hinges, with
  hand poses and handles. Unbreakable (health 0), no wiring (map data).
- **State, Changed by, Alone, Need:** as
  `prop_physics_override` `carrytype_override=carry_type_1h_constrained`
  (chapters 4 to 6). Alone: no, a tied prop pulled by one player's hand
  (map data: its hinge, no wiring). Shared, a player causes it.
- **Built:** built (HM-72, HM-79): tied props are never claimed, and a
  pull is sent as where it settled.

#### `xen_foliage` `model=xen_v2_fungus`

- **First in:** `a3_distillery` (87), in nine patches; also `a4_c17_zoo`
  (7) and `a4_c17_water_tower` (5). Spore fungus: each patch has a
  `trigger_multiple` cough volume where `OnStartTouch` makes `!player`
  cough and starts `@timer_cough` (more coughs while inside). Coughing
  makes noise Jeff hears. Each fungus's `OnKilled` adds one to its patch's
  `_death_count`; when the whole patch is dead the cough volume is turned
  off.
- **State:** alive or killed; its patch's cough volume on or off.
- **Changed by:** a player killing it (`OnKilled`; the map doesn't say
  how, and what kills one is a person-only check); a player walking into
  its patch (the cough).
- **Alone:** no: killed by one player's shot, and the counter and the
  cough volume are host-only logic (map data).
- **Need:** the fungus Shared, a player causes it (the kill); the cough
  Per player (each player who walks in coughs, and Jeff hears them).
- **Built:** not built: `xen_` is not in `SHARED` (hlamp_world.lua), so
  a client's kill counts only in its own game and the host's patch
  counter never hears it. The cough volume is a `trigger_multiple` a
  client's touch fires in the host's game (HM-30), but its output makes
  `!player`, the host's player, cough, and no cough reaches the host's
  Jeff from a client.
- **Question:** the cough is aimed at `!player`, the host's player only:
  Question 2 covers it (should a client's player cough in the spores, and
  Jeff hear it? HM-307).
- How a cough sounds and feels to the player is a person-only check.

#### `item_item_crate` `itemclass=item_hlvr_clip_shotgun_multiple`

- **First in:** `a4_c17_water_tower`, once: a crate with a pack of
  shotgun shells (the map's other two crates hold SMG clips).
- **State, Changed by, Alone, Need:** as `item_item_crate`'s entry; only
  what drops is new. Alone: no, a hit or knock breaks it in one game
  ([chapter.md](chapter.md), "Looks, crates and the cardboard cage
  (HM-48)"). Shared, a player causes it (the break); what drops is the
  host's.
- **Built:** built (HM-48: `MAP_KEYS.crates` gives a client's crate the
  host's contents; the break as a prop's, HM-31).

#### Debris groups (`a4_c17_parking_garage`, `a5_vault`, `a5_ending`)

Physics props the map moves many at a time: floating up the garage's
beam, blown down the vault's corridors, levitated in the upside-down
apartment. Each group is props named alike, with an `interactas` naming
the group (map data: filters and relays pick them by name, not by
`interactas`).

- **State:** each prop's place and motion; spawned or not (most come from
  templates); asleep, motion off, woken.
- **Changed by:** map logic, many at once: templates spawning them,
  `Wake`, `EnableMotion`, `env_physexplosion`s and `trigger_physics`
  volumes pushing or floating them (`SetLinearForce`), welds; then a
  player's hands and shots on any one of them.
- **Alone:** no: they are spawned and pushed by host-only logic, several
  on timers and random picks (the garage's and the stairwell's are a
  `logic_case` `PickRandomShuffle`: host-only since HM-63, chapter.md
  "Random map logic (HM-63)"), and physics makes each game's land
  differently.
- **Need:** Shared, host decides (where they are), the host's game
  running them all; one a player holds, Shared, a player causes it (a
  prop claim). Who should run them: the host, since its relays push them
  and a prop belongs to the host until a player takes it ([Shared
  world](../systems/shared-world.md), "Physics props"). The vault's
  largest group is 168 props made at once, more than the 30-a-second
  budget can keep exact while they all move.
- **Built:** partly built: `prop_physics` is in `SHARED` and `MOVING`
  (hlamp_world.lua): the host's templates make them and a client makes
  the host's spawns (HM-32); the host's relays, `env_physexplosion`s and
  `trigger_physics` push them in the host's game (their entries), and
  their moves go out 10 a second, chosen by the budget (`Budget` in
  crates/net/src/props.rs); a held one is claimed (HM-31); the random
  pickers are the host's (HM-63, `RANDOM_LOGIC` for the garage and the
  vault). Not tried: whether a client's game keeps close while a hundred
  or more move at once (the Question; no chapter route reaches chapters 7
  to 11).
- **Question (new):** many props at once: send every prop of a group the
  host pushes, send only those near a player (the rest each game's own
  and allowed to differ), or send only where they come to rest? The
  garage's beam debris dies when touched, so it could be each game's own;
  the vault's are thrown at enemies, so they matter.

- `prop_physics_override` `interactas=ufo_beam_debris`
  (a4_c17_parking_garage): 14 concrete and junk props
  (`debris_ufo_beam_prop_01` to `_14`), one per template, spawned at random
  (`debris_ufo_beam_case`, from `debris_ufo_beam_timer`, while the counter
  is under 110) to float up the vault's beam with the player
  (`relay_enter_ufo_beam`). Each kills itself when woken (`OnAwakened`
  `!self.Kill`); kill triggers count them down. Need: Each game alone is
  enough (scenery that can't be kept), or Shared, host decides: the
  question above.
  **Built:** partly built, as the group; the pick (`debris_ufo_beam_case`,
  `debris_ufo_beam_timer`) is the host's (`RANDOM_LOGIC`), and the kill
  when woken runs in the host's game and is sent as the prop's removal.
- `prop_physics` `interactas=corridor2_objects` (a5_vault): 40 of the 45
  boards of the second corridor (`corridor2_boards1`, 27, and
  `corridor2_boards2`, 18), motion off and asleep at start.
  `corridor2_start_relay` (a `trigger_look` or a `trigger_once`) fires
  `corridor2_boards1_relay`: motion on, three rounds of explosions over
  15 s and two point `trigger_physics` pulling them; a pinned zombie
  is let go at 15 s. Need: Shared, host decides.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=corridorfight_firstarea_objects_layer`
  (a5_vault): 142 of the 168 props in
  `corridorfight_firstarea_objects_template`, spawned when a player walks
  onto the Combine catwalk (`combine_catwalk`, a `trigger_once`); once
  spawned, `corridorfight_firstarea_disturb_objects_relay` turns their
  motion on in a zero-g `trigger_physics` (force -15, then 0). The
  props of the corridor fight. Need: Shared, host decides; a held one
  Shared, a player causes it.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=debris1a` (a5_vault): 17 of the 18 props of
  one kind in `debris1_models_template`, made by `debris_shoot_in_relay`
  (the long corridor's start) 0.9 s after the second set, woken and shot
  in by `debris1_pushout_trigger`; `longcorridor_energyevent_relay`
  wakes them again and levitates them. Need: Shared, host decides.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=debris1b` (a5_vault): 16 of the 19 props of
  the second kind in the same template; as `debris1a`.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=debris2a` (a5_vault): 17 of the 18 props of
  one kind in `debris2_models_template`, made first by
  `debris_shoot_in_relay` and pushed in by `debris2_pushout_trigger`; as
  `debris1a`.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=debris2b` (a5_vault): 17 of the 20 props of
  the second kind in the same template; as `debris2a`.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=firstvista_debris` (a5_vault): 37 of the 70
  props of the first room's view (`firstroom_vista_debris_01` to `_03`,
  three templates), made 6 s after the map loads and again whenever their
  volume empties or 15 s later, floating in `trigger_physics` volumes;
  `firstroom_killvista_relay` (5 s after a `trigger_once`) kills them.
  Need: Each game alone is enough if no player can reach them, else
  Shared, host decides: whether a player can reach them is a person-only
  check.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=stairwell_objects` (a5_vault): 12 of 13
  props, one per template (`stairwell_object_1_template` to `_13`), picked
  at random (`stairwell_object_case` `PickRandomShuffle`, from
  `stairwell_object_timer`, on from the map's load) while fewer than 110
  are out, falling down the stairwell; kill triggers count them down.
  Need: as `ufo_beam_debris`.
  **Built:** partly built, as `ufo_beam_debris` (`stairwell_object_case`
  and `_timer` in `RANDOM_LOGIC`).
- `prop_physics` `interactas=updownapt_evac_objects` (a5_vault): 112
  props of the upside-down apartment (`updownapt_objects_kitchen_top`,
  `_bot`, living room, bedroom, `updownapt_ashtrays` and their breakable
  sets), asleep or motion off. `updownapt_evac_timer` explodes them loose
  and `updownapt_evac_wakeall_relay` wakes them all as gravity turns over
  (the `updownapt_evac_trigger*` `trigger_physics` volumes); the exit door
  opens 12.5 s later. Need: Shared, host decides; the room's event is
  HM-314's.
  **Built:** partly built, as the group.
- `prop_physics` `interactas=upsidedownapt_evac_objects` (a5_vault): 2
  unnamed props, asleep, no wiring (map data). Need: as `prop_physics`
  (Shared, a player causes it).
  **Built:** built as `prop_physics`'s entry (HM-31).
- `prop_physics_override` `interactas=corridor2_objects` (a5_vault): the
  other 5 of the second corridor's boards; as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=corridorfight_firstarea_objects_layer`
  (a5_vault): the other 26 of the corridor fight's props, 3 of them the
  large ones (`corridorfight_firstarea_objects_large`, woken, not
  motion-enabled); as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=debris1a` (a5_vault): the 18th
  prop of `debris1a`; as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=debris1b` (a5_vault): the other 3
  of `debris1b`; as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=debris2a` (a5_vault): the 18th
  prop of `debris2a`; as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=debris2b` (a5_vault): the other 3
  of `debris2b`; as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=firstvista_debris` (a5_vault): the
  other 33 of the first room's view; as the `prop_physics` ones.
  **Built:** partly built, as the group.
- `prop_physics_override` `interactas=innervault_ashtray` (a5_ending):
  one ashtray among the 25 props of `gmanvault_physobjects`, the objects
  of the G-Man's inner vault, with no input or output (map data). Need:
  as `prop_physics` (Shared, a player causes it); the room is HM-315's.
  **Built:** built as `prop_physics`'s entry (HM-31).

### Map logic and scripted machinery (HM-306)

The one logic class new in chapters 7 to 11. Chapters 1 to 3's and 4 to
6's entries for this kind still hold, rule 4 included: a client's game
doesn't run the story.

**Evidence used** for this kind, the two below and the triggers: the
seven maps' entity lumps, templates included (`tools/inventory.py`'s
reader, run on 2026-12-14), with the keys the reader can't name matched by
their hashes (`distancetoplayer`, `damagetype`, ...): "map data" below.
Where a map leaves a class's behaviour to the game's code, the names in
the game's `server.dll` (its inputs, outputs, fields and sound names) say
what it does; nothing beyond those names is read from it. A connection
whose output is written `//OnTimer` or `\\Position` is one the map's
makers switched off: it is kept in the map but never fires. No pair run
was needed: every *Alone* line below is decided by map data. *Built* is
marked by HM-316.

#### `math_remap`

- **First in:** `a3_distillery` (chapter 7), twice, both on hand-crank
  wheels (`prop_animinteractable`, the `hand_crank_wheel` model):
  `verticaldoor_wheel_remap` between `verticaldoor_wheel` and the
  warehouse door `@verticaldoor` (a `func_movelinear`), and
  `11478_6233_crankgate_wheel_remap` by the cellar's tutorial wheel and
  its shutter gate. Each maps 0 to 1 onto 0 to 1 (`in1`, `in2`, `out1`,
  `out2`), clamped (spawnflags 3): it passes the wheel's position on
  unchanged.
- **State:** none of its own: each `InValue` it gets goes straight out as
  `OutValue`.
- **Changed by:** the warehouse wheel's `Position` (`InValue`), each
  turn of it sending `SetPosition` to the door. The tutorial one is never
  fed: its wheel's `Position` output is switched off (`\\Position`), and
  the wheel moves its gate directly (`PositionInitialLimitsRemap` to
  `SetPosition`). So only one of the two does anything (map data).
- **Alone:** no: what feeds it is the wheel a player turns, and the door
  it moves is a mover (map data: the wheel's `Position` is its only
  input). In the turning player's game the wheel's outputs
  fire; in the other game the wheel is a copy (`prop_animinteractable`'s
  entry), so whether its `Position` fires there too, and moves that game's
  door a second time, decides whether the two doors agree.
- **Need:** Shared, a player causes it (the wheel's turn). The remap
  itself needs nothing sent: the door's place is what must be the same in
  every game, as `func_movelinear`'s entry says (Shared, host decides,
  from the wheel). Two players on the wheel: Question 22.
- **Built:** built: a wheel's turn is the host's state, replayed in every
  game with `SetCompletionValue` and the `Position` output that drives
  what it moves (HM-33, HM-47, hlamp_mechanisms.lua), so each game's
  remap moves its own door to the same place. Two hands on one wheel:
  HM-240, open. Not tried (no chapter route reaches chapters 7 to 11).

### Sound and effects (HM-306)

The effect classes new in chapters 7 to 11. Evidence as for map logic
above. `point_vort_energy` is listed here because the inventory sorts it
with the effects, but it is a thing a player takes from: its entry treats
it that way.

#### `hl_vr_environmental_interaction_volume`

- **First in:** `a4_c17_zoo` (chapter 8), once, unnamed, in the zoo's
  greenhouse exhibit (by `autosave_exhibit_c` and the 43
  `trigger_foliage_interaction`s below). Players only (spawnflags 4,097,
  the clients flag); on from the start; no inputs or outputs (map data).
  A code entity: its fields in `server.dll` are a test type, whether it
  is interacting, how many players touch it, the entities interacting with
  it, and a rate (`vr_environment_interaction_rate`), next to the
  physics layer `EnvironmentalInteractionLayer`. So it is the game's
  "a player is pushing through the plants" volume: what it changes is not
  in the map data, and is a look (plants bending round a body and hands)
  as far as the names show.
- **State:** the players touching it; the plants' response.
- **Changed by:** a player walking or reaching into it.
- **Alone:** no: each game's volume counts its own game's player only
  (map data: the clients flag), so the plants answer the player near them
  in that player's game and not in the other's. Nothing in it changes play
  (no outputs).
  - **Today:** each game for its own player. **Should be:** each game for
    every player near it, the other player's avatar included.
- **Need:** Each game alone, with the other player's avatar counted as a
  body in every game. Nothing needs sending: it holds no state another
  game uses. Chapters 4 to 6's Question 14 (Xen plants reacting to a
  player) covers whether one player's effect on plants must show in the
  other's game.
- **Built:** partly built: each game's volume counts only its own player
  (an avatar isn't a player to it), as `trigger_xen_foliage_interaction`'s
  entry; nothing needs sending.
- Whether plants bend round the other player's body in each game is a
  person-only check.

#### `env_tonemap_controller`

- **First in:** `a5_vault` (chapter 10), twice: `tonemap_controller` and
  an unnamed one nothing sends an input to. Both start at exposure 0.25 to
  2.
- **State:** the view's exposure: how bright the scene is to the player
  looking at it.
- **Changed by:** map logic, three flashes of white, each setting the
  exposure to a high value and back to 0.25 to 2: `firstcorridor_flash_relay`
  (16 for 0.3 s, with two lights on for 0.15 s), fired by the first
  corridor's `trigger_look` (`firstcorridor_looktrigger`) through
  `firstcorridor_looktrigger_relay`; the peeled corridor's door
  (`peeled_corridor_door`, `OnOpen`, once: 8, until a `trigger_once`
  behind it sets it back 1.5 s after a player walks in); and a
  `trigger_once` further on (8 for 1.1 s). All three are players-only
  volumes (spawnflags 4,097) (map data).
- **Alone:** no: every change comes from host-only logic (a look
  trigger, a `trigger_once`, a door's output in the host's game), so a
  client's view never flashes (map data; rule 4 disables a client's
  `trigger_once` and `trigger_look`).
- **Need:** Per player (the exposure is in the player's own headset), as
  `env_fade`: every player's view flashes when the host's logic fires it.
- **Built:** not built: not a cue (`CUE_CLASSES` in tools/storycues.py)
  and not in `SHARED`, so a client's view never flashes.
- **Question:** the first corridor's flash comes from a look: whose look
  starts it? Chapters 1 to 3's Question 4 (whose action moves a scene on)
  covers it, and Question 11 (a fade only for the players it concerns) the
  rest: should a flash reach a player who is elsewhere in the vault?
- How the flash looks to each player is a person-only check.

#### `game_text`

- **First in:** `a5_vault` (chapter 10), once: `snd_explo_txt`, the text
  "d2 explo" on screen channel 1, centred, held 1.2 s. A sound
  designer's marker: its only callers are three timers
  (`@snd_d20_explosion_timer`, `_02`, `_03`) whose outputs to it are
  switched off (`//OnTimer`), so it is never shown (map data).
- **State:** none in play.
- **Changed by:** nothing (map data).
- **Alone:** yes: nothing ever fires it, in any game (map data).
- **Need:** Each game alone (nothing to send). If a later map used it for
  real, it would be Per player (text on one player's screen).
- **Built:** built: nothing to send.

#### `point_vort_energy`

- **First in:** `a5_vault` (chapter 10), 57, each a glowing node
  (`vort_energy_node_tip`) the gloves pull vortigaunt energy from, once
  the gloves carry it ("The gravity gloves in the vault and the ending:
  vortigaunt energy" above). Each node has its own light and two relays,
  `*_enable` and `*_disable`; `*_disable` turns the light off and the
  node off.
- **State:** on (glowing, can be pulled) or off; for the two banks by
  the locks, how many nodes are left.
- **Changed by:**
  - a player's gloves pulling from it: `OnEnergyPulled` fires its own
    `*_disable`, so a node gives once;
  - two banks of 12 nodes by the two locks also count down
    (`lock1_energysource_counter` from 12, `lock2_energysource_counter`
    from 9); when a bank's count reaches 0, three (lock 1) or two (lock 2)
    of its nodes come back 3 to 6 s later at random (`logic_case`
    `PickRandomShuffle`, counter `Add`), so the supply there never runs
    out until the lock is broken and the bank's counter and case are
    killed (lock 1: `lock1a_lock1b_counter` full or
    `longcorridor_doors_1_relay`; lock 2: `5_3178_mug` breaking);
  - the long corridor: 21 nodes are turned on three at a time as the
    surprise attack's particle wave passes each `path_track`
    (`longcorridor_energysource_01` to `_07_activate_relay`);
  - a `trigger_once` by lock 1 turns that bank's 12 off 1 s after a player
    walks in (map data).
- **Alone:** no: a pull happens in the game of the player whose gloves
  pull it, and `OnEnergyPulled` fires there only; the corridor's wave,
  the banks' random refill and the trigger are host-only logic (a
  `path_track` on the host's train, a `logic_case`, rule 4's
  `trigger_once`). Map data shows no other link: the host's node knows
  nothing of a client's pull, and a client's node is never turned back on
  by the host's refill.
- **Need:** the node's on or off: Shared, a player causes it (the pull,
  checked by the host as any take); the refill and the corridor's
  switching on: Shared, host decides; the energy itself goes to the
  puller's gloves: Per player ("The gravity gloves in the vault ...").
- **Built:** not built: not in `SHARED` (hlamp_world.lua), so a pull
  turns the node off in the puller's game only, and the host's refill and
  the corridor's wave never turn a client's nodes on. Its `*_enable` and
  `*_disable` relays are listed (`logic_`), but a client's relays fire
  only from what reaches its game.
- **Question:** one node, two players: should a node one player drains
  be gone for both (first come, as a clip in chapters 1 to 3's Question
  26), or should every player get energy from it? If gone for both, the
  banks' refill (two or three nodes back) is shared between two players
  instead of one.
- How a pull looks to the other player (the beam to the node, the node
  going dark) is a person-only check.

### Triggers and player checks (HM-306)

The trigger classes new in chapters 7 to 11, and the two new hurt kinds.
Evidence as for map logic above, with chapters 1 to 3's "What 'the
player' means in the host's game": a volume with the "clients" flag
(spawnflags 1) and a check of "the player" see only their own game's
player. For each one: who sets it off today, and who should. Rule 4
disables only `trigger_once`, `trigger_multiple`, `trigger_look`,
`trigger_autosave` and `trigger_changelevel` in a client's game, and
removes `logic_autosave` and `logic_distance_autosave` (hlamp_world.lua's
`CLIENT_DISABLE` and `CLIENT_REMOVE`); every other class below runs in
every game.

#### `logic_distance_autosave`

- **First in:** `a3_distillery` (chapter 7), 3, all for Jeff:
  `@autosave_bz`, `@autosave_bz_short` and `@autosave_bz_far`. Each names
  Jeff (`targetentityname` `@blind_zombie`) and a distance
  (`distancetoplayer`: 128, 96 and 270 units), and has `checkcough` and
  `newlevelunit` set (map data). Its fields in `server.dll` (the distance
  to the player, the target, `CheckCough`, `DangerousTime`, a save think)
  say what it does: a save waits until Jeff is at least that far from the
  player, and not while the player is coughing in the spores (the
  player's cough suppression); `SaveDangerous(5)` keeps the save only if
  the player is still all right 5 s later, as `logic_autosave`'s does.
- **State:** a save waiting for Jeff to be far enough; it holds nothing a
  player sees.
- **Changed by:** `Save` (1) and `SaveDangerous` (18, mostly 5 s, one 8 s)
  from triggers (4 `trigger_once`, 2 `trigger_multiple` to the far one),
  relays (the freezer's power, the crank, the elevators, the plug and its
  console), the bread-bowl scene's end (`ss_breadbowl`), a
  `logic_branch` (`@b_bz_locked_in_freezer`), and the three batteries'
  `OnPlayerUse` (`@crank_battery`, `@clam_battery`, `@barnacle_battery`)
  (map data). The distance check reads Jeff's place and "the player",
  which is that game's own player.
- **Alone:** no. In the host's game it measures Jeff against the host's
  player only: a save can be taken while the client's player stands next
  to Jeff, or coughs. Most of its callers are host-only (rule 4's
  triggers, the story's relays), but the batteries' `OnPlayerUse` fires in
  the game of the player who takes one, so a client's copy would try a
  save of its own there (map data); HM-368 removes a client's copies
  (`CLIENT_REMOVE` in hlamp_world.lua).
- **Need:** Shared, host decides: the host's save is the checkpoint, as
  `logic_autosave`'s entry says. **Which player:** the save should wait
  until Jeff is far from every player, and no player is coughing; today
  it waits for the host's player only.
- **Built:** partly built: the host's save is the checkpoint (HM-34), and
  it waits for the host's player only. A client's game removes its copies
  at load (`CLIENT_REMOVE` in hlamp_world.lua, HM-368), so a battery taken
  by a client's player fires nothing there: checked by a quiet pair run on
  `a3_distillery` (the three are gone in the client's game, and its
  batteries' `OnPlayerUse` saved nothing there).
- **Question (new):** the distillery's saves wait until Jeff is far from
  "the player". With two players, should a save wait until Jeff is far
  from both (it may then not happen for a long time while one player is
  near him), or is the host's player enough (a load may then put the
  other player next to Jeff)? Chapters 1 to 3's Question 47 (what a
  checkpoint means for a player far away or mid-fight) is the general
  form; this is its sharpest case, and Jeff himself is HM-307's.

#### `trigger_foliage_interaction`

- **First in:** `a4_c17_zoo` (chapter 8), 43, all unnamed, in the
  greenhouse exhibit (with the interaction volume above). Players only
  (spawnflags 4,097); on from the start; no inputs or outputs (map data).
  A code entity: its names in `server.dll` are a touching think, a count
  of what touches it, a speed threshold and two delays
  (`foliage_interaction_sound_*`), and the sounds `Foliage.Interact` and
  `Foliage.Explosion`. So it plays rustling when something moves through
  the plants fast enough, and a burst of it on a blast: a sound, nothing
  else.
- **State:** who is inside and how fast they move; the rustle playing.
- **Changed by:** a player moving through it; an explosion in it.
- **Alone:** no: each game's trigger hears its own game's player only
  (map data: the clients flag), so a player's rustle plays in their own
  game, and the other player hears nothing when they push through the
  plants. Nothing in it changes play (no outputs).
  - **Today:** each game for its own player. **Should be:** each game for
    every player, the other's avatar included, so each hears the other
    in the plants.
- **Need:** Each game alone, with the other player's avatar counted in
  every game; nothing needs sending.
- **Built:** partly built: each game's trigger hears only its own player
  (an avatar isn't a player to it), as `trigger_xen_foliage_interaction`'s
  entry.
- Whether a player hears the other push through the greenhouse plants is
  a person-only check.

#### `trigger_hurt` `damagetype=64`

- **First in:** `a4_c17_tanker_yard` (chapter 9), once:
  `tripwire_room_hurt`, the trip-mine room's blast. Damage type 64 is
  blast in Source's damage bits. 500 damage (a kill), players only
  (spawnflags 4,097, no filter), off at start (map data).
- **State:** on or off.
- **Changed by:** `tripwire_room_relay`, fired when the room's oil drums
  or gas can break (`tripwire_room_oildrums`, `tripwire_room_gascan`,
  `OnBreak`): it turns the hurt on for 0.5 s, spawns the stairs
  (`stairs_template`), saves 2.5 s later and lets the barnacle hall's boxes
  move. Before that, breaking the hatch (`hatch_breakable`) turns on
  `trigger_filter_blast_damage`, a players-only `trigger_multiple` that
  gives `!activator` the damage filter `damage_filter_tripmine_room` (a
  `filter_damage_type` of type 64, with a second key set) while they stand
  in it and takes it off when they leave; the relay turns that trigger off
  1 s after the blast. Its output to clear `!player`'s filter is switched
  off (`\\OnTrigger`). So the blast is the room's trap, and the place
  under the hatch is the safe spot from it (map data).
- **Alone:** no, as `trigger_hurt`'s entry: each game hurts its own
  player, but what turns it on is the host's drums breaking and the
  host's relay (map data), so in a client's game it never turns on and a
  client's player in the room is never hurt by the blast. The safe spot is
  worse: in the host's game the filter goes to `!activator`, which for a
  client's player is its stand-in (HM-110), not the client's player in its
  own game.
  - **Who:** today the host's player only, with the host's player alone
    protected under the hatch. **Should be:** every player in the room is
    hurt by the blast in their own game, and every player in the safe spot
    is protected.
- **Need:** Per player (each game hurts its own player; each player's own
  damage filter); on or off: Shared, host decides (the blast follows the
  host's drums). The filter's on or off is per player, set by where each
  player stands: map logic that follows a player through a trigger is
  chapters 4 to 6's Question 7, and a blast by the other player Question
  13.
- **Built:** partly built: as `trigger_hurt`'s entry, each game hurts its
  own player, but the host's relay never turns on a client's copy, so a
  client's player isn't hurt; the drums' break is the host's (HM-72,
  `MAP_KEYS.damage`). The safe spot's filter is built: its
  `!activator` outputs are in `MAP_KEYS.triggers` for the tanker yard
  (hlamp_world.lua), so a client's player standing in it gets the filter
  in its own game (HM-110), but with no blast there it protects from
  nothing. Not tried (no chapter route reaches chapters 7 to 11).
- What a client's player feels of the room's blast (the explosion, the
  shake, whether they are hurt in or out of the safe spot) is a
  person-only check.

#### `trigger_hurt` `damagetype=1024`

- **First in:** `a4_c17_parking_garage` (chapter 10), once:
  `trigger_player_killed_by_strider`. Damage type 1024 is the energy beam
  in Source's damage bits: the strider's cannon. 200 damage, players only
  (spawnflags 4,097), off at start (map data).
- **State:** on or off (never turned off once on).
- **Changed by:** the strider's scripted shot at the "heli" spot, the
  place the volume covers: walking in (`trigger_player_entered_heli_activate_strider`,
  a `trigger_once`) starts the strider's scene there
  (`ss_strider_arena_heli_entered`); when the strider is down to a
  quarter of its health (`OnQuarterHealth`, once),
  `logic_relay_strider_heli_kill_player` plays its kill scene
  (`ss_strider_arena_heli_kill_player`), whose eighth script event fires
  `logic_relay_strider_heli_kill_player_shoot`: the hurt turns on and the
  cannon's blast effect spawns (`trigger_vfx_warp_cannon_blast`), once
  (map data).
- **Alone:** no, as `trigger_hurt`'s entry: each game hurts its own
  player, but the strider, its scene and the relay are the host's (map
  data), so in a client's game the hurt never turns on: a client's player
  in the spot is never hurt by the cannon. The scene's aim is "the player"
  of the host's game.
  - **Who:** today the host's player only. **Should be:** a player in the
    spot when the cannon fires, in their own game.
- **Need:** Per player (each game hurts its own player); on or off:
  Shared, host decides (from the strider's health, the host's).
- **Built:** partly built: as `trigger_hurt`'s entry: the strider's
  health is the host's (its entry), but the host's relay never turns on a
  client's copy, so the cannon hurts only the host's player.
- **Question:** the strider aims its kill shot at the player in the spot;
  with two players, at which one, and is a player outside it spared?
  Chapters 1 to 3's Question 1 (which player an enemy goes for) covers
  whom it aims at, and Question 46 (a death the map scripts) what follows;
  the strider is HM-309's.
- Whether the cannon's blast effect shows in a client's game is a
  person-only check.

### The player's own systems (HM-305)

What is new about the player's own state in chapters 7 to 11: weapons
taken away, the gloves' vortigaunt energy in the vault and the ending, and
new ways health is set. Each adds to the earlier batches' entries under
"The player's own systems", which still hold. Evidence as for "Things a
player touches" above (map data; the strip's keys read by their hashed
names, and both code entities' names from `server.dll`).

#### `point_hlvr_strip_player`

- **First in:** `a4_c17_parking_garage`, once: `playerstrip`; then
  `a5_vault` (`strip_player`) and `a5_ending` (two `strip_player`). A code
  entity with inputs `StripPlayer` and `StripPlayerQuiet` (no sound,
  `Inventory.StripWeapons` otherwise): the player's weapons leave the
  hands and holsters as physics items, flung at `ItemVelocity`, given
  physics after `EnablePhysicsDelay` and dissolved after
  `DissolveItemsDelay` (the garage's 40, 1 and 5 s; the vault's and the
  ending's 20, 1 and 3 s).
- **Fired by:** the garage: `relay_enter_ufo_beam` (a `trigger_once` as a
  player steps into the vault's beam), quiet, 5 s in, after health is set
  to 100. The vault: the airlock's light strips fully open
  (`airlock_lightstrips` `OnFullyOpen`), with sound, 2 s later, as health
  refills over 4 s. The ending: `innervault_unenergize_relay`,
  `energy_overload_relay` and `relay_advisor_dead`, quiet. The player has no
  weapons left by then, so what these take (anything in the hands) is a
  person-only check.
- **What it takes:** every weapon the player carries: pistol, shotgun and
  SMG, with their upgrades. The vault's kit (`equip_player`, fired at
  every load) has no weapons either: the gloves, wrist pockets and
  backpack, with the inventory off.
- **From whom:** "the player": it has no target key (map data), so it
  acts on its own game's player, and only the host's game runs the relay
  or door that fires it.
- **State:** the weapons a player has; the stripped items in flight
  before they dissolve.
- **Alone:** no: fired by host-only logic (a trigger, a door's output and
  relays, map data), so a client's player keeps their weapons.
- **Need:** Per player: every player loses their weapons at the same
  moment, each in their own game; the flung items are each game's own
  looks (they dissolve in 3 to 5 s).
- **Built:** not built: not in `SHARED` (tools/campaign.py prints it as
  `UNSHARED` for the garage, the vault and the ending), and what fires it
  runs in the host's game, so only the host's player is stripped; a
  client's player keeps their weapons.
- **Question (new):** whose weapons go: every player's when the host's
  logic fires (wherever they stand), or only a player inside the beam or
  airlock? Linked to Question 33 (equipping), the other way round.
- How the strip looks and sounds to a VR player, and what the other
  player sees of it, is a person-only check.

#### The gravity gloves in the vault and the ending: vortigaunt energy

- **First in:** `a5_vault`: `surpriseattack_particlewave_train_energytrigger`
  (a `trigger_multiple`) gives `!player` `GiveVortEnergy`: the gloves
  carry the vortigaunts' energy, which locks onto and pulls, knocks and
  sets fire to enemies (`vr_vort_energy_pull`, `_lock_beam`,
  `_knock_speed`, `_ignition_chance` in `server.dll`), from either hand.
  `point_vort_energy` (HM-306's entry) is where it comes from. In
  `a5_ending`: `GiveVortEnergyHint`, `GiveVortEnergyResidual` and
  `GiveVortEnergyOverload` from the scenes and relays of the G-Man's vault
  and the Advisor (each hand's overload stopped when that hand is posed:
  `left_hand_posed_and_energized_relay`, `right_..._relay`), stopped by
  `relay_gman_space`. The ending's last scene (`vcd_ending_eli`) sets
  Gordon's gloves (`SetGlovesGordon`) and fires `equip_ending` (no gloves,
  no weapons).
- **State:** each hand's energy: none, hint, residual, full, overload;
  its target.
- **Changed by:** the map (the inputs above, aimed at `!player`); the
  player's hands (aiming, pulling, firing it at a target).
- **Alone:** no: every input is aimed at `!player` from host-only triggers
  and scenes (map data), so a client's player gets none; and what it hits
  (an enemy pulled or set alight) is in one game only.
- **Need:** the energy Per player (every player's gloves); what it does
  to an enemy Shared, a player causes it (as a shot); others must see the
  energy on a player's hands and its beam.
- **Built:** not built: every input is aimed at `!player` from the host's
  triggers and scenes, so only the host's player gets the energy; nothing
  sends it to a client, and what a client's energy does to an enemy
  happens on its own copy (enemies are puppets there, HM-32) and isn't a
  request the addon knows.
- **Question:** does every player get the energy when the host's player
  walks into the trigger? Question 2 (outputs aimed at `!player`) and
  Question 33 (equipping) cover it.
- How the energy's pull and beam feel, and whether the other player sees
  them, is a person-only check.

#### Health, ammo, resin and upgrades

- **Health:** new ways the map sets it, all aimed at the player proxy
  (the host's player): `a4_c17_parking_garage` sets 20 at load (after the
  crash, `player_proxy_intro.SetPlayerHealth`) and 100 in the beam;
  `a5_vault` scales damage taken to 0.75 (`SetReceivedDamageScale`, a
  `trigger_once`) and refills health over 4 s at the airlock
  (`SetFullPlayerHealthOverTime`); `a5_ending` turns the HUD off.
  Alone: no: the beam's, the damage scale's and the airlock's come from a
  relay, a `trigger_once` and a door's output, host-only logic (map data),
  so only the host's player is set; the garage's 20 at load is a
  `logic_auto`'s, which each game runs at its own load. Need: Per player, every player. Question 45 (seeing each
  other's health) and Question 50 (difficulty) cover the rest.
- **Ammo:** nothing new: the three kinds as before, from crates (one with
  a shotgun pack, above), stations and pickups; seven
  `trigger_player_out_of_ammo`s in `a3_distillery`, `a4_c17_tanker_yard`
  and `a4_c17_water_tower` as before (random logic, chapter.md).
  Stripped weapons take their ammo with them.
- **Resin:** nothing new: found in the chapter 7 to 9 maps (35, 35, 21
  and 13 pickups), none from `a4_c17_parking_garage` on. Direct-start
  kits give 100, 115, 130 and 140 resin from `a3_distillery` to
  `a4_c17_water_tower`; the garage's keeps the count (-1).
- **Upgrades:** nothing new: the last three crafting stations, one each
  in `a4_c17_zoo`, `a4_c17_tanker_yard` and `a4_c17_water_tower`, as
  "Weapon upgrades first offered here" (chapters 4 to 6). None after
  them: the weapons are taken in chapter 10.
- **Direct starts:** `a3_distillery` to `a4_c17_parking_garage` give the
  full kit as chapters 4 to 6's `info_hlvr_equip_player`
  `rapidfire=true`; `a5_vault`'s `equip_player` fires at map spawn
  (`EquipNow`, on every arrival) with the gloves and no weapons;
  `a5_ending`'s `equip_ending` is fired by the last scene. Per player, as
  `info_hlvr_equip_player`'s entry.
- **Built:** partly built: as chapters 1 to 3's "Health, damage and
  healing" (fixed hits, RQ-32), "Ammo" and "Resin, crafting stations and
  weapon upgrades" (built, HM-43); the garage's health at load is each
  game's own `logic_auto`. Not built: the beam's health, the vault's
  damage scale and the airlock's refill reach only the host's player
  (aimed at the player proxy from the host's logic); the kits as
  `info_hlvr_equip_player`'s entry.

### Chapter 7 (HM-310)

Each one-off scripted event in `a3_distillery`, one line each: what starts
it and its Need. The wiring, the entities in each event (all 284 the
inventory's `SCRIPTED` lines name for this map) and the evidence for
*Alone* are in [campaign.md](campaign.md), "Chapter 7", "What co-op needs
here"; each class is covered by its entry above (chapters 1 to 3's, 4 to
6's or this batch's; Jeff is `npc_zombie_blind`'s). **Built** (HM-316) ends each
line. A question number is chapters 1 to 3's unless it says otherwise.
What kills the player here: Jeff (his reach, or a cough close to him), 5
headcrabs, 5 barnacles, 2 Xen bloaters (their entries); four door-smash
`trigger_hurt`s (on 0.25 s when Jeff tears a door off); the compactor's
crush (`trigger_compactor_hurt`); a fall in the tank room
(`trigger_hurt_tanker_room_catwalk_fall`); two unnamed `trigger_hurt`s at
-180 -880 112. The other fail states are blocks: the locked transition
door and the way back (its `trigger_changelevel` starts off and nothing
turns it on), Larry's ladder top, the roll-up door, the vertical door, the
elevator (power, then Jeff at the back of the car), the padlocked cellar
door, the crank gate, the Combine fences, the console (three batteries)
and the plug.

**`a3_distillery`**

- Start: from `a3_c17_processing_plant`, relative to
  `@landmark_processing_to_distillery`; one `info_player_start`; Jeff made
  deaf, held and gagged at 1 s. The level change Shared, host decides;
  Jeff Shared, host decides.
  **Built:** partly built: the level change is built (HM-34, HM-46,
  HM-90); Jeff and his holds as `npc_zombie_blind`'s entry (drawn as an
  ordinary zombie).
- Through the map: Russell's and Alyx's lines Per player (Question 43);
  hints Per player (Question 44); the Combine fences' sound sets Each game
  alone; the door smashes (Jeff or a blast tears a door off) Shared, host
  decides; the spores' cough timer Per player (Question 2); the batteries'
  respawn volumes as `interactas=cellar_battery`; out-of-ammo clips as
  `trigger_player_out_of_ammo` (a random pick); test relays: nothing fires
  them.
  **Built:** partly built: the lines are cues (HM-51), hints each game's
  own, the fences' sounds each game's own; the door smashes follow the
  host's Jeff and relays (the doors as their entries; the four smash
  `trigger_hurt`s turn on in the host's game only, `trigger_hurt`'s
  entry); the cough timer isn't built (`xen_foliage`
  `model=xen_v2_fungus`'s entry); the batteries as
  `interactas=cellar_battery`; out of ammo as
  `trigger_player_out_of_ammo`'s entry (partly).
- The vista line: a look. Per player.
  **Built:** built: a client's look is a request (HM-48,
  `MAP_KEYS.looks`) and the line a cue (HM-51).
- Larry and the barnacle: a place or a look starts his talk; the
  player's weapon out (`@player_proxy`) picks his next line; a shot kills
  the barnacle and he drops and kicks his ladder down. Shared, host
  decides; Questions 3, 4. **Question (new):** whose weapon counts for
  Larry's check?
  **Built:** partly built: the places and looks are requests (HM-30,
  HM-48), Larry is a scene kind (`generic_actor`, HM-120) and his scenes
  and lines cues (HM-51), the barnacle as its entry; the weapon check
  reads `@player_proxy`, the host's player, so a client's drawn weapon
  doesn't count.
- Larry's ladder and the catwalk: a player pulls the ladder; a place (a
  player on the catwalk) starts the bottle scene; a gunshot switches it;
  Jeff wakes (`relay_bz_showtime`). Shared, host decides; the ladder
  Shared, a player causes it (Question 22); Question 7.
  **Built:** partly built: the ladder as `prop_animinteractable`
  `model=ladder_larry` (built), the catwalk's trigger counts any player
  (HM-30), the scenes are cues (HM-51); the gunshot switch is a
  `logic_gameevent_listener` that hears only the host's player's shots
  (its entry); Jeff wakes as his entry.
- Larry's cough talk, Alyx's replies, the hat lines and the cough nags: a
  place, a look or a cut-short teleport; the player's covered mouth, hat
  (random line within a kind) and cough pick the lines. Shared, host
  decides; the cough Per player. **Question (new):** whose mouth, hat and
  cough count?
  **Built:** partly built: the triggers and looks count any player
  (HM-30, HM-48) and the scenes are cues (HM-51); the covered mouth, the
  hat and the cough are read from the host's player only, so a client's
  hat and cough pick nothing.
- The ledge bottle: a door closing or a place. Shared, host decides.
  **Built:** built: the door and the place are the host's (HM-30) and
  the bottle a shared prop (HM-31). Not tried.
- The roll-up door and Jeff's headcrab (`ss_breadbowl`): two hands lift
  it. The door Shared, a player causes it (Question 22); the scene
  Shared, host decides; Question 4.
  **Built:** partly built: the door as `prop_animinteractable`
  `model=twohandlift_no_move_singlehand` (built); the scene as
  `scripted_sequence`'s entry, with Jeff drawn as an ordinary zombie
  (his entry).
- The drop to the basement: a place; Jeff remade below if still above; a
  clip shuts the way back. Shared, host decides; Questions 7, 12.
  **Built:** partly built: the trigger counts any player (HM-30) and
  Jeff's remake is the host's maker's (his entry); the clip that shuts
  the way back is a brush nothing shares if it is a `func_brush` (its
  entry).
- The freezer and the vertical door: the wheel's turns (each a noise),
  the freezer door and hook shut with Jeff inside lock him in, opening
  either lets him break out. The wheel and door Shared, a player causes
  it (Questions 21, 22); the breakout Shared, host decides; HM-305's
  freezer question.
  **Built:** partly built: the wheel, door and hook are built
  (`math_remap`'s and the freezer door's entries); each turn's noise and
  the lock-in follow the host's Jeff, who hears only the host's game
  (his entry).
- The elevator's arrival, the power cut and the wire puzzle: a button
  press calls the car, which jams; the power goes; wires in the paths open
  the doors and send Jeff into the car. The car and doors Shared, host
  decides (`func_tracktrain`); the press and wires Shared, a player causes
  it; the flashlight Per player.
  **Built:** partly built: the press is replayed (`PRESS`), the wires'
  paths are the host's (HM-33), the doors the host's (HM-30); the car's
  moves aren't sent (`func_tracktrain`, `func_movelinear`'s entry); the
  flashlight is each player's own.
- The ride with Jeff: the inside button, taken once Jeff is at the back;
  flickers, fades, blasts and timers (random); at 13.3 s a
  `trigger_teleport` moves whoever is in the lower car to the upper one
  and Jeff is remade there; he kills a headcrab and the doors open. The
  teleport Shared, host decides (Questions 9, 10; chapters 4 to 6's
  Question 5); the fades Per player (Question 11); the rest Shared, host
  decides.
  **Built:** partly built: the button and the timers' random picks are
  the host's (`PRESS`, `RANDOM_LOGIC` for `a3_distillery`), the fades
  are cues (HM-51), and the `trigger_teleport` is turned on as a cue,
  each game moving its own player (its entry); not built: the car's ride
  (`func_tracktrain`, `func_movelinear`'s entry), so a client's car isn't
  where the host's is, and the flickers' lights (not shared).
- The falling planks: a place; Jeff breaks the door after. Shared, host
  decides.
  **Built:** built: the trigger counts any player (HM-30) and the planks
  are shared props (HM-31); the door as Jeff's entry. Not tried.
- The cheeky headcrab: a look or a place; crate blasts, bottles, the
  escapee with a bottle on its head (a second look); Jeff runs to the
  cellar. Shared, host decides; Question 4.
  **Built:** partly built: looks and places are requests (HM-30, HM-48),
  the headcrab as its entry (with its scripted pose, HM-55), the bottles
  and crates shared props (HM-31); the blasts' flashes as
  `env_explosion`'s entry (not built); Jeff as his entry.
- The cellar door and the crank: a shot at the padlock; the crank fitted
  and turned raises the gate. Shared, a player causes it (Question 22);
  the gate Shared, host decides.
  **Built:** built: the padlock's break is the host's (HM-72,
  `MAP_KEYS.damage`), the crank as `interactas=cellar_crank` and the
  gate as `math_remap`'s entry. Not tried.
- The power units: a battery or a reviver's heart in a unit; three
  batteries unlock the console. Shared, a player causes it; chapters 4 to
  6's Question 8.
  **Built:** partly built: the batteries as `interactas=cellar_battery`
  (built); a reviver's heart isn't shared (`prop_reviver_heart`,
  chapters 4 to 6).
- The compactor: its lever shuts Jeff in; its button squashes him (or runs
  empty); a look at his body makes the player cough. Shared, a player
  causes it; his death Shared, host decides; the crush Per player,
  decided by the host. **Question (new):** should the compactor wait
  until no player is inside?
  **Built:** partly built: the lever and button are shared (HM-33,
  `PRESS`) and Jeff's death is the host's remake (his entry); the crush
  is the host's `trigger_hurt` only (its entry), and the look that makes
  a player cough reaches the host's player only (`!player`).
- Larry's goodbye: a place, once Jeff is shut in or squashed. Shared,
  host decides; Question 13.
  **Built:** built: the trigger counts any player (HM-30) and the scene
  is a cue (HM-51), with Larry a scene kind (HM-120).
- Jeff's breakout into the control room: the console's lever, 5 s later.
  Shared, host decides.
  **Built:** partly built: the lever is shared (HM-33); the breakout as
  Jeff's entry.
- The plug console: the lever starts a 26 s countdown whose beeps Jeff and
  the flowers hear; two pull-twist handles and an arc lever open the plug,
  or the console resets. The handles Shared, a player causes it (chapters
  4 to 6's Question 9, Question 22); the countdown and the plug Shared,
  host decides. **Question (new):** keep 26 s with two players?
  **Built:** built for the handles and the lever (HM-33,
  `prop_animinteractable` `model=combine_switch_slide` and the others
  above); the countdown runs in the host's game; its beeps reach Jeff
  and the flowers in the host's game only (their entries).
- End: a trigger under the plug closes it behind 9 s later; the level
  change to `a4_c17_zoo` (`landmark_tunnel`) is on from load and reached
  only through the plug. Shared, host decides; Question 12.
  **Built:** built: the trigger counts any player (HM-30) and the level
  change is built (HM-34, HM-46, HM-90).

### Chapter 8 (HM-311)

Each one-off scripted event in `a4_c17_zoo`, one line each: what starts it
and its Need. The wiring, the entities in each event (all 101 the
inventory's `SCRIPTED` lines name for this map) and the evidence for
*Alone* are in [campaign.md](campaign.md), "Chapter 8", "What co-op needs
here"; each class is covered by its entry above (the antlions, their
makers and destinations and the floor turrets are HM-308's). **Built** (HM-316)
ends each line. A question number is chapters 1 to 3's unless it says
otherwise. What kills the player here: the enemies (antlions, 13 zombies,
4 headcrabs and a poison headcrab, 8 barnacles, a captain, a charger and
two grunts, the captain's manhacks, 9 Xen bloaters, 2 grenade plants; their
entries), four trip mines (two armed by the health trap's wire, two by the
vertical door) and the grenade booby trap; no `trigger_hurt`, no fall
kill. The other fail states are blocks: the way back (its
`trigger_changelevel` starts off and nothing turns it on), the vet
building's power door, the health trap's door, the hidden room's padlock,
the vertical door, and the Combine fence across the way out. Many outputs
here name entities the map doesn't have (the antlion portals, the
background walker prefabs, `antlion_water_tower`, a second storage
zombie): they do nothing in either game.

**`a4_c17_zoo`**

- Start: from `a3_distillery`, relative to `landmark_tunnel`; three
  `info_player_start`s (one flagged); the flashlight on. The level change
  Shared, host decides.
  **Built:** built: the level change (HM-34, HM-46, HM-90); the
  flashlight is each player's own.
- Through the map: Russell's, Eli's and Alyx's lines Per player (Question
  43); hints Per player (Question 44); the music, the Combine radio's
  random static and the wire sparks (random timers) Each game alone; the
  flashlight Per player (Question 31); the two achievements Per player;
  test relays: nothing fires them.
  **Built:** partly built: the lines and music are cues (HM-51), hints
  each game's own, the static and sparks' random timers the host's
  (`RANDOM_LOGIC` for `a4_c17_zoo`; the sparks are particles, not
  shared, `info_particle_system`'s entry); achievements each player's
  own.
- The vodka bottles: a place; the player's wrist pockets or a carried
  bottle pick Russell's line. Per player. **Question (new):** whose
  pockets count for the line?
  **Built:** partly built: the trigger counts any player (HM-30) and the
  line is a cue (HM-51), but the pockets checked are the host's
  player's.
- The vet building's power door: a battery (or a heart) in the power unit,
  then the switch; the gate opens and the lights come on. The battery and
  switch Shared, a player causes it (chapters 4 to 6's Question 8); the
  door and lights Shared, host decides.
  **Built:** partly built: the battery and switch are shared
  (`interactas=introbattery`, HM-33), the gate the host's (HM-30); the
  heart isn't shared (`prop_reviver_heart`); the lights as
  `light_omni`'s entry.
- The crafting station: a player's hands. As its entry; Question 30.
  **Built:** built: as `prop_hlvr_crafting_station`'s entry (each
  player's own, HM-33, HM-43).
- The stunt man: a place; the turrets switch on, an antlion leaps through
  the gallery glass and is shot. Shared, host decides (`npc_turret_floor`).
  **Built:** partly built: the trigger counts any player (HM-30); the
  turrets and the antlion aren't puppets of the host's
  (`npc_turret_floor`'s and `npc_antlion`'s entries); the glass as
  `func_breakable`, `func_shatterglass`'s entry.
- The gallery and the first arena's set-up: places make bodies and the
  feeding zombie. Shared, host decides (Question 20).
  **Built:** partly built: places count any player (HM-30) and the
  bodies and the feeding zombie are the host's templates and enemies
  (HM-32, `npc_zombie`'s entry).
- The feeding area: a place or a hit starts the zombie's scene; the
  hidden headcrab's schedule. Shared, host decides; Question 2.
  **Built:** partly built: the zombie's scene and the headcrab's
  schedule are the host's (HM-55), a client's hit a request (HM-53);
  `!player` relationships follow the host's player (Question 2).
- The turret and the antlion actor: a place; tipping a turret ends it.
  Shared, host decides; the tip Shared, a player causes it.
  **Built:** not built: the turret and the antlion aren't puppets of the
  host's, and a client's tip stays in its own game (their entries).
- The first antlion fight: places; the ground burst, three termite mounds
  after a death and a place, background walkers until 5 deaths. Shared,
  host decides; a client's kill counts on the host's counters.
  **Built:** partly built: places count any player (HM-30), the makers
  and counters are the host's (`npc_template_maker` in `CLIENT_REMOVE`),
  and deaths are the host's; the antlions themselves aren't puppets
  (`npc_antlion`'s entry), so a client fights its own copies.
- The reptile house: a two-handed lift makes a poison headcrab, a Combine
  zombie and the skylight runners; a look starts a crawler (its maker
  names nothing). The lift Shared, a player causes it (Question 22); the
  rest Shared, host decides.
  **Built:** partly built: the lift is built
  (`model=twohandlift_no_move_singlehand`), the headcrab and zombie as
  their entries (HM-94, HM-32); the look is a request (HM-48); the
  skylight antlions as `npc_antlion`'s entry.
- The worker hall's barnacles: a place drops seven tongues over 3 s; the
  hall's lift drops the mannequins. Shared, host decides (Question 41);
  the lift Shared, a player causes it.
  **Built:** partly built: the trigger counts any player (HM-30) and the
  barnacles as their entry (each game's own AI); the lift is built
  (HM-33).
- The greenhouse's zombies: places and hits wake five zombies and the
  subway-sign zombie; a mask is parented on; the gorilla's glass and line.
  Shared, host decides; Question 2; the line Per player.
  **Built:** partly built: places and hits as requests (HM-30, HM-53),
  the zombies as their entry (HM-32), the parented mask as
  `prop_dynamic`'s entry (a parent set by map logic isn't sent); the
  glass as `func_breakable`, `func_shatterglass`'s entry; the line is a cue (HM-51).
- The aquarium headcrab: a look plays the headcrab's jump at the glass
  and Alyx's line. The headcrab Shared, host decides; the line Per
  player. **Question (new):** a scare one player's look starts: for both,
  or for the one who looked?
  **Built:** partly built: the look is a request (HM-48), the headcrab's
  jump its scripted pose (HM-55), the line a cue (HM-51).
- The Combine and the antlions: a place makes the platform's captain and
  grunt and endless fodder antlions; a place, a death, a sighting or a
  blast turns them on the player. Shared, host decides; Questions 1, 2.
  **Built:** partly built: the captain and grunt as their kinds (HM-96),
  the fodder as `npc_antlion`'s entry; what turns them on the player
  follows the host's player (Questions 1, 2).
- The canal waves: a place starts wave 1, 3 deaths wave 2, 5 deaths a
  save. Shared, host decides.
  **Built:** partly built: places and counters are the host's (HM-30)
  and the save the host's (HM-34); the antlions as their entry.
- The van: hits flinch and break its parts; a hand on the wheel sounds the
  horn. Shared, a player causes it; the parts Shared, host decides.
  **Built:** partly built: a client's hits are requests where the parts
  are wired to damage (HM-72, `MAP_KEYS.damage`); the horn and the
  parts' looks as their classes' entries. Not tried (no chapter route
  reaches chapters 7 to 11).
- The health trap: a wire arms two trip mines and wakes a zombie that
  walks into them (after a look or 6 s), another wire opens the door.
  The wire Shared, a player causes it; the mines, door and zombie Shared,
  host decides (chapters 4 to 6's Question 12). **Question (new):** whose
  look sends the zombie walking?
  **Built:** partly built: the wires' paths are the host's (HM-33), the
  door the host's (HM-30), the mines the host's
  (`item_hlvr_weapon_tripmine`, chapters 4 to 6); the zombie as its
  entry. The look as a request (HM-48).
- The hidden room: places, a look or a hit wake the caged zombie; a shot
  padlock opens the door. The padlock Shared, a player causes it; the
  rest Shared, host decides.
  **Built:** built: the padlock's break is the host's (HM-72), the
  places and look requests (HM-30, HM-48), the zombie as its entry. Not
  tried.
- The second arena and Eli's line: places, a crawling antlion's death
  (Eli's line and a save), skylight runners; the booby trap goes off when
  the resin is picked up first. Shared, host decides; the pickups Shared,
  a player causes it. **Question (new):** the booby trap with two players,
  and whom its grenade hurts (Question 42)?
  **Built:** partly built: places, the counter and the save are the
  host's (HM-30, HM-34), the line a cue (HM-51); the resin pickup is
  each player's own (HM-43), so the booby trap fires on the host's
  pickup only (not tried); the antlions as their entry.
- The storage building's wire puzzle: wires open ports, sparks (random),
  the floor drain's look and the doors; the cough volumes. The wires
  Shared, a player causes it (Question 29); what they open Shared, host
  decides; the sparks Each game alone; the cough Per player.
  **Built:** partly built: the wires and what they open are the host's
  (HM-33, HM-30), the look a request (HM-48); the sparks are particles
  (`info_particle_system`'s entry); the cough as the fungus entry (not
  built).
- The floor drain headcrab: a look, once a wire is powered; it climbs out
  of the pipe. Shared, host decides.
  **Built:** built: the look is a request (HM-48) and the headcrab and
  its climb the host's (HM-32, HM-55). Not tried.
- The vertical door: a wire opens it (headcrabs and the storage zombies'
  trigger after it); unpowered it closes. Shared, host decides
  (`func_door`).
  **Built:** built: `func_door`'s entry (HM-30) and the wire path
  (HM-33). Not tried.
- The storage zombies and the cough: the player's cough (`@player_proxy`
  `OnPlayerCoughed`), a gunshot, places or hits wake them and, once in,
  alert the Combine. Shared, host decides; the cough Per player.
  **Question (new):** should a client's player's cough wake the host's
  zombies and alert the Combine (chapter 7's cough question)?
  **Built:** partly built: places and hits as requests, the zombies as
  their entry; the gunshot is a `logic_gameevent_listener` (the host's
  player's shots only), and `OnPlayerCoughed` is the host's player's
  (`@player_proxy`): a client's cough and shot wake nothing.
- The surprise zombie: a place, a hit or its stand's hinge. Shared, host
  decides.
  **Built:** built: the place and hit are requests (HM-30, HM-53), the
  hinge a tied prop (HM-72, HM-79). Not tried.
- The shield panel: wire path 11, then the switch pulled back; the fence
  powers down 4 s later and a save. The switch Shared, a player causes it
  (Question 22); the fence Shared, host decides.
  **Built:** built: the path and switch are shared (HM-33), the fence
  the host's (HM-92, `MAP_KEYS.fences`), the save the host's (HM-34).
  Not tried.
- The Combine squad: with the shield down and the door open, a place
  makes a charger and a grunt on patrol; a sighting, a hit, a shot or a
  cough sends them at the player. Shared, host decides; Questions 1, 2.
  **Built:** partly built: the charger and grunt as their kinds (HM-96);
  a sighting, shot or cough follows the host's player (Questions 1, 2;
  the cough as above).
- End: past the fence, the level change to `a4_c17_tanker_yard`
  (`@landmark_alley1`), on from load; nothing else must be true. Shared,
  host decides; Question 12. A second level change (to this map) starts
  off and nothing turns it on.
  **Built:** built: the level change (HM-34, HM-46, HM-90).
- Checks only a person can make here (for HM-316's list): with a VR
  headset, carry a distillery bottle in a wrist pocket into the tunnel and
  hear Russell's vodka line; lift the reptile house's two-handed lift and
  see the poison headcrab and the skylight runners appear; look at the
  aquarium's headcrab and see it jump at the glass; arm the health trap's
  wire and watch whether the zombie walks into the mines; stand in the
  storage building's spores until you cough, and see the zombies (and,
  once they are in, the Combine) come for you.

### Chapter 9 (HM-312)

Each one-off scripted event in `a4_c17_tanker_yard`, one line each: what
starts it and its Need. The wiring, the entities in each event (all 281 the
inventory's `SCRIPTED` lines name for this map) and the evidence for
*Alone* are in [campaign.md](campaign.md), "Chapter 9", "What co-op needs
here"; each class is covered by its entry above (the antlions, their makers,
destinations, sequences and spitters are HM-308's; the winch, the
elevator's slide and the trip-mine room's blast have their own entries).
**Built** (HM-316) ends each line. A question number is chapters 1 to 3's unless
it says otherwise. What kills the player here: the enemies (59 antlions
placed and 50 makers, four of them spitters, 4 zombies, 6 barnacles, 7
grunts, the suppressor and the captain, a Xen bloater; their entries), the
captain's grenade, the trip-mine room's drums, gas can, mines and its
0.5 s blast, three `trigger_hurt`s on the drops in the scientist's
building, and two on the toilet elevator (under it, and leaving it while it
moves). The other fail states are blocks: the Combine gate, the brick wall,
the waste pit before the bridge, the Combine door to the crafting station,
the tanker yard's backtrack blocker and the wire puzzle door. Many outputs
here name entities the map doesn't have (the antlion portals, the skylight
antlions, the scenes' `@player_speak_radio`, the vault's SOS lights, a third
depot soldier): they do nothing in either game. One correction to the
`citizen_switch_slide` entry: in this map the elevator's
`!player.EnableTeleport` calls are commented out, so teleport is never
turned off.

**`a4_c17_tanker_yard`**

- Start: from `a4_c17_zoo`, relative to `@landmark_alley1`; two
  `info_player_start`s (one flagged, with the equip kit). The level change
  Shared, host decides. The way back to the zoo is on from load.
  **Built:** built: the level change (HM-34, HM-46, HM-90).
- Through the map: Alyx's radio lines Per player (Question 43); no scene
  silences her (its target names nothing); hints Per player (Question
  44); the music Each game alone; the flashlight Per player (Question 31);
  the 19 breakable boards Shared, a player causes it (their pick is
  random: chapter.md, the host's game picks); the
  cars' and the van's parts Shared, a player causes it (hits counted);
  out-of-ammo clips random as before (Question 51); test relays: nothing
  fires them. **Question (new):** should a client's game switch its own
  visibility boxes by its own player's place?
  **Built:** partly built: the lines and music are cues (HM-51), hints
  and the flashlight each player's own; the boards' break-or-fall picks
  are the host's (HM-63, `RANDOM_LOGIC` for `a4_c17_tanker_yard`, with
  the boards' damage as `feed`); the cars' and van's parts as
  damage-wired props (HM-72); out of ammo as
  `trigger_player_out_of_ammo`'s entry. The visibility boxes switch by
  each game's own logic (not shared).
- The gate and the gantry soldier: a place; he presses the button and the
  gate shuts; a shot, a hit or the gate trigger starts the fight. Shared,
  host decides; Questions 1, 2.
  **Built:** partly built: the place counts any player (HM-30), the
  soldier is the grunt's kind (HM-96) and his scripted press the host's
  (HM-55), the gate the host's (HM-30); what starts the fight follows
  the host's player where it is a sighting (Question 2).
- The switch box: the instant hack, then a hand pose on the button opens
  the gate. Shared, a player causes it (Questions 23, 29); the gate Shared,
  host decides.
  **Built:** partly built: the hack is shared (HM-33); the button's hand
  pose is a `prop_handpose`, which nothing shares (its entry), so a
  client's press opens the gate in its own game only.
- The falling cables and the vault: the soldier's death, then a look or a
  place; timed relays move the vault and wake the antlions. Shared, host
  decides (Question 13); the lines Per player.
  **Built:** partly built: the soldier's death and the look or place are
  the host's or requests (HM-32, HM-48, HM-30), the lines cues (HM-51);
  the vault's and the cables' moves as their movers' entries
  (`func_movelinear`'s: a `func_tracktrain`'s or `func_rotating`'s moves
  aren't sent); the antlions as their entry.
- The background antlions (the distant mound, the walkers): the cable's
  relay; makers. Shared, host decides. The building eater's sequence has
  no actor and never plays.
  **Built:** not built: the makers are the host's (`CLIENT_REMOVE`), but
  the walkers aren't puppets (`npc_antlion`'s entry). The building
  eater's sequence never plays, in any game.
- The antlion alley: places, then deaths on counters bring the second
  wave and end it. Shared, host decides; a client's kill counts on the
  host's counters (Question 2).
  **Built:** partly built: places and counters are the host's (HM-30);
  the antlions as their entry.
- The alley's Combine (a grunt and the suppressor): a place. Shared, host
  decides (chapters 4 to 6's Question 4).
  **Built:** partly built: the place counts any player (HM-30); the
  grunt and the suppressor as their kinds (chapters 4 to 6's entries:
  the sweep not built).
- The garage's barnacles and cone zombie: places, hits, a pickup, hands in
  a trigger. Shared, host decides (Question 41).
  **Built:** partly built: places and hits are requests (HM-30, HM-53),
  the pickup a shared item (HM-31), the barnacles and zombie as their
  entries; hands in a trigger count only the host's player's (a hand
  isn't an avatar the trigger sees: not tried).
- The eavesdropping (four radio scenes): looks, places and the scenes'
  ends. Shared, host decides (Question 13).
  **Built:** built: looks and places are requests (HM-30, HM-48) and the
  radio scenes cues (HM-51). Not tried.
- The window scientist and the footsteps: a place or a look. Shared, host
  decides; the footsteps' sounds Each game alone once started.
  **Built:** built: the place or look is a request (HM-30, HM-48), the
  scientist a scene kind where he is an `npc_furniture` or
  `generic_actor` (HM-120), the footsteps' sounds cues (HM-51). Not
  tried.
- The scientist's scene and the advisor's screens: a place, then a look;
  the player can't attack until it ends. Shared, host decides (Question
  13). **Question (new):** should every player be stopped from attacking
  during the scene, and may a client's shot hit the scientist or the
  screens?
  **Built:** partly built: the place and look are requests and the scene
  a cue (HM-30, HM-48, HM-51); the attack block is set on the host's
  player only (aimed at the player), and the screens as `func_monitor`'s
  entry (not built where map logic switches them).
- The grunt's patrol, the scanner, the captain and the brick wall: the
  scene's end or a timer; the soldier's path; a random bullseye every 4 to
  7 s; the captain's grenade breaks the wall. Shared, host decides (random
  logic: the host picks); Questions 1, 2, 42. **Question (new):** may a
  client's player break the wall's way out before the grenade does?
  **Built:** partly built: the scene's end and the timers are the
  host's, the random bullseye picks the host's (`RANDOM_LOGIC`), the
  grunt and captain as their kinds (HM-96, the captain's entry); the
  wall's break is the host's if it is a damage-wired breakable (HM-72,
  `MAP_KEYS.damage`): not tried.
- The lift shaft out: places move the teleport magnet down; Alyx's line.
  The magnets Per player, moved by the host's player (chapters 4 to 6's
  Question 7).
  **Built:** not built: the magnets are moved by the host's logic and
  are each game's own (`info_teleport_magnet` in the traversal triggers'
  entry), so a client's magnets stay where its map started them; Alyx's
  line is a cue (HM-51).
- The roof antlions: a look, a death count or a place. Shared, host
  decides.
  **Built:** partly built: the look, count and place are the host's or
  requests (HM-30, HM-48); the antlions as their entry.
- The antlion lab: the juicers loop from load, Each game alone; looks play
  Alyx's line, Per player.
  **Built:** built: the juicers' loops are each game's own, the looks
  requests (HM-48) and the line a cue (HM-51). Not tried.
- The lockers: one hack opens a locker and makes its items. Shared, a
  player causes it (Questions 26, 29); the other starts open.
  **Built:** built: the hack is shared (HM-33) and the items the host's
  spawns (HM-32). Not tried.
- The courtyard, the window antlions and the walkway zombie: places, spit
  on the player, deaths. Shared, host decides; the spit's
  `OnPlayerHitBySpit` is the host's player's (Question 2).
  **Built:** partly built: places and deaths are the host's (HM-30,
  HM-32); the antlions and their spit as their entry (not puppets);
  `OnPlayerHitBySpit` is the host's player's (Question 2); the walkway
  zombie as its entry.
- The canal spitter: a place; its death brings a second. Shared, host
  decides.
  **Built:** partly built: the place counts any player (HM-30); the
  spitter as `npc_antlion`'s entry.
- The barrel crew: a place, or a player starting to heal at one health
  station; shots or a sighting turn them to fight. Shared, host decides
  (Questions 1, 2). **Question (new):** should a client's player healing
  at that station bring the barrel crew?
  **Built:** partly built: the soldiers as their kinds (HM-96); the
  healing start is the host's player's (the station's output fires in
  the healing player's game), so a client's healing brings nothing (not
  tried).
- The barrel arm bridge: a player's hand on the winch; Alyx's concern and
  crowbar lines on timers. As the winch's entry; the lines Per player.
  **Built:** built for the winch (`prop_animinteractable`
  `model=combine_barrel_arm_winch`'s entry); the timers are the host's
  and the lines cues (HM-51).
- The trip-mine room: shooting a drum, the can or a mine; the hatch's
  safe spot; the stairs and zombies after. As `trigger_hurt`
  `damagetype=64`'s entry; chapters 4 to 6's Question 12; Question 46.
  **Built:** partly built: as `trigger_hurt` `damagetype=64`'s entry;
  the drums, can and mines break as the host's (HM-72), the stairs are
  the host's template (HM-32).
- The power unit and the crafting station door: a battery or a heart in
  the unit. Shared, a player causes it (chapters 4 to 6's Question 8); the
  door Shared, host decides.
  **Built:** partly built: a battery as `item_hlvr_prop_battery`'s entry
  (built), the door the host's (HM-30); the heart isn't shared
  (`prop_reviver_heart`'s entry).
- The crafting station: a player's hands. As its entry; Question 30.
  **Built:** built: as `prop_hlvr_crafting_station`'s entry.
- The toilet elevator: the slide, a player stepping in, the bloater
  bursting in the toilet. As the slide's entry: the car Shared, host
  decides; its two hurts kill a player under it or off it (chapters 4 to
  6's Question 5; Question 10); the bloater chapters 4 to 6's Question 13.
  **Built:** partly built: as `prop_animinteractable`
  `model=citizen_switch_slide`'s entry: the car's ride isn't sent and
  its hurts turn on in the host's game only (`trigger_hurt`'s entry);
  the bloater as `xen_foliage_bloater`'s entry (not built).
- The tanker yard arena: places and death counters bring the waves, the
  spitters, the wall walkers and the flying antlion, and end them. Shared,
  host decides; a client's kill counts on the host's counters (Questions
  1, 2).
  **Built:** partly built: places and death counters are the host's
  (HM-30); the antlions as their entry (not puppets).
- The depot Combine: the arena relay, then a player's place moves them in
  and back. Shared, host decides (chapters 4 to 6's Question 7).
  **Built:** partly built: the relay and the place are the host's or
  requests (HM-30); the soldiers as their kinds (HM-96).
- The dropships: a place; a fixed fly-by. Shared, host decides.
  **Built:** partly built: the place counts any player (HM-30); the
  fly-by as `npc_furniture`'s entry (chapter 1's flybys still don't play
  right in a client's game, HM-184, open).
- The wire puzzle door: three locks powered at once open the door; the
  achievement. Shared, a player causes it (Questions 28, 29); the door
  Shared, host decides; the achievement Per player.
  **Built:** built: three paths' power is the host's (HM-33), the door
  the host's (HM-30); the achievement is each player's own. Not tried.
- End: past the door, the level change to `a4_c17_water_tower`
  (`landmark_antlions_3`), on from load; only the wire puzzle must be
  done first. Shared, host decides; Question 12.
  **Built:** built: the level change (HM-34, HM-46, HM-90).
- Checks only a person can make here (for HM-316's list): with a VR
  headset, watch the vault move off after the cables fall and see whether
  both players see it at the same place; sit through the scientist's scene
  and try to shoot; ride the toilet elevator with the bloater still in it;
  solve the wire puzzle and see the door open for both; heal at the
  waste dump's health station before the barrel crew comes and see if
  they appear.

### Chapter 10 (HM-313, HM-314)

Each one-off scripted event in `a4_c17_water_tower` (HM-313), one line
each: what starts it and its Need. The wiring, the entities in each event
(all 116 the inventory's `SCRIPTED` lines name for this map) and the
evidence for *Alone* are in [campaign.md](campaign.md), "Chapter 10",
"What co-op needs here (HM-313: the water tower)"; each class is covered
by its entry above (the antlions, their makers and the floor turrets are
HM-308's; the soldiers HM-309's; the console, the desk levers, the hoist
control and the hanging pipe have their own entries). **Built** (HM-316) ends
each line. A question number is chapters 1 to 3's unless it says
otherwise. What kills the player here: the enemies (5 antlions, two of
them spitters; 5 zombies; a headcrab; 4 barnacles; 14 Combine soldiers;
8 manhacks; their entries), grenades, falls, a `trigger_hurt` under the
starting pit and `pit_hurt` in the substation building (once). The other
fail states are blocks: the chasm's two hanging blockers and its player
clip, `antlion_clip` until the spitters die, two padlocked doors,
`fence_blocker`, the broken vent's clip, the platform door behind the
console, and three Combine fences that never go down (nothing fires their
relays). Many outputs here name entities the map doesn't have (the
zombie fence and seat prefabs, `zombie_sublevel_01`, the fungus death
counters, three Combine templates, two schedules, `topside_combat_save_counter`,
`worldent`, the vault's `vault_nova`): they do nothing in either game. Two
topside counters never fill (6 of 9 and 3 of 4 soldiers feed them), so
their save and Alyx's `water_tower_post_combat` never come; the bucket
spitters' makers are never turned on and their templates are empty.

**`a4_c17_water_tower`**

- Start: from `a4_c17_tanker_yard`, relative to `landmark_antlions_3`;
  three `info_player_start`s (one flagged, with the equip kit). The level
  change Shared, host decides. The way back starts off and nothing turns
  it on.
  **Built:** built: the level change (HM-34, HM-46, HM-90).
- Through the map: Alyx's radio lines Per player (Question 43); hints Per
  player (Question 44); the music Each game alone; the 60 breakable
  boards Shared, a player causes it (their pick is random: chapter.md,
  the host's game picks); the vans' parts and the trucks' windows Shared,
  a player causes it (hits counted); the horns Shared, a player causes it;
  out-of-ammo clips random as before (Question 51); test relays: nothing
  fires them.
  **Built:** partly built: the lines and music are cues (HM-51), hints
  each game's own; the boards' picks are the host's (HM-63,
  `RANDOM_LOGIC` for `a4_c17_water_tower`); the parts and windows as
  damage-wired props and breakables (HM-72); the horns are cues only if
  they are sound events (HM-51): not tried; out of ammo as
  `trigger_player_out_of_ammo`'s entry.
- The pit's turrets and antlion actors: a place; a tipped turret ends its
  show; a place removes them. Shared, host decides; a tipped turret
  Shared, a player causes it (Question 19).
  **Built:** not built: places count any player (HM-30), but the turrets
  and antlions aren't puppets and a client's tip stays in its own game
  (`npc_turret_floor`'s and `npc_antlion`'s entries).
- The sub level's bodies and zombies: places and hits. Shared, host
  decides; bodies Question 20; the wake-ups aim at `!player` (Question 2).
  **Built:** partly built: places and hits are requests (HM-30, HM-53)
  and the zombies as their entry (HM-32); bodies as `prop_ragdoll`'s
  entry; `!player` wake-ups follow the host's player.
- The play-dead zombies, the spores and the cough: a cough, a gunshot, a
  hit or a place wakes them; a place walks them off and removes them.
  Shared, host decides; the cough Per player; the gunshot listener hears
  the host's player only; chapter 8's new question (a client's cough).
  **Built:** partly built: places and hits as requests, the zombies as
  their entry; the cough is the host's player's and the gunshot listener
  hears the host's player only (the fungus entry,
  `logic_gameevent_listener`'s entry).
- The sub level's lockers, doors and items: a shot padlock, hit grates,
  the locker's hack, the crafting station. Shared, a player causes it
  (Questions 26, 29, 30); the doors Shared, host decides.
  **Built:** built: the padlock and grates are the host's breaks
  (HM-72), the hack shared (HM-33), the items the host's spawns (HM-32),
  the station each player's own. Not tried.
- The crowbar line: a place or two deaths. Per player (Question 43).
  **Built:** built: the place and deaths are the host's (HM-30) and the
  line a cue (HM-51).
- The chasm's cranes, the hanging pipe and the desk levers: a player's
  hands on two levers, the hoist control and the pipe; places freeze and
  free the hanging things. The controls Shared, a player causes it
  (Questions 22, 48); the cranes and blockers Shared, host decides (tied
  props); the box's forced drop aims at `!player` (Question 2).
  **Built:** partly built: the levers, the pipe and the box as their
  entries (`model=desk_lever`, `interactas=hanging_pipe`,
  `interactas=crane_control`); the cranes as `func_movelinear`'s entry;
  the box's forced drop aims at the host's player.
- The chasm's spitters: the first blocker lifted; two makers and mound
  sequences; their deaths save and drop `antlion_clip`. Shared, host
  decides (Questions 1, 2).
  **Built:** partly built: the blocker is a tied prop (HM-72, HM-79),
  the makers the host's, the save the host's (HM-34); the spitters as
  `npc_antlion`'s entry; `antlion_clip` as the host's spawn (HM-32).
- The topside entrance (the captain and the grunt): a place; scripted
  entrances looking at `!player`. Shared, host decides (Question 2).
  **Built:** partly built: the place counts any player (HM-30), the
  captain and grunt as their kinds with their scripted entrances
  (HM-55); their look follows the host's player.
- The antlion and Combine fight: a player opening a door; a fixed grenade
  kill. Shared, host decides (Question 42).
  **Built:** partly built: the door is the host's (HM-30), the soldiers
  as their kinds; the grenade kill as "A grunt's grenade"; the antlions
  as their entry.
- The topside Combine: places, deaths, a shot padlock. Shared, host
  decides (Questions 1, 2); the padlock Shared, a player causes it.
  **Question (new):** `trigger_combine_go_defensive` turns every soldier
  defensive while a player is in it, and back when any player steps out:
  should it hold while any player is still inside?
  **Built:** partly built: places and deaths are the host's (HM-30), the
  padlock the host's break (HM-72), the soldiers as their kinds;
  `trigger_combine_go_defensive` is a `trigger_multiple` whose touches
  the host counts, so a client's player in it counts there (HM-30), but
  its end-touch follows the host's copy (not tried).
- The water tower's foot: a place; bodies, a tied syringe, the silo's
  hanging barricade, the achievement. The syringe Shared, a player causes
  it (Question 26); the barricade Shared, host decides; the achievement
  Per player.
  **Built:** partly built: the place counts any player (HM-30), the
  syringe a tied item (HM-72, HM-79), the barricade the host's; bodies
  as `prop_ragdoll`'s entry; the achievement each player's own.
- The water tower's climb (manhacks, the falling step, the suppressor,
  the grunt and the captain): places. Shared, host decides (Questions 1,
  39); the step Shared, host decides (a tied prop).
  **Built:** partly built: places count any player (HM-30), the
  manhacks, suppressor, grunt and captain as their kinds (HM-95, HM-96);
  the step a tied prop (HM-72, HM-79).
- The substation building: places and a soldier's health bring the
  soldiers and manhacks; `pit_hurt`. Shared, host decides.
  **Built:** partly built: places and the soldier's health are the
  host's (HM-30, HM-32), the soldiers and manhacks as their kinds;
  `pit_hurt` as `trigger_hurt`'s entry.
- The tractor beam console and docking: a player's hands on the console
  and its levers; timers. As its entry: each lever Shared, a player
  causes it; the vault, gangway, door and lights Shared, host decides;
  chapters 4 to 6's Question 5 (the door shuts behind whoever started
  it); Question 22; the hand trigger the host's player's only (Question
  2). The look at the falling vault never fires.
  **Built:** not built: the console and its levers aren't shared
  (`hlvr_vault_tractor_beam_console`'s entry), so a client's pull docks
  nothing; the vault's and gangway's moves as their movers' entries; the
  hand trigger is the host's player's.
- The vault's crash: the fourth lever; fixed timers. Shared, host decides
  (a big moving thing both see in step); the sounds Each game alone once
  started; the fade Per player, by the host's cue (Question 11); the
  teleport into the level change moves only the host's player (Question
  9).
  **Built:** partly built: the timers are the host's and the sounds and
  fade cues (HM-51); the vault's fall as its movers' entries (a
  `func_tracktrain`'s or a `prop_dynamic`'s sequence isn't sent); the
  teleport moves only the host's player (`point_teleport`'s entry:
  RQ-31, open).
- End: the crash's teleport 31 s after the fourth lever puts the host's
  player in `changelevel_antlions_to_strider` (to `a4_c17_parking_garage`,
  `landmark_antlions_to_strider`), which takes everyone. Shared, host
  decides.
  **Built:** built: the level change takes everyone once the host's
  player is in it (HM-34, HM-46, HM-90).
- Checks only a person can make here (for HM-316's list): with a VR
  headset, work the chasm's hoist control and desk levers as a client and
  see whether the cranes, the pipe and the blockers move the same in both
  games; tip a pit turret as a client; walk into the spores as a client
  and see whether the play-dead zombies get up; pull the console's levers
  as a client; watch the vault's crash from both players and see that
  both arrive in the parking garage together.

Each one-off scripted event in `a4_c17_parking_garage` (HM-314), one line
each: what starts it and its Need. The wiring, the entities in each event
(all 270 the inventory's `SCRIPTED` lines name for this map) and the
evidence for *Alone* are in [campaign.md](campaign.md), "Chapter 10",
"What co-op needs here (HM-314: the parking garage)"; each class is
covered by its entry above (the strider, the truck gun, its shield, the
falling cabinet door, the kill volume, the beam's debris and the weapon
strip have their own). What kills the player here: the enemies (14
Combine soldiers: 3 captains, 8 grunts, 2 suppressors and a charger; the
strider; a headcrab and a black headcrab; their entries), grenades, the
strider's gun, the fire its kick leaves and its kill shot at the truck
(200), falls (the arena's pit: 100 fall damage), `elevator_hurt` (1000
crush, riding with the car until it rises) and 23 fires (10 burn a hit,
at most 20; one off until the kick). The other fail states are blocks:
the call button locked until the winch runs, the boarded opening's
teleport clip, the fallen cabinet door, the elevator's clips, the one-way
drop into the arena, the clip behind the truck, the beam's clips. Many
outputs here name entities the map doesn't have (`prefab_bridge`,
`trigger_send_strider_to_arena`, `trigger_player_hurt_by_warp_cannon`,
`template_pit_manhacks`, `counter_spawn_squad_02`, the six
`apartment_soldier_*`, `prefab_eli_screen`, `combine_spawn_pit_dazed`,
`cs_intro_underground_01` and two black headcrabs, `template_ammo_zombie_*`,
the suppressor's relationships and bullseye, and the strider's eight in
its entry): they do nothing in either game. So the car park's count of 8
deaths changes only the music, and no manhacks come when the truck gun is
grabbed (correcting the gun's entry above).

**`a4_c17_parking_garage`**

- Start: from `a4_c17_water_tower`, relative to
  `landmark_antlions_to_strider`; two `info_player_start`s (one flagged,
  with the equip kit). Health set to 20 at load, Per player (the health
  entry). The level change Shared, host decides. The way back starts off
  and nothing turns it on.
  **Built:** built: the level change (HM-34, HM-46, HM-90); the health
  of 20 is each game's own `logic_auto` (the health entry).
- Through the map: Alyx's radio lines Per player (Question 43); hints Per
  player (Question 44); the music and the Overwatch lines Each game alone;
  the 6 breakable boards Shared, a player causes it (random pick:
  chapter.md, the host's game picks); the cars' and the van's parts
  Shared, a player causes it (hits counted); the 11 horns Shared, a player
  causes it; the sparks' and dust's random timers the host's game only,
  Shared, host decides or Each game alone (they change nothing else); test
  relays: nothing fires them.
  **Built:** partly built: the lines, music and Overwatch lines are cues
  (HM-51), hints each game's own; the boards' picks and the sparks' and
  dust's timers are the host's (`RANDOM_LOGIC` for
  `a4_c17_parking_garage`); the parts as damage-wired props (HM-72); the
  horns are cues only if they are sound events (HM-51): not tried.
- The wreck and the way down (falling rubble, the bodies removed): a
  place. Shared, host decides (Question 20).
  **Built:** partly built: the place counts any player (HM-30), the
  rubble as shared props (HM-31); bodies removed as `prop_ragdoll`'s
  entry.
- The pipe room's soldier: a place, a shot, a blast, a hit. Shared, host
  decides (Question 2).
  **Built:** partly built: the soldier as the grunt's kind (HM-96);
  places and hits as requests (HM-30, HM-53); a blast counts only in the
  host's game.
- The basement's headcrabs, locker and items: places, the locker's hack.
  The headcrabs Shared, host decides; the locker and items Shared, a
  player causes it (Questions 26, 29).
  **Built:** built: places count any player (HM-30), the headcrabs as
  their entries, the hack shared (HM-33), the items the host's spawns
  (HM-32). Not tried.
- The soldiers at the downed strider: places, a blast, a grenade, combat;
  their deaths turn on the look at the strider. Shared, host decides
  (Questions 1, 2); the look the host's player's only (Question 2).
  **Built:** partly built: the soldiers as their kinds (HM-96, HM-113
  for the grenades); the look at the strider is a request (HM-48) once
  its trigger is on in the host's game; the strider as its entry.
- The wire puzzles, the sliding ladder and the winch switch: a player's
  hands. Shared, a player causes it; sparks and lights Shared, host
  decides.
  **Built:** partly built: the paths are the host's (HM-33), the ladder
  and switch as `prop_animinteractable`'s entries (built); sparks as
  `info_particle_system`'s entry, lights as `light_omni`'s.
- The elevator call (the car down, the cabinet door falls, the strider
  wakes): a player's hand on the button. The car and door Shared, host
  decides (chapters 4 to 6's Question 5; Question 12); the achievement
  Per player.
  **Built:** partly built: the button is replayed (`PRESS`), the cabinet
  door as `interactas=falling_door`'s entry; the car's moves aren't sent
  (`func_movelinear`'s entry); the strider as its entry; the achievement
  each player's own.
- The elevator ride (the strider pins it): the button in the car. Shared,
  host decides (chapters 4 to 6's Question 5; Question 10 for a player
  left below); the car's anchor on `!activator` Per player (Question 9).
  **Built:** not built: the car's ride isn't sent and its anchor on
  `!activator` reaches the touching player's game only (HM-110), so a
  client's car isn't known to carry its player; `elevator_hurt` as
  `trigger_hurt`'s entry.
- The strider's chase through the garage (twitches, the bathroom wall,
  the pillar): places. Shared, host decides (the strider's entry;
  chapters 4 to 6's Question 7).
  **Built:** not built: the places count any player (HM-30), but the
  strider's scenes aren't sent (`npc_strider`'s entry).
- The garage's soldiers (the investigation with its officer, the car
  park with its suppressor and charger, the apartment's three): places, a
  look, damage, combat, deaths. Shared, host decides (Questions 1, 2).
  **Built:** partly built: the soldiers as their kinds (HM-96 and the
  captain's, charger's and suppressor's entries); places, the look and
  damage as requests (HM-30, HM-48, HM-53).
- The two-hand lift, the bridge and the strider's exit: a player's hands
  on the lift. The lift Shared, a player causes it (Question 22); the
  rest Shared, host decides.
  **Built:** partly built: the lift is built
  (`model=twohandlift_no_move_singlehand`); the bridge as its mover's
  entry and the strider's exit as `npc_strider`'s entry (not built).
- The arena (the drop, the upper deck, the rock and the kick's fire):
  places. Shared, host decides; the one-way drop Question 12 and chapters
  4 to 6's Question 7.
  **Built:** partly built: places count any player (HM-30); the kick's
  fire and the rock as the strider's entry (not built); the one-way
  drop's clips as `func_brush`'s entry.
- The truck gun (the cab, the gun, single-controller mode): a player's
  place and hands. As the gun's entry (Questions 22, 48); the cab Shared,
  host decides. **Question:** the cab opens when any player steps out of
  `trigger_truck_cab`, with the other still inside: as the water tower's
  new question (`trigger_combine_go_defensive`).
  **Built:** partly built: as `prop_animinteractable`
  `model=combine_truck_gun01_interactable`'s entry (the pump built, the
  aim not); the cab's trigger counts touches in the host's game (HM-30),
  its end-touch the host's copy's (not tried).
- The strider's end (the kill scene and volume, its death): its health.
  As the strider's entry and its new Questions.
  **Built:** partly built: its health and death are the host's
  (`npc_strider`'s entry); the kill scene and volume as their entries
  (`trigger_hurt` `damagetype=1024`: the host's player only).
- The beam surge (the debris, its sounds, the path's clips): the
  strider's death, 20 s. As "Debris groups"; the sounds Each game alone
  once started.
  **Built:** partly built: as "Debris groups"
  (`interactas=ufo_beam_debris`); the sounds are cues (HM-51).
- The beam ride (the platform, health 100, the strip, the teleport at
  34 s, the gnome achievement): a player's place. The platform Shared,
  host decides; the anchor, teleport-off, health, strip and look Per
  player (Question 9; the strip's Question); the teleport moves only the
  host's player (Questions 9, 10); the achievement Per player.
  **Built:** not built: the platform's rise follows the host's player's
  place, and the anchor, health, strip and teleport reach the host's
  player only (`point_hlvr_strip_player`'s and the health entry;
  `point_teleport`'s entry: RQ-31, open); the achievement each player's
  own.
- End: the beam's teleport 34 s after a player steps in puts the host's
  player in the unnamed `trigger_changelevel` (to `a5_vault`,
  `landmark_strider_to_vault`), which takes everyone. Shared, host
  decides; first the strider must die.
  **Built:** built: the level change takes everyone once the host's
  player is in it (HM-34, HM-46, HM-90).
- Checks only a person can make here (for HM-316's list): with a VR
  headset, run the wire puzzles, pull the reset switch and press the call
  button as a client; ride the elevator up with both players inside, and
  with only the client inside; lift the two-hand lift as a client; drop
  into the arena as the host with the client still above; step out of the
  truck's cab with the other player inside; step into the beam as the
  client and see whether the platform rises, both players are stripped
  and both arrive in `a5_vault` together.

### Chapter 11 (HM-315)

Each one-off scripted event in `a5_vault` and `a5_ending`, one line each:
what starts it and its Need. The wiring, the entities in each event (all
94 and 104 names the inventory's `SCRIPTED` lines give for the two maps)
and the evidence for *Alone* are in [campaign.md](campaign.md), "Chapter
11", "What co-op needs here (HM-315)"; each class is covered by its entry
above (the vault's soldiers HM-309's; the debris groups,
`point_vort_energy`, the gloves' energy, `point_hlvr_strip_player`, the
health set by the map, `env_tonemap_controller` and `game_text` HM-305's
and HM-306's). **Built** (HM-316) ends each line. A question number is chapters
1 to 3's unless it says otherwise. In these maps the story cues are fades,
movers, music, scenes, sounds and teleport triggers; particles, lights and
`point_teleport`s are not, so they run in the host's game only.

**`a5_vault`**

What kills the player here: the 19 soldiers who fight (16 grunts, a
charger, 2 suppressors; the assembly's four grunts never fight), grenades,
falls and thrown physics. No `trigger_hurt` or player kill volume: the
map's kill volumes take props and bodies only. The other fail states are
blocks: fourteen doors shut behind the first player through
(Question 12), the three energy locks, the debris' blockers and clips,
and teleports that work only once turned on. Names that do nothing:
`vault_orbit_stop_relay`, `teleport_to_inverted` (and its relay, which
nothing fires), `first_teleport_apartment_objects`, `teleport_2_branch2`,
`soldiers_aggressive_relay` and `devonly_setupmap_relay` (nothing fires
them).

- Start: from `a4_c17_parking_garage`, relative to
  `landmark_strider_to_vault`; three `info_player_start`s, none flagged
  (two for direct starts). The kit, teleport-on and fade at load Per player
  (Question 16); Alyx's opening scene Shared, host decides (Question 43).
  The way back to the garage is on from load beside the start: whether a
  player can reach it is a person-only check.
  **Built:** partly built: the level change (HM-34, HM-46, HM-90); the
  kit as `info_hlvr_equip_player`'s entry (partly: the gloves reach only
  the player in whose game the relay runs; here `equip_player` fires at
  each game's own spawn), the fade and Alyx's scene are cues (HM-51).
- Through the map: the music, sound boxes and the vortigaunt blasts
  (`@snd_d20_explo_relay` from three 40 s timers) Each game alone once
  started; the main chamber's storm (particles and lights, with
  `timer_electrical_storm`) Each game alone once started, started and
  stopped by the host; the energy hints Per player (Question 44); picture
  frames, toilets and knobs Shared, a player causes it.
  **Built:** partly built: the music, sounds and blasts are cues
  (HM-51); the storm's particles and lights aren't shared
  (`info_particle_system`'s and `light_omni`'s entries), so a client sees
  no storm the host's logic starts;
  hints each game's own; frames, toilets and knobs as shared props
  (HM-31).
- The first room's view (debris templates, the random dust, the door
  locked behind): the load and a place. Debris as "Debris groups"; the
  dust random, host's game only, Each game alone would do; the door Shared,
  host decides.
  **Built:** partly built: as "Debris groups"
  (`interactas=firstvista_debris`); the dust's picks are the host's
  (`RANDOM_LOGIC`), its particles not shared; the door the host's
  (HM-30).
- The first corridor's flash and boards: a player's look or its time-out.
  The look Shared, a player causes it; the boards Shared, host decides;
  the exposure as `env_tonemap_controller`'s entry.
  **Built:** partly built: the look is a request (HM-48,
  `MAP_KEYS.looks`); the boards are `prop_welded_physics` (not built,
  its entry); the flash isn't built (`env_tonemap_controller`'s entry).
- The stairwell's falling gravel (random, up to 110) and its health pen:
  the load; stopped by a place. As "Debris groups"; the pen once taken
  Shared, a player causes it (Question 26).
  **Built:** partly built: as "Debris groups"
  (`interactas=stairwell_objects`); the pen is a shared item (HM-31).
- The four teleports and the apartment's exit (`teleport_1_trigger` to
  `teleport_4_trigger`, `updownapt_exit_teleport_trigger`): places turn
  them on. Per player, turned on by the host's cue (`trigger_teleport`'s
  entry); each stays on, so a later player goes through alone (Question
  10).
  **Built:** built: turned on as cues and each game moves its own player
  (HM-51, `trigger_teleport`'s entry); a later player going through
  alone is the open Question.
- The rooftop (the door, zero-g, the concrete chunks 23 s later): a
  player's hand on the door. The door Shared, a player causes it; the rest
  Shared, host decides.
  **Built:** partly built: the door as its class's entry (HM-30 or
  HM-33); the zero-g volume is a `trigger_physics` in the host's game
  (its entry, built) and the chunks shared props (HM-31); whether a
  client's player floats is its own game's volume, which only the host's
  logic turns on (not tried).
- The sideways lobby (the clown door blown off, Alyx's reaction, falling
  debris, the piano): a player's hand on the door; places. The door's
  break Shared, a player causes it; the debris Shared, host decides; the
  piano chapters 4 to 6's Question 11.
  **Built:** partly built: the door's break as a damage-wired break
  (HM-72) and the debris as shared props (HM-31), the reaction a cue
  (HM-51); the piano isn't shared (`hlvr_piano`'s entry;
  tools/campaign.py prints it as `UNSHARED` for `a5_vault`).
- The upside-down kitchen (the cutlery's loop, the chairs, the closet):
  places; a player's hand on the closet. Shared, host decides; the closet
  Shared, a player causes it.
  **Built:** partly built: the cutlery is `prop_welded_physics` (not
  built, its entry); the chairs as shared props (HM-31); the closet as
  its class's entry (a door or a tied prop: built).
- The second corridor (the boards, the pinned body let go, the kitchen
  shut behind): a look or a place. The look Shared, a player causes it;
  the rest Shared, host decides.
  **Built:** partly built: the look is a request (HM-48); the boards as
  "Debris groups" (`interactas=corridor2_objects`); the pinned body's
  release as `prop_ragdoll`'s entry; the door shut behind the host's
  (HM-30).
- The peeled corridor (the soldiers' assembly seen through a gap, the
  fade, the props pulled): a door, a look, places. The grunts Shared, host
  decides; the fade Per player by the host's cue (Question 11).
  **Built:** partly built: the door's output and the look are the host's
  or requests (HM-30, HM-48), the grunts as their kind (HM-96) with
  their scripted walk (HM-55), the fade a cue (HM-51); the flash isn't
  built (`env_tonemap_controller`'s entry).
- The upside-down apartment (lights, ashtrays, the random door creak,
  gravity turned over room by room, the exit torn open): places, a timer,
  a player's look. As "Debris groups" (`updownapt_evac_objects`); the
  gravity volumes Shared, host decides; the creak random, host's game
  only.
  **Built:** partly built: as "Debris groups"
  (`interactas=updownapt_evac_objects`); the gravity volumes are
  `trigger_physics` run in the host's game (built); the creak's pick is
  the host's (`RANDOM_LOGIC`); the lights as `light_omni`'s entry.
- The Combine catwalk (the apartment's props removed, the first soldiers,
  168 props in zero-g): the first player to arrive. **Question:** as
  Questions 12 and 13, it starts while the other player may still be in
  the apartment.
  **Built:** partly built: the trigger counts any player (HM-30), the
  apartment's props' removal is the host's (sent as removals), the
  soldiers as their kinds, the 168 props as "Debris groups"
  (`interactas=corridorfight_firstarea_objects_layer`).
- Lock 1 (two mugs broken by energy; the first soldiers aiming at
  `!player`): places and a player's energy. The soldiers Shared, host
  decides (Questions 1, 2); the mugs Shared, a player causes it.
  **Built:** not built: the mugs break to the energy, which only the
  host's player has (the gloves' energy entry); a client's energy acts
  on its own copies only. The soldiers as their kinds (HM-96), aiming at
  the host's player.
- The closet ambush (three from the closet, the charger and suppressor;
  all ten dead opens lock 2 and sends the next five): places, a look,
  deaths. Shared, host decides.
  **Built:** partly built: places, the look and deaths are the host's or
  requests (HM-30, HM-48), the soldiers as their kinds and the vault's
  soldiers' entry.
- Lock 2 and the long corridor's start (the inner door, the debris shot
  in): a player's energy, a place. The mug Shared, a player causes it; the
  debris as "Debris groups"; the rest Shared, host decides.
  **Built:** partly built: the mug as lock 1's (not built); the debris
  as "Debris groups" (`interactas=debris1a` and the others); the doors
  the host's (HM-30).
- The long corridor's fight (a count to 120: time, grenades picked up,
  deaths; the suppressor stands aside; groups 3 and 4) and the energy wave
  (a `func_tracktrain` turning on 21 nodes and giving `!player` the energy):
  host-only counters. Shared, host decides; a grenade any player picks up
  should count (Question 4); the energy Per player, today the host's only
  (Question 2).
  **Built:** partly built: the counters are the host's, the soldiers as
  their kinds; a grenade a client picks up counts only if its pickup
  fires in the host's game (not tried); the wave's train isn't sent
  (`func_movelinear`'s entry), the nodes aren't shared
  (`point_vort_energy`'s entry), and the energy goes to the host's
  player only.
- The end door (its mug opens to energy when no soldier is left): the
  last soldier gone, a player's energy. The mug Shared, a player causes
  it; the door Shared, host decides.
  **Built:** not built: the mug opens to the energy, which only the
  host's player has (as lock 1); the door the host's (HM-30).
- The airlock (the outer door shut behind, the light strips, the strip
  with sound, health refilled): a place. The doors and strips Shared, host
  decides; the strip and health Per player (the strip's Question);
  chapters 4 to 6's Question 5.
  **Built:** partly built: the doors and strips are the host's (HM-30);
  the strip and the refill reach only the host's player
  (`point_hlvr_strip_player`'s and the health entry).
- End: `changelevel_trigger` (to `a5_ending`, `landmark_vault_ending`),
  on 12 s after the strips open, its box around the airlock. Shared, host
  decides; first the three locks broken, the first fight's soldiers dead,
  none left in the long corridor, and a player in the airlock.
  **Built:** built: the level change (HM-34, HM-46, HM-90).
- Checks only a person can make here (for HM-316's list): with a VR
  headset, try to walk into the start's way back; break lock 1's mugs as a
  client; stand in the long corridor as a client when the energy wave
  passes; go through each teleport as the client after the host; step
  into the airlock with only one player inside.

**`a5_ending`**

Nothing kills the player here: no enemies, no hurt volumes. The blocks:
the inner door and the light bridge behind, the void and the warehouse
reached only by teleport, teleport turned off in the void and never back
on, hands hidden in the credits, saving prevented from the dossier on.
The airlock's parts copied from the vault never run (nothing opens the
strips); `timer_buzz_hands`, `timer_mask_prompt` (so `case_mask_prompt` and
`vcd_mask_prompt_d`), `dev_relay_advisor_void` and four logo relays are
never fired; `@snd_gman_space` is aimed at with a trailing space and never
fires.

- Start: from `a5_vault`, relative to `landmark_vault_ending`, in the
  airlock's copy; three `info_player_start`s, none flagged (one in the
  void for direct starts); the kit Per player. The inner door opens at
  2 s; the G-Man waits in his cage. The way back is on and holds the
  arrival (the inner door shuts it off).
  **Built:** partly built: the level change (HM-34, HM-46, HM-90); the
  kit as `info_hlvr_equip_player`'s entry; the inner door the host's
  (HM-30).
- Through the map: the music, sounds and 13 scenes are cues; the fades
  Per player by the host's cue (Question 11); every move of the player is
  a `point_teleport` on `!player`, which moves the host's player only
  (Question 9); the energy and `player_proxy` inputs the host's player's
  only (Per player, Question 2); the ghost speakers Each game alone.
  **Built:** partly built: the music, sounds, scenes and fades are cues
  (HM-51); not built: the `point_teleport`s move the host's player only
  (`point_teleport`'s entry: RQ-31, open; tools/campaign.py prints it as
  `UNSHARED` for `a5_ending`), and the energy and `player_proxy` inputs
  reach the host's player only.
- Into the inner vault (the door shut behind, the achievement, a first
  energy pulse, the candelabras, the cage's random arcs): places. The
  door Shared, host decides (Question 12); the arcs host's game only, Each
  game alone would do; the achievement Per player.
  **Built:** partly built: the place counts any player (HM-30), the door
  the host's, the pulse as the gloves' energy entry (host's player
  only); the arcs' picks are the host's (`RANDOM_LOGIC` for
  `a5_ending`); the achievement each player's own.
- The cage (two hand poses on its handles, each counting 1, or 2 in
  single-controller mode; the power-down, the G-Man freed): a place, then
  hands. The handles Shared, a player causes it; the rest Shared, host
  decides. **Question (new):** the counter counts poses, so one player's
  two hands or one hand from each player free him: allowed, and whose
  overload stops (Question 23; Question 48)?
  **Built:** not built: the handles are `prop_handpose`s, which nothing
  shares (its entry), so a client's pose counts only in its own game's
  counter.
- The G-Man's void (the teleport, Alyx silenced, the HUD off, the G-Men
  and their split selves, the speeches): the cage's timers. The teleport
  Needs a decision (Question 9); the actors Shared, host decides.
  **Built:** not built: the teleport moves the host's player only
  (`point_teleport`'s entry); `point_hlvr_player_input_modifier` as its
  entry (not built); the actors are scene kinds where they are
  `npc_furniture` or `generic_actor` (HM-120) and the speeches cues
  (HM-51).
- The briefcase: a player's grab or 15 s. Shared, a player causes it
  (Question 4); its teleport to the warehouse Question 9.
  **Built:** partly built: a shared item or prop (HM-31), so a client's
  grab is seen; whether the grab output that moves the scene on fires in
  the host's game isn't tried; its teleport is the host's player's only.
- The warehouse and the Advisor's void (Eli's death rewound; a
  `trigger_teleport` into the void, each game's own for a player standing
  in it): the scene's events. Shared, host decides; the trigger teleport
  Per player by the host's cue (Question 10).
  **Built:** partly built: the scenes are cues (HM-51) and the
  `trigger_teleport` is a cue each game applies to its own player
  (built); the scene's other moves as the void's (not built).
- Killing the Advisor (`brush_target`, only the energy beam hurts it; the
  overload given back after two misses; the G-Man's door, Gordon, the
  achievement): the host's player's energy. Shared, a player causes it
  (Question 2); the achievement Per player.
  **Built:** not built: `brush_target` keeps its own filter
  (`S.OWN_FILTER` in hlamp_world.lua), so only the energy beam hurts it,
  and only the host's player has the energy; the achievement each
  player's own.
- The dossier and the credits (hands hidden, saving prevented, the
  teleport to the credits room, the panels; `@relay_credits_end` or
  `@relay_credits_skip`, from the credits panel itself, then the logo):
  a scene's trigger, the panel. **Question (new):** whose skip moves
  everyone on, and what a client sees of credits shown in a room only the
  host's player is moved to.
  **Built:** partly built: the scene's trigger and the hands hidden as
  the input modifier's entry (not built); the teleport to the credits
  room moves the host's player only; the panels' skip fires in the game
  of the player who presses it.
- After the credits (Eli, the dog and the helicopter; Gordon's gloves and
  `equip_ending`; the G-Man on the balcony, a look): the credits' end. The
  teleport Question 9; equipping Per player (Question 33); the look Shared,
  a player causes it.
  **Built:** partly built: the scene is a cue (HM-51); the teleport and
  `equip_ending` reach the host's player only (`point_teleport`'s and
  `info_hlvr_equip_player`'s entries); the look is a request (HM-48).
- End: the crowbar taken (or `timer_ending`, 10 s) fires
  `relay_end_credits`, and 10 s after it `credits_clientcommand` sends
  `map startup`. Shared, host decides (`point_clientcommand`'s entry: the
  host's map command takes everyone to the menu). **Question (new):**
  should the game's end take every player to the menu and end the co-op
  run, or each player's game on its own? Nothing in the map waits for a
  second player, and every scene's teleport moves the host's player only,
  so whether both must be there is Question 9's decision.
  **Built:** built: the host's map command takes everyone to the menu
  (HM-90, `point_clientcommand`'s entry); a client's crowbar as a shared
  item (HM-31): whether its pickup starts the end isn't tried.
- Checks only a person can make here (for HM-316's list): with a VR
  headset, pose a hand on a cage handle as a client, and one hand each
  with the host; take the briefcase and the crowbar as a client; see what
  a client's player sees and hears from the void to the menu; see whether
  both games reach the menu.

### Design questions for chapters 7 to 11

Every **Question:** in this section, gathered and merged where several
entries or events ask the same thing. New questions are numbered here;
a question chapters 1 to 3 or 4 to 6 already ask is named by its number
in that batch's list, below the new ones, not repeated. Each names the
entries and events it touches and the options seen; none is decided here
(the user decides). "Today" is what the mod does now, from the *Built*
lines. None of the earlier batches' questions is answered yet: HM-284
(chapters 1 to 3) and HM-303 (chapters 4 to 6), which ask the user to
decide them, were both still waiting in Needs testing with no answer when
this list was gathered.

**Jeff and what he hears**

1. **Two players' noises at once:** Jeff goes where the game's noise
   system sends him (by its cvars, the loudest over the last 3 s). Should
   a client's noises count exactly as the host's, so he may turn from one
   player to the other, or should he keep to the first player he is after
   until he loses them? Today only noises made in the host's game reach
   him. (`npc_zombie_blind`, `xen_hearing_flower`)
2. **Which noises a client's game sends:** every noise its own player
   makes (steps, objects, shots, coughs), or only the ones the map or the
   game marks as noise (generators, coughs, breaking glass), the rest
   staying silent? (`npc_zombie_blind`)
3. **A client's player's cough:** should it count in the host's game as
   the host's player's does: draw Jeff, wake the storage building's and
   the water tower's play-dead zombies and alert the Combine? And near
   Jeff, should a cough kill only the player who coughed, with Jeff going
   to that player's place rather than the host's player's? Today only the
   host's player coughs (the spores aim at `!player`) and only the host's
   cough is heard. (`npc_zombie_blind`, `xen_foliage`
   `model=xen_v2_fungus`; chapter 8's storage zombies, chapter 10's
   play-dead zombies)
4. **Which wander area Jeff uses:** the two players stand in two
   different wander areas: the host's player's (today), the nearest
   player's, or the area of the player he last heard?
   (`trigger_blind_zombie_wander_area`)
5. **A safe spot with one player in it:** should a sound area hide only
   the player inside it, as it would alone? It can once the host's noise
   system knows where each noise came from (questions 1 to 3).
   (`trigger_blind_zombie_sound_area`)
6. **A player shut in with Jeff:** the freezer's door and hook, and the
   compactor, can be shut by one player while the other is still inside.
   Wait until no player is inside, or leave it to the players?
   (`prop_animinteractable` `model=industrial_freezer_door` and
   `_hook`; chapter 7's freezer and compactor)
7. **The distillery's saves:** they wait until Jeff is far from "the
   player". Wait until he is far from both players (it may then not
   happen for a long time), or is the host's player enough (today; a load
   may then put the other player next to Jeff)? The sharpest case of
   chapters 1 to 3's question 47. (`logic_distance_autosave`)

**Enemies**

8. **The background antlion walkers:** 34 makers, one walker each, made
   without end while their stretch is on, scenery a player can shoot.
   Share them as enemies, so both see the same walker fall, or let each
   game make its own and send only a client's kill of one? Today the
   host's makers make them and a client's copies aren't puppets.
   (`npc_antlion`; chapters 8 and 9)
9. **A spitter's spit landing by the other player:** should the 40-unit
   glob hurt both, and is its poison (30%, coming back) each player's own?
   One answer can cover chapters 4 to 6's question 13 and chapters 1 to
   3's question 42. (`npc_antlion`)
10. **A floor turret one player holds or knocks over:** should a turret a
    client holds keep shooting the antlions near either player, and
    should a client tipping it (which ends the show and blows it up) count
    as the host's would? Today a tip stays in the tipping player's game.
    (`npc_turret_floor`; the zoo's and the water tower's pit turrets)
11. **The strider's fire at two players:** the map aims its gun, look and
    enemy at `!player`. Shoot at whichever player the scene faces, at the
    nearer, or split its fire, and should a player hiding (its "free
    pass") count for both? The truck gun's shield needs a decision only
    if the fire isn't shared. (`npc_strider`,
    `combine_attached_armor_prop`)
12. **Who beats the strider:** only the truck gun's bomb hurts it, and one
    player holds the gun. Should a client's bomb count as the host's (a
    request the host checks), and should the kill scene at a quarter
    health wait for whoever holds the gun? (`npc_strider`,
    `item_hlvr_grenade_bomb`)
13. **Aiming the truck gun from a client's game:** the gun turns toward a
    `point_grabbable` only a hand in that game can hold, so the host's gun
    follows only the host's hand. Build a new kind of request (a hand that
    steers a map entity) so a client can aim it, or let only the host's
    player man the gun? (`prop_animinteractable`
    `model=combine_truck_gun01_interactable`; chapter 10's truck gun)

**Whose action, look or kit counts**

14. **"The player's" kit in a check:** Larry's weapon check, his cough
    talk's covered mouth, hat and cough, and Russell's vodka line's wrist
    pockets all read the host's player (`@player_proxy`, today). Should
    they read the player nearest the speaker, any player, or each player
    for their own line? (chapter 7's Larry, chapter 8's vodka bottles)
15. **A scare or a walk a look starts:** the aquarium headcrab's jump is
    started by one player's look: play it for both, or only for the one
    who looked? And whose look sends the health trap's zombie walking?
    (chapter 8's aquarium and health trap)
16. **The booby trap:** it goes off when the resin is picked up first:
    with two players, whose pickup sets it off, and whom does its grenade
    hurt (chapters 1 to 3's question 42)? (chapter 8's second arena)
17. **Healing that brings an ambush:** should a client's player starting
    to heal at the waste dump's station bring the barrel crew, as the
    host's player does? (chapter 9's barrel crew)
18. **The scientist's scene:** should every player be stopped from
    attacking during it (today only the host's player), and may a
    client's shot hit the scientist or the screens? (chapter 9)
19. **The brick wall:** may a client's player break the wall's way out
    before the captain's grenade does? (chapter 9)
20. **Visibility boxes:** should a client's game switch its own
    visibility boxes by its own player's place? (chapter 9)
21. **A volume that holds while any player is inside:**
    `trigger_combine_go_defensive` turns the soldiers defensive while a
    player is in it and back when any player steps out; the truck's cab
    opens when any player steps out of it. Should each hold while any
    player is still inside? (chapter 10's topside Combine and truck cab)
22. **The plug console's countdown:** keep 26 s with two players, or give
    them longer? (chapter 7's plug console;
    `prop_animinteractable` `model=combine_switch_slide`)

**One thing, two players**

23. **Many props at once:** send every prop of a group the host pushes,
    send only those near a player (the rest each game's own and allowed to
    differ), or send only where they come to rest? The garage's beam
    debris dies when touched, so it could be each game's own; the vault's
    are thrown at enemies, so they matter. (Debris groups,
    `prop_welded_physics`)
24. **An energy node, two players:** should a node one player drains be
    gone for both (first come, as a clip in chapters 1 to 3's question
    26), or should every player get energy from it? If gone for both, the
    banks' refill is shared between two players. (`point_vort_energy`)
25. **The G-Man's cage:** its counter counts hand poses, so one player's
    two hands or one hand from each player free him. Allowed, and whose
    overload stops (chapters 1 to 3's questions 23 and 48)? (chapter 11's
    cage)

**Moving players, and the end**

26. **The weapon strip:** whose weapons go: every player's when the host's
    logic fires (wherever they stand), or only a player inside the beam or
    the airlock? Today only the host's player's. Linked to chapters 1 to
    3's question 33 (equipping). (`point_hlvr_strip_player`)
27. **The credits:** whose skip moves everyone on, and what does a client
    see of credits shown in a room only the host's player is moved to?
    (chapter 11's dossier and credits)
28. **The game's end:** should it take every player to the menu and end
    the co-op run (today the host's map command takes everyone), or each
    player's game on its own? Whether both must be there is chapters 1 to
    3's question 9. (chapter 11's end)

**Raised again from chapters 1 to 3** (their numbers there; where they
come up here):

- **1, which player an enemy goes for:** Jeff, the burrowed poison
  headcrab, the antlions and spitters, the strider and its kill shot,
  and every Combine squad (the zoo's platform and storage squad, the
  tanker yard's gate, patrol, barrel crew and arena, the water tower's
  spitters and topside soldiers, the garage's soldiers, the vault's lock
  1 soldiers).
- **2, relationships and outputs aimed at `!player`:** the antlions'
  `OnFoundPlayer` and `OnPlayerHitBySpit`, the turret, `SetForceAim
  !player`, the spores' cough, the gloves' energy and `player_proxy`
  inputs, the zombies' wake-ups, the looks at the strider and the
  console's hand trigger.
- **3, whom an actor looks at:** Larry.
- **4, whose action moves a scene on:** the roll-up door's lift, Larry's
  talk, the cheeky headcrab, the vault's first flash, the long corridor's
  grenade count and the briefcase.
- **9, a teleport aimed at "the player":** the elevator ride with Jeff,
  the vault's crash, the garage's elevator and beam, the ending's void,
  briefcase and credits teleports, and the game's end.
- **10, a player not in the car when its teleport turns:** the ride with
  Jeff, the toilet elevator, the garage's elevator and beam, the vault's
  four teleports and the Advisor's void.
- **11, a fade with a teleport:** the ride with Jeff, the vault's crash,
  the peeled corridor, the vault's flashes and the ending's fades.
- **12, a trigger that shuts the way back:** the drop to the basement,
  the plug, the levels' ends, the strider's one-way drop, the fallen
  cabinet door, the vault's doors shut behind and the inner vault's door.
- **13, a scene the first player to arrive starts:** the burrowed poison
  headcrab, Larry's goodbye, the falling cables, the eavesdropping, the
  scientist's scene and the Combine catwalk.
- **16, a client that loads later:** the vault's kit, teleport and fade at
  load.
- **19, two players grab one physics prop:** the pit turrets.
- **20, bodies the map places:** the zoo's gallery, the water tower's sub
  level and the garage's wreck.
- **21, two players push one door:** the freezer's vertical door.
- **22, two players grab one wheel or lever:** the plug console's
  handles, the freezer's hook, the desk levers, the hoist control, the
  truck gun, the tractor beam console, the cellar crank, the roll-up door
  and Larry's ladder.
- **23, both players pose a hand on one handle:** the tanker yard's
  switch box and the G-Man's cage (question 25 above).
- **26, ammo:** the lockers' and the sub level's items, the syringe, the
  stairwell's health pen and the energy nodes (question 24 above).
- **28, two players at one Combine console:** the tanker yard's wire
  puzzle door.
- **29, seeing a hack:** the zoo's and the tanker yard's wire puzzles and
  lockers, the switch box, the water tower's and the garage's lockers.
- **30, one crafting station:** the zoo's, the tanker yard's and the
  water tower's.
- **31, the one flashlight:** the zoo and the tanker yard.
- **33, equipping:** the weapon strip (question 26 above), the gloves'
  energy and the ending's kit.
- **39, a manhack held in one player's hand:** the floor turret (question
  10 above) and the water tower's manhacks.
- **41, a barnacle holding a player:** the zoo's worker hall and the
  tanker yard's garage.
- **42, a grenade that lands by the other player:** the spit (question 9
  above), the booby trap (question 16), the captain's grenade at the
  wall and the antlion fight's grenade kill.
- **43, Alyx's own lines:** Russell's, Eli's and Alyx's lines in every
  map, the "stop wasting ammo" count, the crowbar line and the vault's
  opening scene.
- **44, a hint the host's logic starts:** every map's hints and the
  vault's energy hints.
- **45, seeing each other's health:** the garage's and the vault's
  health set by the map.
- **46, death:** Jeff's kill, the trip-mine room's blast and the
  strider's kill shot.
- **47, saves:** the cellar battery's save, the arc lever's save and the
  distillery's distance saves (question 7 above).
- **48, settings that change shared things:** single-controller mode on
  the truck gun, the hoist control and the G-Man's cage.
- **50, difficulty:** the antlions' numbers and the health the map sets.
- **51, ammo balancing:** the tanker yard's and the water tower's
  out-of-ammo clips.

**Raised again from chapters 4 to 6** (their numbers there):

- **4, a suppressor removed while it is fought:** the tanker yard's alley.
- **5, elevators that leave on one press:** the toilet elevator, the ride
  with Jeff, the tractor beam's platform door, the garage's elevator and
  the vault's airlock.
- **7, map logic that follows the last player through a trigger:** the
  strider's chase and the arena's drop, the trip-mine room's safe spot,
  the lift shaft's teleport magnets, the depot Combine, and chapter 7's
  Larry's catwalk and drop to the basement (written "Question 7" there;
  by its sense, this one).
- **8, the reviver's heart in a power unit:** the distillery's units, the
  zoo's vet building and the tanker yard's crafting station door.
- **9, two handles of one console:** the plug console.
- **11, the piano:** the vault's sideways lobby.
- **12, a trip mine's beam:** the zoo's health trap and the tanker yard's
  trip-mine room.
- **13, blasts next to the other player:** the spit (question 9 above),
  the truck gun's bomb, the trip-mine room and the toilet's bloater.
- **14, Xen plants reacting to a player:** the greenhouse's interaction
  volume and rustling triggers.

### Checks only a person can make (chapters 7 to 11)

Things only a person in VR can see or feel, in plain words, from HM-305 to
HM-315. Two players: "the host" is the player whose game hosts, "the
client" is the other. Most are done as the client, since the host's game
runs the story. None could be measured without VR: a player without a
headset makes no noise Jeff hears and is attacked by nothing here, and no
chapter route reaches chapters 7 to 11 yet, so nothing here has been run.

**Jeff and the distillery**

1. Once the roll-up door frees Jeff, walk, drop a bottle, throw
   something and shoot near him, first as the host, then as the client:
   which of these make him turn and come, and from how far?
2. Shoot Jeff: how do the shots look on him, and do the wounds close?
3. Cough in the spores near Jeff, as the host and then as the client:
   does he come, and does it kill the player who coughed?
4. While the host makes noise, watch the hearing flowers as the client:
   do they open in the client's game? Try to knock or grab one.
5. Kill a spore fungus: does a shot, a hand or a thrown object do it?
   How does a cough sound and feel?
6. As the client, climb the cellar's sliding ladder once the host has
   pulled it down.

**Antlions and turrets**

7. Shoot an antlion's shell, legs and belly: which shots hurt, which take
   a leg off, what flips one (a blast, a shotgun shot, a thrown object),
   and how does it get back up?
8. Let antlions bite and a spitter spit at you: how often, how much, and
   what does the spit's poison do? Do it as the client too.
9. Kill a spitter: does it burst every time, how does it look, and does
   the burst hurt anyone near it?
10. Watch the garage's burrowed poison headcrab and the zoo's burrowed
    antlions come up: what does a player see?
11. Lift a floor turret with the gloves. As the client, tip one of the
    pit turrets: does the host's turret tip and end its show?

**The strider and the truck gun**

12. Fight the strider: how many bombs does it take, what does its gun do
    to a player, and how does it fall?
13. As the client, aim and fire the truck gun: does the host's gun point
    where the client aims, and does a bomb fly in both games?
14. Stand behind the gun's shield: does it stop the strider's bullets,
    and what do its hit effects look like?
15. Stand in the heli spot as the client when the strider's kill shot
    fires: does the cannon's blast show in the client's game, and is the
    client hurt?

**Things a player works**

16. As the client, pull the tractor beam console's levers: what does the
    client see of them deploying, and does the vault dock?
17. As the client, wind the barrel arm's winch: does the bridge swing
    smoothly in the client's game?
18. As the client, work the chasm's hoist control (hold the box, press its
    buttons) and the two desk levers, and pull the hanging pipe: do the
    cranes, the pipe and the blockers move the same in both games?
19. In the vault's first room, can a player reach the floating debris?

**Effects**

20. Walk through the zoo's greenhouse plants: do they bend round the other
    player's body, and does each player hear the other push through?
21. Watch the vault's white flashes (the first corridor, the peeled
    corridor's door) as the host and as the client: how does each look?
22. Pull vortigaunt energy from a node: how does the pull look to the
    other player (the beam, the node going dark)?
23. Use the gloves' energy: how do the pull and the beam feel, and does
    the other player see them?

**Hurts, strips and health**

24. As the client, stand in the trip-mine room when the drums blow, once
    in the open and once under the hatch: what does the client see, feel
    and take?
25. Watch the weapon strips (the garage's beam, the vault's airlock, the
    ending's three): how do they look and sound, what does the other
    player see, and what happens to anything held in the hands?

**Map by map** (the chapters' own lists)

26. Chapter 8: carry a distillery bottle in a wrist pocket into the
    tunnel and hear Russell's vodka line; lift the reptile house's
    two-handed lift and see the poison headcrab and the skylight runners
    appear; look at the aquarium's headcrab and see it jump at the glass;
    arm the health trap's wire and watch whether the zombie walks into the
    mines; stand in the storage building's spores until you cough, and
    see the zombies (and, once they are in, the Combine) come for you.
27. Chapter 9: watch the vault move off after the cables fall, and see
    whether both players see it at the same place; sit through the
    scientist's scene and try to shoot; ride the toilet elevator with the
    bloater still in it; solve the wire puzzle and see the door open for
    both; heal at the waste dump's health station before the barrel crew
    comes and see whether they appear.
28. Chapter 10, the water tower: as the client, walk into the spores and
    see whether the play-dead zombies get up; watch the vault's crash
    from both players and see that both arrive in the parking garage
    together.
29. Chapter 10, the parking garage: as the client, run the wire puzzles,
    pull the reset switch and press the call button; ride the elevator up
    with both players inside, and with only the client inside; lift the
    two-hand lift as the client; drop into the arena as the host with the
    client still above; step out of the truck's cab with the other player
    inside; step into the beam as the client and see whether the platform
    rises, both players are stripped and both arrive in `a5_vault`
    together.
30. Chapter 11, the vault: try to walk into the start's way back; break
    lock 1's mugs as the client; stand in the long corridor as the client
    when the energy wave passes; go through each teleport as the client
    after the host; step into the airlock with only one player inside.
31. Chapter 11, the ending: pose a hand on a cage handle as the client,
    and one hand each with the host; take the briefcase and the crowbar as
    the client; see what the client sees and hears from the void to the
    menu, and whether both games reach the menu.

## Nothing to replicate

Classes that never change in play and that no player can see change: the
map's editor notes and baked lighting and visibility data. Each game loads
its own copy from the same map.

- `info_notepad`: a note the map's makers left in the editor; no outputs.
- `env_combined_light_probe_volume`: baked lighting data.
- `env_light_probe_volume`: baked lighting data.
- `env_cubemap_box`: a baked reflection.
- `info_visibility_box`: data for the map compiler's visibility; nothing
  in play reads it.
- `save_photogrammetry_anchor`: two in chapter 1 (`balcony_anchor`,
  `van_anchor`), with no wiring and only a name; nothing in play sends
  them an input or reads them in the map's logic, so nothing about them
  changes.
- `light_importance_volume`: first in chapter 6
  (`a3_c17_processing_plant`); baked lighting data, read only when the
  map's lighting is compiled.
