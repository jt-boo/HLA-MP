# addon/: the in-game half of HLA-MP (Lua, VScript)

`addon/hlamp/` is a Half-Life: Alyx addon. It runs inside the game as VScript
(Lua), reports to the desktop app with tagged console lines and takes orders
through console commands. The desktop app (`hlamp/`, Rust) talks to it over
VConsole. See `docs/projects/P-1.md` for the plan.

```
addon/hlamp/addoninfo.txt                     name and version
addon/hlamp/scripts/vscripts/hlamp_main.lua   the script
addon/hlamp/scripts/vscripts/hlamp_bench.lua  a measuring script, only for hlamp-bench
addon/hlamp/scripts/vscripts/hlamp_enemies.lua  an enemy research probe (HM-27), only for research runs
addon/hlamp/scripts/vscripts/hlamp_puzzles.lua  a puzzle and physics research probe (HM-28), only for research runs
```

## Loading it

No Workshop Tools are needed for a script-only addon
(`docs/research/testing-without-vr.md`, section 4):

1. Copy `addon/hlamp` to `<game folder>\game\hlvr_addons\hlamp`
   (`hlamp-check` does this for you, and removes it afterwards).
2. With the game at the main menu, over VConsole:
   ```
   addon_enable hlamp
   addon_play a1_intro_world
   ```
   and wait for `Player ... has joined the game`.
3. Start the script:
   ```
   ent_create logic_script {targetname hlamp_main vscripts hlamp_main}
   ```

Running step 3 again is harmless: the game prints
`RegisterCommand replacing command already registered: hlamp_ping` and the
new copy answers.

Once started it prints a `POSE` line 30 times a second (the player's head and
hands) and waits for commands to draw other players.

## Tagged lines (protocol 2)

Every line meant for the desktop app looks like

```
HLAMP <protocol> <TAG> key=value key=value ...
```

- `<protocol>` is `HLAMP_PROTOCOL` in `hlamp_main.lua`, now `2` (1 had only
  HELLO and PONG; 2 added poses and avatars, HM-15). The Rust side
  (`hlamp/check/src/protocol.rs`, `PROTOCOL`) must match; a `cargo test`
  checks that they do. Change both together when the format changes.
- `<TAG>` is upper case.
- Values never contain spaces or `=` (the addon turns them into `_`), are at
  most 64 characters, and an empty value is printed as `_`.
- A **transform** `<t>` is a position and angles written as six numbers with
  two decimals, joined with commas: `x,y,z,pitch,yaw,roll` (game units and
  degrees, angles in (-180, 180]). `none` means there is none.

