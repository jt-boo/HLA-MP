# App core

covers: crates/app/src/lib.rs, crates/app/src/app.rs, crates/app/tests/players.rs, crates/app/tests/two_apps.rs

## What it does

The App core is the part of `hlamp` that runs while players play. Each player
runs one copy next to their own game. It connects that game's developer
console to the session with the other players, and then, over and over:

- sends this player's head and hands to everyone else;
- draws every other player in this game as an avatar, moving 30 times a
  second, adding one when a player joins and removing it when they leave;
- puts the game in the right map with the HLA-MP addon running: the host's
  chosen map, or on a client whatever map the host is in;
- keeps going when the game's console drops or the game restarts;
- reports what goes wrong in the game (dropped commands, an addon of another
  version) as log lines instead of hiding them;
- hands the rest of the shared game to the parts that do it: the shared
  world (props, enemies, doors, desync repair) and level changes,
  checkpoints and respawns. Those parts are their own lines on
  [the map](../README.md) (Shared world, Level changes); the App core calls
  them at the right moments.

Players never start the App core by hand: the [Launcher](launcher.md) builds
one after it has connected to the session and started the game, and shows
its log lines and player list. For tests and local play, `hlamp host` and
`hlamp join` run the App core alone over the local transport (loopback
sockets, for testing on one PC), next to a game started with `-vconsole`:

```
cargo run --release -p hlamp -- host --map a1_intro_world --name alice
cargo run --release -p hlamp -- join 127.0.0.1:27100 --name bob --vconport 29001
```

Options: `--name NAME`, `--vconport N` or `--console ADDR` (the game's
VConsole, default 127.0.0.1:29000), `--transport local`, and for `host`
`--listen ADDR` (default 127.0.0.1:27100) and `--map MAP`. The rest of the
command line (`--resin`, `--hold-limit`, the game folder) is on the
[Launcher](launcher.md) page. It prints one line per thing that happens
(connected, who joined, map loads, dropped commands) and runs until closed.

## How it works

One `App` owns two links: a [console link](console-link.md) to the local game
(which reconnects by itself) and one side of the
[session](../../crates/net/README.md), either the `Host` or a `Client`.
`App::host` and `App::join` make it; `App::run` calls `App::step` until the
session ends or it is told to stop, then `App::shutdown`.

**One step.** Each `step` reads every line the game printed, pumps the
session (waiting a few milliseconds for it), reads the game again, and then
runs the timers: loading, probing, the level change's hold and the pose
write.

**What the app knows about the game** is a `GameState`:

- `Offline`: the console isn't connected (the game isn't running yet, or the
  link dropped).
- `Probing`: just connected; the app sent `hlamp_ping` and waits up to 3 s for
  the addon's `PONG`.
- `Idle`: connected, but the addon isn't running (the main menu, or another
  map).
- `Loading(map)`: loading that map with the addon.
- `Running(map)`: the addon runs in that map.

