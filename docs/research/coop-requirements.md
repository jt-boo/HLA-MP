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
starts with it. So each placeholder below already counts, and a ticket that
replaces a placeholder with a full entry keeps the check passing. A class
moved to the "Nothing to replicate" list counts too. The check passes once
every class in the batch has one, and every ticket that edits this page
keeps it passing.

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
classes first seen here. Each kind below lists its classes as placeholders
(the class and the map it first appears in); the ticket named in the heading
turns them into entries.

### Enemies and NPCs (HM-276, HM-277: enemies)

Enemies, the AI around them (relationships, makers, targets, nodes and nav
markup) and the armor and items enemies carry. HM-276 and HM-277 research
how each senses, targets, moves, attacks, takes damage and dies, and how the
maps script it.

- `ai_relationship` (a1_intro_world)
- `func_hlvr_nav_markup` (a1_intro_world)
- `info_node_air` (a1_intro_world)
- `info_node_air_hint` (a1_intro_world)
- `ai_attached_item_manager` (a2_quarantine_entrance)
- `func_nav_blocker` (a2_quarantine_entrance)
- `npc_barnacle` (a2_quarantine_entrance)
- `func_nav_markup` (a2_pistol)
- `info_node_hint` (a2_pistol)
- `npc_bullseye` (a2_pistol)
- `npc_enemyfinder` (a2_pistol)
- `npc_headcrab` (a2_pistol)
- `npc_template_maker` (a2_pistol)
- `npc_zombie` (a2_pistol)
- `ai_goal_actbusy` (a2_hideout)
- `info_hint` (a2_hideout)
- `info_node` (a2_headcrabs_tunnel)
- `npc_headcrab_armored` (a2_headcrabs_tunnel)
- `npc_headcrab_black` (a2_headcrabs_tunnel)
- `npc_headcrab_fast` (a2_headcrabs_tunnel)
- `npc_manhack` (a2_drainage)
- `ai_markup_hlvr` (a2_train_yard)
- `npc_combine_s` (a2_train_yard)

### NPCs that aren't enemies (HM-278)

- `npc_vr_citizen_female` (a1_intro_world)
- `npc_vr_citizen_male` (a1_intro_world)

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
- **Built:** for HM-282 (HM-31's ownership, HM-72's damage rule).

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
- **Built:** for HM-282 (HM-48).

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
- **Built:** for HM-282.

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
- **Built:** for HM-282 (HM-30).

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
- **Built:** for HM-282 (HM-30 shares it as state).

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
- **Built:** for HM-282 (HM-33).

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
- **Built:** for HM-282 (HM-33).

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
- **Built:** for HM-282.

#### `point_grabbable`

- **First in:** `a1_intro_world`, once: `205_2724_grabcam`, the grabbable
  camera spot campaign.md names.
- **State:** held by a hand or not.
- **Changed by:** a player's hand only; it has no outputs and nothing
  sends it inputs (map data).
- **Alone:** yes: nothing in either game reads it (map data).
- **Need:** Per player.
- **Built:** for HM-282.

#### `func_dry_erase_board`, `prop_dry_erase_marker`

- **First in:** `a1_intro_world` (21 boards, 11 markers), one board and two
  erasers in `a1_intro_world_2`. None is named or wired (map data).
- **State:** the strokes drawn on a board; a marker's or eraser's place.
- **Changed by:** a player drawing or erasing with a held marker; the
  marker moves as a physics prop.
- **Alone:** no: each game has only its own player's strokes. Leftovers:
  "a dry-erase marker settling differently".
- **Need:** markers and erasers Shared, a player causes it (as props);
  the drawings Need a decision.
- **Question:** should one player's drawing show on the other's board
  (send each stroke), or does each game keep its own?
