# Launcher

covers: crates/app/Cargo.toml, crates/app/src/main.rs, crates/app/src/cli.rs, crates/app/src/launcher.rs, crates/app/src/window.rs, crates/app/src/setup.rs, crates/app/src/cmdport.rs, tools/game_cmd.py, tools/test_game_cmd.py

## What it does

The launcher is everything between a player clicking **Host a game** or
**Join** and playing. It is the `hlamp` program players run: a small window
that connects to the other players over Steam, finds Half-Life: Alyx, puts the
HLA-MP addon into it, starts the game in VR, loads the map and then shows who
is connected. `hlamp launch` does the same from the command line, which is how
the checks drive it without a screen.

Run `hlamp` with no arguments for the window:

- **Your name** (empty: your Steam name).
- **Host a game**: starts Steam (as Half-Life: Alyx, App ID 546560, or the
  App ID in `HLAMP_STEAM_APP_ID`), waits for the relay network, makes a
  friends-only lobby and shows its **join code** with a **Copy code** button
  and an **Invite friends (Steam)** button (Steam's invite dialog: you pick
  who gets an invite; it may not open, since the app has no Steam overlay).
  - **Everyone gets all resin found** (next to the button, on by default):
    every player gets all the resin anyone stores; off, whoever stores it
    keeps it.
  - **Start at**: the host's map, from a drop-down list: chapter 1's start
    (Entanglement, `a1_intro_world`), then chapter 2's three maps (`a2_quarantine_entrance`,
    `a2_pistol`, `a2_hideout`), the chapter the shared-world milestone covers.
    A `--map` given to `hlamp launch` that isn't one of them is added to the
    list and picked.
- **Join**: paste a join code and click **Join**, or click **Wait for a Steam
  invite** and accept an invite in Steam while the launcher runs.
- Then, either way, the window shows **Steam**, **Game** and **Session**
  status lines, the join code (a host), the **players** (slot, name, ping to
  the host) and a log. **Leave** ends the session (the button says
  "Leaving..." until it has); the game stays open. Once a launch has ended the
  status box says `Ended: <why>` and the button says **Back**, which returns
  to Host / Join. Closing the window also leaves the session.

How the player gets `hlamp` and plays a chapter with it is in the
[Player guide](../guide.md); the zip they download is the
[Player bundle](bundle.md).

## How it works

### One launch, in three steps

`launcher::run` takes a `Plan` (host or join, transport, name, map, VR or
not, and the check options below) and runs it to the end on its own thread:

1. **Connect.**
   - Steam: start the Steam API, wait up to 30 s for the relays, then make a
     friends-only lobby (a host, 20 s) or join one by code or by an accepted
     invite (20 s), and connect to the host over the relays (20 s,
     `hlamp_steam::messages::CONNECT_TIMEOUT`). With an empty name, the
     player's Steam name is used. The lobby, join codes and transport are the
     [Steam](../../crates/steam/README.md) part.
   - Local transport (checks only): a loopback socket, `LocalHost` listening
     on `--listen` (default 127.0.0.1:27100) or `LocalClient` connecting to
     `--join-addr`. Steam is then "not used".
2. **The game** (`prepare_game`): find its folder, install or update the
   addon, and start the game unless it is already running.
3. **Play.** The [App core](app-core.md) bridges the game and the session: it
   waits for the game's console, loads the map with the addon (the host's
   map; a joining player loads the host's map, as the Level changes part on
   the [map](../README.md) describes) and draws everyone else. Four times a second
   the launcher copies its state into the status: the game (waiting for the
   console, in the menu, loading or playing a map, and while a level change
   holds everyone, who is still loading), the session (`hosting, N players`,
   `joined as player N` or `waiting for the host to let us in`) and the
   player list.

The launch ends when the player clicks Leave (or closes the window), the
session ends, the game it started closes, or `--secs` runs out. A host then
leaves its Steam lobby. Whatever went wrong before playing ends the launch
with `failed: <why>`, which the window shows and `hlamp launch --no-window`
turns into a failing exit code.

### Finding the game (`setup.rs`)