**Loading a map.** Whenever the game is `Idle`, or `Running` in the wrong
map, and the game has finished loading at least one map (the main menu
counts), the app loads the wanted map in three steps, as the
[In-game check](check.md) does: `addon_enable hlamp` (waiting up to 10 s for
"Addon 'hlamp' enabled", then going on anyway), `addon_play <map>` (waiting
up to 180 s for the game's "has joined the game" line), then the command that
starts the addon's script (waiting up to 15 s for its `HELLO`). A step that
times out is logged and tried again 10 s later. The wanted map is the host's
`--map`; without one, the host takes whatever map its addon says `HELLO`
from, and a client takes the host's map from the session. When the host's
game loads a map by itself (a save from its menu, a reload), the host starts
the addon again there and that map becomes everyone's.

**The host moves the session from its console (HM-363).** A `map <name>` or
`changelevel <name>` typed in the host's game console, or sent through the
launcher's command port, starts a load the host's app sees
(`CHostStateMgr::QueueNewRequest( Loading (<map>), n )` or
`Changelevel to <map>`; `levels::parse_map_loading`,
`levels::parse_console_changelevel`). `game_loads_map` makes that map the
wanted one at once, so the app never loads its `--map` back over it, as it
did when the addon's script didn't start in the new map ("Script not
found"): the app then loads the new map itself with the addon. Once the
addon says `HELLO` there, every client loads it as for any new map. Only a
map other than the one running and the menu's `startup` count; a client's
game loads maps only when its app says so.

**Has the game finished starting?** The app knows from the "has joined the
game" line, new or in the console's replay at connect. Every new console link
forgets it (it may be a new game, still starting). A game that sat in its
menu before the link can have that line before the replay's start (a VR game
fills the buffer fast), and the link can drop and come back once as the app
starts: so while `Idle`, with a map to load and no such line seen, the app
asks `status` every 3 s. Its `loaded spawngroup(...) : SV: [1: <map> | main
lump | mapload]` line names the loaded map (`startup` for the menu), and the
app logs "the game has <map> loaded" and goes on (HM-350).

**A paused game.** While `Running`, an addon that says nothing for 5 s is
pinged; if it answers, the game is paused (its script waits), so the app
sends `unpause`. An addon that keeps answering commands while its `POSE`
lines stopped for 5 s is paused too, and gets `unpause` as well (at most once
every 5 s). A VR game loaded by a console map command waits paused behind its
"press the trigger" screen, and a paused game falls out of step with the
session (HM-350). A game held still for a level change (`frozen_at`) is left
alone.

**A game that runs no commands.** The SteamVR dashboard pauses the game so
fully that it runs no console commands, so the ping goes unanswered. A game
that closed or crashed drops the console link, so a ping that goes unanswered
on a link that never dropped means the same game, with the addon still in its
map: the app logs "our game doesn't answer but is still there (paused,
perhaps by the SteamVR dashboard); waiting for it" and loads nothing. It
stays `Running` and waits (`unanswered`): no more pings and no pose writes
pile up in the frozen game. The addon's next line carries on as after an
answered ping (the avatars brought back in line, the newest poses written)
and the app logs "our game answers again after Ns". Before HM-351 the app
loaded the map again mid-play, throwing everyone's place away. A game hung
for good is waited for too (a reload wouldn't run either); closing it drops
the link and the map loads as for any new game.

**When the addon is running** (`running`): every avatar is added
(`hlamp_add`), and after a reconnect every slot not in the session is
removed first; every player's newest pose is marked to be written; on the
host a fresh addon starts a new map generation in the session; the shared
world is listed (`hlamp_wlist`); the map's scripted sequences are sent; and
the game is set up for play (nobody dies, its own save folder
`save/hlamp_<slot>`, the autosave rules), as Level changes says.

**Poses out.** The addon prints a `POSE` line for this player's head and
hands about 30 times a second; in VR it also carries each hand's fingers and
the weapon in a hand (HM-357). The app reads it and gives it to the session:
the host sets its own pose, a client sends it once it has a slot.

**Poses in and avatars.** A player joining (`Joined`) adds an avatar slot and
a player leaving (`Left`) removes it; the `hlamp_add` / `hlamp_remove`
command goes to the game at once if the addon runs, or when it next starts.
Slots past what the addon draws (`MAX_SLOT`) are logged and skipped. Each
incoming pose replaces that player's last one and marks them as moved.

**The pose write** keeps a steady beat of `Config::pose_interval` (30 a
second, the rate HM-12 measured as safe for the console). On each beat the
newest pose of every player that moved becomes one `hlamp_pose` command, and
all of them go in as few console packets as possible, together with the
shared world's moving props for that beat (at most
`world::COMMANDS_PER_PACKET` commands to a packet). Each write is due one
interval after the last one was due, so a late wake-up doesn't lower the
rate; after a gap longer than an interval the beat starts again from now
instead of catching up in a burst. A player who didn't move isn't written.
In the same beat a player whose fingers or held weapon changed since the
last write gets a `hlamp_gear` command (HM-357; `gear_sent` keeps what each
avatar was last given, and is emptied whenever the avatars are made again).
A fresh avatar has open hands and no weapon, so a player without VR never
needs one.

