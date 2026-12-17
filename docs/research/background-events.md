# Background events: what plays the same for every player (HM-355)

The tester found, in a VR session with a desktop client beside it, that the
background scenery wasn't the same in the two games: birds, observers,
helicopters, distant scripted props and other scripted events played on
their own in each game (RQ-60, with RQ-50's cases). This page is the
research behind HM-355: what drives those events, the ways they could be
matched, which way was chosen, and what is matched now and what stays each
game's own.

It builds on [What co-op needs to replicate](coop-requirements.md) (P-7:
every class's state, what changes it, and whether a game can run it alone),
[chapter.md](chapter.md) ("Story cues", "Random map logic") and
[Shared world](../systems/shared-world.md). The counts below are from the
campaign's 22 maps and their 3D skyboxes, read with the map tools
(`tools/storycues.py`, `tools/randomlogic.py`; 2026-12-16).

## What drives a background event

Nearly every background event is **map I/O**: a trigger, a look, a relay,
a timer, a random case or a scripted sequence's script event sends an
input to the entity that shows it. Under rule 4 a client's game doesn't run
the story: its `trigger_once`, `trigger_multiple` and `trigger_look` are
off, its random pickers, makers and templates are gone, so the relays
behind them fire in the host's game only. Before HM-355 only the classes
the story cues knew (scenes, sounds, music, speech, fades, `func_movelinear`,
`trigger_teleport`) were played in a client's game; every other input the
host's logic sent stayed in the host's game.

The inputs the campaign's logic sends, by the class that shows them (the
biggest kinds; all inputs, every map):

| What a player sees | Class | Inputs map logic sends | Driven by |
| --- | --- | --- | --- |
| Pigeons flying off, skybox flybys and dropships, cracking roof tiles, console doors, the balcony ladder, screens and signs | `prop_dynamic`, `prop_dynamic_override` | `SetAnimation` 717, `SetBodyGroup` 323, `Skin` 317, `TurnOff`/`TurnOn` 210, `SetDefaultAnimation` 94, `SetAnimGraphParameter` 75, `Color` 79, `Enable`/`Disable` 51, `Alpha` 14 | relays, branches, counters, random cases, the prop's own `OnAnimationDone`, sequences' script events, looks and triggers (the player walking near, looking, shooting) |
| Sparks, beams, scans, dust, fire, the birds fleeing the dropship | `info_particle_system`, `env_spark` | `Start` 1,496, `StopPlayEndCap` 662, `Stop` 295, `DestroyImmediately` 53; sparks 27 | random cases (485 starts), relays, templates, timers |
| Lights going on, off and flickering | `light_omni`, `light_spot` | `TurnOff` 346, `TurnOn` 271, `SetAppearance` 91, `SetLightEnabled` 36 | relays, hacking plugs, timers |
| Screen covers, window blocks, clips | `func_brush` | `Disable` 160, `Enable` 130 | relays, triggers, props breaking |
| The train's rumble, explosions' shake | `env_shake` | `StartShake` 27 | relays, timers, a train's path |
| Laundry drums | `func_rotating` | `Toggle` 7 | branches |
| Walkers, scene cops, scanners, the striders, a dropship | `npc_furniture`, `generic_actor` | scripted sequences and scenes | shared as scene puppets (HM-120); HM-184 |
| Flocks and cats on paths, Xen floaters | `xen_flora_animatedmover` | none from logic | each game's own player startles them |
| Idle loops (a pigeon pecking, a fan, `heli_01` circling in the skybox) | `prop_dynamic` | none | the model's own loop from map load |

**The 3D skybox has its own logic.** Each map's skybox is a sub-map
(`maps/<map>/<name>_skybox.vpk`, named by the map's `skybox_reference`),
loaded into the same game with its own entities and wiring. The map tools
read only the main map's lump before HM-355, so what is wired in a skybox
was invisible to them: `a1_intro_world`'s `relay_start_skybox_dropships`
sends `dropship_02` and `dropship_03` their `SetAnimation` 15 s and 26 s
after the refuge relay, and `a1_intro_world_2`'s
`@relay_skybox_heli_flyby_start` turns on and starts the helicopter and
dropship flybys (`3969_heli_flyby`, `3970_heli_flyby`,
`3975_dropship_flyby`) when the host's `trigger_heli_flyby1` fires. That
skybox also has a random flyby loop (`timer_skybox_heli_flyby2_loop`, a
random-interval timer, and `case_skybox_heli_flyby2_loop`, a shuffle) that
`randomlogic.py` had missed. These are P-7's "skybox dropships set off in
the host's game only" and "the client's flybys never leave their
`pre_idle`" (HM-184's `known.txt` lines).

## The ways to match them

1. **Replay the host's map I/O** (the story cues' way, HM-51). The host's
   addon hooks every output wired to a background entity; when one fires it
   reports the input, and every other game sends the same input to its own
   copy, which its own logic can no longer reach (renamed). Cost: one hook
   per wiring in the host's game and a small reliable message per input
   (cue count and last input in the entity's state). Reliable: the effect
   is the game's own (the same sequence, particle or light), started within
   a network trip of the host's; a lost message is made good by the next
   state; a late joiner gets the last input. It needs nothing new in the
   app or the protocol: a cue's `k` is once, music or state as before.
2. **Make every game pick the same.** Seed the random pickers and timers
   the same and let each game run its own logic. Not possible from the
   addon: VScript has no way to seed the engine's random numbers, a
   `logic_timer`'s random interval or a `logic_case` shuffle, and the
   triggers that start most events fire for one game's own player at its
   own moment. One different pick sends the two games down different
   chains for the rest of the map. Rejected; rule 4's "only the host
   picks" (HM-63) stays.
3. **Send each entity's state every tick** (sequence, cycle, skin, on or
   off), as enemies and puppets do. Needed where the host's game moves an
   entity by AI or physics, and already done for them. For logic-driven
   scenery it costs far more (hundreds of props, particles and lights a
   map, most of them still) and gains little: a particle's state can't be
   read or set from a script at all, and a prop's sequence started by the
   same input plays the same. Kept for actors (puppets, HM-120) and props;
   not used for scenery.
4. **Leave it each game's own.** Right where nothing in the map decides
   it: idle loops, flocks and cats on paths, particles that start on at
   load, unwired lights. Wrong for anything the story or a player starts,
   since a client's game then never shows it (rule 4).

**Chosen: 1, for every background class the host's logic sends inputs to,
and 4 for the rest.** It is the cheapest, it reuses the cue path that
already carries 3,500 scene, sound and speech wirings, and it matches what
a player sees: the same thing starts at the same moment in every game.

## What is matched now

`tools/storycues.py` lists, besides HM-51's cues (3,500 wirings), these
background kinds (with the skyboxes; 9,195 wirings in all):

| Kind | Classes | Inputs | Wirings, targets | A late joiner |
| --- | --- | --- | --- | --- |
| `anim` | `prop_dynamic`, `prop_dynamic_override`, `point_entity_fader`, `point_render_attr_curve`, `hl_vr_texture_based_animatable` | `SetAnimation`, `SetDefaultAnimation`, `SetPlaybackRate`, `SetAnimGraphParameter`, `Skin`, `SetBodyGroup`, `Color`, `Alpha`, `SetRenderAttribute`, `TurnOn`, `TurnOff`, `Enable`, `Disable`, `EnableCollision`, `DisableCollision`; `Start` | 2,098, 750 | the last input, but a played sequence or a fade's `Start` only while young (`once`) |
| `particle` | `info_particle_system`, `env_spark` | `Start`, `Stop`, `StopPlayEndCap`, `DestroyImmediately`; `StartSpark`, `StopSpark`, `ToggleSpark`, `SparkOnce` | 2,530, 992 | the last input (`SparkOnce` only while young) |
| `light` | `light_omni`, `light_spot`, `light_ortho`, `light_rect`, `light_capsule` | `TurnOn`, `TurnOff`, `Toggle`, `SetLightEnabled`, `SetLightColor`, `SetLightBrightness`, `SetAppearance`, `SetCustomAppearance` | 785, 251 | the last input |
| `brush` | `func_brush` | `Enable`, `Disable`, `Toggle` | 275, 122 | the last input |
| `shake` | `env_shake` | `StartShake`, `StopShake` | 27, 13 | a shake only while young |
| `mover` (added) | `func_rotating` | `Start`, `Stop`, `Toggle`, `SetSpeed`, `Reverse`, `StartForward`, `StartBackward` | with the movers: 91, 44 | the last input |

A target of any of these is now a shared entity whatever its class (as
every cue is), so its removal (`Kill`) is the host's too: the host's
`REMOVED` reaches every game.

In the RQ-60 terms: **pigeons flying off** (their `SetAnimation` scatter;
their removal was already shared), **the skybox dropships and helicopter
flybys** of both chapter 1 maps, **the strider's cracking footstep props**
(`vfx_footstep_animated_object`, from `ss_strider_enters_street_to_welding_spot`),
**the cable sparks the strider breaks** (`fx_cable_break_spark`,
`StopPlayEndCap` from `ss_strider_evac`), **the birds fleeing the gardeners'
dropship** (`particles_birds_evade_dropship`), the balcony ladder dropping,
the shootable cars' and consoles' skins and body groups, sparks, beams and
scans, lights and flickers, window blocks and screen covers, the train's
rumble, and the laundry drums now play from the host's logic in every
game.

Also fixed while looking:

- `randomlogic.py` reads the skyboxes too, so `a1_intro_world_2`'s random
  flyby loop is the host's only (`RANDOM_LOGIC` in `hlamp_world.lua`).
- `npc_proxy` is never listed: an engine helper each game makes for itself
  (after a save load the host's game made 9; RQ-50 saw them reported stuck
  in the client's game).

## What stays each game's own, and why

- **Idle loops** with no wiring (a pigeon pecking, a fan, a sign, the skybox
  helicopters `heli_01` to `heli_03` circling `a1_intro_world` from load):
  nothing sends them an input, so there is nothing to replay, and each game
  starts them at its own map load. They look the same, out of phase.
  `expected.txt` keeps the pigeons', rats', cat's and unnamed props' cycle
  rules; `heli_01` to `heli_03` stay a `known.txt` line under HM-184.
- **Flocks, cats and floaters on paths** (`xen_flora_animatedmover`): each
  game's own player startles them, and no logic drives them.
- **What starts on at load** (most particles, path particle ropes, unwired
  lights): the same in every game already.
- **Parenting** (`SetParent`, `SetParentAttachment`, `ClearParent`): not
  replayed. The parent's name may be another cue (renamed in a client's
  game) or a shared actor whose client copy is hidden behind a puppet, so
  the child would hang on the wrong thing. The strider's cable targets
  (`fx_cable_break_target_strider*`), the stunsticks and batons, and
  `@skybox_reference` riding the van are parenting; they follow the actor
  work (HM-184) and the van and train (HM-266).
- **Trains and paths** (`func_tracktrain`, `path_track`, `point_teleport`,
  `skybox_reference`): where they are is a place, not an effect; replaying
  `StartForward` from a different starting point ends somewhere else. The
  opening train is HM-266.
- **Monitors, world panels and movie textures** (`func_monitor`,
  `point_clientui_world_panel`): what a screen shows is per screen state
  (CSS classes, cameras), HM-190.
- **Scene actors** (`npc_furniture`, `generic_actor`: walkers, scene cops,
  scanners, striders, dropships): shared as puppets (HM-120); where their
  puppets go wrong is HM-184.

## Limits of the chosen way

- **A renamed target misses every input of a client's own logic,** not only
  the replayed ones. What a client's own logic would send it that isn't in
  the table (a parent, a `Kill`) comes only from the host: a removal as
  state, a parent not at all (above).
- **A source both games fire** (a shared puzzle's output, such as
  `item_hlvr_combine_console`'s `OnCompleted`) whose class is a player's
  own (`CUE_OWN`) plays in a client's game from its own source and again
  from the host's cue: a sequence restarts once. HM-51's sounds have the
  same.
- **A late joiner gets only each entity's last input**, so a prop that was
  re-skinned and then animated keeps its map skin.
- **Timing** is the host's plus one network trip; a cue's wiring delay is
  kept, so a delayed effect lands at the same moment.

## RQ-50's cases

| Case | What drives it | Covered by |
| --- | --- | --- |
| After `a1_intro_world`'s elevator some NPCs disappear in one game and stand still in the other | background walkers (`npc_furniture` on scripted sequences, `Kill` at a sequence's end) | scene puppets: HM-184 (a puppet that stays on its spawn idle); their removal is already the host's |
| The host had cops and the client citizens; a woman in a jumpsuit; a floating head and hands | template-made walkers and scene actors, picked at random by `case_walkers_groupA`/`B` and timers (the host's pick only, HM-63), drawn in a client's game by puppets with the host's look | scene puppets and looks: HM-184 (a puppet with the wrong model or missing body parts) |
| 9 `npc_proxy` reported stuck in the client's game after a save load | an engine helper, made by each game | **fixed here**: never listed |
| The strider scene's cables hang only in the client's game, maybe two sets | in `a1_intro_world` the cables are an actor, `npc_furniture cable`: in the flybys run its puppet played `strider_choreo_vista_wirework_cable` while the host's stood on its `pre_idle`, 2,857 units apart; in `a1_intro_world_2` `ss_strider_evac` parents the cable targets to `strider_evac` and ends `fx_cable_break_spark` with `StopPlayEndCap` | the sparks' end: **fixed here** (a particle cue); the cable actor's puppet and the targets following the strider: scene puppets and parenting, HM-184 |
| A large grey creature or dropship sat in the client's alley only | `basement_street_dropship` (`npc_furniture`, made by a template on `relay_start_alarm`, removed at its sequence's end) | scene puppets: HM-184 |
| A pigeon's fly-away isn't sent, only its removal | `SetAnimation` on a `prop_dynamic` pigeon from a trigger or look | **fixed here** (an `anim` cue) |

## How it was checked

- The map tools: `python tools/storycues.py "<game>/game/hlvr/maps" --counts`
  before and after (3,511 wirings, then 9,270 listed and 9,195 in the
  table), the regenerated `hlamp_storycues.lua` keeping every HM-51 line,
  and `tools/test_storycues.py` (the new classes and kinds, no parent or
  `Kill` cue, a load wiring, every kind known to the addon, the skybox
  sub-map).
- **The flybys run** (2026-12-16, `hlamp-bot chapter --route
  crates/bot/routes/flybys.route --quiet`, release build, plain network),
  against P-7's runs of the same route before the change
  ([P-7.md](../projects/P-7.md), "The examples, caught"):
  - Every story cue the host started played in the client's game, in every
    step (0 missing, at most 48 ms after the host's); 0 entities stuck,
    nothing gone in the client's game by its own logic.
  - `a1_intro_world_2`'s skybox flybys: before, `3969_heli_flyby`,
    `3970_heli_flyby` and `3975_dropship_flyby` stayed on their `pre_idle`
    in the client's game, 1,115 units off. Now no flyby difference at all:
    the run says HM-184's `_heli_flyby` `known.txt` line wasn't seen.
  - `a1_intro_world`'s skybox dropships: before, the client's
    `dropship_02` stayed on `dropship_idle` while the host's flew
    `intro_skybox_citadel_ascent_mute`, 1,434 to 3,019 units apart. Now
    both play the same sequence, 15 to 62 units apart while flying (the
    network trip).
  - Still different, as this page expects: `heli_01` to `heli_03` (idle
    loops from each game's load, 590 to 2,600 units apart), the street
    strider and the cable actor (scene puppets, HM-184), template-made
    beams the client's game has no copy of (`particle_beam*`, host only),
    and the van's `van_road_brush`, killed by the host's van scene (a
    `Kill` only, so not a cue; the van is HM-266's).