Steam's folder comes from the registry (`reg query
HKCU\Software\Valve\Steam /v SteamPath`), else `C:\Program Files
(x86)\Steam`. `steamapps/libraryfolders.vdf` lists the library folders and the
App IDs each holds (read by a small VDF parser in `setup.rs`). The library
with App ID 546560 is tried first, in the folder its
`steamapps/appmanifest_546560.acf` names (`installdir`), then
`steamapps/common/Half-Life Alyx` in every other library, then the default
install folder. A folder counts when it holds the game's `hlvr.exe`. If none
does, the error lists every folder it looked in and says to install the game
or pass `--game-dir`. `--game-dir` overrides the search; a folder given there
without the game fails at once.

### The addon

The addon comes from `--addon DIR` when given, else from `addon/hlamp` next
to `hlamp.exe` (the bundle players get), else from this repo's `addon/hlamp`
(a developer build); a folder counts when it has `addoninfo.txt`. It goes
into `game/hlvr_addons/hlamp`:

- not there yet: installed (`addon installed`);
- the same files already there: left alone (`addon up to date`);
- different files: replaced (`addon updated`), unless the game is already
  running, when replacing files under it would break it. Then it is left
  alone, and the status says to close the game and start again to update it.

`--remove-addon` takes it out again when the launch ends (for checks).

### Starting the game

In VR the game starts as a normal process with `-vr` and the console link:
`-vr -console -vconsole -vconport 29000 -novid` (another port with
`--vconport`). VR is not the game's default: Steam's own launch entry passes
`-vr`, and without it the game runs on the desktop (its console says
"MovementType: Non-VR Walk", every render target is 0 x 0) and crashes as
the first map loads (HM-347). A VR game is left running when the launch
ends.

With `--novr` (checks) the game starts the way the
[In-game check](check.md) starts it (`hlamp_check::game::Launch`): quiet by
default (hidden desktop, no window, sound or focus), or shown with `--show`,
or as `hlamp-check mode` last said. The launcher closes a game it started this
way when the launch ends: it turns the addon off, sends `quit`, and ends the
process if the game hasn't quit within 30 s.

A game that is already running is used as it is. It needs to have been
started with `-vconsole -vconport 29000` for the app to reach its console
(the [Console link](console-link.md)). One exception (HM-348): a `--novr`
launch whose console port nothing answers on starts its own copy beside the
running one, closing that copy's one-copy lock first as the bots do
(`tools/close_instance_lock.py`, so Python is needed). That is a desktop test
player joining someone who plays in VR on the same PC: before, it took the
VR game for its own and waited for a console that was never opened.

A VR launch whose console port nothing answers on (HM-350) reads the running
copies' command lines (`Get-CimInstance Win32_Process` through PowerShell,
`hlamp_check::game::running_command_lines`). If every copy was started with
`-novr` (desktop test players), it starts its own VR copy beside them the
same way. Otherwise the running game may be the player's own VR game,
started from Steam without the link: the launch uses it and says so plainly
("a game is running in VR but its console doesn't answer on port N: using it
and waiting for its console", with what to do), instead of waiting without a
word (`choose_game`, `GameChoice::WaitForRunning`).

### The window (`window.rs`)

Plain Win32 controls through `windows-sys` 0.59: edit boxes, buttons, a
check box, a drop-down list, a list box and a read-only log. The launch runs
on its own thread; the window reads the launch's `Status` every 250 ms and
sends it `Cmd::Invite` (the Invite button) or `Cmd::Stop` (Leave, or closing
the window). Started by double-click, `hlamp` lets go of the console window
Windows gave it, so a player sees only the launcher; started from a terminal,
the terminal keeps its console.

### The status log

Every status change is also a line, stamped with seconds since the start:
on standard output with `--no-window` (or `hlamp launch` with the window), in
`--status-log FILE` when given, and in the window's log (the newest 400 to 500
lines). The lines are:

- `host: starting at <map>` and `host: resin: <setting>` (a host);
- `steam: ...`, `game: ...` and `session: ...`, each written only when it
  changes;
- `players: 0 host (0 ms, you), 1 bot_1 (3 ms)`, written when someone comes
  or goes, or their ping is first measured (the host times every player's
  round trip once a second and shares the list; see
  [Session protocol](../../crates/net/README.md));
- the App core's own lines, as `app: ...`;
- `finished: <why>` at the end.

A check can follow a whole run from this file, without a screen.

### The command line (`cli.rs`, `main.rs`)

`hlamp --help` prints the full usage. There are three ways to run it:

- `hlamp` alone: the window, nothing started.
- `hlamp launch [options]`: one launch started at once, in the window, or with
  `--no-window` in the terminal.
- `hlamp host` / `hlamp join ADDR`: the App core alone over the local
  transport, with the game already running and nothing found, installed or
  started. Its options are on the [App core](app-core.md) page.

`hlamp launch` does what the buttons do:

```
hlamp launch --host [--map M]          host (Steam)
hlamp launch --join ABC-DEFG           join by code (Steam)
hlamp launch --join-invite             wait for an invite (Steam)
hlamp launch --host --transport local [--listen 127.0.0.1:27100]
hlamp launch --join-addr 127.0.0.1:27100 --transport local
```

Other options:

| Option | What it does |
| --- | --- |
| `--name NAME` | your name (default: your Steam name; `player` on the local transport) |
| `--map MAP` | host only: the map to start at (default `a1_intro_world`) |
| `--resin everyone\|first` | host only: how resin is shared (default everyone) |
| `--hold-limit SECS` | host only: how long a level change waits for players still loading (default 90) |
| `--novr` | start the game without VR, as the checks do |
| `--show` / `--quiet` | with `--novr` only: watch this run, or keep it hidden (`--copy I/N` is also taken, as in `hlamp-check`) |
| `--game-dir DIR` | the game's folder (default: found through Steam) |
| `--addon DIR` | the addon to install (default: `addon/hlamp` next to `hlamp`) |
| `--vconport N` | the console port to start the game with (default 29000) |
| `--no-window` | no window: status goes to the terminal |
| `--status-log FILE` | also write every status line to FILE |
| `--console-log FILE` | write every line the game's console prints to FILE (checks: the launcher is the game's only console client, so nothing else can read it; the lines can show the Steam name and paths, so keep the file outside the repo) |
| `--secs N` | stop after N seconds |
| `--remove-addon` | take the addon out of the game at the end |
| `--command-port N` | take console commands for the game on 127.0.0.1:N and send its console lines back (see [The command port](#the-command-port-hm-346)) |

Mistakes are refused with a message and the usage, exit code 2: more than
one of `--host`, `--join`, `--join-invite`, `--join-addr`; none of them;
`--join-addr` without `--transport local`, or a code or invite with it;
`--map`, `--resin` or `--hold-limit` without `--host` (a joining player loads
the host's map and follows the host's settings); `--show` or `--quiet`
without `--novr`; a `--map` with spaces or `;` in it.

A one-PC check with a bot:

```
hlamp launch --host --transport local --listen 127.0.0.1:27150 --novr --quiet \
  --no-window --status-log status.log --console-log console.log --secs 90 \
  --vconport 29020 --remove-addon
