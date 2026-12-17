# Half-Life: Alyx modding: what the game allows

history: see addon/README.md

Research for P-1 (see `docs/projects/P-1.md`), ticket HM-1. Every later ticket
builds on these facts, so each one says where it comes from. Keep this doc
current as later work learns more.

## How to read the source tags

- **[game]**: read from the installed game's own files, read-only, on
  2026-12-09 (build id `26446291` in `steamapps/appmanifest_546560.acf`).
  Mostly text strings found in the game's libraries with `grep -a`, so they
  prove a name or option *exists* in this build, not exactly how it behaves.
- **[KCOM]**: read from KCOM's code in this repo (file named each time).
- **[docs]**: public documentation, from memory. This session had no web
  access (web fetches were refused), so these were **not re-checked**. Treat
  them as leads. Sources to re-check, once web access is allowed:
  - Valve Developer Community, "Half-Life: Alyx Workshop Tools" and its
    "Scripting" / "Scripting API" pages
    (https://developer.valvesoftware.com/wiki/Half-Life:_Alyx_Workshop_Tools).
  - FrostSource's `hla_extravaganza` (https://github.com/FrostSource/hla_extravaganza),
    which KCOM's scripts README cites, and whose `vlua_globals.lua` API stub
    KCOM ships at `reference/kcom/WorkshopAddon/game/hlvr_addons/kiwimp_alyx/scripts/vlua_globals.lua`.
- **[untested]**: a belief or inference nobody has run yet. Ticket "run and
  check the game without VR" (m1) should confirm or correct these.

## What the game install looks like today

- The base game ships with the addon search path already set:
  `game/hlvr/gameinfo.gi` has `AddonRoot hlvr_addons` and
  `ToolsDir ../sdktools`. [game]
- No `game/hlvr_addons`, `game/sdktools` or `content/` folder exists, so the
  Workshop Tools are **not installed**. Installed depots are only `546561` and
  `546563` (the game and one other depot). [game]
- Some tool libraries ship with the base game anyway:
  `game/bin/win64/resourcecompiler.dll`, `toolframework2.dll`,
  `toolscript.dll`, `workshop.dll`, and `vconsole2.exe`. [game]
- Game libraries: `game/bin/win64/engine2.dll` (engine),
  `game/bin/win64/vconcomm.dll` (the VConsole link),
  `game/hlvr/bin/win64/server.dll` (game logic and VScript bindings),
  `game/hlvr/bin/win64/client.dll`. [game]

## 1. VScript (Lua) in Half-Life: Alyx

### Language and where scripts live

- Scripts are Lua, loaded from `scripts/vscripts/` (the string
  `scripts/vscripts/%s` is in `server.dll`). [game] The Lua version string
  was not found in `server.dll`; the community describes it as Lua 5.1.
  [docs, untested]
- For an addon, scripts live in
  `game/hlvr_addons/<addon>/scripts/vscripts/*.lua` (the layout KCOM uses, and
  the one `vlua_globals.lua` describes). Lua files are plain text and are
  **not compiled** by the Workshop Tools; only maps, models, sounds and
  similar assets are. [KCOM, docs]
- An addon folder holds `addoninfo.txt` (KeyValues3: `IsPlayable`, `maps`, ...).
  `engine2.dll` reads `addoninfo.txt` and its `Dependencies`. [game, KCOM]

### How a script starts running

- **An entity's `vscripts` key**: any entity can name a script; it runs in that
  entity's scope when the entity spawns. `logic_script` exists for this. [docs]
- **From the console, the way KCOM did it** (`reference/kcom/AlyxGamemode/AlyxGamemode.cs`):
  `sv_cheats 1`, then
  `ent_create logic_script {targetname kcom_script vscripts kcom_interval}` and
  `ent_create logic_timer {targetname kcom_timer refiretime 0.01}`, then
  `ent_fire kcom_timer addoutput OnTimer>kcom_script>CallScriptFunction>KiwisCoOpMod>0>-1`.
  So KCOM ran its Lua 100 times a second by a timer output, and it needed
  cheats on. [KCOM]
- **Console commands for scripts** in `server.dll`: `script_reload`,
  `script_reload_code`, `script_reload_entity_code`, `script_help`,
  `script_dump_all`, `script_debug`, `script_attach_debugger`,
  `script_think_interval`, `script_profile`, `script_trace_*`. [game]
  `script_help` and `script_dump_all` should print the live API to the console;
  that is the best way to get an exact API list for this build. [untested]
- `server.dll` and `client.dll` both mention `addon_init` next to the script
  debugger strings, which suggests an init hook when an addon loads. What it
  is (event, function, or file) is unknown. [game, untested]
- There is a core library `utilsinit.lua` whose functions are automatically
  available (per `vlua_globals.lua`). [KCOM]
- A launch option `-vscript_allow_local_disk_access` exists. Whether it lets
  Lua read or write files (a channel that would skip the console) is unknown:
  `StringToFile` / `FileToString` are not in `server.dll`. [game, untested]

### Functions and events that exist in this build

All of these names are present in the current `server.dll`. [game]

| Need | Names found |
| --- | --- |
| Listen to game events | `ListenToGameEvent`, `StopListeningToGameEvent`, `FireGameEvent`, `FireGameEventLocal` |
| Entity outputs | `RedirectOutput`, `FireOutput`, `DoEntFire`, `EntFireByHandle`, `DoEntFireByInstanceHandle` |
| Spawn entities | `SpawnEntityFromTableSynchronous`, `SpawnEntityFromTableAsynchronous`, `SpawnEntityListFromTableSynchronous`, `SetSpawnCallback` |
| Console | `Convars:RegisterCommand` (`RegisterCommand`), `RegisterConvar`, `SendToConsole`, `SendToServerConsole`, `Msg`, `Warning` |
| Repeating code | `SetContextThink`, `ThinkFunction`, `Time`, `FrameTime`, `GetFrameCount` |
| Find entities | `FindAllByClassname`, `FindAllByName`, `GetLocalPlayer`, `EntIndexToHScript` |
| VR player | `GetHMDAvatar`, `GetHMDAnchor`, `GetVRHand`, `GetHandAttachment`, `GetVRControllerType` |
| Move and read entities | `SetAbsOrigin`, `SetAbsAngles`, `GetAnglesAsVector`, `GetEntityIndex`, `SetEntityName`, `GetChildren`, `GetMapName` |
| Other | `PrecacheModel`, `StartSoundEvent`, `DebugDrawText`, `LoadKeyValues`, `IncludeScript`, `DoIncludeScript` |

In the game's Lua, `DoIncludeScript` is defined but `IncludeScript` is not
(HM-170, [loading Lua from several files](lua-modules.md)).

- Game event names `player_connect`, `player_spawn`, `player_activate` are in
  `server.dll`. [game]
- `SetThink` was not found as a string (only `SetContextThink`), though
  `vlua_globals.lua` documents `CBaseEntity:SetThink`; it may be a Lua wrapper
  in `utilsinit.lua`. [game, KCOM, untested]
- KCOM also calls `GetHandFromController`, `GetHandIdFromTip` and
  `EstimateNearestEntity`; these are not in `server.dll`, so they come from a
  Lua library (KCOM's `util/` or the game's own), not the engine. [game, KCOM]
- Every engine function KCOM's `kcom_interval.lua` uses still exists by name.
  So "the API was removed" is not, on its own, why KCOM stopped working.
  [game, KCOM]

### What changed in game updates since 2022

- Not answerable offline: the game files carry no change history, and the
  patch notes could not be fetched this round. What can be said: the names
  KCOM depends on are all still present (above), and `-allowmultiple`,
  `-novr` and the VConsole packet types below exist in today's build. [game]
- Open: compare against the Steam news / patch notes for Half-Life: Alyx
  (store page news, Valve Developer Community changelog). The KCOM research
  ticket ("what broke") should pick this up.

## 2. The VConsole protocol (port 29000)

### Packet layout

From KCOM's writer (`reference/kcom/KiwisCoOpMod/VConsole.cs`, `WriteCommand`) and reader
(`reference/kcom/KiwisCoOpMod/StreamWatcher.cs`). [KCOM] All numbers big-endian.

| Bytes | Field | Notes |
| --- | --- | --- |
| 0-3 | type | 4 ASCII letters, for example `CMND`, `PRNT` |
| 4-7 | version | KCOM sends `00 D3 00 00` (its setting `VconsoleProtocol` = 211 = `0xD3`) |
| 8-9 | length | whole packet, header included |
| 10-11 | handle | KCOM sends `00 00` |
| 12- | payload | |

- **`CMND`** (to the game): payload is the command text plus a NUL byte, so
  length = 12 + text + 1. Several commands can be joined with `;`. [KCOM]
- **`PRNT`** (from the game): console output. KCOM takes the text from byte 40
  to the end, minus the trailing NUL, so the PRNT payload has 28 bytes of
  fields (channel, colour and similar; meanings not checked) before the text.
  [KCOM, untested]
- **`VFCS`** (to the game): window focus, one payload byte (1 = focused); KCOM
  sends it on connect. [KCOM]
- The game's `vconcomm.dll` contains these packet type constants (stored
  byte-reversed in code): `PRNT`, `CMND`, `VFCS`, `CHAN` (channel list),
  `PING`, `PONG`, `AINF` (app info), `ADON` (addon list), `CFGV`, and the string
  `CVAR`. [game] Which way each one flows, and its payload, is untested.
