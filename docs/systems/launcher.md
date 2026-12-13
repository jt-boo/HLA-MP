# Launcher

covers: crates/app/Cargo.toml, crates/app/src/main.rs, crates/app/src/cli.rs, crates/app/src/launcher.rs, crates/app/src/window.rs, crates/app/src/setup.rs

> This page starts from the sections that were moved here from
> [Workspace and building](../../crates/README.md); it doesn't cover the whole
> part yet.

## The launcher (`hlamp`)

Run `hlamp` with no arguments for the launcher window:

- **Your name** (empty: your Steam name).
- **Start at**: the host's map, from a drop-down list
  (`launcher::START_MAPS`: chapter 1's start, then chapter 2's three maps,
  the chapter m3 shares; a `--map` given to `hlamp launch` that isn't one of
  them is added and picked). The status log's first line for a host is
  `host: starting at <map>`.
- **Everyone gets all resin found** (next to **Host a game**, on by
  default; HM-43): every player gets all the resin anyone stores; off,
  whoever stores it keeps it. `--resin everyone|first` for `hlamp launch
  --host`. The status log says `host: resin: <setting>`.
- **Host a game**: starts Steam (as Half-Life: Alyx, App ID 546560, or
  `HLAMP_STEAM_APP_ID`), waits for the relay network, makes a friends-only
  lobby and shows its **join code** with a **Copy code** button and an
  **Invite friends (Steam)** button (Steam's invite dialog: you pick who gets
  an invite; it may not open, since our app has no Steam overlay).
- **Join**: paste a join code, or **Wait for a Steam invite** (an invite you
  accept in Steam while the launcher runs; whether invites reach the app is
  checked at the m2 gate).
- Then, either way: finds the game, installs or updates the addon in
  `game/hlvr_addons/hlamp`, starts the game **in VR** with
  `-console -vconsole -vconport 29000 -novid`, waits for its console, loads
  the map with the addon (the host's **Start at** map, `a1_intro_world`
  unless another is picked; a joining player loads the host's map) and shows **Steam**, **Game**, **Session**,
  the **players** (slot, name, ping to the host) and a log. **Leave** ends
  the session; the game stays open.

A game that is already running is used as it is (it needs `-vconsole
-vconport 29000`), and its addon isn't replaced under it.

**Finding the game.** Steam's folder comes from the registry
(`HKCU\Software\Valve\Steam`, `SteamPath`); `steamapps/libraryfolders.vdf`
lists the library folders and what each holds; the one with App ID 546560 is
tried first, in the folder its `appmanifest_546560.acf` names, then the usual
`steamapps/common/Half-Life Alyx` in every library and the default install
folder. `--game-dir` overrides it.

**The addon** comes from `addon/hlamp` next to `hlamp.exe` (the bundle
players get), else from this repo. It is copied only when its files differ.

**Builds.** Steam is behind the cargo feature `steam`, off by default so
`cargo test` needs no Steam; players' builds use
`cargo build --release -p hlamp --features steam` and need `steam_api64.dll`
next to `hlamp.exe`. The window is the default feature `gui`: plain Win32
controls through `windows-sys`, which builds with the GNU toolchain as it is
(egui's current Windows crates need `dlltool.exe` on the PATH there).

### `hlamp launch`: the same without clicking

`hlamp launch` does what the buttons do, at once, in the window or with
`--no-window` in the terminal, for checks:

```
hlamp launch --host [--map M]          host (Steam)
hlamp launch --join ABC-DEFG           join by code (Steam)
hlamp launch --join-invite             wait for an invite (Steam)
hlamp launch --host --transport local [--listen 127.0.0.1:27100]
hlamp launch --join-addr 127.0.0.1:27100 --transport local
```

Other options: `--name`, `--novr` (start the game without VR, quietly as the
checks do: no window, sound or focus; `--show` to watch it), `--game-dir`,
`--addon`, `--vconport N`, `--no-window`, `--status-log FILE` (every status
line also goes to FILE), `--secs N` (stop after N seconds),
`--resin everyone|first` (a host: how resin is shared, HM-43),
`--hold-limit SECS` (a host: how long a level change waits for players
still loading, default 90, HM-46) and
`--remove-addon` (take the addon out at the end). A `--novr` game is closed
when the launch ends; a VR game is left running.

The status log has one line per change: `host: starting at <map>` (a
host), `steam: ...`, `game: ...`,
`session: ...`, `players: 0 host (0 ms, you), 1 bot_1 (3 ms)` (written when
someone comes or goes, or their ping is first measured), the app core's own
lines (`app: ...`) and `finished: <why>`. A one-PC check with a bot:

```
hlamp launch --host --transport local --listen 127.0.0.1:27150 --novr --quiet \
  --no-window --status-log status.log --secs 90 --vconport 29020 --remove-addon
hlamp-bot join 127.0.0.1:27150 --count 1 --seconds 12   # once the log says "game: playing"
```

Pings: the host times every player's round trip once a second and shares the
list (session protocol 2, `crates/net/README.md`).
