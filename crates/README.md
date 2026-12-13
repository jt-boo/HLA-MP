# crates: the HLA-MP desktop app (Rust)

The desktop half of HLA-MP, rewritten in Rust (see `docs/projects/P-1.md`).
It is a cargo workspace: `Cargo.toml` is at the top of the repo, and each
crate is a folder here. Run every `cargo` command below from the top of the
repo. So far it has:

| Crate | What it is |
| --- | --- |
| `vconsole` | The link to the game's developer console (VConsole, TCP 127.0.0.1:29000). `codec` frames packets (`CMND` out, `PRNT` in, every other kind passed through); `client` is a threaded client that reconnects on its own and turns console output into events. |
| `fake-console` | A fake game console for tests: a TCP server that speaks the same protocol, sends game-like startup packets and buffered output, replays scripted lines, answers commands and records every command it gets. |
| `check` (`hlamp-check`) | The scripted in-game check: copies the addon (`addon/hlamp`) into the game, starts the game without VR and without disturbing whoever is using the PC, loads a map with the addon, pings it over VConsole, checks the player's pose line and other players' avatars, and prints PASS or FAIL. Its `protocol` module reads the addon's lines (`POSE`, `AVATAR`, ...) and writes the `hlamp_pose`, `hlamp_add` and `hlamp_remove` commands. See "Running the in-game check" below. |
| `bench` (`hlamp-bench`) | Measures what the game's console carries: commands per second, bursts, line length, arguments, lines printed per think, and the cost of moving props. See "Measuring the console" below. |
| `net` (`hlamp-net`) | The players' session: the session protocol (hello with versions, slots for up to 16 players, poses, join and leave, map), the `Transport` trait the session talks to, a local transport over loopback sockets for many players on one PC, and the host that relays poses. No Steam code. See `net/README.md`. |
| `steam` (`hlamp-steam`) | The session over Steam: a `Transport` over Steam Networking Messages (relays, no port forwarding), friends-only lobbies with the session version and host in their data, short join codes, Steam invites, and `hlamp-steam-try` to try it under a real account. The Steam parts are behind the cargo feature `steam`, so `cargo test` needs no Steam. See `steam/README.md`. |
| `app` (`hlamp`) | The app players run. Its launcher window hosts (a friends-only Steam lobby with a join code) or joins (by code or Steam invite), finds the game through Steam's library folders, installs or updates the addon, starts the game in VR with the console link and shows who is connected with their ping. Its core connects the local game's console to the session, sends this player's head and hands, draws everyone else as avatars, and makes a joining player's game load the host's map with the addon. See "The launcher" and "Running the app" below. |
| `bot` (`hlamp-bot`) | Fake players: `hlamp-bot join` adds 1 to 15 bots to a session, each moving its head and hands in a scripted pattern (circle, wave, walk); `hlamp-bot check` starts one game, hosts for it with the app, adds bots up to 10 players and checks every avatar follows its bot; `hlamp-bot pair` starts two copies of the game, one hosting and one joining, and checks each draws the other player; `hlamp-bot chapter` drives two games and two bots through a whole chapter from a route file and compares the shared worlds after every step; `hlamp-bot runs` does a route's three chapter runs (plain and `--net bad` under two seeds) and records each in a results file. See "Bots" below. |

## Setting up

Install Rust with [rustup](https://rustup.rs). On this project's Windows PC it
was installed with the GNU toolchain, which needs no Visual Studio:

```
rustup-init.exe -y --default-host x86_64-pc-windows-gnu --profile minimal -c clippy -c rustfmt
```

The MSVC toolchain works too if the Visual Studio C++ build tools are
installed. Open a new terminal afterwards so `cargo` is on the PATH (or add
`%USERPROFILE%\.cargo\bin` to it).

## Running the tests

From the top of the repo (where `Cargo.toml` is):

```
cargo test
```

No game, headset or network is needed: everything runs against the fake
console on a free local port. A run takes a few seconds and ends with every
`test result:` line saying `ok`. What is covered:

- `vconsole/src/codec.rs` (unit tests): the exact bytes of a `CMND`, long
  commands and lines (over 256 bytes, the size that broke KCOM), the 65535-byte
  limit, `PRNT` text starting at byte 40, unknown packet kinds, bytes arriving
  one at a time, and a broken length.
- `fake-console/tests/client.rs` (integration tests, real TCP):
  - the round trip: the client sends a command, the fake console records it
    and answers with `PRNT` lines the client decodes;
  - `echo`, unknown commands and commands joined with `;`;
  - the game's startup burst (thousands of `CVAR` packets) and the
    "Buffered Messages" replay, which is marked so it isn't taken as new output;
  - packets split into small pieces, and a 2,000-character command;
  - reconnecting after the game drops the connection or sends bad data;
  - waiting for the game to start, and closing cleanly.
- The example in `fake-console/src/lib.rs` runs as a doc test.
- `check/src/` (unit tests): the addon's tagged lines and pose commands
  (`protocol.rs`: POSE and AVATAR lines, broken ones refused, pose commands
  for 10 players within the console's 510-character and 62-argument limits),
  copying the addon in and out of a game folder (`addon.rs`), the game's
  launch options and command line, and starting and ending a process on the
  hidden desktop (`game.rs`); and that the Lua addon and the Rust side agree
  on the protocol and addon version (`lib.rs`).
- `check/tests/fake_game.rs` (integration tests): every step of the in-game
  check against a fake console playing the game, passing, and failing at the
  right step when the addon isn't mounted, no PONG comes, the addon speaks
  another protocol, the PONG names another map, the game has exited, or the
  main menu never comes; and the avatar check passing, and failing when
  avatars don't move, jump instead of gliding, stay after removal, a model
  isn't loaded, or hands are reported without VR.
- `steam/src/` (unit tests) and `steam/tests/session.rs`: join codes (round
  trips, forgiving reading, bad codes), the lobby data a joiner checks
  (missing, other version, no host), the App ID setting, and the Steam
  transport's handshake on an in-memory network (connect, packets in order,
  bye, peer ids not reused, strangers and stray messages ignored, lost
  unreliable packets, failed sessions), plus a full session (three players
  join, a pose is relayed, one leaves, the host goes away) over it.
- Story cues (HM-51): `net/src/cues.rs` (a cue plays once, a doubled one
  never, a lost one is made up by the next state, news keeps the wiring's
  delay whatever the clock, a late joiner skips old lines and scenes but
  keeps music and what stays set, and a joiner whose clock can't tell yet
  skips lines), `check/src/world.rs` (`WCUE` read, `hlamp_wcue` written) and
  `bot/src/route.rs` (the `near` and `same` route lines, and the story cue
  routes read).
- The desync repair (HM-40): `net/src/digest.rs` (equal worlds give equal
  digests in any order; a changed field, a missed version or an entity a
  game shows otherwise marks exactly its bucket; what a client's game made
  by itself goes or stays), `net/tests/world.rs` (the digest reaches every
  client after the states it covers, a reply comes back to the host, and
  the repair reaches the asking client only, under a bad network),
  `app/src/desync.rs` (reading `WOBS` lines; doors, props, puzzles, buttons
  and enemies compared with their slack) and `app/src/world.rs` (a changed
  field found and repaired, a missed state asked for again, a lost prop
  made again and an entity the host has gone removed, a door on its way
  looked at again, three repairs at most, unknown entities removed or
  kept).

Before a commit, format the workspace and commit the result with the
round (HM-68: the whole workspace was formatted once, so `cargo fmt` only
ever changes the files a round touched):

```
cargo fmt --all
cargo fmt --all --check
```

`cargo fmt --all --check` has to pass on what is committed; a round that
leaves it failing leaves the next worker unrelated changes. `cargo test
--workspace` runs it too (`check/tests/fmt.rs`, HM-80) and fails naming the
unformatted files; it is skipped, with a printed note, only when rustfmt
isn't installed. Also worth
running:

```
cargo clippy --all-targets
```

`hlamp-check`'s tests also guard the addon's scripts: every
`Convars:RegisterCommand` in `addon/hlamp/scripts/vscripts/*.lua` must use
its own name, because a second registration silently replaces the first
(HM-63 broke `hlamp_whurt` that way).

### Before handing back a round

The tests have to pass on what is committed, not on the working tree:

1. Run `git status` before and after the work. A modified file the round
   didn't touch is named in the round summary (what it is, who it seems to
   be from); it is never assumed to be the tester's and quietly left.
2. After committing, run the tests on a clean checkout of the commit, so
   nothing uncommitted can make them pass:

   ```
   git worktree add --detach <scratch>/hlamp-check HEAD
   cd <scratch>/hlamp-check
   cargo fmt --all --check
   CARGO_TARGET_DIR=<repo>/target/checkout cargo test --workspace --no-fail-fast
   cd <repo> && git worktree remove --force <scratch>/hlamp-check
   ```

   A copy of the repo builds into its own target folder, never the one
   `cargo test` in `<repo>` uses: cargo can reuse a crate built from
   the copy, and anything that crate fixed at build time (`env!`) then
   names the copy, which is deleted afterwards (HM-78). `target/checkout`
   is kept between checks, so only what changed is built again. The same
   goes for routes, checks or bots run from any other copy or scratch
   folder: give them their own `CARGO_TARGET_DIR`.

   Code that needs a file in the repo (the addon, `tools/`, a bot route)
   finds the repo with `hlamp_check::repo_root()`, which looks when the
   program runs, never with `env!("CARGO_MANIFEST_DIR")` alone.

   A fresh Windows checkout has CRLF line ends (`core.autocrlf`), so a test
   that reads repo files must not depend on `\n` (HM-61).

## Using the client

```rust
use std::time::Duration;
use vconsole::{Client, Event, Options};

let client = Client::connect(Options::default()); // 127.0.0.1:29000
client.wait_connected(Duration::from_secs(60));
client.send_command("echo hello")?;
let line = client.wait_for_line(Duration::from_secs(5), |l| l == "hello");
```

The game must be started with `-vconsole`, and it serves one VConsole client
at a time, so close the `vconsole2.exe` window first. See
`docs/research/testing-without-vr.md` and `docs/research/hla-modding.md`
(section 2) for what the game sends.

## Running the in-game check

`hlamp-check` runs the real game once, end to end. It needs Half-Life: Alyx
installed and Steam running and signed in; no headset, no SteamVR and no
Workshop Tools. The game must not be running already (close it first).

From the top of the repo:

```
cargo run --release -p hlamp-check
```

or build once (`cargo build --release -p hlamp-check`) and run
`target\release\hlamp-check.exe`. It takes about 25 to 30 seconds and prints:

```
hlamp-check: addon copied to <game folder>\game\hlvr_addons\hlamp
hlamp-check: started the game (quiet: no window, no sound), process 28548
hlamp-check: connected to the game's console
hlamp-check: main menu is up
hlamp-check: addon enabled
hlamp-check: map a1_intro_world loaded with the addon
hlamp-check: addon 0.2.0 said hello
hlamp-check: pong 979780 from a1_intro_world in 34 ms
hlamp-check: local pose line: head at -256.31,1984.00,-1833.93,0.00,90.00,0.00 (no VR, no hands)
hlamp-check: added avatars in slots 0 and 2
hlamp-check: sent 15 pose updates to both
hlamp-check: both avatars are where they were sent (within 0.00 units)
hlamp-check: a 100-unit step glides: 0.00 units in the first frame, there after 600 ms
hlamp-check: removed slot 2; slot 0 is still there
hlamp-check: closed the game
hlamp-check: addon removed from the game folder
PASS: addon 0.2.0 answered ping 979780 on a1_intro_world in 34 ms; pose line seen, 2 avatars moved by 15 updates and found within 0.00 units, one removed (25s in all)
```

After the ping it checks poses and avatars in the same game (HM-15; skip
with `--ping-only`): a `POSE` line of the player must come, without VR and
without hands; two avatars are added (slot 0 with hands, slot 2 without, as
for a player not in VR), moved by 15 updates at 30 a second (each one packet
of `hlamp_pose` commands joined with `;`, built by `protocol::pose_commands`),
and `hlamp_dump` must find them at their last pose within 0.5 units and 1
degree; a 100-unit step sent in the same packet as a dump must not have
arrived yet (the avatar glides) and must have after 600 ms; then slot 2 is
removed and the next dump has only slot 0. A model the map hasn't loaded
(`is not loaded`), a dropped command (`Command too long`, `Command buffer
full`), a Lua error or the addon's own `ERROR`/`POSE_BAD` lines fail the
step they appear in.

The last line starts with `PASS` (exit code 0) or `FAIL: <step>: <why>`
(exit code 1; 2 for a setup problem such as the game already running). The
game it started is closed either way, and the addon is taken out of the game
folder again (along with `game\hlvr_addons` if the check created it).

**It stays out of the way.** By default the game runs with `-nosound` and
`-nowindow`, on a separate hidden Windows desktop, so it plays no sound, shows
no window and never takes the keyboard focus: the PC can be used normally
while it runs. (With `-nowindow` alone the game still took the focus with an
invisible window; the hidden desktop is what stops that. See
`docs/research/testing-without-vr.md`, section 5.) The game's own start-up
output, which contains the Steam ID, is not passed through.

**Pictures in a quiet run (HM-65).** With `-nowindow` the game draws
nothing, so `jpeg_screenshot` saves blank pictures. With the environment
variable `HLAMP_QUIET_WINDOW` set (to anything but empty), a quiet game
gets a 960x540 window instead, on the same hidden desktop: still no sound,
nothing on screen and never the focus, but it draws, so pictures are real
(for example `HLAMP_QUIET_WINDOW=1 hlamp-bot pair --enemies --shots DIR`).
It costs the GPU work of drawing, so it is off by default.

### Watch mode

To watch the tests instead, turn **watch mode** on. It is a remembered
switch: every later run of `hlamp-check` and `hlamp-steam-probe` follows it
until it is turned off again. Quiet stays the default.

```
hlamp-check mode watch   # show the game in tests from now on
hlamp-check mode quiet   # back to hidden (the default)
hlamp-check mode         # say which is on
```

(With `cargo run`: `cargo run --release -p hlamp-check -- mode watch`.) When a
player tells Claude "let me watch" or "go quiet", this is the command to run.
The choice is kept in `%LOCALAPPDATA%\hlamp\view.txt`, outside the repo
(`HLAMP_VIEW_FILE` names another file).

In watch mode:
- the game opens in a normal window (`-windowed -w W -h H`), on the normal
  desktop, and is moved into place as soon as its window appears; it plays
  sound;
- when a test runs several copies of the game (host and client), each is
  started with `--copy I/N` (`--copy 1/2`, `--copy 2/2`). The windows are then
  laid out side by side on the main screen (a grid for more than two), so all
  can be seen at once, and only copy 1 has sound: the others get `-nosound`.
  `--copy` with a number above 1 also lets the tool start while another copy
  runs; the second copy still needs the first one's instance lock closed
  (`tools/close_instance_lock.py`, see `docs/research/testing-without-vr.md`);
- the copies share the game's addon folder: a copy started with `--copy`
  (N above 1) while another copy runs keeps the addon that copy already put
  there (and fails at setup if a different addon is there), and a copy that
  ends while another still runs leaves the addon in place, so the last one to
  close removes it. Replacing or removing the addon under a running copy
  breaks that copy's check. If two copies close at the same moment, the
  addon may be left behind; the next run replaces it;
- the game saves the window size in its `game\hlvr\cfg\video.txt`, so a
  watch run keeps the player's own copy (`video.txt.hlamp-saved`) and puts it
  back when the last copy closes;
- the game ignores the tester's mouse and keyboard, so a test that moves
  players isn't disturbed while the tester uses the PC (HM-24). The windows
  are still normal windows the tester can click or pick from the taskbar.
  The game brings itself to the front as it starts; for 15 s after its
  window appears, the tool gives the focus back to the window that had it
  (asking Windows, and if Windows refuses, minimizing the game's window and
  showing it again without activating it). In a test run each copy held the
  focus for about 4 s as it started, then let go. The game is started with `+mouse_disableinput 1 +cl_mouseenable 0`
  (no mouse look or clicks) and `+unbindall` (no key does anything). The
  game saves `unbindall` in its key files (`game\hlvr\cfg\user_keys*.vcfg`),
  so a watch run keeps the player's own (in `cfg\hlamp-saved-keys`) and puts
  them back when the last copy closes, as with `video.txt`. Not blocked: a
  gamepad (its bindings stay), and probably Escape and the console key,
  which the engine handles itself.

The layout and the switch are in `check/src/view.rs`.

Options (`--help` lists them):

| Option | Does |
| --- | --- |
| `--game-dir DIR` | The game folder. Default: `HLAMP_GAME_DIR`, else Steam's default `C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx`. |
| `--map NAME` | The map to load (default `a1_intro_world`). |
| `--port N` | VConsole port (default 29000). |
| `--show` | Watch this run (window and sound), whatever the remembered mode. Also `--watch`. |
| `--quiet` | Keep this run hidden, whatever the remembered mode. |
| `--copy I/N` | This is copy I of N copies of the game in one test: sets its place in the window layout and mutes all but copy 1 (watch mode only); with N above 1 the copies also share the addon (see above). Default `1/1`. |
| `--attach` | Use a game already running with `-vconsole` instead of starting one; it is left running. |
| `--keep-addon` | Leave the addon in the game folder afterwards. |
| `--addon DIR` | Test another copy of the addon (default `addon/hlamp` in this repo). |

The steps it runs are in `check/src/check.rs`; the addon and its tagged lines
are described in `addon/README.md`.

## The Steam probe (`steam-probe`)

`hlamp-steam-probe` answered one question for HM-7: can our own process use
Half-Life: Alyx's Steam App ID (546560) for Steam's relay network and lobbies?
It starts the Steam API as 546560 under the signed-in Steam account, waits
for the relay network, creates a private lobby (nobody invited, never listed)
and leaves it. Nothing is bought or changed on the account, but Steam may
show the account as playing Half-Life: Alyx while it runs, so ask the
account's owner before running it.

```
cargo run --release -p hlamp-steam-probe              # game closed
cargo run --release -p hlamp-steam-probe -- --game        # starts the game first
cargo run --release -p hlamp-steam-probe -- --game-after  # starts the game after attaching
```

The game follows the watch mode switch, as `hlamp-check` does (quiet by
default); `--show`, `--quiet` and `--copy I/N` work as there. Run it with
`cargo run` (which finds the bundled `steam_api64.dll`); the exe alone needs
that DLL next to it. The last line is `PASS` or `FAIL`. Results are in
`docs/research/steam-networking.md` ("Probe results (HM-7)"). Its output
includes a line from the Steam API with the account's Steam ID: don't paste
that anywhere public.

## Measuring the console (`bench`)

`hlamp-bench` measured, for HM-12, how much the game's console carries before
it drops commands, so the pose rate and line format are based on numbers. It
starts the game the same quiet way as `hlamp-check` (always quiet: no window,
no sound, no focus; it ignores watch mode), loads `a1_intro_world` with the
addon, starts the measuring script `hlamp_bench.lua` from the addon
(`addon/README.md`) and prints one row per measurement, then closes the game
and removes the addon. A run takes about 3-4 minutes.

```
cargo run --release -p hlamp-bench > bench.txt
cargo run --release -p hlamp-bench -- --attach   # a game already running with -vconsole
```

Options: `--game-dir DIR`, `--port N`, `--map MAP`, `--seconds N` (how long
each rate step sends, default 2). The last line is `DONE` or `FAIL`. The
numbers and what they mean are in `docs/research/hla-modding.md`, "Console
throughput".

## Dumping a map's entities (`entdump`)

A research tool (HM-26), kept as an example of `hlamp-check`. It starts the
game the way `hlamp-check` does (quiet, or the saved watch mode with input
blocked), then runs a small script of steps over the console: `map NAME`,
`start` (the addon), `dump LABEL` (the addon's `hlamp_entdump`, one line per
entity), `wait SECONDS`, `cmd TEXT`, `expect SECONDS TEXT` and `ping`. With
`--copies 2` a second copy starts while the first still runs and runs the
same script. It writes `<tag>-<copy>-<label>.ent` per dump and
`<tag>-<copy>.log` with every console line.

```
cargo run -p hlamp-check --example entdump -- --script steps.txt --out DIR --tag run1 [--copies 2]
python tools/entcompare.py same A.ent B.ent    # also: change, spawned, order, keys, counts
```