- On connect the game sends its saved-up output between
  `=== VConsole Buffered Messages ===` and `=== End VConsole Buffered Messages ===`
  lines. [game] A reader must not treat that replay as new output. [untested]

### Bugs in KCOM's code to avoid

- The length is written with `Convert.ToByte`, so any command over 242
  characters throws. [KCOM]
- The reader reads a 10-byte header and uses only byte 9 of the length, so any
  packet of 256 bytes or more (a long console line) is mis-framed and every
  packet after it is garbage. It also ignores short reads. [KCOM] This may be
  part of why KCOM was unreliable. [untested]
- The Rust codec should read the full 12-byte header, use the 16-bit length,
  loop until the whole packet has arrived, and test all this against the fake
  console.

### Clients, ports and limits

- Launch options in `vconcomm.dll`: `-vconsole`, `-vconport` (the port, default
  29000 per KCOM's `Settings.settings`), `-vconbuffer`, `-vconmaxlisten`,
  `-notransport`, `-wv`, `-consoleapp`. [game, KCOM] `-vconmaxlisten` suggests
  a cap on connected clients; the default is unknown. Whether the
  `vconsole2.exe` window and our app can both be connected at once is
  **untested**; KCOM's README had users open VConsole and run KCOM together,
  which suggests at least two clients work. [KCOM] **Tested (HM-4): only one
  client at a time by default.** A second client's TCP connection is accepted,
  but it gets no output and its commands are ignored, while the first keeps
  working. So the `vconsole2.exe` window must be closed while our app is
  connected (or `-vconmaxlisten` tried; untested).
- **"Command buffer full"**: the full message in `engine2.dll` is
  `WARNING: Command buffer full... ignoring!`. So when commands arrive faster
  than the engine runs them, the extra ones are **dropped**, not queued. [game]
  KCOM hid these lines rather than slow down (`VConsole.cs`,
  `MessageAvailable`). [KCOM] **Measured (HM-12):** the buffer holds about
  1,024 commands between two frames; see "Console throughput" below.
- **Another channel, untested**: `engine2.dll` has `-netconport` and
  `-netconpassword` (`Unable to open netconsole on port %d`), a plain-text
  network console. It might be simpler than the binary protocol; not tried.
  [game]

### Console throughput

Measured by `hlamp-bench` (HM-12, `crates/README.md`, "Measuring the
console"): the game started quietly with `-novr`, `a1_intro_world` loaded
with the addon, and `hlamp_bench.lua` counting what arrives. The tool was run
twice; both runs gave the same limits, and the rows below are from them
(trimmed to the columns that matter). [tested]

**1. The limit is per frame, not per second.** The engine queues console
commands and runs the queue once a frame; the queue holds about **1,024
commands**. Anything beyond that in one frame is dropped with
`WARNING: Command buffer full... ignoring!` (one warning per dropped
command, or per dropped packet when commands are joined). A steady rate is
not the problem: 5,000 commands a second, one per packet, all arrived.

```
single     rate=1000/s  sent=2000   received=2000   dropped=0
single     rate=5000/s  sent=10000  received=10000  dropped=0
single     rate=max     sent=10000  received=2050   dropped=7950  full_warnings=7951
burst1000  rate=max     sent=1000   received=1000   dropped=0
burst1500  rate=max     sent=1500   received=1025   dropped=475
burst3000  rate=max     sent=3000   received=1025   dropped=1975
```

("max" sends as fast as the socket takes them, about 250,000 a second, so
the whole lot lands in one or two frames: 1,025 or 2,050 arrive. Run 1 had
two bursts, 2,500 and 4,000, where a frame boundary fell inside the burst
and 1,662 and 3,010 arrived.)

**2. Joining commands with `;` in one packet costs nothing extra.** Each part
still counts against the 1,024, but 100 commands joined in one packet, 100
packets a second (10,000 commands a second, lines of about 1,300
characters), all arrived:

```
joined50   rate=100/s per_packet=50  sent=10000 received=10000 dropped=0
joined100  rate=100/s per_packet=100 sent=20000 received=20000 dropped=0
joined10   rate=max   per_packet=10  sent=20000 received=1025  dropped=18975
```

**3. One command is at most 510 characters and 62 arguments.** A single
command (the part between `;`) of 511 characters or more is dropped whole,
with `WARNING: Command too long... ignoring!` (not "buffer full", and
nothing reaches Lua). Past 62 arguments the rest are cut off silently; the
command still runs with the first 62. A packet joined with `;` may be far
longer (1,728 characters worked), as long as every command in it is short
enough.

```
len payload=494  line=510  arrived=494  whole
len payload=495  line=511  arrived=none NO ANSWER   (Command too long)
args sent=62  arrived=62  all
args sent=63  arrived=62  CUT
```

**4. Many players' poses in one command does not fit; one command per player
does.** A pose here is 19 numbers (the slot, then position and angles for the
head and each hand), two decimals, about 170 characters. As separate
arguments or packed in one argument with commas, 3 players fit in one
command (504 characters); 4 players (660) and 10 (1,548) are dropped every
time, at every rate. One command per player, all joined with `;` in one
packet, arrived complete at every steady rate tried, every value intact:

```
packed3p     rate=90/s  sent=180  received=180  values=10260 bad_values=0
packed4p     rate=90/s  sent=180  received=0    dropped=180   (Command too long)
joinpose10p  rate=30/s  per_packet=10 sent=600   received=600   bad_values=0
joinpose10p  rate=90/s  per_packet=10 sent=1800  received=1800  bad_values=0
joinpose10p  rate=180/s per_packet=10 sent=3600  received=3600  bad_values=0
```

Packing with commas and separate arguments cost the same; packing only
helps with the 62-argument cap (one pose of 19 numbers is under it either
way).

**5. The addon can print far more than we need.** A think function that
returns 0 ran 90 times per second of game time, and printing up to 200 lines
per think (18,000 lines a second) reached our client with none lost. (The
quiet game drew about 40 frames a second; thinks still ran at 90.)

```
print per_think=1    thinks=90  printed=90     received=90     lost=0
print per_think=200  thinks=90  printed=18000  received=18000  lost=0
```

**6. Moving props is cheap.** `SetAbsOrigin` on 30 props, done 1,000 times
in one command and timed against an empty command, costs about **0.025 ms**
per 30 props (about 0.03 ms with `SetAngles` too), for `prop_dynamic` and
`prop_physics` alike. Moving 30 props every frame is a rounding error. The
models must already be loaded in the map: props spawned with a model the
map doesn't use print `requested is not loaded` errors, and physics props
with such a model are removed by the game (and the game writes a crash file
for each such spawn, so the bench stopped measuring that case in HM-373). Even a model the script
precaches can be "requested is still pending and is not loaded" when a prop
is spawned with it in the first moments after the script starts (seen once
in five HM-17 runs, avatars added within milliseconds of `HELLO`; never
after 2 seconds). The addon now holds avatars added in its first second and
spawns them when it is over (HM-22); six checks adding avatars at once all
came out clean.

```
move prop_dynamic props=30 rounds=1000 angles=no  per_round(30 props)=0.0256ms
move prop_dynamic props=30 rounds=1000 angles=yes per_round(30 props)=0.0300ms
move prop_physics props=30 rounds=1000 angles=no  per_round(30 props)=0.0230ms
```

**Recommendation for m2.**
- **Line format:** one registered addon command per player per update (for
  example `hlamp_pose <slot> <18 numbers>`, numbers with two decimals),
  well under 510 characters and 62 arguments. All the commands for one
  update are joined with `;` into a single `CMND` packet.
- **Pose rate: 30 updates a second**, with the addon smoothing between
  them. 90 a second (the game's think rate) for 10 players also worked
  without a drop and can be tried if 30 looks jerky; the cost is the same
  per command either way.
- **Budget:** keep every packet well under the 1,024-command frame queue,
  for example at most 200 commands per packet, and never send faster than
  the game can run them (no "send as fast as possible" bursts). If
  `Command buffer full` or `Command too long` ever appears, the app should
  report it, not hide it as KCOM did.
- The return channel (the addon printing state for our app to read) has
  plenty of room: printing every frame is fine.

## 3. Launch options

| Option | What it is | Source |
| --- | --- | --- |
| `-novr` | Run without VR. `engine2.dll` says: "Mod enables VR by default. You can opt out of VR using the -novr command line arg." **Tested (HM-4):** the game starts without SteamVR or a headset, loads `a1_intro_world` and runs VScript (`MovementType: Non-VR Walk`). See `testing-without-vr.md`. | [game, tested] |
| `-console` | Opens the in-game console. | [game, KCOM README] |
| `-vconsole` | Enables the VConsole link. | [game, KCOM README] |
| `-vconport N` | VConsole port (default 29000). | [game, KCOM] |
| `-condebug`, `-consolelog`, `-con_logfile`, `-conrotate`, `-consolelog_notimestamp` | Write the console to a log file. **Tested `-condebug` (HM-4):** writes `game/hlvr/console.log`, rewritten at each start, lines like `12/09 23:43:08 [VScript] ...`. Others untested. | [game, tested] |
| `-allowmultiple` | In `tier0.dll` next to `%s_singleton_mutex`. **Tested (HM-4): not enough.** A second copy still shows "Only one instance of the game can be running at one time." (`engine2.dll`). `tools/close_instance_lock.py` gets past it; see `testing-without-vr.md`. | [game, tested] |
| `-addon NAME` | Names the addon for tools mode ("tools mode requires a single addon specified on the commandline via -addon"). `-addon_path` also exists. | [game] |
| `-tools`, `-toolsvr` | Start the Workshop Tools (needs them installed). | [game] |
| `-insecure` | Present in `engine2.dll`; behaviour untested. | [game] |
| `-netconport N`, `-netconpassword` | Plain-text network console. | [game] |
| `-novid` | Present in `client.dll` (skip intro video, by Source convention). | [game, untested] |
| `+command` | Runs a console command after start-up. **Tested (HM-4):** `+map a1_intro_world` works. `+addon_play <map>` loads the map but does **not** mount the addon; send `addon_play` over VConsole after the main menu instead. | [tested] |
| `-language english` | Used by KCOM's README. | [KCOM] |

- Starting `hlvr.exe` directly (not through Steam) works while the Steam
  client is running: it does not relaunch through Steam, and
  `SteamAPI_Init succeeded ... AppID is 546560`. [tested, HM-4]

### Console commands for addons

From `client.dll` help text: [game]

- `addon_enable <addon_name_or_id>` / `addon_disable <addon_name_or_id>`
- `addon_list`
- `addon_play <map_name>`: load a map with the default-enabled addons.
- `addon_tools_map [map_name]`: only in tools mode ("Cannot use
  addon_tools_map when not in tools mode (use addon_play ...)").
- KCOM sent `addon_play <map>; addon_tools_map <map>` so it worked in both
  modes, and `addon_enable 2739356543` (its Workshop item id). [KCOM]

## 4. The Workshop Tools

- A free DLC: "Half-Life: Alyx - Workshop Tools", installed from the game's
  DLC section in the Steam library (KCOM's README says the same). [KCOM, docs]
  Installing a free DLC goes through the user's Steam client; the project
  goal allows Claude to install them.
- What it adds: the `content/` source tree, `game/sdktools` (the gameinfo
  `ToolsDir`), Hammer, ModelDoc, Material Editor, the asset browser, the
  resource compiler front end, and Workshop upload. It starts the game in
  tools mode (`-tools`), where exactly one addon is active (`-addon`) and maps
  load with `addon_tools_map`. [game, docs]
- **Needed to load a local addon?** Probably **not for a script-only addon**:
  the base game already has `AddonRoot hlvr_addons`, the `-addon` option and
  `addon_enable` / `addon_play`, and Lua is not compiled. They **are** needed
  to compile anything else (maps, models, sounds). KCOM shipped a compiled test
  map (`mp_kiwitest`), which needed them. [game, KCOM]
- **Tested (HM-4): a script-only addon loads without the Workshop Tools.**
  With no `content/` or `sdktools` folder installed, `addon_enable` +
  `addon_play a1_intro_world` mounted a local addon and
  `ent_create logic_script {... vscripts <file>}` ran its Lua (no cheats
  needed). Exact steps: `testing-without-vr.md`, section 4.

## 5. Other co-op attempts

- **KCOM (Kiwi's Co-Op Mod)**, the project this repo forks
  (https://github.com/TeamPopplio/kcom, Workshop item 2739356543). [KCOM]
  How it moved state:
  - in-game Lua printed tagged console lines (`HEAD`, `HAND`, `PLYR`, `PHYS`,
    ... ending in `KCOM`), which the desktop app read as VConsole `PRNT`;
  - the desktop app sent them over WebSockets (direct IP and port) to the
    host's server and on to the other players;
  - other players' apps applied them with console commands the Lua had
    registered (`kcom_teleport`, `kcom_setlocation`, `kcom_fireoutput`, ...),
    sent as `CMND`;
  - remote players were `prop_dynamic` headset and hand models; entities
    were matched by class, name and rounded spawn position; outputs were
    redirected with `RedirectOutput` so buttons and triggers fired everywhere.
  Details and what broke: the KCOM research ticket.
- **Others**: no other Half-Life: Alyx co-op mod could be confirmed this
  round (no web access). Leads to check: Workshop and GitHub searches for
  "Half-Life Alyx multiplayer / co-op", and the non-VR mod community
  ("Half-Life: Alyx NoVR"), which shows how far the campaign runs without a
  headset. [untested]

## Open questions this doc leaves

- The exact VScript API list: run `script_help` / `script_dump_all` in game.
- Answered by `testing-without-vr.md` (HM-4): a script-only addon loads
  without the Workshop Tools; the campaign's first map runs with `-novr`; two
  copies run on one machine, but only after closing the first copy's
  instance lock (`-allowmultiple` alone is not enough).
- How many VConsole clients may connect, and how fast can commands go before
  "Command buffer full"? **Answered:** one client by default (HM-4); about
  1,024 commands per frame, with no limit found on a steady rate (HM-12,
  "Console throughput").
- What is `addon_init`, and does `-vscript_allow_local_disk_access` give Lua
  a file channel?
- What changed in game updates since 2022 (needs the patch notes).
- Re-check every [docs] fact against its source once web access is allowed.