| Line | When |
| --- | --- |
| `HLAMP 2 HELLO version=<addon version> map=<map>` | The script has started. `version` is `HLAMP_VERSION`, which matches `addonversion` in `addoninfo.txt` (a test checks this too). |
| `HLAMP 2 PONG id=<id> map=<map>` | Answer to `hlamp_ping <id>`. |
| `HLAMP 2 POSE seq=<n> vr=<0\|1> head=<t> left=<t> right=<t>` | The local player's head and hands, 30 times a second (see `hlamp_rate`). `seq` counts up from 1. In VR: the headset (`GetHMDAvatar`) and each hand's glove (`GetVRHand(0)` left, `GetVRHand(1)` right). Without VR: `vr=0`, the head is the eyes (`EyePosition`, `EyeAngles`) and both hands are `none`. A VR part that is missing is `none`; the script never stops on one. |
| `HLAMP 2 RATE rate=<n>` | Answer to `hlamp_rate`. |
| `HLAMP 2 SLOT slot=<n> state=added name=<name>` | Answer to `hlamp_add`. `state=broken` if a prop could not be made. |
| `HLAMP 2 SLOT slot=<n> state=removed\|missing` | Answer to `hlamp_remove` (`missing`: that slot had no avatar). |
| `HLAMP 2 SLOT slot=<text> state=bad` | A slot that isn't a whole number from 0 to 15. |
| `HLAMP 2 AVATAR slot=<n> name=<name> ok=<0\|1> head=<t> left=<t> right=<t>` | One per avatar from `hlamp_dump`, in slot order: where its props are drawn now (`none` before its first pose, and for a hand it has no pose for). `ok=0` if a prop is gone. |
| `HLAMP 2 DUMP count=<n>` | Ends `hlamp_dump`'s answer. |
| `HLAMP 2 ENT i=<index> n=<walk> class=<class> name=<name> model=<model> origin=<x,y,z> angles=<p,y,r> parent=<index> sg=<spawn group>` | One per entity from `hlamp_entdump`, in entity index order. `n` is the entity's place in the game's own walk (`Entities:First`/`Next`, the order entities were made), `-` stands for no name, model or parent. Names are cut at 128 characters, models at 160. |
| `HLAMP 2 ENTDONE count=<n> map=<map> time=<game time>` | Ends `hlamp_entdump`'s answer. |
| `HLAMP 2 POSE_BAD at=<i> args=<n>` | A `hlamp_pose` command didn't parse; the rest of it was skipped. |
| `HLAMP 2 ERROR where=<smooth\|pose> what=<message>` | A Lua error inside the think, caught so the script keeps running. |

## Console commands