hlamp-bot join 127.0.0.1:27150 --count 1 --seconds 12   # once the log says "game: playing"
```

### The command port (HM-346)

The game takes one console client at a time and the launcher is it, so
nothing else can reach a game while a launch runs. A test that has to drive
a running game (a desktop test player beside someone playing in VR) starts
the launch with `--command-port N`. The launcher (`cmdport.rs`) then
listens on 127.0.0.1:N, never another address: each line a client sends
(up to 510 characters, the game's limit) goes to the game as a console
command, and every line the game's console prints goes back to every
connected client. It is off unless asked for, and the window never opens
it.

`tools/game_cmd.py --port N` is the helper: `send LINE` (with `--match` to
keep only some of the answer), `where`, `others` (the avatars, from
`hlamp_dump`), `goto [SLOT]` (stand in front of another player, facing
them), `face [SLOT]`, `move FWD [RIGHT [UP]]` and `turn YAW [PITCH]`.
`getpos` answers with the eyes and `setpos` takes the feet, 64 units lower;
the helper allows for it. `goto`, `move` and `turn` turn `sv_cheats` on in
the game they drive, so they are for a desktop test player's game only,
never one someone plays in VR. No window focus is used.

Measured (2026-12-16, two desktop games on one PC in a1_intro_world): the
client's `goto`, `turn`, `face` and `move` all took effect, and the host's
`hlamp_dump` drew the client where the client said it stood.

### Builds (`Cargo.toml`)

The package is `hlamp`: the library `hlamp_app` (the launcher, the App core
and the rest) and the binary `hlamp`. Two cargo features:

- `gui` (on by default): the window, through `windows-sys`. Windows only; a
  build without it has `hlamp launch --no-window` and `host` / `join` only.
- `steam` (off by default, so `cargo test` needs no Steam): connects through
  Steam (`hlamp-steam/steam`). Players' builds use
  `cargo build --release -p hlamp --features steam` and need
  `steam_api64.dll` next to `hlamp.exe`. A build without it fails a Steam
  launch with "this hlamp was built without Steam".

How the workspace builds is on [Workspace and building](../../crates/README.md).

## Limits

- **Windows only** for the window and for finding the game (the registry,
  `hlvr.exe`).
- **Steam invites** reach the app only while the launcher runs and waits for
  one, and the Invite friends dialog may not open, since the app has no Steam
  overlay.
- **The start maps** are chapter 1's start and chapter 2's maps; other maps
  need `hlamp launch --host --map`.
- **An already running game** keeps the addon it has loaded, even when
  `hlamp` brings a newer one; the player has to close the game and start
  again.
- **The status log in the window** keeps only the newest lines (it drops the
  oldest 100 once there are more than 500).
- **`hlamp host` / `hlamp join`** use the local transport only; Steam comes
  only with `hlamp launch` and the window.

## Where it lives

| File | What's in it |
| --- | --- |
| `crates/app/src/main.rs` | the `hlamp` program: picks the window, `launch`, or `host` / `join`; hides the console on double-click |
| `crates/app/src/cli.rs` | `USAGE`, `parse_launch` (`hlamp launch`), `parse` (`host` / `join`), and their tests |
| `crates/app/src/launcher.rs` | `Plan`, `Status`, `Cmd`, `Reporter` (status and log), `START_MAPS`, `run`, the Steam and local connects, `prepare_game` and the play loop |
| `crates/app/src/window.rs` | the Win32 window and its tests (it runs hidden in tests and closes by itself) |
| `crates/app/src/setup.rs` | finding Steam and the game (VDF parsing), `ensure_addon`, the game's start options |
| `crates/app/Cargo.toml` | the package, its `gui` and `steam` features and dependencies |

Tests: `cargo test -p hlamp` runs the parsers' tests (`cli.rs`), the status
and failure tests (`launcher.rs`: a local launch with no game fails clearly,
codes need Steam), the game lookup and addon tests on temporary folders
(`setup.rs`) and the window's (a hidden window runs a launch, the host starts
at the picked map, the start map list). None needs Steam or the game.

## Decisions

- **Plain Win32 instead of a GUI crate.** eframe/egui was tried first, but
  its Windows crates (`windows-link`) need `dlltool.exe` on the PATH under the
  GNU toolchain, which a plain Rust install doesn't have. `windows-sys` 0.59
  links through import libraries that ship with the crate, so `cargo build`
  just works. The window is small, so native controls cost little code and
  look like any Windows tool.
- **Steam behind a feature.** `cargo test` and the checks run with no Steam
  client and no `steam_api64.dll`; only players' builds turn it on.
- **One launch path for the window and the command line.** Both build a
  `Plan` and call `launcher::run`, and every status change is a log line, so
  the checks exercise what players click without a screen.
- **The addon is never replaced under a running game,** since swapping files
  a running game has loaded breaks it.
- **A VR game is left running, a `--novr` game is closed.** Players keep
  their game when a session ends; checks clean up after themselves.

## History

- HM-19 (2026-12-10): the launcher window, `hlamp launch`, finding the game,
  installing the addon, and pings in the player list.
- HM-37 (2026-12-10): the host picks where to start (**Start at**).
- HM-55 (2026-12-10): `hlamp host` finds the game folder too, for the maps'
  scripted sequences.
- HM-43 (2026-12-11): **Everyone gets all resin found** and `--resin`.
- HM-46 (2026-12-11): `--hold-limit`, and the game status says who is still
  loading during a level change.
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-141 and HM-145 (2026-12-13): the launcher sections moved here from
  [Workspace and building](../../crates/README.md), then this page was
  written as the Launcher page of the living docs.
- HM-188 (2026-12-14): `--console-log FILE`, so the bundle check can read
  the game's console (for `HELLO` and Lua errors) while the launcher holds
  the only console connection.
- HM-242 (2026-12-14): the **Start at** list names chapter 1 Entanglement,
  as the game does (it said "Entry Point").