**Big writes go out in chunks (HM-375).** The game runs only so many
console commands a frame and drops the rest ("Command buffer full"). A
write of more than one chunk (`BURST_COMMANDS` commands or `BURST_CHARS`
characters; a client's game made ready gets every host state at once, about
750 on `a3_distillery`) goes into `backlog`: one chunk is sent, then
`hlamp_ping burst<n>`, and the next chunk only when that `PONG` is back (or
after `BURST_WAIT`). Anything sent while a chunk is unconfirmed waits behind
it, so the order holds. A dropped or new console link, or a new `HELLO`,
empties the backlog.

**Notices (HM-374).** The app also tells its own player what happens, on
the game's notice panel (`hlamp_notice`, built by
`protocol::notice_command`; the addon's side is in `addon/README.md`, "The
notice panel"): `<name> joined` on the host, `<name> is here` on a client
(everyone already there included), `<name> left` (the name read before the
avatar goes), and the level change hold's lines (see
[Level changes](levels.md)). A line that comes while the addon isn't
running is kept, the newest three (`NOTICES_KEPT`), and sent when it next
starts (`running`).

**Console drops and game restarts.** On every (re)connect the app pings the
addon. A `PONG` means only the link dropped: the addon survived, so the
avatars are put back in line and the shared world kept. No answer means the
game is fresh: the map is loaded again and the avatars added once the addon
says `HELLO`. While running, if the addon prints nothing for 5 s (and the
game isn't held still for a level change), the app pings again.

**What the game says wrong.** "Command buffer full" and "Command too long"
are counted (`ConsoleStats::dropped`) and logged, at most once every 5 s. An
addon whose protocol differs from the app's is warned about once and its
lines ignored; one whose `HELLO` names another version than `ADDON_VERSION`
is warned about once. The session host turns away a player whose app has
another version.

**The session ending.** A client that the host turns away, or whose
connection to the host is gone, ends the app with that reason. On
`shutdown` the app lets go of a game it held still, releases the level
change lock, takes every avatar out of the game, and a client says bye to
the host.

**Other players' rows.** `App::players` lists everyone in the session by
slot, this player included once it has one, with their round trip to the
host (the host's own is 0). The launcher's player list shows these.

**For checks.** `App::tap_console` sees every line the game prints (the game
takes one console client at a time, and the app is it), `App::command` sends
a command through the app, and `App::stats` counts the console packets and
commands the app wrote and the drops the game reported. `App::state`,
`App::avatars`, `App::world_stats` and the hold accessors let the
[bots and chapter runs](bots.md) wait for the right moment.

## Limits

- **One console client.** The game takes one VConsole client at a time, so
  while the app runs nothing else can talk to the game except through
  `App::command` and `App::tap_console`.
- **`hlamp host` / `hlamp join`** use the local transport only; Steam comes
  only through the [Launcher](launcher.md).
- **Avatars only up to `MAX_SLOT`**, the slots the addon draws.
- **30 pose writes a second** at most, by design: the console can't carry
  much more alongside everything else.
- **No answer is not a crash report.** When the addon doesn't answer, the
  app assumes the game restarted and loads the map again; a game stuck in a
  menu is loaded over once its first map has loaded.

## Where it lives

| File | What's in it |
| --- | --- |
| `crates/app/src/lib.rs` | the library `hlamp_app`: its modules and what it exports (`App`, `Config`, `ConsoleStats`, `ConsoleTap`, `GameState`, `PlayerRow`, `Session`, `ADDON_VERSION`, `WorldStats`) |
| `crates/app/src/app.rs` | `App` and `Config`: the console lines, the session events, loading, probing, the pose write and the calls into the shared world, level changes and resin; a test that `ADDON_VERSION` equals the addon's |

Tests (`cargo test -p hlamp`, no game or Steam needed):

- `crates/app/tests/two_apps.rs`: two or three apps, each on its own fake
  game console, in one session over the local transport: a pose on one
  console becomes a `hlamp_pose` on the other, join and leave add and remove
  slots, the client loads the host's map and follows it, a console drop and a
  game restart recover, a quiet addon is asked again, dropped commands are
  reported, and poses are written 30 times a second.
- `crates/app/tests/players.rs`: both sides list everyone with their ping,
  with consoles that never answer, and a leaving guest is taken off the
  host's list.

The shared world's and level changes' own tests (`crates/app/tests/world.rs`,
`crates/app/tests/levels.rs`) belong to those parts.

## Decisions

- **The app drives the game through its console only.** No injected code and
  no files the game reads while running: the addon prints tagged lines and
  takes console commands, so the same app works with any copy of the game.
- **A fixed beat for poses,** not a write per incoming pose: the console
  drops commands when flooded, and one packet per beat with every moved
  player in it is what HM-12 measured as safe.
- **Ask, don't guess, after a reconnect.** The ping tells a dropped link from
  a restarted game, so a surviving addon keeps its avatars and world, and a
  fresh one gets the map loaded again.
- **Everything goes through `step`.** One thread, one loop, no locks: the
  launcher, `hlamp host` / `join`, the bots' pair check and chapter runs and
  the tests all drive the same
  `App`, so checks exercise what players run.
- **Problems are logged, never hidden** (dropped commands, version and
  protocol mismatches), so a broken session says why.

## History

- HM-16 (2026-12-10): the App core bridges the game's console and the
  session: poses, avatars, loading the map, console drops.
- HM-19 (2026-12-10): the launcher runs the App core, and the player list
  shows pings (`players.rs`).
- HM-23 (2026-12-10): pose writes keep a steady 30-a-second beat.
- HM-29, HM-30, HM-31, HM-41 (2026-12-10): the shared world is wired in.
- HM-34, HM-46, HM-90 (2026-12-10 to 2026-12-12): level changes, checkpoints
  and respawns are wired in.
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-136 (2026-12-13): a client follows the host's level change by the map
  the event says it leaves; a failed level change is an ERROR line; the host
  logs when a player's game first takes part ("... has loaded the map:
  level changes wait for it"). See [Level changes](levels.md).
- HM-141 and HM-146 (2026-12-13): the "Running the app" section moved here
  from [Workspace and building](../../crates/README.md), then this page was
  written as the App core page of the living docs.
- HM-339 (2026-12-15): a client's own grenade that exploded in its game
  (`WBLAST`) becomes a blast request to the host (`client_blast`,
  `Action::Blast`, protocol 19); the host checks it (`check_blast`) and
  never restates a refused one that names no entity.
- HM-351 (2026-12-17): a ping that goes unanswered on a console link that
  never dropped (a game paused by the SteamVR dashboard) no longer loads the
  map again: the app waits for the game's next line. Checked with two desktop
  games, the host's game frozen for 60 s: neither game reloaded.
- HM-357 (2026-12-16): the other players' fingers and held weapon are drawn:
  they ride on the pose (protocol 20) and go to the game as `hlamp_gear`
  when they change.
- HM-374 (2026-12-17): the app sends its own game notice lines (`hlamp_notice`):
  players joining and leaving, and the level change hold.
- HM-375 (2026-12-17): big writes to the game go out in chunks the game
  confirms. A client that joined a second after the host's map loaded had
  about 750 host states written at once; the game dropped half, Jeff's
  spawn on `a3_distillery` among them, and the client never had him.
