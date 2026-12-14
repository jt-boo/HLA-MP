# Puzzles and physics objects: what can be shared, and how

history: see docs/systems/shared-world.md

Research for P-1 m3 (see `docs/projects/P-1-history.md`, "m3 plan"), ticket HM-28.
The design asks for puzzles to be shared (solved by one player, solved for
everyone, and watched while it happens where possible) and for physics
objects to be the same in every game. This doc lists every puzzle kind in
chapter 2, says how each can be shared, and measures what HM-31 (physics) and
HM-33 (puzzles) need from props.

**Short answer.**

- **Puzzles.** Every puzzle in the chapter ends in outputs that the map wires
  to doors, lights and relays, and firing those outputs in another game
  (`FireOutput` from VScript) makes the same things happen there: the locker
  opens and its ammo appears, the power door opens, the quarantine tunnel
  opens, the winch puzzle turns green. So every puzzle can be **shared as
  solved**. Two can also be **watched**, because their progress is made of
  steps the game can replay: the winch button panel (each button press) and
  the hand-crank wheels (the wheel's turn and the door's height). The holo
  hacking puzzles and the multitool wire puzzle can't be watched: the hacking
  puzzles run in the hacker's own game with a random layout, and the wire
  puzzle's junctions can't be turned or read from script. The crafting
  station stays **per player**.
- **Physics.** Position and angles read exactly; velocity does not (it reads
  0 on a flying prop), so velocity comes from position samples. A prop is
  frozen and released without a jump by `DisableMotion` and `EnableMotion`.
  A frozen prop moved by `SetAbsOrigin` pushes other props but passes through
  players. A resting prop moved by `SetAbsOrigin` stays asleep, even in mid
  air. `OnAsleep` says a prop has settled. In a no-VR game only the `Use`
  input stands in for a pickup; the hand and glove events are first seen at
  the gate. Reading 125 props costs about 0.08 ms and moving them about
  0.16 ms.

Every claim names the run that showed it (`p1` to `p12`) or the entity lump
it was read from. Each run is a script of console steps in
`docs/research/puzzles-runs/`, run on 2026-12-10 by the `entdump` tool
(`crates/README.md`) in a game started without VR the quiet way
(`hlamp_check::game`), with cheats on, using the research probes
`addon/hlamp/scripts/vscripts/hlamp_puzzles.lua` (`hlp_*` commands) and
`hlamp_enemies.lua` (`hle_*`, from HM-27; `addon/README.md`). Console logs
stay out of the repo; the numbers below are copied from them.

## How it was measured

- **The map's wiring, from its entity lumps.** The console can't list an
  entity's output connections, so `tools/entlump.py` reads them from the map
  file itself (`<game>/game/hlvr/maps/<map>.vpk`, the same `.vents_c` lumps
  the game loads): every entity with its key values, and every connection as
  `output -> target.Input(param)`. Rows marked "lump" below come from that.
  Input and output names an entity accepts were checked against the names
  in the game's `server.dll` (`InputBeginHack`, `InputHackingPlugSuccess`,
  `InputSetComplete` and so on) before trying them.