| Command | Does |
| --- | --- |
| `hlamp_ping <id>` | Prints `PONG`. Used by `hlamp-check` to prove the addon is loaded and answering. |
| `hlamp_rate <n>` | `POSE` lines a second, 0 to 90 (0 stops them; default 30, HM-12's rate). Prints `RATE`. |
| `hlamp_add <slot> <name>` | Draws another player in slot 0-15: a headset prop, left and right glove props and a name tag above the head, all non-solid, parked far outside the map until the first pose. Replaces what was in the slot. Prints `SLOT`. In the first second after the script starts (while its models finish loading) the avatar waits: poses sent for it are kept, and it is spawned, and `SLOT` printed, when that second is over. |
| `hlamp_remove <slot>` | Removes a slot's avatar. Prints `SLOT`. |
| `hlamp_pose <slot> <head> <left> <right> [<slot> ...]` | Sets the newest pose of one or more slots; prints nothing when all is well. `<head>` is six numbers (`x y z pitch yaw roll`), each hand six numbers or `-` for no hand (a player without VR; that glove is parked out of sight). A full slot is 19 arguments, so one command takes up to 3 slots (the console keeps only 510 characters and 62 arguments of one command, `docs/research/hla-modding.md`). For more players, send several `hlamp_pose` commands joined with `;` in one console packet (`protocol::pose_commands` in Rust builds them). Slots with no avatar are ignored. |
| `hlamp_dump` | Prints an `AVATAR` line per avatar, then `DUMP`. For checks. |
| `hlamp_entdump` | A developer command: prints an `ENT` line for every entity in the map, then `ENTDONE`. Used by the `entdump` research tool (`cargo run -p hlamp-check --example entdump`) and `tools/entcompare.py` to find entity ids every game agrees on (`docs/research/chapter.md`). A map has 1,000 to 1,400 entities, so the answer is long. |

**Smoothing.** Every frame (90 a second) each avatar part moves part of the
way to its newest pose, halving the distance left every 20 ms, so it glides
between updates (30 a second) and settles about 0.1 s after the last one.
Angles take the short way round. A part's first pose, or a jump of more than
256 units (a teleport), is taken at once.

**Models.** The avatar models are the ones KCOM used:
`models/props/choreo_office/headset_prop.vmdl`,
`models/hands/alyx_glove_left.vmdl` and `..._right.vmdl` (still in the game).
The script precaches them (`Precache`), so they load in maps that don't use
them; `hlamp-check` fails if the game says a model `is not loaded`. The
precached models finish loading a moment after the script starts: a prop
spawned with one in the first frames can print "requested is still pending
and is not loaded", so `hlamp_add` holds avatars added in the script's first
second (HM-22).

**Running the script twice** keeps the avatars (they live in the global
`HLAMP`) and only the newest copy's think runs, so poses aren't printed
twice. After a map change the old props are gone; their slots are forgotten
and must be added again.

## The measuring script (`hlamp_bench.lua`)

Not part of normal play: `hlamp-bench` (HM-12) starts it with
`ent_create logic_script {targetname hlamp_bench vscripts hlamp_bench}` to
measure the console. It still tags its lines with protocol 1 (it has its own `PROTOCOL`, apart
from the addon's, as `hlamp-bench` doesn't check versions). It prints
`HLAMP 1 BREADY` and registers `hlamp_b_*`
commands: `hlamp_b <seq>` (count one command), `hlamp_b_poses` and
`hlamp_b_packed` (count pose numbers sent as separate arguments or packed with
commas in one), `hlamp_b_len` and `hlamp_b_args` (report how much of a long
line or how many arguments arrived), `hlamp_b_print` (print numbered `TICK`
lines from a think function), `hlamp_b_spawn` and `hlamp_b_move` (spawn props
and move them), `hlamp_b_reset` and `hlamp_b_report` (zero and print the
counters as a `BENCH` line). The results are in
`docs/research/hla-modding.md`, "Console throughput".

## The enemy research probe (`hlamp_enemies.lua`)

Not part of normal play: the HM-27 research runs (`docs/research/enemies.md`,
steps in `docs/research/enemies-runs/`) start it with cheats on and
`ent_create logic_script {targetname hlamp_enemies vscripts hlamp_enemies}`
from an `entdump` script. It precaches the headcrab, zombie and Combine
soldier, prints `HLAMP 1 HLEHELLO` and registers `hle_*` commands: listing the
script API (`hle_api`, `hle_methods`, `hle_sig`), spawning and moving
entities (`hle_spawn`, `hle_spawnabs`, `hle_move`, `hle_go`, `hle_fire`,
`hle_throw`), reading them (`hle_info`, `hle_try`, `hle_graph`, `hle_att`,
`hle_watch` with `hle_watchgraph`, `hle_class`, `hle_near`, `hle_floor`,
`hle_scan`), copying one enemy onto another as a client would
(`hle_mirror`, `hle_puppetseq`, `hle_steer`, printing `HLEMIR` and
`HLESTEERST` once a second), and watching damage and deaths (`hle_damage`,
`hle_outputs`, `hle_events`). Its lines are tagged `HLAMP 1 HLE<kind>`.

## The puzzle and physics research probe (`hlamp_puzzles.lua`)

Not part of normal play: the HM-28 research runs
(`docs/research/puzzles-and-physics.md`, steps in
`docs/research/puzzles-runs/`) start it next to the enemy probe with
`ent_create logic_script {targetname hlamp_puzzles vscripts hlamp_puzzles}`.
It prints `HLAMP 1 HLPHELLO` and registers `hlp_*` commands: reporting an
entity's or a whole class's outputs (`hlp_hook`, printing `HLPOUT`) and
pickup, glove, break and save events (`hlp_events`, `HLPEVENT`), firing an
output as the game would (`hlp_fireout`), reading physics state once or
several times a second (`hlp_phys`, `hlp_track`, `hlp_moving`), spawning,
placing and throwing props (`hlp_spawnprop`, `hlp_set`, `hlp_vel`), moving a
prop along a line with `SetAbsOrigin` every frame (`hlp_sweep`), timing
reads and moves of many props (`hlp_bench`, `HLPBENCHSTART`/`END`) and
listing global functions (`hlp_globals`). Its lines are tagged
`HLAMP 1 HLP<kind>`.

## License

MIT, keeping KCOM's credit: see `LICENSE.md` at the repo root. No game files
are copied into this folder.