The console log can show the Steam name and home folder, so `DIR` belongs
outside the repo (the board's `.board/tmp/`). What the dumps showed is in
`docs/research/chapter.md`.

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
list (session protocol 2, `net/README.md`).

### The player bundle

`python tools/make_bundle.py` (from the repo root) builds what players get:
it runs `cargo build --release -p hlamp --features steam`, then puts
`hlamp.exe`, `steam_api64.dll` (from the steamworks crate's build), the addon
(`addon/hlamp`), the player guide (`docs/guide.md`, as `README.txt`) and
`LICENSE.txt` (the top-level MIT `LICENSE`, KCOM's `reference/kcom/LICENSE.md` and a note on
the Steam DLL) into `target/bundle/HLA-MP/`, and zips that folder as
`target/bundle/HLA-MP-<version>-<commit>.zip`. It refuses to finish if the
folder holds anything else (never any game files), or if `hlamp.exe` needs a
DLL other than Windows' own and `steam_api64.dll`. Options: `--out DIR`,
`--no-build`, `--no-zip`.

Checked by unzipping it into an empty folder and running the one-PC check
above from there: the bundled `hlamp.exe` found the game, installed the
bundled addon and listed the bot.

## Running the app (`hlamp`)

`hlamp` bridges the local game and a session. One player hosts, the others
join; each runs their own copy next to their own game (started with
`-vconsole`, so the console link is open). For now players connect over the
local transport (loopback sockets, for testing on one PC); over Steam,
players use the launcher above.

```
cargo run --release -p hlamp -- host --map a1_intro_world --name alice
cargo run --release -p hlamp -- join 127.0.0.1:27100 --name bob --vconport 29001
```

Options: `--name NAME`, `--vconport N` or `--console ADDR` (the game's
VConsole, default 127.0.0.1:29000), `--transport local`, and for `host`
`--listen ADDR` (default 127.0.0.1:27100) and `--map MAP`. It prints one
line per thing that happens (connected, who joined, map loads, dropped
commands) and runs until closed.

What it does, over and over:
- reads the addon's `POSE` lines (30 a second) and sends them to the session;
- writes the other players' newest poses to the game at most 30 times a
  second, every moved player in one console packet (`hlamp_pose` commands
  joined with `;`, the format HM-12 measured);
- adds an avatar (`hlamp_add`) when a player joins and removes it
  (`hlamp_remove`) when they leave, and takes all of them out when it stops;
- loads the wanted map with the addon when the game isn't in it
  (`addon_enable hlamp`, `addon_play <map>`, then starting the script, as
  `hlamp-check` does): the host's `--map`, or on a client the host's map.
  Without `--map` the host uses whatever map its addon reports, and clients
  follow when it changes;
- survives the console dropping: on every reconnect it pings the addon. An
  answer means only the link dropped, so the avatars are put back in line;
  no answer means the game restarted, so the map is loaded again and the
  avatars added once the addon starts. If the addon goes quiet for 5 seconds
  it pings again;
- reports `Command buffer full` and `Command too long` from the game instead
  of hiding them;
- shares the world (HM-29, `app/src/world.rs`): after each map load it asks
  the addon for the shared entities (`hlamp_wlist`). On the host that list
  starts a new map generation in the session, and the addon's reports
  (gone, health, outputs, moving props, new entities) become the entities'
  states, sent to everyone once; a client's request is applied to the host's
  game (`hlamp_wdo`). A client matches its list to the host's, gives its
  addon the host's ids (`hlamp_wids`), writes every host state into its game
  (`hlamp_wset`, `hlamp_wspawn`) and moving props at the pose beat
  (`hlamp_wmove`); what its game reports goes to the host as a request only
  when it differs from the host's state, so nothing echoes. The log says how
  many entities were listed and matched, and the host logs each client's
  match summary.
- finds and repairs desyncs (HM-40, `app/src/desync.rs`): every 2 s the
  host sends a digest of its world; a client's app then asks its addon how
  every shared entity looks in its game (`hlamp_wobs`), compares that with
  the host's state, and asks the host for the buckets that differ. The host
  sends those states again and each named entity as a restate, and the
  client puts its game back: a door opened or shut, a prop parked at the
  host's rest, an entity the host has gone removed, a prop or enemy its game
  lost made again. Enemies and physics objects its game made by itself are
  removed (break pieces, ragdolls, items and its player's own things stay).
  Each is logged with the entity, the field and both values (`desync #n:
  ...`, `repaired entity ...`), and counted in the app's world stats
  (`desyncs`, `repaired`, `revived`, `unknown_removed`, `unrepaired`; on the
  host `repair_asks`, `repair_sent`). One entity is repaired at most 3 times
  a map. HM-119: none is given up silently. One still different after
  that, one its game can't make again (logic, a door), and one its game
  could not make again (`WREVIVED ok=0`) is stuck for the map: one
  `ERROR desync: entity N (class name) is stuck: ...` line with both values
  and what was tried, kept in `stuck_log`, and still reported in the digest
  reply (and asked for again) about every 30 s. HM-82: an id its game has no entity for is repaired too: one its
  game lost before the id came (`our game's ... went before it had its
  id`), and the host's matching leftovers that can be made again; a look
  pass that doesn't report such an id counts it gone.
- follows level changes, checkpoints and respawns (HM-34,
  `app/src/levels.rs`; the rules are in `docs/projects/P-1.md`, "Level
  changes, checkpoints and respawn"): when the host's game changes level
  (its `Changelevel` line) the host tells everyone at once and starts the
  addon again in the new map; a client in the old map moves its player to
  where the host's stood and changes level the same way (`hlamp_follow`),
  so it keeps its health, ammo and inventory. HM-90: map logic that loads
  a map with a `map` command (a `point_clientcommand`, as at the end of
  `a1_intro_world`) makes the game change level with a landmark it makes
  up, `<from>_to_<to>`, that no map has, and keeps the addon; a client
  follows that one by sending the same command the same way
  (`hlamp_mapcmd`: through the map's own `point_clientcommand`), since its
  console's `map` (or a `point_clientcommand` the addon makes) loads the
  map from scratch without the addon, and its `changelevel` refuses that
  landmark. HM-46: it starts at once,
  unless another game on the same PC is changing level: games on one PC
  share files a level change goes through, so they take turns through a
  lock file next to the game's saves (`save/hlamp_levelchange.lock`), each
  holding it until a second after its game has arrived. Once the host's
  game has loaded and listed the new map it is held still (`host_timescale
  0`) until every other player's game has loaded it (`Loaded`), or
  `--hold-limit` seconds (90) pass; a client's game that loads first is
  held the same way; then the host says go (`LevelWait`) and every game
  goes on at once. A player who leaves while loading no longer counts, one
  who is too late joins as a late joiner does, and bots (no game) are
  never waited for. The window's Game line says who is still loading.
  Clients' games never make the
  game's own save after a level change (`sv_autosave 0`), and the host's
  turns it off while changing level and back on 4 s after everyone has
  loaded (that save crashed a client's game following into the same map);
  the host's app marks the arrival as a checkpoint itself. Each game saves in
  `save/hlamp_<slot>` while in a session, never over the player's own
  saves. The host's autosaves are
  checkpoints (`hlamp_spot`, then `Checkpoint` to everyone): every other
  player is moved there (`hlamp_tp`), and a client arriving in a map is put
  at the checkpoint or next to the host. Every game runs `sv_cheats
  1;buddha 1`, so a player's health stops at 1: the addon says `DOWN`, and
  the app brings the player back with full health at the checkpoint or
  next to another player (`hlamp_respawn`). No game loads a save, so
  nobody else's world changes. When the host's game loads a map by itself
  (a save loaded from its menu), the host starts the addon again there and
  that map becomes everyone's.

`cargo test -p hlamp` runs two and more app instances, each on its own fake
game console, in one session over the local transport: poses crossing
between the games, join and leave, the client loading and following the
host's map, console drops and game restarts; and (`app/tests/world.rs`) a
host and a client sharing the world over a bad network: matching, a removal
and a health change reaching the client, a client's removal and damage going
through the host, and no echo even from an addon that reports replayed
changes.

For checks, `App::tap_console` sees every line the game prints and
`App::command` sends a command through the app (the game takes one console
client at a time, and the app is it); `App::stats` counts the console packets
and commands the app wrote and the drops the game reported.

## Bots (`hlamp-bot`)

Fake players, so syncing players (and later physics and puzzles) can be
tested with one game and one Steam account.

```
cargo run --release -p hlamp-bot -- join 127.0.0.1:27100 --count 3
cargo run --release -p hlamp-bot -- check
cargo run --release -p hlamp-bot -- pair
```

**`hlamp-bot join [ADDR]`** connects bots to a session (default
127.0.0.1:27100, where `hlamp host` listens) over the local transport. Each
bot waits for the host player's pose and plays its pattern in front of it
(slot by slot in two rows, 70 units apart, so ten players don't overlap),
sending its head and both hands 30 times a second. Every 5 seconds each bot
prints how many poses it received from every other player and where the
host player's head is. Options: `--count N` (1 to 15), `--pattern
circle|wave|walk` (default: by slot: circle, wave, walk, circle, ...),
`--name PREFIX`, `--at X,Y,Z` (play in front of this point instead of the
host player), `--seconds S` (leave after S seconds).

The patterns (`bot/src/pattern.rs`) are functions of time, 4 seconds a loop,
all under 80 units a second:
- **circle**: the head goes round a 30-unit circle, facing the way it moves,
  hands in front;
- **wave**: the head stands still facing the host; the right hand waves
  above the shoulder, the left hangs down;
- **walk**: side steps 35 units either way facing the host, with a small
  bob and swinging hands (side steps, because turning on the spot would
  swing the hands faster than an avatar can follow).

**`hlamp-bot check`** is the one-game check. It starts the game in the
saved mode, as `hlamp-check` does (quiet: no window, no sound, never the
keyboard focus; watch: a window; `--show` and `--quiet` pick for one run),
copies the addon in, hosts a
session for it with the `hlamp` app (which loads the map with the addon),
then for each stage (default `--bots 1,9`: 2 players, then 10):
1. the bots join; each gets a slot, the app draws its avatar, and each must
   receive the host player's pose: the same head as the game's `POSE` line;
2. three times a second apart, `hlamp_dump` must show every avatar's head
   and hands within 4 units of where its bot's pattern was at some moment
   in the second before (the avatar trails its bot a little);
3. the app's console writes are counted, and the game must not drop any;
4. the bots stand still; after 0.6 s every avatar must be at its bot's last
   pose (0.5 units, 1 degree, as `hlamp-check`);
5. every bot must have poses from every other player.

At the end the bots leave and the dump must be empty. It prints PASS or
FAIL with each stage's numbers; exit code 0, 1, or 2 for a setup problem.
Other options: `--map`, `--game-dir`, `--addon`, `--port`, `--attach`,
`--keep-addon`, `--net NET` (see below), and `--join-after S` (wait S seconds after the addon starts
before the first bots join, default 0: the addon holds avatars added in its
first second until its models have loaded, HM-22).

What it measured (HM-17, release build, about 35 seconds a run, six runs):
avatars followed their bots within 0.12 to 0.18 units and stood within 0.01
units of their last pose; with 10 players the app wrote about 65 `hlamp_pose`
commands a second in 22 packets a second, and the game dropped none. The
app wrote 22 updates a second rather than 30, because each wait was counted
from the moment of the last write and the loop wakes late on Windows. HM-23
fixed it: writes keep a steady beat (each is due one `pose_interval` after
the last was due). Two runs since: 31 packets a second with 2 and with 10
players (83 commands a second with 10), none dropped.

**`hlamp-bot pair`** is the two-game check: two real copies of the game on
one PC see each other. It copies the addon in once (both copies share it)
and starts the host's game in the saved mode (watch mode puts the two
windows side by side, sound from the first only). The host's `hlamp` app
loads the map with the addon; 2 seconds after the addon starts, the tool
closes the first game's instance lock (`tools/close_instance_lock.py`, so
Python must be on the PATH, or named by `HLAMP_PYTHON`) and starts the
second game on the next VConsole port, with a second app that joins the
host's session over the local transport. One map load at a time, and the
host adds the client's avatar well after its addon started (HM-22). Then:
1. the client app loads the host's map with the addon;
2. each game must draw the other player where it stands: without a headset
   the addon reports a player as its eyes and no hands, so the other game's
   `hlamp_dump` must show that avatar's head at the eyes the player's own
   `POSE` line gives (0.5 units, 1 degree, once both stand still);
3. three times, both players are moved 32 units with `setpos` over their own
   consoles (the host along x, the client along y, back and forth), and each
   game's avatar of the other must follow. `setpos` is a cheat: without
   `sv_cheats 1` the game ignores it without a word, so the command sent is
   `sv_cheats 1;setpos X Y Z` (`--setpos CMD` changes the part before X Y Z);
4. 2 bots join the host (`--bots N`, 0 for none): both games must draw 3
   others, the bots within 4 units of their patterns and the other player
   where it stands; the players move once more;
5. the bots leave (each game draws 1 other again), then the client leaves
   (the host game draws nobody).

**Faster runs** (HM-54): `pair` and `chapter` run the games 4 times faster
(`host_timescale 4`, a cheat; `sv_cheats 1` is already on) wherever only
game time passes: the chapter's walking, route waits, console actions and
the settling after each step, the late join's host playing alone, and the
desync check's prop knocked to a rest. Everything that measures how well
the games follow each other (moves, bots, avatars, the chapter's compares,
enemies, the desync repair's 5 s) stays at real time, because the app's
network timing (the 100 ms interpolation, the 2 s digest, `--net bad`'s
delays) runs on wall time. `--fast N` picks another scale (1 to 16),
`--real-time` keeps everything at 1. Waits inside sped-up parts are given in
game time and shortened by the scale. The desync check's last 5 s became a
wait for the client's copy of the world to match the host's, with 5 s as
the deadline (most waits already were waits on a condition). Both games are asked about
entities together, as many ids a command as fit (`hlamp_winfo`), and a
chapter step whose only differences are the ones the last step ended with
doesn't look again. Every run ends with a table of where its time went
(phase, fixed waits, waiting on a condition, sped up). The measurements and
why 4: `docs/research/testing-without-vr.md`, "Faster runs".

**`--world`** (HM-29) adds the shared world after step 2: both games must
list the map's shared entities and the client must match them to the host's
list; then a prop both games have is removed in the host's game (`ent_fire
<name> kill` when it has a name only it has, otherwise `hlamp_wdo <id>
remove`), and the client's game must lose it (`hlamp_winfo`), with nothing
coming back: no request from the client, nothing applied in the host's game,
and the entity changed once in the host's world.

Then the authority step (HM-41): a prop both games have, more than 512 units
from the client player, gets `OnUser1` hooked in both games
(`hlamp_whook`). The client's game fires it with no activator, as its own
map logic would (`hlamp_wtest <id> OnUser1 world`): the client app must
count it as local drift and send no request for that prop, and the host's
world must not change (HM-59: only the prop's own requests count; the
client app counts requests per entity, and any other entity the client's
player asked about meanwhile is named in the result). The client's player then fires it from where it stands (`...
player`): the host must refuse it (out of reach) and the client app must put
the entity back. Last the client player is moved next to the prop
(`setpos`; put there again, up to 3 times, when the host's start
checkpoint moves it away first) and fires it again: the host's game must do it (the entity is
marked fired in the host's world); then the player is moved back.

**`--doors`** (HM-30; a map with doors, buttons and triggers: `--map
a2_hideout`) adds, after that (or after step 3 without `--world`):

1. The client player is put next to a button both games have and presses it
   (`hlamp_wtest <id> OnIn player`): the host's world must count exactly one
   press, its game must have done one request, and the client's addon must
   count 1 (`hlamp_winfo ... count=1`).
2. Both games press another button at the same moment: both must count 1
   (the host's app refuses the client's press as made against an older
   state, or its addon drops it as the same press).
3. The client player is put next to a closed, named door and opens it
   (`ent_fire <name> Open` in its game): the host's world must end with it
   open and settled, from exactly one request, and the client's door must
   have started opening once (its own `Open`; the host's open state does
   nothing to a door already open).
4. The client player is put inside `trigger_once`s the host hasn't fired,
   one by one, until one fires in the host's game (a trigger disabled there
   doesn't): exactly one request applied, and the trigger is gone from both.
5. Every door and button must end the same in both games: the same door
   state, angles within 3 degrees, the same press count.

**`--puzzles client|host`** (HM-33; with `--world`, on
`a2_quarantine_entrance`, `a2_pistol` or `a2_hideout`) adds, after the
world steps, the map's puzzles solved in the client's (`client`) or the
host's (`host`) game. Without hands their steps are fired by console in the
solver's game; with `client` the client player is first put next to each
(each side tried until it stays standing, and with `god`, since some spots
drop it out of the map or by a barnacle):

1. Every holo hacking plug (`hlamp_wtest <id> OnHackSuccess player`), the
   Combine console (`OnCompleted`) and each wire path in turn (`OnPowerOn`,
   standing at the port's plug): the host's world must have it solved (or
   powered), changed exactly once, from at least one client request with
   `client`, and the other game's addon must show it solved (`hlamp_winfo
   ... solved=1`, `on=1`); a plug's trigger must be found and removed in the
   game that replayed it.
2. Each crank wheel: turned half way (`hlamp_wturn <id> 0.5 player`): the
   host's world must have it at 500 and the other game's wheel there too,
   with the roller door at the same height in both (watched); then turned
   all the way and done (`OnCompletionA`): solved in both.
3. The winch panel (`a2_hideout`): its two right buttons pressed
   (`8271_winch_buttons_c`, `_o`): every winch button's count the same in
   both games.
4. Every puzzle both games share must end the same (solved, powered, turn
   within 10 thousandths), and what they open must be open in both
   (`hlamp_wnamed`): the locker and the powered door playing `open`,
   `block_quarantine_tunnel` gone, the roller doors and the eye door moved
   from where they were and within 2 units of each other.

`HLAMP_PAIR_CONSOLE=<folder>` writes every console line of each game to
`<folder>/host_game.log` and `client_game.log`, to find out why a step
failed (they can show the Steam name: keep them outside the repo).

**`--props`** (HM-31; a map with many props: `--map
a2_quarantine_entrance`) adds, after `--world`'s steps (or after step 3),
checks of physics props, standing in for the hands with the addon's check
commands (`hlamp_wgrab`, `hlamp_wthrow`, `hlamp_wpush`, `hlamp_wbreak`).
Props are taken from those both games have at the same place, nearest
the client player first (maps keep some in rooms nobody can reach);
breakables only for step 5. "The same in both" means the two games have it
within 0.1 units (and degrees) of each other and within 1 unit of the rest
(a rest taken while a prop still crept may relax a little, alike in both).
Each step waits up to 8 seconds after the rest for that.

1. The client player is put next to a prop (trying each side) and picks it
   up: the host's world must make the client its owner. The player steps
   back (a body is solid only in its own game, so a prop resting against it
   would rest differently in the other) and the prop is thrown
   (`hlamp_wthrow <id> 0 250 220`): it must fly at least 8 units, the host's
   game must play it back, the host's world must take it back with the
   client's rest, and it must rest the same in both.
2. A prop more than 300 units from the client is knocked in the host's game
   (`hlamp_wpush`): the client's game must play it back and it must rest the
   same in both.
3. Both games pick up one prop at the same moment: exactly one claim is
   lost, the winner's game has it (`mode=mine`), the loser's has dropped it
   and follows (`mode=player`, frozen); dropped, it rests the same in both.
4. 20 props far from the client are knocked at once in the host's game (one
   packet): all must rest the same in both games.
5. A breakable next to the client player is broken by it (`hlamp_wbreak
   <id> player`): the host's world must mark it broken or removed and the
   host's game must lose it.

Measured results are in `docs/research/puzzles-and-physics.md` ("As built
(HM-31)").

**`--enemies`** (HM-32; `--map a2_pistol`) adds checks of enemies, with
the addon's check commands standing in for a gun (`hlamp_whit`; HM-53:
`hlamp_wshoot`, a ray traced as a bullet is) and for a
zombie the map would spawn (`hlamp_wnpcspawn`), and asking each game what
it has (`hlamp_wnpcinfo`, `hlamp_whealth`):

1. Every living enemy of the host's game is drawn in the client's by a
   puppet within 4 units of it, its copy alive with health padded above
   100000.
   HM-52: and each puppet must look exactly like the host's enemy: the look
   read back from both games (`hlamp_wnpcinfo`'s `look`: material group,
   mesh group mask, scale, colour, clothing models) must be equal, and the
   hidden copy's mask and material group too.
   HM-55: every enemy the map holds in a scripted pose (a `scripted_sequence`'s
   idle) must be played by its puppet with the same named animation (the
   puppet's own sequence read back), facing within 10 degrees, its eye point
   within 6 units of the host's enemy's on average over a second (16 for an
   idle that moves by itself, where each game is at its own point of the
   loop). Then (after the pictures of `--shots`) two sequences are begun in
   the host's game (`ent_fire ... BeginSequence`): `ss_surprise_zombie`, which
   ends by itself, and `4517_ss_zombie_lean_on_pillar`, which loops until
   cancelled (`CancelSequence`). For each, the client's puppet must begin the
   host's action at most 200 ms after the host's enemy, face within 10
   degrees, keep its eyes within 12 units of the host's on average while it
   plays, and go back to the animation codes once the host's enemy ends.
   These run before steps 2 to 4 (those enemies stand far from the zombies
   made there).
2. The host's game makes a zombie (`check_zombie` at 450,650,336): the
   client's game must draw it, looking like the host's (HM-52).
3. The client player stands at 600,650,336, nearer to the zombie than the
   host's player: the host's zombie must walk at least 64 units towards the
   client's avatar; the client's puppet must stay within 8 units on average
   (24 at worst) of the host's path, playing the host's animation in at
   least 80% of the samples; the zombie must hit the avatar and the client
   player must lose health.
   HM-53: while it walks, the client's player shoots its puppet's head: the
   puppet must be flinching at the bot's next look, and the shot must count
   as a head shot in both games, taking more than the body would.
   HM-66: once the hit is proven, the client's game turns on `god`, so the
   zombies of step 4 can't kill its player (it would come back next to the
   host's player, too far away to shoot them).
4. HM-53: the client's player kills that zombie with head shots, a second
   zombie (`check_zombie2`) with body shots and a headcrab
   (`check_headcrab`): each must take as many shots as one game's own
   values give (health and damage read from the game: 4, 6 and 3 at the
   default skill), every shot placed and applied on the part aimed at, each
   exactly one request; the client's copy stays padded, both games show the
   ragdoll and no puppet is left, and the client's ragdoll looks like the
   host's zombie (HM-52). The run prints how long after the killing shot
   the client's game showed each death (timed by the game).

**`--tied`** (HM-74; with `--world`, `--map a2_pistol`) checks a prop held
by its constraint swinging: the hazmat crate lid `8004_hazmat_crate_lid`,
on a hinge, which an enemy's puppet once shoved open in a client's game
only. Both players stand far off; every 250 ms both lids are read back
(`hlamp_winfo`). (1) The host's game knocks its lid open (`hlamp_wpush`,
as nobody): the client's must open the same way (within 2 degrees, as the
host's rest marked `TIED` in its state). (2) The client's game knocks its
lid shut, as nobody: it must go back to the host's, and the host's must not
move. (3) The client's player, moved next to it, swings its lid shut
(`hlamp_wpush ... player`): the client's app asks the host (a `Swing`
request, checked by reach like a claim), and the host's lid must follow.
The lid must stay tied in both games throughout. The same request from
where both players first stood is refused as out of reach and the client's
lid put back. Passed plain and with `--net bad --bots 2` (the client's lid
followed the host's open in about 1.7 s, was put back in about 1 s, and
the host's followed the client's player in about 1.4 s).

**`--glass`** (HM-69; with `--world`, `--map a2_hideout`) checks the
glass-smasher zombie. The host's game fires the map's own relay
(`logic_relay_start_glass_smash`, which a player looking at the window
fires), so its zombie begins its scripted action and a script event in it
breaks the window. Every 200 ms both games are read back: the host's
script and the client's puppet's animation (`hlamp_wnpcinfo`), and whether
each game's window broke (`hlamp_winfo`'s `shattered`). The client's puppet
must play the host's action, and the window must break in both games within
1.5 s of each other and be broken in the host's state. With `--shots DIR`
(quiet games need `HLAMP_QUIET_WINDOW=1`) both players stand 80 units in
front of the zombie, outside the window, and both games take a picture at
the same moment 1.2 s into the action: `glass-host.jpg` and
`glass-client.jpg` (keep `DIR` out of the repo).

**`--panes`** (HM-70; with `--world`, `--map a2_pistol`) checks windows
the client's player breaks. The client's player stands about 200 units
from a window both games have whole, with nothing solid in the way
(`hlamp_wpanespot`), and shoots it (`hlamp_wshootat`: no gun fires without
a headset and the game's damage doesn't break a window, so it counts as
the player's shot and sends the window `Hit`, as a bullet breaks it). Then
it takes the nearest unbreakable prop both games have at the same place,
stands by another window and throws the prop at it (`hlamp_wthrowat` at
1,500 units a second; up to four props). Each window must break in both
games within 3 s and be broken in the host's state; the report says how
each game told the break (`hlamp_winfo`'s `shatterby`).

**`--busy`** (HM-60; with `--world`, `--map a2_hideout`) checks the
act-busy zombie. Both players stand behind the glass smasher's window
(1190,1096,0, `god` on) and the host's game fires the window's relay; once
its action is over and it can't reach the players, the zombie walks to the
map's `Zombie_Bang_Fence` hint and pounds the fence. Every 200 ms both
games are read back (`hlamp_wnpcinfo`): the client's puppet must play the
host's loop within 1 s, and its eyes are compared with the host's zombie's
(each relative to its origin). Then the host's game turns the goal off
(`@actbusy_zombies Deactivate`): the puppet must play the host's exit and
go back to the animation codes when the host's ends.

**`--crabs`** (HM-94; with `--world`, `--map a2_headcrabs_tunnel`) checks
the armored, poison and fast headcrabs (`npc_headcrab_armored`,
`npc_headcrab_black`, `npc_headcrab_fast`). It runs on the map that holds
them, because made in `a2_pistol` they neither move nor animate (their
models and animgraphs aren't loaded there). For each kind in turn the
host's player stands at 1925,1705,-136 and the client's at 2425,1735,-139,
and the host's game makes one at 2250,1752,-127 (a line along the
corridor a headcrab walks; nearer its middle, rails and rubble stop one).
Then:
1. the client's game must draw it alike (puppet and copy, as `--enemies`);
2. it must go after the client's avatar (64 units at least), with the
   client's puppet within 12 units of the host's path on average and 48 at
   worst, playing only that kind's own animations, walking or running among
   them, and its attack (watched up to 2 s after the hit). The puppet's
   sequence is read back from the client's game, and a name the model
   lacks would leave another sequence playing. The fast headcrab doesn't
   walk in this game, so the client's player waits within its reach
   (2320,1752,-135) and it isn't asked to move;
3. its hit must hurt the client's player;
4. the client's shots (8 each, at its middle) must kill it in as many as
   its health over 8 gives, each shot one request, with a ragdoll in both
   games that looks alike.

Last, the battery the map makes at load (`item_hlvr_prop_battery`) must
be in both games.

**`--manhacks`** (HM-95; with `--world`, `--map a2_drainage`) checks a
manhack (`npc_manhack`), on the low floor (z 114) where the map's first one
comes. The host's player stands at 3500,-3800,114 and is hidden from enemies
(`notarget`) for the step, since a manhack's own AI flies at a player it
sees however far; the client's player stands at 3700,-3600,114, and the
host's game makes a manhack in the air at 3800,-3480,170. Then:
1. the client's game must draw it (its copy asleep and bone merged onto
   the puppet) alike;
2. it must fly after the client's avatar (64 units at least from where it
   was made, on average 32 units or more above the floor), with the
   client's puppet within 12 units of the host's path on average and 48 at
   worst, height included, over at least 8 s, playing only
   `manhack_blade_spin`, and with the attack code once it reaches the
   avatar;
3. its hit must hurt the client's player;
4. the client's shots (8 each) must kill it in as many as its health over 8
   gives (15: two), each shot one request; the client's puppet goes, and
   the client's game must break it into as many pieces (gibs and the camera
   ragdoll, counted by `hlamp_wnpcinfo`'s `pieces`) as the host's game
   broke its manhack into.

**`--grunts`** (HM-96; with `--world`, `--map a2_train_yard`) checks a
Combine grunt (`npc_combine_s`) in the yard by the map's
soldiers-versus-zombies fight. The host's player is hidden from enemies
(`notarget`) for the step. An enemy far from the host's player, out of its
sight, hardly thinks (a grunt made there never saw a zombie), so for the
fight the host's player stands near it, at 1700,131,10, and the client's
player at the map's start (1498,-1775,32, beyond the addon's chase range).
The host's game makes a grunt at 1900,131,10 and a zombie at 2250,200,10.
Then:
1. the client's game must draw the grunt (its copy asleep and bone merged
   onto the puppet) alike;
2. it must kill the zombie within 45 s in the host's game, with the attack
   (firing) code sent by the host and played by the client's puppet, its gun
   heard in the client's game (`hlamp_wnpcinfo`'s `fired`), and the zombie
   dead in the client's game too (puppet gone, ragdoll there);
3. the zombie's headcrab is killed (it would chase the avatar too), the
   host's player goes to 2250,200,10 and the client's to 1720,210,4 (the
   nearer one, checked from where the grunt stands): it must go after the
   client's avatar and shoot it, with the client's puppet within 12 units
   of the host's path on average and 48 at worst, playing only its kind's
   names, its firing heard there, and the shots must hurt the client's
   player (HM-113: god mode goes on for the client's player as soon as they
   do, as a grenade and the shots could kill it);
3b. (HM-113) once no grenade of its own is in the air, the client's player
   is put back to 100 health and the host's game makes the grunt throw a
   grenade at the client's avatar (`hlamp_wnpcthrow <id> <slot>`). The
   grenade must be shared once let go (an id in both games), the client's
   copy must stay on the host's grenade's path (16 units on average, 64 at
   worst, over the 1.5 s before each sample, from when the copy starts
   playing the host's motion; how far behind it was is reported), it must
   come to rest within 120 units of the avatar's feet, explode in the host's
   game and be shown exploding in the client's game within 4 units of the
   host's place, and its blast must hurt the client's player exactly once;
3c. (HM-113) the host's game makes a second zombie at 2250,200,10 and,
   1.5 s later, the grunt throw a grenade wherever its own AI throws it
   (`hlamp_wnpcthrow <id>`); the zombie is removed once the grenade is in
   the air (it could kill the grunt). The grenade must be shared, followed
   and shown exploding as in 3b;
4. the client's shots (8 each) must kill it in as many as its health (at
   the start of this step: a blast may have hurt it) over 8 gives (70:
   nine), each shot one request; the client's puppet goes and a ragdoll
   falls there; every item the host's grunt drops (a new `item_*` within
   160 units of where it died) must be in the client's game within 24
   units (HM-113: its grenade is shared once dropped).

**`--thrown`** (HM-56; with `--world`, `--map a2_pistol`) checks thrown
objects on enemies. The host's game makes a zombie (`check_thrown` at
450,650,336). The client's player takes the nearest unbreakable prop both
games have at the same place (`hlamp_wgrab`), stands at 600,650,336 and
throws it at the zombie's puppet (`hlamp_wthrowat`), first at 650 units a
second, then, if it lives, at 1000. Each throw must be noticed once on the
puppet in the client's game, with the damage one game deals at the speed it
struck (`hlamp_wnpcinfo`'s `thrown`). The host's zombie must lose exactly
that, or die, from one request. A killing throw must show the ragdoll and
no puppet in the client's game. A throw that misses is tried again (four
tries). The run also says how many props the client's game froze and put
back meanwhile. Measured results are in `docs/research/enemies.md`
("Thrown objects (HM-56)").

**`--shove 1|0|auto`** (HM-62; with `--world`, `--map a2_pistol`) measures
how much a client's puppets disturb props. It sets the client's puppets'
collision (`hlamp_wpupsolid`: `1` solid, as played; `0` off; `auto` on only
while the client's player is within 150 units or points at the puppet).
The client's player waits at 600,650,336; the host's game sets six props in
the way from 450,650,336 and beside that player (`hlamp_wplace`), and both
games must show them at the same places. Then the host's game makes a
zombie (`check_shove`) that walks through them to the player and stays 5
seconds. The run says how many props the host's zombie moved, and what the
client's game did besides (`hlamp_wprops`): props frozen (and of them, next
to its player with a puppet touching), put back, taken as its player's
push, requests and desync repairs, and which props were ever more than 8
units from the host's place. It fails only when it can't be set up.
Results are in `docs/research/enemies.md` ("Puppets and props (HM-62)").

`--shots DIR` (HM-52, with `--enemies`; in watch mode, or quiet with
`HLAMP_QUIET_WINDOW=1` set, HM-65: a quiet game with no window saves blank
pictures) then puts each
game's player in front of up to three of the host's living enemies and has
each game take a picture (`jpeg_screenshot`), saved in `DIR` as `<id>-host.jpg` and
`<id>-client.jpg` for comparing side by side. Pictures can show personal
things: keep `DIR` out of the repo (for example under `.board/tmp/`).

Measured results (plain and `--net bad`) are in `docs/research/enemies.md`
("As built (HM-32)", "Looks and exact animation (HM-52)" and "Shots
(HM-53)").

**`--levels`** (HM-34; with `--world`, on `a2_quarantine_entrance`) adds,
after every other step (it takes both games to another map):

1. The client player takes 11 damage (`hlamp_whurt 11 0`), so the two
   players' health differ.
2. The host player is put into the level change `to_tunnels` (`setpos`):
   both games must end in `a2_pistol` with the addon running and the world
   shared in a new map generation, each player with the health it had, the
   client player within 64 units of the host player (it followed from the
   same place), and each game drawing the other player where it stands.
   HM-46: once the host's game has loaded and listed `a2_pistol` it must be
   held still until the client's game has loaded: a test enemy is made
   beside the host player (`hlamp_testnpc`), and every second while held
   the host's game time and the enemy must stand still (`hlamp_time`: at
   most one frame, and 1/500 of the time held, since the game takes
   `host_timescale 0` as 0.001; the enemy within 4 units); both games must
   be let go within a second of each other, and game time must go on
   afterwards. `--slow-client SECS` makes the client's game start following
   SECS later, a slow loader.
3. The host player stands at 450,650,336 and the client player at
   600,650,336; the host's game autosaves (`ent_fire @autosave Save`): the
   host's checkpoint must change and the client player must be moved to
   within 16 units of the host player.
4. The client player is killed (`hlamp_whurt 500 0`): it must come back
   within 16 units of the checkpoint with 100 health, neither game may load
   a map (`has joined the game`), both map generations must stay, and up to
   12 doors and props in the client's game must be as they were (state, and
   place within 16 units: resting props still settle a little).

**`--early`** (HM-57) starts the second game right after the host's, so it
waits at its main menu until its app joins and loads the host's map, as a
player's game often does when they join a friend. Without it the second
game starts once the host's map has loaded. With `--world` the client must
still match every shared entity: such a game runs the addon before the map's
`logic_auto` entities fire, so the addon's list waits for the first second
of game time (`pair --world --map a2_quarantine_entrance --early`: 526 of
526 matched; 515 before the fix).

**`--late`** (HM-35; on `a2_pistol`) joins late: before the second game
starts, the host's game plays alone. Its player walks into a `trigger_once`
(one-shot logic), a door is opened (`hlamp_wdo <id> fire OnOpen`), the
crank wheel is turned all the way and done (`hlamp_wturn`, `hlamp_wtest`),
a prop is knocked to a new rest (`hlamp_wpush`), a breakable is broken
(`hlamp_wbreak`), an enemy is killed (`hlamp_wdo <id> damage 10000`), a
zombie is made (`hlamp_wnpcspawn`) and (HM-55) the zombie leaning on the
pillar begins its scripted action, which loops. Then the second game starts and joins.
Once its world is ready, every shared entity of the host's list and every
entity the host made is asked for in both games (`hlamp_winfo`, sixteen to a
command line) and must be the same: there or gone, a door's state and
place, a button's presses, a puzzle's state and turn, a prop's place (the
knocked one within 0.1 units of the host's rest, others within 1), and the
flags the client has from the host; every living enemy must be drawn by a
puppet where the host's stands, wearing its look (HM-65: material group,
body parts and clothing, as in step 1b of `--enemies`), and every dead one
gone; the roller door the
wheel opens must be at the same height; and (HM-55) the leaning zombie's
puppet must play the host's looping action (past its entry), facing within
10 degrees of the host's. Classes a client removes at load
(rule 4: autosaves, makers, templates) are not compared. A prop still held
by a constraint in both games (a nailed board, a hanging padlock; `tied=1`
in `WINFO`) has no slack of its own (HM-109; it had 8 from HM-44 to
HM-104): once the host's is at its rest (within 0.1 units or degrees),
the client's copy must be at that rest within 0.1 too, as both games keep
it (HM-104); moving, it is compared as any moving prop (1, or at the
client's playback time). An entity the client's own game removed after it joined (local
drift its app logged, not the snapshot's doing) fails the check (HM-44: the
nailed boards by the train used to fall in the client's game by
themselves). Then (HM-44) the client's copy of the nailed board `5822` is
given places 0.2 units off (`hlamp_wown` with a host's rest for its nail,
`hlamp_wpark` for the board, as a snapshot or the desync repair would):
board, nails and `5822_relay_removed_board` must still be there 3 s later,
none of them frozen, since a frozen nail let go can break the board's
constraints. Then (HM-79) its other nail is repaired to a place 40 units
above where it hangs (`hlamp_wpark` with no `tied` and the host's prop not
`LOOSE`, as when a client's copy was knocked off): board and nails must
still be held by their constraints and the relay there 3 s later, since
only the host's `LOOSE` breaks a copy loose. Then (HM-63) the random break-or-fall pick: the client's game
must have no `5823_relay_break_or_fall` (the host's has), and three board
groups are hurt with `hlamp_wdamage`: `5823` in the client's game by the
world (as a puppet's shove: nothing may pick, it hangs in both), `5824` in
the host's game, and `5825` by the client's player (a shot: the client asks,
the host's game picks). 8 s later each must be the same in both games:
hanging, gone, or fallen (no constraint left) and resting within 16 units.
Random pickers a client's addon removed at load (`stripped=1` in `WINFO`)
are not compared, like the classes above.

**`--desync`** (HM-40; with `--world`, on a map with doors and props such
as `a2_quarantine_entrance`) checks the desync repair. A prop is knocked to
a rest in the host's game (`hlamp_wpush`), so the host's world says where it
rests. Then, in the client's game and behind the sync's back
(`hlamp_wdesync`: the addon reports nothing and puts nothing back by
itself), a shut door is opened, that prop is moved 40 units, another prop is
removed and a headcrab is made. The door is given 2.5 s to start opening (a
physics door, `prop_door_rotating_physics`, can take over a second); one that
doesn't is named and passed over for the next shut door, up to 12 (HM-71).
Within 5 s of the prop changes the client's game must be back:
the door shut as in the host's game, the prop within 1 unit of the host's
rest, the removed prop made again, the headcrab removed, each counted in the
client app's repairs; after 5 s more the client's copy of the host's world
must equal the host's (no state left missing).

**`hlamp-bot chapter`** (HM-36) is the chapter run: two games and two bots
(four players) driven through a whole chapter from a route file, with the
shared worlds compared after every step. It starts the games as `pair`
does (in the remembered mode, `--world` on, 2 bots by default) in the
route's first map, then plays the route
(`crates/bot/routes/chapter2.route`, or `--route FILE`; the format is at
the top of `bot/src/route.rs`): `go X Y Z` puts both players there with
`setpos` (the bots play around the host's player), and what a player
without VR can't do is done by console in the game named: `fire` (an
`ent_fire`, such as opening a door), `solve` (a hack, the console, a wire
path, a wheel all the way: HM-33's steps, the player put next to it first),
`press` (a button), `cmd`, `wait`, `change MAP X Y Z [TRIGGER]` (the
host's player into a level change; both games must load the map and share
its world again), and `load MAP` (HM-90: a map the host's own map logic
loads with a `map` command, set off earlier in the step, say by a `fire`;
the run waits for both games as for `change`).
`output host|client NAME OUTPUT` (HM-93) is a hand's doing no console
input stands in for: that game's player sets off the output of the shared
entities of that name (`hlamp_wout`), such as the gravity-glove training's
`OnComplete` or a hands-up listener's `OnHandsUp`. The host's game fires
it with its player as the activator (an entity that isn't shared can be
named for the host's player); a client's asks the host as its player's
doing does, the host's game runs it for that player's stand-in, and the
step waits until the host took or refused it (a refusal is one of the
step's differences). `crates/bot/routes/training.route` has the client's
player finish `a1_intro_world_2`'s training: the host applies the request,
its `pistol_give_relay` runs (Russell's scene starts in both games, the
pistol he hands over is made and shared), and both games agree, plain and
with `--net bad`.
`shoot host|client NAME [head|chest|center] [DAMAGE]` (HM-102) is a fight:
that game's player shoots the living shared enemies of that name (`*`
matches any run of letters) until each is dead, at that part (`center` by
default) for that much damage a shot (25 by default). A client's shot is
`hlamp_wshoot` (HM-53: a gun's ray from its player's eyes on the enemy's
puppet; the host's game applies it, and the run waits until it did, so the
client's player can fight although the route can't know the enemy's shared
id); the host's player's is `hlamp_wdamage ID DAMAGE player` in its own
game. Before each shot the player is put next to the enemy when it is more
than 200 units away (the enemy walks, and a player it killed comes back at
the checkpoint); an enemy still alive after 40 shots, or after 30 misses in a
row (a wall or another enemy in the way), is one of the step's differences.
`on NAME 0|1` (HM-92) checks, once the step settles, that the shared
entities of that name are on or off in both games (`on` in
`hlamp_winfo`: a Combine fence, a wire path).
`crates/bot/routes/fences.route` (HM-92) turns `a2_train_yard`'s Combine
fences by their relays: off in both games, back on in the host's game
only (the client's follows the host's state), off by the client's own
logic only (put back on), and off behind the sync's back with
`hlamp_wdesync NAME off` (the desync repair puts it back); every fence the
same in both games after each step, and on or off as `on` says.
`crates/bot/routes/grunts.route` (HM-96) runs `a2_train_yard`'s own
soldiers-versus-zombies fight from the host's map logic alone (the relay
that makes it, then the train's leaving, which lets the grunts' bullets
hurt the zombie): the two grunts and the zombie alike in both games after
each step, the zombie dead in both.
`crates/bot/routes/intro-load.route` (HM-90) is chapter 1's first map's end:
`fire host relay_stun_player Trigger` and `load a1_intro_world_2`.
`crates/bot/routes/chapter1.route` (HM-86) is chapter 1 in 42 steps, from
`a1_intro_world`'s opening through the refuge, the elevator, the streets and
the Combine stop, the `map` load into `a1_intro_world_2`, and from the van
crash through Russell's lab, the gravity-glove training and the pistol to
the level change into `a2_quarantine_entrance`: handles, doors, hands up,
the headset and the pistol by `solve`, `fire`, `output` and `hlamp_wtake`
(seeds 101 and 102, run at `--real-time`; `docs/research/campaign.md`,
chapter 1, has what the route stands in for). Chapter 2's route has 43 steps: the paths through
`a2_quarantine_entrance`, `a2_pistol` and `a2_hideout`, mostly the maps' own
`trigger_once` and `trigger_autosave` volumes in the order a player meets
them (checkpoints move everyone), the doors, hacks, wire puzzle, console,
locker, wheels and winch panel, four fights in `a2_pistol` (HM-102: the
client's player shoots the bench zombie by the first train cars with
`shoot client`; HM-87: the host's player kills two zombies and a headcrab
with `cmd host hlamp_wdamage NAME 500 player`, as a shot of its own, and the
client's game must show them dead), and every level change out to `a2_headcrabs_tunnel`, the next
chapter's first map.
`crates/bot/routes/chapter3.route` (HM-88) is chapter 3 in 41 steps, from
`a2_headcrabs_tunnel` through `a2_drainage` and `a2_train_yard` to the level
change into `a3_station_street`: two wire puzzles, the lift and the
shotgun-bar wheel, the shotgun's pickup (`hlamp_wtake`), door hacks, two
crank wheels made by their sockets' relays, the train yard's soldier fight,
the console and the hacks by the exit (seeds 301 and 302;
`docs/research/campaign.md`, chapter 3, has what the route stands in for).

After each step it lets the games settle, then checks: both games in the
route's map with the same map generation, each game drawing the other three
players where they are, and every shared entity the same in both (the
`--late` comparison: there or gone, doors, presses, puzzles, prop places,
the flags the client has, every living enemy drawn by a puppet where the
host's stands); what differs is looked at again twice, 3 s apart, before it
counts, and up to three times more while a prop that differs hasn't settled
in the host's game yet (it stands away from its last rest there: moved again
just before the look, so its new rest hasn't reached the client; HM-50).
A prop the client's game is playing back from the host's samples (HM-76: a
prop still moving in the host's game, afloat say) is compared with the
host's place at the client's playback time, 100 ms behind, not with the
host's newest: the host's app keeps the samples it sent (by its clock), the
client's app the places it wrote into its game (by playback time), and the
client's game shows the last place written before it was asked. A copy that
shows no such place (its own physics moved it) is compared as at rest. The
step line counts these ("N moving props at the client's playback time").
A prop held by a constraint is compared the same way when it is moving in
the host's game (HM-107: `a1_intro_world_2`'s carousel turns for minutes,
and the host now sends its motion), with no slack of its own (HM-109): 1
unit or degree while it moves, and 0.1 once it is at its rest in the
host's game, which both games set exactly (HM-104).
A prop an enemy holds in both games (`carried=1` in `hlamp_winfo`, HM-77:
the leaning zombie's bottle in `a2_headcrabs_tunnel`) moves with the
host's enemy's hand as the enemy idles; HM-105: the host sends that motion
like any moving prop's and the client's copy, in the puppet's hand, plays
it back, so it is compared like any other prop (1 unit or degree, or at the
client's playback time), with no slack of its own.
`crates/bot/routes/hideout-water.route` (HM-76) starts in `a2_hideout`,
knocks the kitchen props into the water in the host's game
(`hlamp_wpush @x,y,z`, the prop nearest a point) and compares them while
they float. `crates/bot/routes/hideout-fall.route` (HM-75) sets the
headcrab tease debris under `a2_hideout`'s floor in the host's game
(`hlamp_wplace @x,y,z`), once deep in the void and once just under the
floor so it falls a while: the host's game must put it back where it
rested (`WFELL` in its log) and both games show it there at the next look
(seed 507341: every step the same).
`crates/bot/routes/pistol-zombies.route` (HM-101) starts in `a2_pistol`
and keeps both players by the zombies at the first train cars and in the
crafting room for about a minute and a half, so the zombies knock the
client's player down several times: the client's game must leave every
copy of a resting prop where the host's rests (P-1, physics rule 4). With
the old 72-unit rule it failed at seed 201 (a prop 28 units apart on the
first train car); since HM-101 it passes plain and at seeds 201 and 202.
`crates/bot/routes/citizens.route` (HM-97) walks `a1_intro_world`'s
courtyard and alley after the opening, past the triggers that make the
citizens and start their scenes (seeds 971 and 972; run it at real time).
Citizens are shared as passive puppets since HM-97, so after each step each
living one is compared as an enemy is: alive in the host's game and drawn by
a puppet where the host's stands, wearing the host's look.
Each step prints one line: what it did, how many entities were
compared and how many differ, the client's repairs during the step (drift
put back and states restored, HM-41), the desync repair's work (HM-40:
found, repaired, made again, and entities the client's game made by itself
that were removed, with the repaired ones named) and the requests the host
applied or refused. Entities the client's own game removed (local drift its
app logged) are listed apart, and at the end every entity the desync repair
put back and everything the client's game made by itself are grouped by
class and name too, so a group like HM-44's boards shows up by itself.
After a step's line comes "the client's own prop moves" (HM-101): each
prop the client's game moved by itself without owning it, with the cause
it decided and what it did (`by=touch claim`, `by=hurt frozen`,
`by=wait back`: the addon's `WSTIR` lines, P-1 physics rule 4); a step
that differed keeps the same list in its results file (`client_moves`), so
one failing run names the path that moved a copy. A
difference doesn't stop the run; it ends with a summary and PASS only if no
step had one. HM-119: every entity stuck in the client's game (its ERROR
line) is a difference of the step it first appears in, and `pair --world`
fails the check it appears in; each shared `prop_animinteractable`'s turn
(`prog` in `WINFO`) is compared, more than 10 thousandths apart or one game
giving none is a difference. The run still compares the games directly (`hlamp_winfo`)
rather than trusting the digests, which it checks. Takes `pair`'s `--bots`,
`--setpos`, `--game-dir`, `--addon`, `--port`, `--show`, `--quiet`,
`--keep-addon`, `--net`, `--fast`, `--real-time` (HM-54: at the default
`--fast 4` the run takes about 5.5 minutes instead of 9.5 to 12) and
`--early` (HM-57).

What it measured (HM-36, release build, four runs, two games and two bots):
every run reached the end of the route, with three level changes (30, 36
and 43 s) and 490 to 1,117 shared entities compared after each step, in 9 to
13 minutes. `a2_quarantine_entrance` had no difference in any run: the
yard and track checkpoints, three doors, the toner port's hack and its 7 wire
paths, the console's hack, the console and the locker each the same in both
games. What the runs found, each now a ticket: the crank wheels a template
makes after a level change aren't shared as puzzles, so the roller door in
`a2_hideout` opened in the host's game only (HM-47); the client's own game
removes `a2_hideout`'s `trigger_mural_far` and cardboard cage and
`a2_pistol`'s ammo crate (HM-48, which stops all three: `docs/research/chapter.md`, "Looks, crates and the cardboard cage") besides HM-44's boards (HM-72 makes it a rule for everything whose damage or break drives map logic, after the train door's rebar: `docs/research/chapter.md`, "Damage and constraint breaks"); once, the client's
sleeping copy of a zombie was killed by its own world (HM-49); under `--net
bad`, a spawned trigger the host's game had fired stayed in the client's,
and props by the train cars rested a few units apart (HM-50: the host's
addon now reports an entity it made that went before its id came back from
the app, which nothing reported before; the props' rests reached the
client, but a leaning prop that creeps in the host's game is re-rested
every second or two and a client's copy, let go at each rest, tipped its
own way: such a copy is now kept parked, and the run looks again while a
prop is still settling in the host's game; props still held by a
constraint had their own tolerance from HM-44 to HM-109). In
`a2_headcrabs_tunnel` (the next chapter) an oil drum and a zombie's bottle
differ on arrival. Under `--net bad` a prop by `a2_pistol`'s start that
nobody moved stood 2 to 2.4 units off in the client's game from the level
change on (HM-73): props nobody moved had no rest, so nothing compared or
put them back. Since HM-73 each `prop_physics` rests at the host's
load-time place from the start (the app's log says "N physics props rest
where they are"); in four runs after it (seeds 520135 twice, 507341 and
762588) that prop never differed, every map's arrival step in chapter 2
had no difference, the oil drum no longer differs, and the desync repair
put 7 to 27 props back during a run. What still differs: the zombie's
bottle in `a2_headcrabs_tunnel`, a hinged locker door in `a2_pistol` once
(HM-74's kind), and, in three runs, props in `a2_hideout` knocked into
the water by the players' path, which float on and are compared mid-drift
(HM-76: the client's copies followed the host's samples all along; the run
now compares them at the client's playback time, and in three runs after
it, seeds 520135, 507341 and 286996, no `a2_hideout` step differed and the
floating props were within 0.83; the water route, seed 214071, passed with
every step's props within 0.62, though a first look caught the tumbling
prop's copy up to 25 degrees behind for a moment, positions within 0.4). Two of the first runs' differences were the run's own:
a level change fired from the middle of a trigger in the air (the players
fell out of the next map), and a button's `count` read from the host's game,
which keeps none.

**Story cues** (HM-51). Every chapter run also matches the story cues the
host's game started (`WCUE`) with what the client's game played
(`WCUEPLAY`): each step's line says how many the host started while the
client's game was ready, how many the client played and how much later the
latest took effect, how many came before the client's game was ready for
them (not asked for: a late joiner doesn't replay old cues, and a cue fired
as the host's game starts a level change is cut off with the map), and the
scenes each game
started (`WSCENE`). A cue the client's game didn't play, one that took
effect more than 200 ms plus the network's delay (`--net`'s latency and
jitter) after the host's, or a scene the client's game started by itself is
a difference. Two route lines check where a scene leaves things: `near X Y Z
UNITS` (both players' feet within that many units of the point) and `same
NAME` (the shared entities of that name at the same place in both games,
within 2 units). Three routes run the scenes the tester named; run them at
real time (`--real-time`: a cue's delay is game time, the network's is
wall time):

- `crates/bot/routes/arrival.route`: chapter 2's opening, arriving as
  players do, by chapter 1's level change (`a1_intro_world_2`'s train car)
  into `a2_quarantine_entrance`: the scene starts in both games, the train
  stops at the same place (`same @traincar_movelinear`) and both players
  end on the platform (`near -865 2452 450 96`).
- `crates/bot/routes/arrival-direct.route`: the same with the map loaded
  directly, so the client's game is ready only after the host's scene
  began, as a late joiner's is: it plays none of it, but the train and the
  players end the same.
- `crates/bot/routes/elevator.route`: chapter 1's elevator in
  `a1_intro_world`: after the opening, both players stand in it, the host's
  player presses its button, and both must come out at the street (`near
  1192 -944 -384 128`).

`elevator.route` waits 50 s first: the map's opening puts the player on the
refuge's balcony 39 s in, so a player moved before that is moved back. The
results are in `docs/research/chapter.md` ("Story cues").

If a player turns during a dump, the dump is taken again once it stands
still, up to 5 times. (Watch mode games ignore the tester's mouse and keyboard
since HM-24, so this should now be rare.)

**A chapter's three runs (`hlamp-bot runs`, HM-85).** P-2 counts a chapter
as passing when its route passes plain and with `--net bad` under two seeds.
`hlamp-bot runs` does the three chapter runs one after the other, each with
its own games started and closed as `chapter` does:

    hlamp-bot runs --route crates/bot/routes/elevator.route --real-time --chapter 1

- **Seeds** come from `--seeds A,B`, or else from the route's line in
  `crates/bot/routes/seeds.txt` (`ROUTE SEED_A SEED_B`). A route keeps its
  seeds, so a failed run can be replayed alone with
  `hlamp-bot chapter --route ... --net bad,seed=N`. A route with no line
  and no `--seeds` is refused.
- **Results files** go to `target/chapter-runs/` (`--out DIR` for elsewhere),
  one per run: `elevator-plain.json`, `elevator-bad-seed101.json`,
  `elevator-bad-seed102.json`. Each holds the route's file name, its maps,
  the run (`plain`, `bad (seed A)`, `bad (seed B)`), the network setting in
  full with its seed, PASS or FAIL and why, the steps done and every step
  that differed with what differed in it (entity, field, both games'
  values), `stuck`: every entity stuck in the client's game (HM-119: the
  desync repair gave up on it, or its game could not make it again), as
  `step: ERROR line` at the step it first appeared in (each is also a
  difference of that step, so the run fails), the repairs (the desync repair's counts and what it put back by
  name, the client's own changes put back), the story cues needed, played
  and missed, the run's time and when it finished (UTC). They come from the
  run's own data, not its console text, and the home folder, user name and
  PC name are replaced (`<home>`, `<user>`, `<pc>`) in every string.
- **At the end** it prints one line per run and a row in the shape of the
  table in `docs/projects/P-2.md` (`--chapter N` fills its first column);
  the join/leave/reload and headset columns are left to fill by hand. Exit
  code 0 if all three passed, 1 if not, 2 for a usage problem.
- Every other option (`--bots`, `--fast`, `--real-time`, `--quiet`,
  `--game-dir` and the rest of `chapter`'s) goes to each run as is;
  `--net` is refused, since the command sets it. The console output is
  `chapter`'s, three times; it can show local paths, so keep a saved copy
  out of the repo.
Both games are then closed, the addon taken out, and the tool checks that no
copy of the game is left and the addon folder is gone. It prints PASS or
FAIL; exit code 0, 1, or 2 for a setup problem. Other options: `--moves N`
(default 3), `--world`, `--doors`, `--map`, `--game-dir`, `--addon`, `--port N` (the host's; the
client's is N+1), `--show`, `--quiet`, `--keep-addon`, `--net NET`,
`--props`, `--enemies`, `--levels`, `--late`.

**A bad network (`--net`).** Both checks run over a perfect loopback by
default. `--net bad` runs the session over a simulated poor connection
instead: every packet 80 ms late, give or take 30, and 5% of the unreliable
ones (poses) lost, 5% reordered and 2% duplicated; reliable ones are only
late. `--net good` is 30 ms +/- 5 with 0.5% loss, and settings can be given
one by one: `--net latency=150,loss=10` or `--net bad,dup=0` (ms and percent).
The run prints the full setting with its seed (`network: --net
latency=80,...,seed=76840`); passing that back replays the same losses and
delays. Each end of each connection (the host app, the client app, every bot)
gets its own share, so both directions are affected. See `net/README.md`,
"Network conditions". World checks (HM-29 on) are run under `--net bad` too.

What it measured (HM-29, release build, quiet, one run each): `pair --world`
in `a1_intro_world` listed and matched 976 shared entities (250 had a second
candidate in range, none left over); `ent_fire 205_3366_antique_globe kill`
in the host's game removed it from the client's, nothing came back.
`pair --world --map a2_quarantine_entrance --net bad`: 526 listed and
matched (55 ties, none left over), `stairs_drum` removed the same way. Both
also passed every player and bot step (each game drew the other within 0.00
units, bots within 0.21 units), 0 commands dropped, about a minute a run:

```
PASS: two games: each drew the other player within 0.00 units after 4 moves (each at least 32 units); with 2 bots both drew 3 others, bots within 0.10 units of their patterns; world: 526 listed, 526 matched; entity 103 removed in the host game was removed in the client game, nothing came back (0 echo(es) stopped by the client app); 0 commands dropped; both games closed and the addon removed (59s in all)
```

What it measured (HM-30, release build, quiet): `pair --world --doors --map
a2_hideout` passed three times (once with `--net bad`), 77 to 91 s a run:
the client's press of `8271_winch_buttons_a` was one request, done once,
count 1 in both games; `8271_winch_buttons_b` pressed in both games at once
counted 1 in both (twice the host's app refused the client's press as made
against version 0, once its addon dropped it as the same press); the
client's `ent_fire coup_gate Open` was one request, the host's game opened
its door and the client's door started opening once; the client player put
into a `trigger_once` (684, `trigger_headcrab_toss`) fired it in the host's
game, one request, gone from both; all 18 doors and buttons ended the same.
A `pair --world --map a2_quarantine_entrance --net bad --bots 2` run checked
the HM-29 and HM-41 steps still pass with doors and triggers watched.

What it measured (HM-33, release build, quiet, one run each): `pair --world
--puzzles client` and `--puzzles host` passed on `a2_quarantine_entrance`
(3 hacking plugs, the console, 7 wire paths: each solved in the other game,
the host's state changed once each; the locker, the powered door and the
tunnel open in both), `a2_pistol` and `a2_hideout` (the crank wheels
watched half way, the roller doors at the same height, then done; the winch
panel's counts the same and the eye door open in both), 64 to 112 s a run;
`--puzzles client --net bad --bots 2` on `a2_quarantine_entrance` passed in
120 s with no command dropped. Details in
`docs/research/puzzles-and-physics.md` ("As built (HM-33)").

What it measured (HM-35, release build, quiet): `pair --late --map a2_pistol
--bots 0 --moves 1` passed (74 s): the joiner matched 669 entities with none
left over, and all 668 shared entities were the same in both games (238
doors and props at most 0.02 and 0.28 units apart, 6 living enemies drawn
within 0.01 units, the dead one gone in both, the roller door at z 474.0 in
both); `--net bad --bots 2` passed too (76 s). Each run's client game lost
2 to 5 nailed wooden boards by itself, also when the host did nothing
before the join (HM-44). The first runs found that a client lost the clip a
zombie carries (removing the zombie to put a sleeping copy in its place
removed what it held); the addon now hands it to the copy, and lets it go
when the host's zombie dies.

What it measured (HM-44, release build, quiet): in a plain game of
`a2_pistol` (no addon), freezing a board's nail for a few seconds and
letting it go broke all five constraints of boards `5822` and `5824` (each
fired its `relay_removed_board` and fell; `5825` went with `5824`), while
the same on six other groups left them hanging: the addon's freezes and
put-backs were what knocked the boards loose, and only sometimes, which is
why some runs lost none. With props held by a constraint left alone (40 in
`a2_pistol`, 13 in `a2_quarantine_entrance`), `pair --late --map a2_pistol`
passed plain and with `--net bad --bots 2`, nothing removed by the client's
own game and the board `5822` left hanging, unfrozen, after its places were
set 0.2 units off; with the addon's old handling of those two commands the
same step failed (the board frozen). `pair --world --props --map
a2_quarantine_entrance` passed, and a chapter run had no board, nail or
board relay missing in any step (7 steps with differences, all known ones:
HM-48, HM-50 and the next chapter's oil drum and bottle).

What it measured (HM-34, debug build, quiet): `pair --world --levels --map
a2_quarantine_entrance` passed (90 s), and again with `--net bad --bots 2`
(98 s): both games went to `a2_pistol` in 27 s, map generation 2 to 3,
each player keeping its health (48 and 37), the client's player arriving
0.0 units from the host's and each game drawing the other within 0.00
units; the autosave moved the client's player to 0.0 units from the
host's; the client's player killed by console came back with 100 health at
the checkpoint, no game loaded anything, and 12 doors and props in the
client's game were unchanged. `pair --world` in `a1_intro_world` still
passed. Earlier runs found why clients wait for the host's load and why
the save after a level change is off (`docs/research/chapter.md`, "Level
changes, checkpoints and death (HM-34)").

What it measured (HM-41, release build, quiet, one run each): `pair --world`
in `a1_intro_world` and `pair --world --map a2_quarantine_entrance --net
bad` both passed the authority step: the client's own logic firing a prop's
output was 1 local drift and no request; its player's press from 1,840 (and
3,852) units away was refused by the host ("reach 256") and put back; from
55 units away it was done by the host's game, in one try.

What it measured (HM-43, release build, quiet, one run each): `pair --world
--resin --map a2_pistol`, also with `--net bad`: the client's player stored
a resin item (the `hlamp_wresin` stand-in), the host counted it and gave its
own player 1, the host's player stored another and the client's game gave
its player 1; both ended with 2 and both items were gone in both games.
With `--late`, the host's player stored three items before the second game
started; the joiner was given all 3 at once, then the same two finds left
both with 5. `--resin` needs resin a player can stand by: `a1_intro_world`
has none (the check says so). `pair --world --map a2_quarantine_entrance`
fails its authority step with and without this change (a client request
for entity 186 at version 0), a fault from before HM-43.

What it measured (HM-91, release build, quiet, one run each): `pair --world
--weapons client --map a1_intro_world_2`, also with `--net bad`: the host's
game made the pistol (`ent_fire pistol_template ForceSpawn`, as the glove
training does), the client's player picked it up (the `hlamp_wtake`
stand-in, standing by it: the host takes a pickup only within reach), and
it was gone in both games; the host's game ran its `OnPlayerPickup` once
and gave its own player the pistol (`WWEAPON why=client`). `pair --world
--weapons host --map a2_headcrabs_tunnel`, also with `--net bad`: the
host's player picked up the shotgun; the client's game gave its player the
shotgun (`why=host`) and played the pickup's story cues from the host
(`WCUEPLAY`), none by itself. `--weapons client` on `a2_headcrabs_tunnel`
puts the client's player in a filtered kill trigger under the shotgun,
which the host then fired on its own player, and its game ended; since
HM-110 the host refuses that trigger (`WTOUCH ok=0 why=filter`, a player
never sets it off) and the run passes.
Without VR no weapon can be held, so these runs show what each game did,
not the weapon in a hand.

What it measured (HM-111, release build, quiet, one run each): before the
pickup, `--weapons` now removes the found weapon from the client's game
with no pickup (`hlamp_wvanish`, as its own map logic, a template or physics
would) while the client's player stands right by it. HM-91 took a weapon
gone from beside our player for its pickup; now only an explicit sign
counts (the VR `item_pickup` event, the weapon's own `OnPlayerPickup` with
our player the activator, or our player gaining a gun of its kind), so this
is the client game's drift: no request, the host kept the weapon, nobody
was given it, and the desync repair made the client's copy again (0.1 to
3.3 s) before the pickup went on as before. Passed: `--weapons client --map
a1_intro_world_2` plain and with `--net bad`, `--weapons host --map
a2_headcrabs_tunnel` plain. With HM-91's addon the same step fails (the
client never reported the weapon as drift: it asked the host to remove it).
Which of the three signs a real VR pickup gives is a headset check.

What it measured (HM-39, debug build, one quiet run each): `pair --net bad`
passed, each game drawing the other within 0.00 units after 4 moves and the
bots within 0.14 units of their patterns, none dropped; `check --net bad`
passed, avatars following within 0.20 units (2 players) and 0.19 (10
players), every bot getting at least 81 poses from each other player.

What it measured (HM-18, release build, about 56 seconds a run, one run
quiet and one in watch mode): each game drew the other player within 0.00
units after 4 moves of 32 units, both games drew the 2 bots within 0.13 to
0.25 units of their patterns, and neither game dropped a command:

```
PASS: two games: each drew the other player within 0.00 units after 4 moves (each at least 32 units); with 2 bots both drew 3 others, bots within 0.25 units of their patterns; 0 commands dropped; both games closed and the addon removed (56s in all)
```

`cargo test -p hlamp-bot` covers the patterns, bots in a session (poses,
the host player's pose, freezing), and both checks against fake games
(`bot/tests/common`: a fake console that plays the addon and takes
`setpos`), each also on a bad network (`Conditions::bad`).

## License

MIT, keeping KCOM's credit: see `LICENSE` at the top of the repo and
`reference/kcom/LICENSE.md`.