- **One game stands in for two.** A puzzle is solved (or its outputs fired)
  in a fresh game the way a client would replay the host's result, and the
  entities its outputs drive are read before and after (`hle_info`: a
  `prop_dynamic`'s sequence, whether an entity still exists, what spawned).
- **Without VR the hands can't play.** Steps a player does by hand are fired
  from the console instead: `BeginHack` on a hacking plug, `PressIn` on a
  button, `Use` on a prop, `SetCompletionValue` on a wheel. What only hands
  can show is listed at the end for the gate.
- **Re-running.** `cargo run -p hlamp-check --example entdump -- --script
  docs/research/puzzles-runs/p6.txt --out <a folder outside the repo> --tag
  p6` (from the top of the repo), then search the log for `HLPOUT`, `HLEINFO`,
  `HLPTR` and `HLPBENCH`. `python tools/entlump.py
  "<game>/game/hlvr/maps/a2_hideout.vpk"` prints a map's wiring.

## The chapter's puzzles

From the entity lumps of `a2_quarantine_entrance`, `a2_pistol` and
`a2_hideout` (with HM-26's dumps, `docs/research/chapter.md`):

| Map | Puzzle | Entities |
| --- | --- | --- |
| `a2_quarantine_entrance` | Multitool wire puzzle | `info_hlvr_toner_port` `toner_port`, 7 `info_hlvr_toner_path`, 4 `info_hlvr_toner_junction`, the port's own plug `toner_port_plug` |
| `a2_quarantine_entrance` | Holo hack on a Combine locker | `info_hlvr_holo_hacking_plug` `27788_locker_hack_plug` (puzzle type 0) |
| `a2_quarantine_entrance` | Combine console (battery, racks, tanks, then a plug) | `item_combine_console` `17670_combine_console`, its plug `17670_console_hacking_plug` (type 5), 2 racks, 2 tanks, `item_hlvr_prop_battery` `battery_for_puzzle` |
| `a2_quarantine_entrance` | Crate under a window (climb) | `prop_physics` `puzzle_crate`, a `trigger_multiple` filtered to it |
| `a2_pistol` | Holo hack on the crafting station | `info_hlvr_holo_hacking_plug` `7939_crafting_hacking_plug` (type 1), `prop_hlvr_crafting_station` |
| `a2_pistol`, `a2_hideout` | Hand-crank wheel opening a roller door | `prop_animinteractable` `4464_135_interactive_wheel` / `4910_135_interactive_wheel`, `func_movelinear` doors |
| `a2_hideout` | Winch button panel | 16 `func_physical_button` `8271_winch_buttons_a` to `_q`, counters, branches, lights |

Not puzzles, but player-driven world changes handled the same way: the
train car doors in `a2_pistol` (`prop_animinteractable`, part of doors in
HM-30), the vortigaunt bell in `a2_hideout` (`prop_animinteractable` `bell`,
`OnCompletionA_Forward` starts the greeting scene), tap handles
(`prop_handpose` `OnHandPosed -> use`) and health stations
(`item_healthcharger`, per player).

### Holo hacking plugs (multitool hacks)

A plug starts a hack on `BeginHack` (p5: `OnHackStarted` fired, the puzzle
entity spawned next to the plug and the game printed a "Hacking Puzzle
Difficulty Log" with the puzzle's type). Outputs on the plug:
`OnHackStarted`, `OnHackSuccess`, `OnHackFailed`, `OnHackStopped`,
`OnPuzzleCompleted`, `OnPuzzleSuccess`, `OnPuzzleFailed` (`server.dll`
names); the chapter's maps wire only `OnHackSuccess` (lump).

| Plug | Type (from the game's log) | Solved outputs (lump) | Replayed in another game | Watched? | Verdict |
| --- | --- | --- | --- | --- | --- |
| `27788_locker_hack_plug` (locker) | Sphere Trace Hacking (p5) | `OnHackSuccess` (times 1): locker `SetAnimation(open)`, light on, `template_ammo_locker.ForceSpawn`, a radio line | `FireOutput("OnHackSuccess")` opened the locker (sequence `closed_idle` to `open`) and spawned `ammo_locker` (p6); firing it again added nothing, the connections fire once (p6) | No: the layout is random each attempt (the "Valid Point Distance" was 12.60 and then 12.06 in the same game, and the puzzle spawned at another place, p5) and nearly all its settings are `client` cvars (`find vr_hacking`, p5), so the puzzle runs in the hacker's own game | **Shared as solved** |
| `17670_console_hacking_plug` (console) | none logged: `BeginHack` fired `OnHackSuccess` at once (p11) | none on the plug; the console reads its plug itself (`hacking_plug` key, `InputHackingPlugSuccess`) | see the console below | Nothing to watch | **Shared as solved** (through the console) |
| `toner_port_plug` (wire puzzle port) | none logged: `BeginHack` fired `OnHackSuccess` at once and the plug was removed (p5) | none (lump); it opens the wire puzzle | see the wire puzzle | Nothing to watch | **Shared as solved** (through the wire puzzle) |
| `7939_crafting_hacking_plug` (crafting station) | Point Search Hacking (p7, p10) | none (lump); the station reads its plug itself (`hacking_plug` key) | `FireOutput("OnHackSuccess")` changed nothing on the station (p10) | No (as the locker) | **Per player** (below) |

Two things to know for HM-33:

- **A replayed success doesn't mark the plug as hacked.** After
  `FireOutput("OnHackSuccess")` the plug was still idle (`in_idle`), and
  `Disable` didn't stop a later `BeginHack` (p6). So on a client the plug can
  still be hacked again; connections that fire once won't repeat, but the
  hack itself can be played. Removing or disabling the plug's
  `hlvr_holo_hacking_plug_trigger` on clients after the host's success is
  the likely fix; it can't be tried without a multitool hand (gate).
- **The point search hack crashes a no-VR game.** Both times `BeginHack` on
  the crafting station's plug was fired without VR, the game closed about 2
  seconds after printing the puzzle's log (p7, p10). The sphere trace hack
  didn't (p5, p6). Checks without VR must not start that hack.

### Multitool wire puzzle (`a2_quarantine_entrance`)

The player opens the port (`toner_port_plug`, above), then turns junctions
with the multitool so power runs from the port along paths to the door.
Each path fires `OnPowerOn` and `OnPowerOff` as power reaches or leaves it
(lump): path 1 ends a hint and enables a timer, path 3 turns a light and a
hum on and off, path 5 opens the door (`powered_combine_door.SetAnimation
(open)`), marks the port complete (`toner_port.SetComplete(1)`) and plays a
radio line, path 7 drives an outlet timer.

| Question | Answer | Run |
| --- | --- | --- |
| Solved in another game by replaying? | Yes: `FireOutput("OnPowerOn")` on `toner_path_5` opened the door (`close_idle` to `open`) | p6 |
| Progress readable? | Partly: the paths' `OnPowerOn`/`OnPowerOff` outputs say which paths carry power (hookable like any output). Junctions have no script getters beyond the base entity's (111 functions, none about orientation) | p1, lump |
| Progress replayable? | Only its effects (lights, sounds, the door). Junctions have no input to turn them (`server.dll` lists none; `Use` did nothing), and `toner_port`'s `OnPlugRotated` input did nothing visible | p5 |
| Verdict | **Shared as solved**; others see its lights and hum follow along, not the wires and junctions | |

### Combine console (`a2_quarantine_entrance`)

The player pulls out racks and tanks, places the battery, then uses the
plug. The console's `OnCompleted` (lump) opens the quarantine tunnel
(`block_quarantine_tunnel.Kill`), triggers the shield relay, plays music and
autosaves; `OnBatteryPlaced` plays a sound.

| Question | Answer | Run |
| --- | --- | --- |
| Solved in another game by replaying? | Yes: `FireOutput("OnCompleted")` removed `block_quarantine_tunnel` and the game autosaved | p6 |
| By its own input? | `HackingPlugSuccess` alone did nothing without the battery in place (no `OnCompleted`, the tunnel block stayed) | p5 |
| Progress watchable? | Not tried: the racks and tanks are hand-driven (`item_hlvr_combine_console_rack`, `_tank`, a `prop_animinteractable` rack); the battery is a physics item (below) | |
| Verdict | **Shared as solved**; the battery's position is shared as a physics object, so others see it carried and placed | |

The puzzle battery (`battery_for_puzzle`, `item_hlvr_prop_battery`) is a
physics item spawned from a template on map spawn; five filtered triggers
around the room kill it and spawn a new one if it falls out of reach (lump).
Like any physics object it belongs to the host (HM-31); whether placing it
fires `OnBatteryPlaced` in the host's game when a client carries it in is a
gate check.

### Crate under a window (`a2_quarantine_entrance`)

`puzzle_crate` is a plain physics prop; a `trigger_multiple` filtered to it
(`filter_puzzle_crate`) enables a traversal (climb) point at the window on
`OnStartTouch` and disables it on `OnEndTouch` (lump). Nothing to replay but
the crate's position and the trigger's outputs: **shared** through physics
(the trigger runs in the host's game, its outputs are replayed).

### Hand-crank wheels (`a2_pistol`, `a2_hideout`)

The wheel's `Position` output drives the roller door's
`SetPosition` as it turns, and `OnCompletionA` disables the wheel and plays
the "door opened" sound (lump).

| Question | Answer | Run |
| --- | --- | --- |
| Wheel's turn readable? | Yes: its cycle reads 0.5 after `SetCompletionValue 0.5` (`GetCycle`) | p7 |
| Wheel's turn settable? | Yes: `SetCompletionValue 0.5` moved it to half; it did not fire `Position`, so the door stayed (384.0). `SetCompletionValueA 1` did nothing | p7 |
| Door settable? | Yes: `SetPosition 0.25` raised the door from 384.0 to 406.5 | p7 |
| Verdict | **Shared and watched**: the host sends the wheel's completion; clients set the wheel (`SetCompletionValue`) and the door (`SetPosition`), and replay `OnCompletionA` | |

### Winch button panel (`a2_hideout`)

Sixteen buttons; each `OnIn` adds to `8271_button_counter` (max 2) and flips
the status light; two of them (`_c` and `_o`) also add to
`8271_solution_counter` (max 2). When two are in, the branch picks success
(green light, buttons locked, `relay_open_eye_door`, autosave) or failure
(red light, buttons reset after 3 seconds) (lump).

| Question | Answer | Run |
| --- | --- | --- |
| Solved in another game by replaying? | Yes: `FireOutput("OnIn")` on `_c` and `_o` ran the counters to `8271_relay_puzzle_success` and `relay_open_eye_door`, and the game autosaved | p9 |
| Button inputs? | `PressIn` fired `OnPressed` but not `OnIn`, and the button didn't move; `SetPosition 1` and `SetPositionImmediately 1` didn't move it either | p8, p9 |
| Verdict | **Shared and watched**: each press's `OnIn` is replayed in order, so every game's counters and lights follow the same steps. Whether the buttons visibly go in on other games is a gate check | |

### Crafting station (`a2_pistol`)

**Per player.** The station's upgrades are bought with each player's own
resin for their own weapons, so using it is per player. Its unlock hack
can't be replayed either: the station reads its plug directly, and firing
the plug's `OnHackSuccess` didn't unlock it (p10). Each player hacks it in
their own game. Its one wired output, `OnPlayerNear`, triggers a zombie
scene (lump) and is shared like any other output.

## Physics objects

Measured on `plastic_container_1` crates (38 kg) spawned on the floor of
`a2_quarantine_entrance` near the console room, and the map's own props.

### Reading a prop

| What | Result | Run |
| --- | --- | --- |
| Position, angles | `GetAbsOrigin` and `GetAnglesAsVector` follow the prop exactly, every frame | p3 |
| Velocity | **Not readable.** `GetVelocity` and `GetAngularVelocity` read 0,0,0 while a crate flew about 43 units and turned 128 degrees; after `SetVelocity` they read back the set value while the crate didn't move. `GetLocalVelocity`, `GetBaseVelocity` read 0 too. Velocity has to come from position samples | p3 |
| Settled | `OnAsleep` fires about half a second after a moving prop comes to rest (landed by 9.86 s, `OnAsleep` at 10.32 s). It also fires when a bump moves a resting prop and it settles again. No `OnAwakened` was seen, neither from an impulse nor from a bump | p3 |
| Frozen props and `OnAsleep` | A prop with motion disabled fires `OnAsleep` **every frame** (140 lines in half a second for three crates), so `OnAsleep` means "settled" only for props with motion on | p4 |

### Moving a prop

| What | Result | Run |
| --- | --- | --- |
| `SetVelocity` | Does nothing to a physics prop (sets the value `GetVelocity` reads back, the prop stays) | p3 |
| `ApplyAbsVelocityImpulse` | Throws it: (0, 200, 300) sent a resting crate up about 48 units and about 43 units along, landing in about 1 second | p3 |
| `DisableMotion` (method or input) | Holds it in mid air where it is (a crate spawned at 260, 60 units over the floor, stayed there) | p3, p4 |
| `EnableMotion` (method or input) | Lets go from where it was put: three frozen crates at 250 to 260 all fell to rest at 200.67 within 0.6 s, whichever way they were released; `OnMotionEnabled` fires | p4 |
| Release without a jump | A frozen crate moved to a spot on the floor at its resting height and released settled by 4 units and 1.6 up (its angles were from its old resting pose); no jump | p4 |
| `SetAbsOrigin` on a frozen prop, through another prop | Pushes it: a resting crate in the path was shoved 74 units ahead | p3 |
| `SetAbsOrigin` on a frozen prop, through the player | Passes through: the player didn't move while a crate swept through their position (twice, once at floor height) | p3, p4 |
| `SetAbsOrigin` on a resting prop with motion on | It stays asleep where it is put: moved 60 units up into the air, it hung there for 3 seconds; pushed 10 units into the floor, it stayed there too. Contact wakes it (a crate landing next to one moved it, and it settled again) | p3 |

### Pickup, gravity gloves, drops and throws

| Source | What it gives | Run |
| --- | --- | --- |
| `Use` input on a prop (no-VR stand-in for a pickup) | game event `physgun_pickup` (`entindex`), then outputs `OnPhysGunPickup` and `OnPlayerPickup`, and `OnPhysGunDrop` 0.02 s later (activator: the player) | p3 |
| `+use` while looking at a crate | Nothing | p3 |
| `item_pickup`, `item_released` (VR hands) | Fields: `userid`, `item` (class), `item_name` (targetname), hand attachment. **No entity index**, so an unnamed prop can't be told from others of its class | `game.gameevents` |
| `grabbity_glove_pull`, `_catch`, `_locked_on_start/stop`, `_highlight_start/stop` | Carry `entindex` | `game.gameevents` |
| Prop outputs (`OnPlayerPickup`, `OnPhysGunPickup`, `OnPhysGunDrop`, `OnGlovePulled`, `OnAttachedToHand`, `OnDetachedFromHand`, `OnPlayerUse`) | Name the prop itself; accepted by `RedirectOutput` | p3, `server.dll` |
| `break_prop` event | `entindex` plus `player_held`, `player_dropped`, `player_thrown` (all 0 when broken by input or damage) | p3 |

None of the VR events fire in a no-VR game, so which of them (and which
prop outputs) a real hand grab, glove pull and throw produce is a gate
check. The plan for HM-31 is to listen to both the glove events (they carry
the entity) and the prop outputs, and to use `item_pickup` only as a hint.

### Breakables

| What | Result | Run |
| --- | --- | --- |
| `Break` input on a breakable prop (`bottle_o_gin`) | Breaks it in that game: the prop is removed, 3 gib pieces appear, `break_prop` fires | p3 |
| Damage (`TakeDamage`, 100) | Breaks it the same way | p3 |
| Glass (`func_shatterglass`) `Shatter` input | Shatters the pane, `OnBroken` fires (no activator); the entity stays. `Break` and damage did nothing more; no `break_breakable` event | p12 |

So a break is shared by firing `Break` (or `Shatter`) on the other games;
the gibs and glass shards are each game's own and won't match.

### Cost

Wall time for one pass over the props in one command, from the console
log's timestamps (VScript here has no clock: `os.clock` is missing and the
only time functions are `Time`, `FrameTime` and `LocalTime`, p2). Each
figure is a run of 20,000 to 50,000 passes taking 1 to 3 seconds, so the log's 0.1 s steps make it accurate to within about 10%.

| Props | Read (origin, angles, velocity, angular velocity) | Move (`SetAbsOrigin` and `SetAngles`) | Runs |
| --- | --- | --- | --- |
| 30 | 0.020 ms | 0.030 to 0.032 ms | p2, p4 |
| 125 (every `prop_physics` in `a2_quarantine_entrance`) | 0.080 ms | 0.16 ms | p2, p4 |

The 30-prop move matches HM-12's 0.03 ms. Even all 232 `prop_physics` of
`a2_pistol` would cost under 0.5 ms a frame to read and move, but props at
rest don't need sending at all: only those whose position changed since the
last sample, or that haven't fired `OnAsleep` yet. (`GetVelocity` can't tell
which are moving; it reads 0 for all of them, p1, p3.)

## Recommendation for HM-31 (physics)

- **The host simulates; a client's copy of a moving prop is frozen and
  placed.** Clients `DisableMotion` a prop while the host reports it moving
  and move it with `SetAbsOrigin`/`SetAngles` between the host's samples. It
  then pushes other props on the client (as the host's would) but never the
  player, so a client player can't be shoved by a copy.
- **Velocity is the difference of samples.** The host sends position and
  angles; when ownership passes (a player picks up or throws), the velocity
  handed over is computed from the last samples and applied with
  `ApplyAbsVelocityImpulse` after `EnableMotion`.
- **Settled is `OnAsleep` plus no change.** When the host's prop fires
  `OnAsleep` (and only for props with motion on), clients put their copy at
  the final place and `EnableMotion` it; it settles without a jump. A copy
  moved while asleep stays asleep, so late corrections can be applied
  without waking it.
- **Hold events from the prop and the gloves.** Hook the prop outputs
  (`OnPlayerPickup`, `OnPhysGunDrop`, `OnGlovePulled`,
  `OnAttachedToHand`/`OnDetachedFromHand`) and the `grabbity_glove_*`
  events; `item_pickup` has no entity index.
- **Breaks:** the host's `break_prop` (or a glass `OnBroken`) becomes a
  `Break` (or `Shatter`) on every game. (The glass half was built only in
  HM-69: until then a window broken in the host's game stayed whole on
  clients; see `docs/research/enemies.md`, "The glass-smasher zombie
  (HM-69)".)
- **Only moving props are sent.** At rest nothing moves; 125 props a frame
  would still cost only about 0.25 ms to read and move.

## As built (HM-31)

HM-31 built the physics design the tester asked for: whoever holds a prop
moves it, and its rest is the truth. The rules are in
`docs/projects/P-1-history.md` ("Physics props"); the code is `hlamp_net::props`
(ownership, epochs, playback, the send budget), `app/src/world.rs` (the
app's part) and the addon's "Physics props" section (`addon/README.md`).

**What two-game runs showed** (`hlamp-bot pair --world --props --map
a2_quarantine_entrance`, both games quiet, no VR; the client player's
pickups and throws stand in for hands with check commands):

| Check | Result |
| --- | --- |
| A prop the client's player picks up and throws | The host grants the claim, its game plays the client's samples back (23 to 33 samples per throw), and once the client's game reports the rest both games have it within 0.02 units of it |
| A prop knocked in the host's game | The client's game plays it back (121 to 255 samples) and both end within 0.05 units of the host's rest |
| Both games pick up one prop at the same moment | Exactly one claim wins (the host's, granted first); the other game drops it, freezes it and follows; dropped, it rests within 0.01 units in both |
| 20 props knocked at once in the host's game | All 20 rest within 0.09 units (or degrees) of each other in both games |
| A breakable the client's player breaks | The host's game breaks it too (its pieces are each game's own) |
| The same over a bad network (80 ms one way, 5% loss and reordering, 2% duplicates) with 2 bots | The same results; 0 console commands dropped |

**What the runs taught**, each now handled in the addon or the app:

- **Turning motion back on wakes a prop, and woken it creeps.** A copy set
  at the owner's rest and let go (`EnableMotion`) slid up to 5 units on a
  slope or relaxed half a degree, where the owner's copy had fallen asleep
  still creeping. So a copy is set frozen and let go two looks later (a
  place set in the frame motion comes back on is lost: the physics keeps
  the frozen place), then sent to sleep (`Sleep`); a copy already within
  0.1 units of the rest is only set, never re-woken.
- **A small slide just after a rest is settling, not a move.** For 3
  seconds after a rest is set, a slide of under 16 units that nobody caused
  is put back once still (at most 3 times) instead of becoming a new rest
  or a claim. A client copy that still won't stay is kept frozen at the
  rest ("parked") until the host moves it or the player comes within reach;
  the host's own copy that won't stay makes where it stays the new rest.
- **A player's body is solid only in its own game.** A prop that came to
  rest leaning on the player who threw it rests differently in another
  game, where that body isn't solid (it fell 1.2 units there and came back
  there each time it was put back). The checks step the player away before
  throwing; in play, the rest the owner reports is still the truth and
  other games park their copy at it.
- **Map props may sleep with motion off.** `ApplyAbsVelocityImpulse` did
  nothing to one; the check commands turn motion on first, as a hand would.
- **The owner is never out of reach of its own prop.** A thrown breakable
  that broke where it landed, far from its player, was refused as out of
  reach and stayed whole in the host's game; the host now takes removal
  and damage requests for a prop from its owner wherever its player is.
- **Near pitch 90 the same turn has other angles.** Rests are compared by
  the prop's axes, not angle by angle.

**Not shown without VR** (gate checks): a prop held in a real hand riding
the holder's avatar glove in other games (`WHOLD`, `hlamp_wride`), the
gloves' pull and catch, and pushes by a player's hands or body.

## Recommendation for HM-33 (puzzles)

- **Shared as solved, by outputs.** The host hooks the outputs listed above
  (`OnHackSuccess` on the plugs, the console's `OnCompleted` and
  `OnBatteryPlaced`, the wire paths' `OnPowerOn`/`OnPowerOff`, the wheels'
  `OnCompletionA`, the buttons' `OnIn`) and every other game fires the same
  output with `FireOutput`, marked as replayed so it isn't reported back.
  Connections that fire once stay once (p6).
- **Watched where the steps can be replayed:** winch buttons (each `OnIn`,
  in order) and wheels (completion plus the door's position).
- **Not watched:** holo hacks (random, run in the hacker's game) and the
  wire puzzle's junctions (no input). Other players see the result, and the
  wire puzzle's lights and hum as power moves.
- **After a replayed hack, stop the plug** on clients (likely its trigger),
  so a solved plug can't be played again (gate check).
- **Autosaves follow the outputs.** The console's and the winch's success
  outputs save the game (p6, p9; in a no-VR game the save goes to the save
  folder's root, not a player's slot). Replayed on clients they would save
  there too; HM-34 decides whether clients keep those saves.
- **Crafting station per player**, and checks without VR never start its
  point search hack (it crashes the game, p7, p10).

## As built (HM-33)

HM-33 built the puzzle recommendation above, with one change asked for in
review: a puzzle is never sent as "fire this output" but as **state** the
host owns, versioned like a door (`docs/projects/P-1-history.md`, "Puzzles are state
the host owns"). The code is the addon's "Puzzles" section
(`addon/README.md`), `app/src/world.rs` and `hlamp_check::world`
(`puzzle_kind`, `output_flags`).

| Kind | State | How a game applies the host's state |
| --- | --- | --- |
| Holo hacking plug (`OnHackSuccess`) | solved | fires `OnHackSuccess` once, then disables and removes the plug's trigger (`<plug>_trigger`) so it can't be hacked again |
| Combine console (`OnCompleted`) | solved | fires `OnCompleted` once |
| Wire path (`OnPowerOn`, `OnPowerOff`) | powered (flag `ON`) | fires `OnPowerOn` or `OnPowerOff` when its own path differs |
| Wheel or handle (`prop_animinteractable`) | turn in thousandths (`count`), solved at `OnCompletionA`; the turn keeps being shared once solved (HM-118) | `SetCompletionValue` (at most 0.999) and its `Position` output, which moves what it drives; when solved, `OnCompletionA` once; a client's copy has its return to completion off (HM-118) |
| Winch buttons | press counts (HM-30) | each new press replayed once |
| Crafting station's plug | per player | left alone |

A game fires an output only when its own puzzle isn't already in that state,
so a duplicate, a late copy, a repair or a snapshot fires nothing twice, and
a puzzle a client already solved by its own play is left alone. A client's
solve or turn is a request (`Event`, or `Progress`: protocol 8); while it
waits, the client keeps what it shows (a turn for up to 3 s, since the
host's game turns there in steps that must not turn the client's back).

**What two-game runs showed** (`hlamp-bot pair --world --puzzles
client|host --map <map>`, both games quiet, no VR; each puzzle's steps fired
by console in the solver's game: `hlamp_wtest` for a solve or power,
`hlamp_wturn` for a turn; every map both ways):

| Map | Solved in | Result |
| --- | --- | --- |
| `a2_quarantine_entrance` | the client's game, then (another run) the host's | The three hacking plugs, the console and all 7 wire paths: each solved or powered in the other game, the host's state changed exactly once each (from one client request each when the client solved); each replayed plug's trigger found and removed; all 16 puzzles the same in both; the locker and the powered door playing `open` and `block_quarantine_tunnel` gone in both |
| `a2_pistol` | both | The crank wheel half way: 500 in both, the roller door at z 429.0 in both (watched); then done: solved in both, the door open (z 474) in both; 4 changes of the host's state; the 4 train doors and the wheel the same in both; the crafting station's plug left per player |
| `a2_hideout` | both | The crank wheel as above (door at z 45.0 half way in both); the winch panel's `_c` and `_o` pressed: every button's count the same, and the eye door moved to the same place in both |
| `a2_quarantine_entrance`, `--net bad --bots 2` | the client's game | The same as the first row, 0 commands dropped |

Each run took 64 to 120 s with both games. One thing seen and not fixed
here: after the client's player solves the locker, its game keeps claiming
the ammo the host's game spawned, from about 2,200 units away (each claim
refused by the host; HM-42).

**What the runs taught**, each now handled:

- **A wheel set to exactly 1 wraps.** `SetCompletionValue 1` reads back as
  cycle 0 (p13), and in a client's game a turn sent there took its roller
  door back to a quarter (z 406.5 instead of 474) while the host's opened
  (the same steps in one game opened it fully, p14: why only the two-game
  run did is not known).
  Handles are set to at most 0.999; the `Position` output still carries 1,
  so the door opens fully. A cycle that reads 0 after more than half a turn
  counts as done.
- **A done handle still turns (HM-118).** Chapter 3's runs showed
  `a2_headcrabs_tunnel`'s two-handed lift (`twohander`) and the shotgun
  bar's wheel (`12712_shotgun_wheel`), both `returntocompletion`, at 1000
  in the client's game while the host's had run back (900; 2 to 7), and
  the repair gave up. Three causes: a done handle's turn was no longer
  reported or applied; a solve set the addon's record of the turn to 1, so
  a wheel back at cycle 0.002 read as 1 (the wrap rule above) and both
  games' records said 1000, which is why the chapter run's compare never
  saw it (it compared records, not the handles); and a client's own copy
  ran back by itself (its return to completion, which the map's outputs
  change: across the campaign's maps 41 outputs send
  `SetReturnToCompletionAmount` and 24 `EnableReturnToCompletion`; 13 maps
  have a handle with it on). Now the turn is shared done or not, the record follows
  the cycle, `WOBS`/`WINFO` read the cycle, and a client's copies have
  their return to completion off (`DisableReturnToCompletion`, at set-up,
  with each turn applied and whenever a copy moves by itself), so they
  hold the host's turn. The same runs' first eight steps then passed with
  neither in a difference. The full runs then showed a fourth cause, in
  `a2_train_yard` (HM-112's levers): a handle the map starts part way
  (`track_switch_lever` at 350, `train_switch_fake` at 1000) was 0 in the
  host's state, since only changes were reported, so the repair turned
  each client's lever to 0 (the fake one, which won't turn, over and over)
  while the host's stood where the map put it. The host's game now
  reports each handle's starting turn at its first look after `WREADY`.
- **A handle turns in steps in the other game.** The host's game reports
  each look while its wheel follows a client's turn; those earlier steps
  must not turn the client's wheel back, so the client keeps its own turn
  until the host's state reaches it.
- **A physbox parented to a door is not a prop.** The roller doors carry a
  `func_physbox` (`..._physbox_blocksound`); it moves with its door, so it is
  no longer shared as a physics prop (HM-31's rules would freeze and place
  it in a client's game).
- **Wire paths are far from the junctions.** `toner_path_5`'s origin is
  about 1,270 units from its port, so a request for a path's power is
  checked within 2,048 units of the player (256 for other puzzles).
- **Map logic in the solver's game runs as usual.** The console's solve
  removes `block_quarantine_tunnel` in each game by its own wiring; the
  winch panel's counters run the same steps in each game from the presses.

## What can be shared, for the tester at the gate

| Thing | Shared | Watched |
| --- | --- | --- |
| Locker hack, console, wire puzzle | Solved for everyone (HM-33) | Only the result (the wire puzzle's lights too) |
| Winch buttons, crank wheels | Solved for everyone (HM-33) | Yes: the buttons press by press, a wheel's turn as it goes |
| Crates, battery, bottles, glass | Positions, breaking | Yes |
| Crafting station | Per player | No |

## What only the gate can show

- Which events and outputs a real hand pickup, glove pull, catch, drop and
  throw produce, and whether a client carrying the battery into the console
  completes it in the host's game.
- Whether the winch buttons visibly go in on other games, and how a frozen
  copy of a prop looks while the host's player carries it.
- Whether disabling a hacked plug's trigger stops a client from hacking it
  again (HM-33 removes it; the runs found it in every game and removed it,
  but only a real multitool can try it).
- Which outputs a real hack, crank and junction fire with a hand, and
  whether they name the player as activator (the addon also counts a
  player within 192 units, 2,048 for a wire path, as the one playing).

## What wasn't tried

- Driving the console's racks and tanks from script.
- `ApplyLocalAngularVelocityImpulse` (it exists on every entity; p1).
- Ragdolls (`prop_ragdoll`) and `func_physbox`.
- The other hack types (point match, rod pull, point drag, core search):
  none is in this chapter.
