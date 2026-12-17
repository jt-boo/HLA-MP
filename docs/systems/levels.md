# Level changes

covers: crates/app/src/levels.rs, crates/app/tests/levels.rs

## What it does

Level changes keep every player in the same map as the host, and put them
back together when they get split up:

- **The host leads level changes.** When the host's player reaches the end of
  a map, every other player's game changes level the same way, so each player
  arrives where the host's did, keeping their own health, ammo and inventory.
- **A client that reaches the end first waits.** A client's own level change
  triggers are off; its player waits there for the host.
- **Everyone arrives together.** After a level change, every game that has
  loaded the new map is held still until every player has loaded it (or a
  time limit passes), then everyone is let go at once.
- **The host's autosaves are the checkpoints.** When the host's game
  autosaves, every other player is moved to where the host's player stands.
- **Nobody dies.** Health stops at 1; a player who goes down is brought back
  with full health at the checkpoint or next to another player, so no game
  ever loads a save and nobody else's world changes.

A player who joins mid-session, or whose game isn't in the host's map, loads
the host's map the way any map is loaded; that part is the
[App core](app-core.md)'s "Loading a map". What players see is in the
[player guide](../guide.md).

## How it works

`crates/app/src/levels.rs` holds the pieces: reading the game's console
lines, building the addon's commands, the hold and the lock. `App` in
`crates/app/src/app.rs` (the [App core](app-core.md)) does the work with them
and sends the session messages (`LevelChange`, `Checkpoint`, `Loaded`,
`LevelWait`; see [Session protocol](../../crates/net/README.md)). The addon's
side (`hlamp_follow`, `hlamp_spot`, `hlamp_tp`, `hlamp_respawn`, `DOWN`,
`WAITLEVEL`) is in [the addon](../../addon/README.md).