- **Built:** for HM-282.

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
- **Built:** for HM-282 (campaign.md: only the host's player can, HM-93).

#### `hlvr_weapon_energygun`

- **First in:** `a1_intro_world_2`, once: `weapon_pistol_fakefire`,
  parented to the pistol on the table, made from a template; relays send it
  `ForceFire`, `SetBodyGroup` and `Kill`.
- **State:** a scripted shot and its look.
- **Changed by:** map logic only.
- **Alone:** no: map data shows only relays and a template drive it, and
  those are host-only logic.
- **Need:** Shared, host decides.
- **Built:** for HM-282.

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
- **Built:** for HM-282 (HM-91).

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
- **Built:** for HM-282.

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
- **Built:** for HM-282.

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
- **Built:** for HM-282.

#### `item_hlvr_crafting_currency_small`

- **First in:** `a2_quarantine_entrance` (17); 78 in the batch.
- **State:** lying in the world, held, or stored.
- **Changed by:** a player storing it in the backpack; physics.
- **Alone:** no: storing is one player's (map data: no wiring, so only
  the player's hand changes it).
- **Need:** the item Shared, a player causes it; the count Per player,
  by the rule in [Shared world](../systems/shared-world.md), "Resin".
- **Built:** for HM-282.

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
- **Built:** for HM-282 (HM-48).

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
- **Built:** for HM-282 (HM-72's damage rule).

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
- **Built:** for HM-282 (HM-72, HM-79).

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
- **Built:** for HM-282 (suggestion RQ-29).

#### `xen_foliage`

- **First in:** `a2_quarantine_entrance` (8), `a2_headcrabs_tunnel` (18):
  tentacles (21) and lamp plants (5). None is named or wired (map data).
- **State:** a plant's reaction (a lamp plant pulling in, a tentacle
  moving).
- **Changed by:** a player close by or touching it.
- **Alone:** no, in looks only: each game's plants react to its own
  player. Nothing reads them (map data: no outputs, no inputs).
- **Need:** Each game alone.
- **Built:** for HM-282.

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
- **Built:** for HM-282 (HM-33).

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
- **Built:** for HM-282 (HM-33).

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
- **Built:** for HM-282 (HM-33).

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
- **Built:** for HM-282 (HM-33).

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
- **Built:** for HM-282.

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
- **Built:** for HM-282 (HM-92).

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
- **Built:** for HM-282.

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
- **Built:** for HM-282.

#### `item_hlvr_prop_discovery`

- **First in:** `a2_hideout`, once, unnamed: a floppy disk.
- **State:** place, held.
- **Changed by:** a player's hand; physics. No wiring (map data).
- **Alone:** no once touched: a physics prop (leftovers: unnamed props at
  different places in each game).
- **Need:** Shared, a player causes it (as a prop).
- **Built:** for HM-282.

### Map logic and scripted machinery (HM-274)

Relays, timers, counters, branches, templates, trains and paths, movers,
choreographed scenes, scripted sequences, furniture and actors, and the
animated props the logic drives. Each map's one-off scripted entities are
in the inventory's `SCRIPTED` lines.

- `env_physexplosion` (a1_intro_world)
- `func_brush` (a1_intro_world)
- `func_movelinear` (a1_intro_world)
- `func_rotating` (a1_intro_world)
- `func_tracktrain` (a1_intro_world)
- `generic_actor` (a1_intro_world)
- `ghost_speaker` (a1_intro_world)
- `info_target` (a1_intro_world)
- `logic_auto` (a1_intro_world)
- `logic_branch` (a1_intro_world)
- `logic_case` (a1_intro_world)
- `logic_choreographed_scene` (a1_intro_world)
- `logic_collision_pair` (a1_intro_world)
- `logic_compare` (a1_intro_world)
- `logic_gameevent_listener` (a1_intro_world)
- `logic_relay` (a1_intro_world)
- `logic_timer` (a1_intro_world)
- `math_counter` (a1_intro_world)
- `npc_furniture` (a1_intro_world)
- `path_corner` (a1_intro_world)
- `point_aimat` (a1_intro_world)
- `point_template` (a1_intro_world)
- `prop_dynamic` (a1_intro_world)
- `prop_dynamic_override` (a1_intro_world)
- `scripted_sequence` (a1_intro_world)
- `worldspawn` (a1_intro_world)
- `logic_branch_listener` (a1_intro_world_2)
- `path_track` (a1_intro_world_2)
- `phys_thruster` (a1_intro_world_2)
- `aiscripted_schedule` (a2_pistol)
- `logic_npc_counter_aabb` (a2_pistol)
- `phys_ragdollmagnet` (a2_pistol)

### Sound and effects (HM-274)

Sounds and soundscapes, particles, lights, fog and post-processing, screens
and world text, fades and shakes.

- `env_cubemap_fog` (a1_intro_world)
- `env_fade` (a1_intro_world)
- `env_gradient_fog` (a1_intro_world)
- `env_sky` (a1_intro_world)
- `env_spark` (a1_intro_world)
- `env_spherical_vignette` (a1_intro_world)
- `env_volumetric_fog_controller` (a1_intro_world)
- `env_volumetric_fog_volume` (a1_intro_world)
- `func_monitor` (a1_intro_world)
- `info_dynamic_shadow_hint_box` (a1_intro_world)
- `info_hlvr_offscreen_particle_texture` (a1_intro_world)
- `info_offscreen_movie_texture` (a1_intro_world)
- `info_offscreen_panorama_texture` (a1_intro_world)
- `info_particle_system` (a1_intro_world)
- `info_particle_target` (a1_intro_world)
- `light_environment` (a1_intro_world)
- `light_omni` (a1_intro_world)
- `light_ortho` (a1_intro_world)
- `light_spot` (a1_intro_world)
- `point_camera` (a1_intro_world)
- `point_clientui_world_panel` (a1_intro_world)
- `point_entity_fader` (a1_intro_world)
- `point_render_attr_curve` (a1_intro_world)
- `point_soundevent` (a1_intro_world)
- `post_processing_volume` (a1_intro_world)
- `skybox_reference` (a1_intro_world)
- `snd_event_alignedbox` (a1_intro_world)
- `snd_event_param` (a1_intro_world)
- `snd_event_point` (a1_intro_world)
- `snd_opvar_set_aabb` (a1_intro_world)
- `snd_opvar_set_obb` (a1_intro_world)
- `snd_opvar_set_point` (a1_intro_world)
- `snd_soundscape` (a1_intro_world)
- `snd_stack_save` (a1_intro_world)
- `xen_flora_animatedmover` (a1_intro_world)
- `env_shake` (a1_intro_world_2)
- `env_wind` (a1_intro_world_2)
- `path_particle_rope` (a1_intro_world_2)
- `env_soundscape` (a2_quarantine_entrance)
- `func_precipitation` (a2_quarantine_entrance)
- `info_dynamic_shadow_hint` (a2_pistol)
- `point_worldtext` (a2_pistol)
- `snd_opvar_set` (a2_pistol)
- `hl_vr_texture_based_animatable` (a2_hideout)

### Triggers and player checks (HM-274)

Triggers, filters, teleports and traversal volumes, look and hands-up
listeners, autosaves, landmarks and level changes.

- `filter_activator_class` (a1_intro_world)
- `filter_activator_model` (a1_intro_world)
- `filter_activator_name` (a1_intro_world)
- `filter_damage_type` (a1_intro_world)
- `filter_multi` (a1_intro_world)
- `func_clip_interaction_layer` (a1_intro_world)
- `info_teleport_magnet` (a1_intro_world)
- `logic_autosave` (a1_intro_world)
- `logic_handsup_listener` (a1_intro_world)
- `point_teleport` (a1_intro_world)
- `trigger_look` (a1_intro_world)
- `trigger_multiple` (a1_intro_world)
- `trigger_once` (a1_intro_world)
- `trigger_teleport` (a1_intro_world)
- `trigger_traversal_invalid_spot` (a1_intro_world)
- `trigger_traversal_modifier` (a1_intro_world)
- `trigger_traversal_tp_interrupt` (a1_intro_world)
- `info_landmark` (a1_intro_world_2)
- `trigger_changelevel` (a1_intro_world_2)
- `trigger_detect_bullet_fire` (a1_intro_world_2)
- `trigger_hurt` (a1_intro_world_2)
- `trigger_player_out_of_ammo` (a1_intro_world_2)
- `trigger_push` (a1_intro_world_2)
- `trigger_transition` (a1_intro_world_2)
- `trigger_autosave` (a2_quarantine_entrance)
- `trigger_resource_analyzer` (a2_quarantine_entrance)
- `trigger_lerp_object` (a2_headcrabs_tunnel)
- `trigger_traversal_no_teleport` (a2_headcrabs_tunnel)

### The player's own systems (HM-275)

The classes that set or read the player's own state, and the systems that
aren't one entity: the player's body, health, inventory, resin and ammo,
saves and checkpoints, level changes, Alyx's voice lines and hints.

- `info_hlvr_equip_player` (a1_intro_world)
- `info_player_start` (a1_intro_world)
- `logic_achievement` (a1_intro_world)
- `logic_playerproxy` (a1_intro_world)
- `point_clientcommand` (a1_intro_world)
- `point_hlvr_player_input_modifier` (a1_intro_world)
- `point_instructor_event` (a1_intro_world)
- `haptic_relay` (a1_intro_world_2)
- `hl_vr_accessibility` (a1_intro_world_2)
- `point_training_gravity_gloves` (a1_intro_world_2)
- `point_player_speak` (a2_quarantine_entrance)

### Unsorted (HM-274)

Classes no kind rule knows yet. The ticket that researches one moves it
into its kind (and adds the class to that kind in `tools/inventory.py`).

- `save_photogrammetry_anchor` (a1_intro_world)

### Design questions and person-only checks

Gathered here as each kind's ticket writes its entries; HM-282 and the
gate hand them to the user.

**Things a player touches (HM-273): design questions**

1. Two players grab the same physics prop: should one be able to pull it
   out of the other's hand? (`prop_physics`)
2. Bodies the map places: share the pose of every one a player knocks, or
   only those that hold something or hang from a constraint?
   (`prop_ragdoll`)
3. Two players push one door from opposite sides: whose push wins?
   (`prop_door_rotating_physics`)
4. Two players grab one wheel or lever: both turn it, the second slips, or
   it is one player's until let go? (`prop_animinteractable`)
5. Both players pose a hand on one handle: should its output run twice?
   (`prop_handpose`)
6. Drawings on the whiteboards: shared stroke by stroke, or each game its
   own? (`func_dry_erase_board`)
7. Russell's one headset: does the first player to put it on move the
   story for both, and does the other get one? (`prop_russell_headset`)
8. Ammo found in the world: first come, or each player gets it, as resin
   does with `--resin everyone`? (`item_hlvr_clip_energygun` and the
   shotgun shells)
9. One health station, two players: whose vial heals whom, and whose use
   does the station show? (`item_healthcharger`)
10. Two players working one Combine console at once.
    (`item_combine_console`)
11. Should the other player see a hack being played?
    (`info_hlvr_holo_hacking_plug`)
12. Both players at one crafting station at once.
    (`prop_hlvr_crafting_station`)
13. One flashlight in `a2_headcrabs_tunnel`: does the second player get a
    light for the dark tunnel? (`item_hlvr_prop_flashlight`)
14. Weapons found in the world: HM-91's rule (every player gets one) is
    kept for later weapons unless the user changes it.

**Things a player touches (HM-273): checks only a person in VR can do**

1. How another player's grab, throw and hold of a prop look and feel from
   your side (the prop riding their hand, a throw arriving).
2. A door another player swings: does it feel solid when your hand meets
   it?
3. A wheel or lever another player turns: does your hand on it get pulled
   along, and does it feel right?
4. Whether a pressed button on the winch panel visibly goes in for the
   other player (a script can't move it).
5. Hand poses: does your hand snap to a handle the other player already
   holds?
6. Whether Xen lamp plants and tentacles react to the other player's
   body, and whether it matters that they don't.
7. Drawing on a whiteboard: does the other player's marker look right in
   their hand?
8. Putting on Russell's headset as the client's player.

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