**The host's level change.** The host's app reads two lines its game prints:
`Transitioning -- setpos X Y Z;setang P Y R` (where its player stands,
`parse_transitioning`) and `Changelevel <map> <landmark>`
(`parse_changelevel`; the later `Changelevel (<map>)` lines are ignored, and
a console `changelevel`'s `Changelevel to <map>` is a new map for the
session, not a level change: no trigger or landmark goes with it, so a
client loads that map from scratch; see the [App core](app-core.md), "The
host moves the session from its console", HM-363). It
tells everyone at once with `LevelChange`. While its game changes level it
turns the game's own arrival save off (`sv_autosave 0`) and turns it back on
4 s after the go (`ARRIVAL_SAVE_BACK`): that save writes the new map's state
where another game on the same PC would load it, which crashed that game.

**A client follows.** A client whose game is in the old map sends
`hlamp_follow X Y Z YAW MAP LANDMARK` (`follow_command`): the addon moves its
player to where the host's stood, then fires `ChangeLevel` on its own
(disabled) trigger there, so the game carries the player across the same
landmark. When no trigger is within 16 units of that place (map logic fired
it, or the host's player stood at a landmark outside it, as at
`a2_drainage`'s `to_trainyard`), the addon fires the trigger nearest the
landmark entity, or else the one nearest the place (HM-115). The console's
`changelevel` is used only in a map with no level change trigger: a disabled
trigger refuses it, and the game reads a landmark starting with `@` as
broken map options, so that level change never finished. A client not in
that map loads the new one as for any load.
Clients always run with `sv_autosave 0`. Which map the host's game leaves
(and its map generation) comes with the `LevelChange` event itself, as it
was when the message arrived (HM-136): on a busy machine the new map's `Map`
message can be read in the same pump and move the client's world on first,
which made the client load the new map from scratch instead of following.

**A level change that fails.** If the game never finishes the level change
(the map timeout, 180 s) or the addon doesn't start after it (15 s), the app
loads the map from scratch, which loses what the level change carries. It
says so with an `ERROR level change: ...` line.

**A map that map logic loads (HM-90).** At the end of `a1_intro_world` the
map loads the next one with a `map` command, and the game makes up the
landmark `<from>_to_<to>`, which no map has (`is_map_command_landmark`). The
console can't repeat that, so a client sends `hlamp_mapcmd <map>`
(`map_command`), which the addon runs through the map's own
`point_clientcommand`.

**Games on one PC take turns (`ChangeLock`).** A level change goes through
files every game on a PC shares (`save/*.hl?`), and two games changing level
at the same moment mixed up their players' health. So each app takes a lock
file, `game/hlvr/save/hlamp_levelchange.lock` (`change_lock_path`), from its
game's level change until 1 s after it has arrived (`FOLLOW_AFTER`). Another
app on the same PC waits for it; games on other PCs never see it. A lock
older than 2 minutes (`ChangeLock::STALE`) was left by an app that died and is
taken over; a folder that can't be written takes no lock, and the level
change goes on. Each game also saves in a folder of its own while in a
session (`save_set_subdirectory hlamp_<slot>`, `save_folder_command`), so
HLA-MP never touches the player's own saves.

**Everyone arrives together (HM-46, `LevelHold`).** Once the host's game has
loaded and listed the new map, it is held still with `FREEZE`
(`sv_cheats 1;host_timescale 0`; the game takes 0 as 0.001, about one frame
every 11 s, while it keeps drawing and answering its console). The host waits
for every client whose game takes part to say `Loaded` for the new map,
telling everyone who it waits for with `LevelWait`. A client whose game loads
first is held the same way. When the last one loads, or after the hold limit
(`HOLD_LIMIT`, 90 s, `--hold-limit` on the command line), everyone is let go
with `host_timescale 1` (`unfreeze_command`); anyone still loading joins as a
late joiner does. A client already loaded before the host's game was listed
isn't waited for, and a player who leaves while loading no longer counts. A
held client goes on by itself 30 s past the hold limit (`HOLD_SPARE`) if the
host's word never comes. Each held game's notice panel (HM-374) says so:
`Waiting for <names> to load` (without our own name), `Still waiting for
<names>` when the list changes, then `Everyone has loaded`, `Going on
without <names>` (the host's limit) or `No word from the host: going on`.
The game's loading screen runs no scripts, so nothing shows during the
load itself.

**Checkpoints.** When the host's game prints `ExecuteSave( autosave )`
(`is_autosave`; the save of the map being left and quick saves don't count),
its app asks the addon where its player stands (`hlamp_spot`) and sends that
place as the map's `Checkpoint`. Every other game moves its player there
with `hlamp_tp X Y Z YAW <why>` (`tp_command`). A client arriving in a map is
put at the checkpoint, or next to the host's player when there is none yet
(not while the host is out of the map, `in_map`: it is put there once the
host is back).
Player feet are worked out from the head pose without VR (`feet_of_head`:
64 units below the eyes, then lifted 4 so the player drops onto the floor).

**Nobody dies.** Every game runs `NO_DEATH` (`sv_cheats 1;buddha 1`). At 1
health the addon says `DOWN`, and the app sends `hlamp_respawn` (full
health, moved to the checkpoint or next to another player, host first;
`respawn_command`). HM-353: a barnacle holding the player lets go first
(its `LetGo` input, `hlamp_barnacles.lua`'s `S.barnLetGo`): a player who
went down in a barnacle's grip and came back elsewhere was still held, and
bitten 17 every 3 s wherever it stood, going down again and again. The
`RESPAWN` answer then says `letgo=1`, and the app's line adds "the
barnacle holding it let go".

**Only somewhere a player can stand (HM-354).** In a VR session the
desktop host had flown out of the world, and a client that went down came
back next to it, out of the world too (at about -23829, 19637, -11343).
Now the app's `respawn_place` passes over a checkpoint or a player whose
feet are outside the map (`in_map`: every axis within `MAP_LIMIT`, 16384
units, Source 2's world edge) and goes to the next player in the map; with
none, it sends a plain `hlamp_respawn`. The addon then checks the place
itself (`standable` in `hlamp_levels.lua`): inside the map, not inside a
wall, with a floor traced from 48 units above it to 96 below. A place that
passes is used with the feet put on that floor (+4); one that fails sends
our player to its last safe place instead (`S.safeAt`: where it last stood
with a floor under it, looked at every 0.5 s while it is up, forgotten on a
new map). With no place given, the player stays where it is unless there
is no floor there. `RESPAWN` says `place=given|safe|stay|none`, and the
app's line adds "nobody could stand there, so at its last safe place".
Measured (2026-12-17, two desktop games on one PC, a2_pistol, no
checkpoint): the host moved to -23829, 19637, -11343, the client went down
and stayed where it stood (`place=stay`); the host in the air 5,700 units
above the floor: the client went back to its last safe place
(`place=safe`); the host back on the floor: the client came back next to
it, on the floor (`place=given`).

## Limits

- **Cheats are on** in every game of a session (`buddha`, `host_timescale`),
  so the game's achievements are off for that session.
- **A level change costs the host's load time on a client on the same PC**,
  since games there take turns: about 27 s for both games in the two-game
  check.
- **A client can't lead.** Reaching the end of a map first means waiting for
  the host's player.
- **The hold limit is a guess** (90 s by default): a slow PC past it arrives
  as a late joiner, into a world that has already moved on.
- **Whether a held game's view keeps following the head in VR** was left to
  the gate that tested it in VR (HM-38); the hold was measured in games
  without VR.

## Where it lives

| File | What's in it |
| --- | --- |
| `crates/app/src/levels.rs` | the console line readers (`parse_changelevel`, `parse_transitioning`, `is_autosave`), the addon commands (`follow_command`, `map_command`, `tp_command`, `respawn_command`, `save_folder_command`), where a player comes back (`respawn_place`, `in_map`, `MAP_LIMIT`; HM-354), the game settings (`NO_DEATH`, `FREEZE`, `NO_ARRIVAL_SAVE`, `ARRIVAL_SAVE`), the timings (`HOLD_LIMIT`, `HOLD_SPARE`, `FOLLOW_AFTER`, `ARRIVAL_SAVE_BACK`), `LevelHold` and `ChangeLock`, with unit tests for each |
| `crates/app/tests/levels.rs` | a host app and a client app, each on a fake game console, over the local transport |
| `addon/hlamp/scripts/vscripts/hlamp_levels.lua` | the addon's side: `DOWN`, `hlamp_spot`, `hlamp_tp`, `hlamp_follow`, `hlamp_mapcmd`, `hlamp_respawn` and `levelThink` (`WAITLEVEL`), a module of `hlamp_main.lua` (P-5) |

The tests (`cargo test -p hlamp`, no game or Steam needed) in
`crates/app/tests/levels.rs` check that:

- the host leads level changes, checkpoints and respawns;
- games on two PCs change level together and are let go at once;
- a map the host's map logic loads is followed with the same command (HM-90);
- a player who never loads is left behind after the time limit;
- a player leaving while loading no longer counts;
- a level change that never arrives gives an ERROR line (HM-136);
- a console `map` or `changelevel` on the host moves the session to that map,
  the client follows, and the host's `--map` is never loaded back (HM-363).

Each test waits for conditions, never a fixed time, so it passes on a busy
machine: 30 of 30 with 6 copies at once beside 16 CPU-burning processes
(HM-136). A failed test prints what both apps said.

## Decisions

The full reasoning is in [P-1's history](../projects/P-1-history.md), "Level changes,
checkpoints and respawn (HM-34)", from the measurements in
[the chapter research](../research/chapter.md).

- **Clients follow with a real level change,** not a teleport or a map load:
  only the game's own level change carries the player's health, ammo and
  inventory across.
- **The host leads; a client that gets there first waits.** Letting a client
  start the change, or pulling the host's player along, would take the host
  away from what they are doing; the checkpoint after the change brings
  everyone together anyway.
- **Held with `host_timescale 0`,** not the game's pause or stopping enemies
  and physics one by one: one command stops game time for everything, the
  game keeps drawing and answering, it isn't the pause the player sees, and
  KCOM held its players' games the same way in VR.
- **Nobody dies, so nobody reloads.** A death loads the last save, which would
  undo that game's shared world; `buddha` and a respawn keep every world as it
  is.
- **Games on one PC take turns** through a lock file rather than running
  their level changes at once, since the files they share mixed up players'
  health.

## History

- HM-34 (2026-12-10): the host leads level changes, its autosaves are the
  checkpoints, and nobody dies.
- HM-46 (2026-12-11): everyone arrives together; games on one PC take turns
  changing level.
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-90 (2026-12-12): clients follow a map that map logic loads with a `map`
  command (the end of `a1_intro_world`).
- HM-148 (2026-12-13): this page was written as the Level changes page of the
  living docs.
- HM-136 (2026-12-13): a client no longer loads the new map from scratch when
  it reads the level change and the new map together (a busy machine); a
  failed level change is an ERROR line.
- HM-115 (2026-12-13): a client follows a level change whose trigger isn't
  where the host's player stood (the trigger nearest the landmark), so
  `a2_drainage` into `a2_train_yard` carries what it should.
- HM-363 (2026-12-17): a console `map` or `changelevel` on the host moves the
  session; `Changelevel to <map>` is no longer read as the map "to".
- HM-374 (2026-12-17): the level change hold shows on each game's notice
  panel: who it waits for, and when everyone goes.
