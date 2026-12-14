# KCOM: how it works and what broke

history: see README.md

Research for P-1 (see `docs/projects/P-1.md`), ticket HM-2. KCOM (Kiwi's
Co-Op Mod, by KiwifruitDev, MIT license) is the reference for what the game
allows. This doc describes the v3.1.0.0 code in this repo, part by part, so the
rewrite (`crates/` in Rust, `addon/` in Lua) can reuse its ideas and avoid its
mistakes. Keep it current as later work learns more. KCOM's code is kept,
unchanged, in `reference/kcom/` (moved there by HM-98); the folder names below
are inside it.

**License credit:** KCOM is MIT licensed, "Copyright (c) 2022 KiwifruitDev"
(header of every `.cs` and `.lua` file; `reference/kcom/LICENSE.md` says the project license
is MIT). That credit must move into HLA-MP's own license file when KCOM's code
or ideas are carried over (decision in `docs/projects/P-1-history.md`).

## Source tags

Same tags as `docs/research/hla-modding.md`:

- **[KCOM]**: read from KCOM's code in this repo (file named each time).
- **[upstream]**: read from the upstream git history fetched into this repo
  (`git remote upstream` = github.com/KiwifruitDev/KCOM, which the README's
  TeamPopplio links point to): tags `v2.0.0.0` to `v3.1.0.0`, and the branch
  `upstream/v4-unfinished` (commit `e90a708`, 2025-11-27, "Unfinished KCOM v4
  code").
- **[game]**: checked against the installed game's files, read-only, on
  2026-12-09 (same build as `hla-modding.md`).
- **[untested]**: a belief or inference nobody has run yet.

**Not read: the upstream issue tracker and release pages.** Web access was
refused again this session (both `curl` to the GitHub API and `gh` were
unavailable or denied). What upstream itself says about breakage is therefore
only what its git history and v4 notes show. Leads to read once web access is
allowed: the issues and releases of github.com/TeamPopplio/KCOM (and
KiwifruitDev/KCOM), the Workshop page for item 2739356543 (comments often
report "stopped working after update"), and Half-Life: Alyx's Steam news since
August 2022.

## Timeline [upstream]

| Date | Version | What |
| --- | --- | --- |
| 2022-02-07 | v2.0.0.0 | First public code: C# app, WebSocket server, VConsole link. |
| 2022-02-08/11 | v2.0.0.1, v2.0.1.0 | Fixes. |
| 2022-08-02 to 08-07 | v3.0.0.0 | Lua scripting in the app (NLua), "Story Mode" campaign gamemode, playtest fixes, "VConsole optimizations". |
| 2022-08-12 | v3.1.0.0 | "VScript UUIDs, checkpoints, and more": the entity id scheme and checkpoints. This is the code in this repo. |
| 2025-11-27 | v4 (unfinished) | Branch `v4-unfinished`: deletes almost all of v3 (plugins, Lua environment, WebSocket server, AlyxGamemode) and starts over with a new VConsole class, save data and a design note (`concept.md`). No networking yet. The author's own rewrite is the strongest sign that v3 was a dead end. |

## The parts

```
 Game (hlvr.exe)                         KCOM app (C#)                      Other players
 ---------------------------------       -------------------------------    --------------
 kcom_interval.lua (VScript)             VConsole.cs / StreamWatcher.cs
   print("HEAD ... KCOM")  --PRNT-->       each console line -> JSON          
                                           {"type":"print"} over WebSocket --> server
   kcom_setlocation ...    <--CMND--     ClientProgram: {"type":"command"}  <-- server
                                         ServerProgram + AlyxGamemode.cs
                                           parse line, broadcast commands
```

Every console line of every player goes to the server, the server's
`AlyxGamemode` turns tagged lines into console commands, and sends those to
every *other* player's KCOM app, which types them into that player's console.
There is no direct Lua-to-Lua path. [KCOM]

### KiwisCoOpMod (the desktop app, C#, .NET, WinForms)

- `Program.cs`, `UserInterface.cs` (+ `.Designer.cs`, `.resx`): the window:
  Server tab, Client tab, chat box, log channels, "Forward Port via UPnP"
  menu. A `kcom://connect/<ip>:<port>` link (or the same as command-line
  arguments) fills in the Client tab (`UseArgs`, case `connect`). [KCOM]
- `Settings.settings`: defaults: server port 27025, max players 16, client
  address `localhost`, username `Someone`, VConsole port 29000, VConsole
  protocol 211, start map `a3_hotel_lobby_basement`, user VConsole input
  allowed (`ServerDisableUserVconsoleInput` = False). [KCOM]
- `VConsole.cs` + `StreamWatcher.cs`: TCP client to the game's VConsole
  (127.0.0.1:29000). Sends `VFCS` (focus) on connect and `CMND` packets;
  every `PRNT` line becomes a `print` message to the server, except lines
  containing "Command buffer full", which are dropped. The packet layout and
  this code's framing bugs are in `hla-modding.md`, section 2. [KCOM]
- `ClientProgram.cs`: WebSocket client (`ws://IP:port`, Websocket.Client).
  Sends `client` (username, password, timestamp) on connect. Handles server
  messages: `authenticated` (with the server's map: if it differs, runs
  `addon_play <map>;addon_tools_map <map>`), `command` (typed straight into
  the game console), `chat`, `status`, `vconsole`. [KCOM]
- `ServerProgram.cs`: WebSocket server (Fleck) on `ws://[::]:27025`. Handles
  `client` (password check, username check, one connection per name; replies
  `authenticated` with the map), `chat` (plain chat, or the chat command `/vc <command>`, which runs a
  console command on the sender's own game), `print`, `lua_chat_handled`.
  Every message first goes through plugins, the Lua environment and the
  gamemode, any of which can mark it handled. Server operator commands: `echo`,
  `persistent_*`, `script_refresh*`, `kick`, `ban`, `ipban`, `unban`, `lua`,
  `tp`, `tpall`, `subgamemode` (README, `base_scripts/base/basic.lua`). [KCOM]
- `LuaEnvironment.cs`: runs server-side Lua (NLua) from a `scripts` folder
  next to the exe, seeded from `base_scripts/`. Scripts register handlers that
  get every plugin event (`Server_PreGamemode_Think`,
  `Server_PreGamemode_PreResponse`, ...). [KCOM]
- `base_scripts/base/basic.lua`: tracks each player from their `PLYR` and
  `HEAD` lines (origin, angles, health, head pose), positions the `kcom_hud`
  text in front of each player's head, chat commands (`/echo`, `/ping`,
  `/help`, `/list`) and the operator commands above. [KCOM]
- `base_scripts/gamemodes/campaign/`: the "Story Mode" gamemode: a pregame
  wait (`host_timescale` slowed to 0 for 60 s with a "Waiting for players"
  HUD), checkpoints and respawning (below), and switches for sharing resin,
  ammo and health (only health is implemented, and off by default). [KCOM]
- `base_checkpoints/_base_checkpoints.json`: checkpoint spheres
  (`x y z r`) for three maps only: `a1_intro_world_2`,
  `a2_quarantine_entrance`, `a3_distillery`. [KCOM]

### KiwisCoOpModCore (shared library)

Plugin and gamemode base classes (`BasePlugin`, `CoreGamemode`, `Gamemode`,
`Plugin`), the WebSocket message type `Response` (`type`, `data`, `map`,
`clientUsername`, `remoteClientUsername`, `password`, `timestamp`, `version`,
`urgent`), `IndexedClient`, `Channel` (log colours), `Map` (a global current
map name) and `Vector` / `Angle` (whose `ToString()` uses the PC's number
format). [KCOM]

### AlyxGamemode (the game logic, a plugin DLL)

- `AlyxGamemode.cs`: the heart of the sync: parses tagged lines and
  broadcasts commands (protocol below). Starts the in-game half when a player
  joins. [KCOM]
- `Packet.cs`: the tag list (below). [KCOM]
- `AlyxGlobalData.cs`, `Player.cs`: up to 16 players, each with an index
  (0-15) that picks their head, hand and name-tag props. [KCOM]
- `Entity.cs`, `Moveable.cs`: "who is moving this object": the first player
  to report an object owns it; others' reports are ignored until the owner
  stops reporting for 5 s, then `kcom_grace` re-enables motion. [KCOM]

### DiscordRpcPlugin

Discord Rich Presence (map, player count). Not needed for HLA-MP. [KCOM]

### WorkshopAddon (the in-game half)

- Workshop item 2739356543, addon folder `kiwimp_alyx`. `addoninfo.txt` lists
  one map, `mp_kiwitest` (a test map, source `.vmap` in `content/`), plus
  sounds (`kcom/blip1-3`, `kcom/jingle_up*`). [KCOM]
- `scripts/vscripts/kcom_interval.lua`: everything in-game (below). It
  `require`s `util.utilinit`, a copy of FrostSource's `hla_extravaganza`
  utility library (`util/*.lua`, `prefabs/`), for `util.GetHandIdFromTip`,
  `util.EstimateNearestEntity` and the `Player` helpers. [KCOM]
- `scripts/vlua_globals.lua`: an API stub for editors, not loaded by the game.
  [KCOM]

## How a session starts [KCOM]

1. The player starts the game with `-console -vconsole -language english`
   (README), loads a map, then starts KCOM and connects.
2. On connect the server sends `addon_enable 2739356543` (`AlyxGamemode.cs`,
   ClientOpen), and `addon_play <map>;addon_tools_map <map>` if the client's
   map differs.
3. When the client's console prints a line containing **"has joined the
   game"**, the server sends `ent_remove kcom_script;sv_cheats 1;echo INIT KCOM`
   and adds the player (index = current player count).
4. On `INIT`: `ent_create logic_script {targetname kcom_script vscripts
   kcom_interval};ent_create logic_timer {targetname kcom_timer refiretime
   0.01};echo IENT KCOM`.
5. On `IENT`, after 2.5 s: `buddha 1;unpause;ent_fire kcom_timer addoutput
   OnTimer>kcom_script>CallScriptFunction>KiwisCoOpMod>0>-1`.
6. The timer calls `KiwisCoOpMod()` about 100 times a second. The first call
   sets everything up (spawns player props, registers the console commands,
   prints `MAPN`, caches entities); later calls print the player's pose every
   6th call and any entity changes.

The `-language english` launch option exists because step 3 matches English
console text.

## The console line protocol (game to app)

Every line the Lua prints is space-separated and, except where noted, ends in
the word `KCOM`. The server treats any console line *containing* `KCOM` as a
packet, splits it on spaces, and maps the first word to a type
(`Packet.cs`, `ParseType`). The trailing `KCOM` stays in the argument list.
Numbers are printed with Lua's default formatting (full float precision).

### Lines the Lua prints (`kcom_interval.lua`)

| Tag | Arguments | When | What the server does (`AlyxGamemode.cs`) |
| --- | --- | --- | --- |
| `HEAD` | `x y z pitch yaw roll` | every 6th timer call; from the HMD avatar, or (no VR) the player's centre + 30 units | Others: `kcom_setlocation_nonuuid kcom_head_<i> <pos> <ang>`, `kcom_setlocation_nonuuid kcom_text_<i> <pos+10z> 0 <yaw+90> 90`, `ent_fire kcom_text_<i> setmessage "<username>"`. `basic.lua` also moves that player's `kcom_hud`. |
| `HAND` | `lx ly lz lpitch lyaw lroll rx ry rz rpitch ryaw rroll` | with `HEAD`, VR only | Others: `kcom_setlocation_nonuuid kcom_lefthand_<i> ...` and `... kcom_righthand_<i> ...`. |
| `PLYR` | `x y z pitch yaw roll health` | every 6th call | Not handled by `AlyxGamemode`; `basic.lua` stores origin, angles and health (used by checkpoints, respawn and `tp`). |
| `PHYS` | `uuid x y z pitch yaw roll` | an entity's floored position changed (or a door's angles) | If the sender owns the object (`Moveable`): others get `kcom_setlocation <uuid> ...`. |
| `NPHP` | `uuid health` | an NPC's health dropped, it hit 0, or it vanished | **Everyone** (sender too): `kcom_npc_sethealth <uuid> <health>`. |
| `BRAK` | `uuid` | a cached `prop_*` / `item_*` entity vanished | Others: `kcom_break <uuid>`. |
| `EREM` | `uuid` | any other cached entity vanished | Others: `ent_remove <uuid>` (an engine command that takes an entity *name*, not a uuid, so it rarely matches). |
| `FIRE` | `uuid output` | a redirected output fired (see "Outputs") | Others: `kcom_fireoutput <uuid> <output>`. |
| `TELE` | `x y z pitch yaw roll` | the player touched a `trigger_teleport` | Others: `kcom_teleportangles x y z pitch yaw roll` (everyone follows). |
| `MAPN` | `mapname apiversion` | once, at setup | Sender: jingle sound, "Detected map" status, warns if API version is not 4; sets the server-wide map name. (Telling others to follow is commented out.) |
| `CMND` | `word` | the player typed `kcom_command <word>` | Turned into a chat message `/<word>` (a chat command from inside VR). |
| `SPWN` | `class name x y z` (**no `KCOM` suffix**) | `item_pickup` game event | Would be `ent_create <class> {targetname <name> origin "<x y z>"}` for others, but the line never contains the word `KCOM`, so the server never sees it as a packet. Dead in practice. |
| `CRFT` | `resin_found` | `player_drop_resin_in_backpack` event | Not in `ParseType`, so ignored. Dead. |

Untagged prints: `KCOM Enabled!` (script loaded) and `Templated: <name>` (from
`kcom_cache_entity_nonuuid`). Neither is handled.

### Lines the app makes the game print

`echo INIT KCOM` and `echo IENT KCOM` (start-up steps above), via the console.

### Tags the C# side knows but nothing prints

`Packet.cs` also maps `INIT`, `IENT` (above) and these leftovers from v2's
index-based design, which `AlyxGamemode` ignores: `RHND`, `LHND`, `HSET`,
`TAGS`, `NPCS`, `PRFX`, `ALIV`, `DMGE`, `PROP`, `BUTN`, `BPRS`, `DOOR`,
`TRIG`, `TRGD`, and `TENT` (template entity: the server would send
`kcom_cache_entity <name>`, but the Lua handles templates locally instead).
`ToString()` maps `BPRS` back to `BUTN` (a copy-paste slip). [KCOM]

### Messages the C# side handles, all together

For the check "every message type the C# side handles appears here":
WebSocket `Response.type` values `client`, `authenticated`, `chat`, `command`,
`status`, `vconsole`, `print`, `lua_chat_handled`; the chat command `vc`;
the link/argument verb `connect`; console tags `PLYR`,
`HEAD`, `HAND`, `INIT`, `IENT`, `RHND`, `LHND`, `HSET`, `TAGS`, `NPCS`,
`PRFX`, `ALIV`, `DMGE`, `PROP`, `PHYS`, `MAPN`, `BUTN`, `BPRS`, `DOOR`,
`BRAK`, `TRIG`, `TRGD`, `EREM`, `FIRE`, `NPHP`, `CMND`, `TELE`, `TENT`,
`SPWN`; the console text `has joined the game`; VConsole packet types `PRNT`
(read), `CMND` and `VFCS` (written).

## The console commands (app to game)

Registered by `kcom_interval.lua` with `Convars:RegisterCommand`. The engine
passes each space-separated word as a separate string argument.

| Command | Arguments | What it does |
| --- | --- | --- |
| `kcom_teleport` | `x y z` | Moves the player (the HMD anchor in VR, else the player entity). Used by checkpoints, respawn, `tp`. |
| `kcom_teleportangles` | `x y z pitch yaw roll` | Same, with angles. Sent on `TELE`. |
| `kcom_setlocation` | `uuid x y z pitch yaw roll` | Looks the entity up in the uuid cache, sends its "off" input (see below, for example `DisableMotion`), then sets position and angles. Sent on `PHYS`. |
| `kcom_setlocation_nonuuid` | `name x y z pitch yaw roll` | Same, by entity name (`FindAllByName`). Moves other players' head, hand and name-tag props, and the HUD. |
| `kcom_fireoutput` | `uuid output` | `FireOutput(output, player, player)` on the cached entity; a `trigger_once` is then disabled. Sent on `FIRE`. |
| `kcom_grace` | `uuid` | Sends the entity's "on" input (for example `EnableMotion`), so a synced object can move again. Sent by `Moveable` 5 s after the owner stops moving it. |
| `kcom_npc_sethealth` | `uuid health` | Sets an NPC's health; plays a hit sound if lower; at 0, kill sound and `BecomeRagdoll`. Sent on `NPHP`. |
| `kcom_break` | `uuid` | Fires `Break` on the entity. Sent on `BRAK`. |
| `kcom_sethealth` | `health` | Sets the local player's health. Used by respawn and health sharing. |
| `kcom_command` | `word` | Prints `CMND <word> KCOM` (only the first word survives). |
| `kcom_cache_entity` | `uuid` (or name if uuids are off) | Re-caches an entity. In uuid mode it only finds entities already cached, so it does nothing useful. |
| `kcom_cache_entity_nonuuid` | `name` | Caches every entity with that name. The Lua runs it itself (`SendToConsole`) for entities spawned by a `point_template`. |
| `kcom_cache_all_entities` | none | Re-runs the full entity scan. Sent at each checkpoint. |

"Off"/"on" inputs (`kcom_toggletypes`): triggers, `logic_relay`,
`logic_timer`, `math_counter`: `Disable`/`Enable`; `func_button`,
`func_physical_button`: `Lock`/`Unlock`; `prop_animinteractable`:
`DisableInteraction`/`EnableInteraction`; physics props, doors, ragdolls and
items: `DisableMotion`/`EnableMotion`. NPCs have none ("loose on purpose").

Engine commands the app also sends: `addon_enable`, `addon_play`,
`addon_tools_map`, `sv_cheats 1`, `ent_create`, `ent_fire`, `ent_remove`,
`echo`, `buddha 1`, `unpause`, `play <sound>`, `host_timescale`,
`disconnect`, and anything a user sends with `/vc`. [KCOM]

## Entity matching (the "uuid")

- At setup, the Lua scans every entity of the classes in `kcom_trackers`
  (triggers, logic, buttons, physics props, doors, ragdolls, breakables, item
  crates, ammo, health pens, batteries, resin, grenades, hacking plugs, and 13
  NPC classes). `prop_handpose` is listed but off ("experimental"). [KCOM]
- For each entity: if it has no name, it is renamed
  `kcom_kcoords_<floor x>_<floor y>_<floor z>` (`SetEntityName`). Its id is
  then `classname+name+floor(x)+floor(y)+floor(z)`, using the position **at
  scan time**, and it is stored in `KCOM_ENTCACHE[id]`. [KCOM]
- Entities spawned later by a `point_template` are cached through its spawn
  callback; entities a player picks up are cached on the `item_pickup` event
  (found by `EstimateNearestEntity` near the hand). [KCOM]
- Doors are unlocked and their latch disabled when cached (so a door locked
  on one machine can't block a player). [KCOM]

Why this is fragile:

1. **It assumes every machine scanned the same world.** Physics props settle a
   little differently on each machine, so `floor(x)` can differ by one unit;
   a player who joins late, or after loading a save, scans moved objects.
   Either way the ids no longer match and the commands silently do nothing.
   [KCOM, untested]
2. **`FIRE` uses the position *now*, the cache uses the position *at scan*.**
   `fireit` rebuilds the id from `GetOrigin()` when the output fires, so any
   entity that has moved (a prop being broken, picked up or killed) fires
   with an id nobody has. [KCOM]
3. **The "already cached" check never works in uuid mode.**
   `KCOM_EntitySyncSpecific` walks `KCOM_ENTCACHE` with `ipairs`, which skips
   string keys, so re-scans (every checkpoint) re-cache and re-redirect every
   entity, piling up duplicate output redirects. [KCOM]
4. Late-spawned entities that are not from a `point_template` or a pickup
   (for example NPCs spawned by `npc_maker` or scripts) are never cached.
   [KCOM]

## Outputs (doors, buttons, triggers, puzzles)

- Each cached entity has about 100 outputs redirected (`RedirectOutput`) to
  `KCOM_<output>` handlers (`OnTrigger`, `OnStartTouch`, `OnPressed`,
  `OnBreak`, `OnKilled`, `OnHackSuccess`, `OnPuzzleCompleted`,
  `OnCompletionA..F`, `OnCase01..16`, `OnHitMin/Max`, `Position`, `Velocity`,
  ...). Each handler prints `FIRE <uuid> <output> KCOM`. [KCOM]
- The receiving machine calls `FireOutput` on its copy, so the map's own
  output connections run there too: a button pressed on one machine "presses"
  on every machine. [KCOM]
- Bugs: the six `OnCompletion?_Backward` handlers report `_Forward`; handlers
  exist for `OnDetectedBulletFire`, `OnDetectedExplosion` and
  `OnSoundGeneratedInside` but those outputs are not in the redirect list, so
  they never fire. [KCOM]
- Echo loops: a `FIRE` replayed on machine B fires B's redirect too, which
  prints its own `FIRE` back to the server and to everyone else. Nothing marks
  a replayed output, so outputs can bounce between machines. The same goes for
  `PHYS`: a moved object reports its new position. `Moveable` ownership damps
  this for physics, nothing does for outputs. [KCOM, untested]
- `Position`, `Velocity` and similar continuous outputs fire every frame
  while something moves, each one a console line, a WebSocket message and a
  console command per other player. [KCOM]

## How other players are drawn

- At setup the Lua spawns 16 slots (`kcom_player_count = 16`), each a
  `prop_dynamic` headset (`models/props/choreo_office/headset_prop.vmdl`), two
  `prop_dynamic` gloves (`models/hands/alyx_glove_left.vmdl`,
  `..._right.vmdl`), and a `point_worldtext` name tag, all non-solid and
  parked at `16128 16128 16128`. Plus one `point_worldtext` `kcom_hud` for
  messages. [KCOM]
- The server gives each player an index 0-15; other machines move slot `i`
  with `kcom_setlocation_nonuuid kcom_head_<i>` etc. on every `HEAD`/`HAND`
  line, and set the name tag's text every time (`ent_fire ... setmessage`).
  [KCOM]
- Poses are sent at about a sixth of the timer rate, positions are set
  directly (no smoothing), and fingers are not synced. [KCOM]
- The index is "number of players so far", so after someone leaves, the next
  joiner can get an index still in use and two players share one body.
  [KCOM, `AlyxGlobalData.AddPlayer`]
- Players have no collision and nothing else (no body, no weapon). Without
  VR, `HEAD` comes from the player's centre and there are no hands. [KCOM]
- The class names and model names it relies on still exist:
  `hlvr_prop_renderable_glove` and `point_worldtext` are in `server.dll`.
  [game]

## Checkpoints, respawn and level changes

- **Checkpoints** (server-side Lua, `checkpoints.lua`): each map has an
  ordered list of spheres. When any player's `PLYR` origin is inside the next
  sphere, *every* player is sent `kcom_cache_all_entities;kcom_teleport
  <checkpoint>` and a HUD message, and the index moves on. Only three maps had
  checkpoints. These are not the game's own saves. [KCOM]
- **Respawn**: `buddha 1` keeps every player's health at 1 or more. When a
  player's reported health is 1 or less, the server teleports them to the last
  checkpoint (or to a random player if there is none) and sends
  `kcom_sethealth 100`. [KCOM]
- **Level changes were not synced.** The server keeps one map name. A client
  connecting to a different map is sent `addon_play <map>;addon_tools_map
  <map>` (meant for addon maps). When a player walks into the game's own
  level-change trigger, only that player's game changes level;
  `trigger_changelevel` is not tracked, and the code that would make others
  follow on `MAPN` is commented out. After any map load the Lua must be
  started again (steps 3-5 above), which relies on the "has joined the game"
  line. [KCOM]
- The campaign pregame freezes time with `host_timescale` (to 0, or ramped)
  for 60 s at each new map. [KCOM]
- Bugs: the HUD clear checks `checkpoint_checkpoint_using_hud` (a typo, so
  the checkpoint message never clears by timer); several loops `break` where
  they should skip one player, so one player without data stops checks for
  everyone after them. [KCOM]

## Upstream's own next plan (v4 `concept.md`) [upstream]

The unfinished v4 branch has a design note worth knowing, since it is the
author's view after v3:

- Sync heads and hands; **do not sync enemy positions** ("to avoid issues"),
  only damage and death (ragdoll for all).
  **HLA-MP note:** HLA-MP does not follow this choice. Enemies must be kept
  in sync (positions, animation and state, damage and death) so every player
  sees the same fight; it is a requirement in `docs/projects/P-1-history.md`
  (milestone m3). It is harder than v4's plan: the game runs its AI
  separately in every copy, so the host must own the enemies and the other
  games must stop their own AI and follow the host's.
- Ammo and resin pooled or multiplied, weapons and upgrades shared or per
  player, chosen in an options file per gamemode.
- Host-only saving; players identified by SteamID; a joining player gets the
  host's save.
- **The game's own autosaves count as checkpoints** and everyone is teleported
  there.
- If a player gets ahead into an area others can't reach, teleport everyone.
- A lobby map, then the host starts the chapter.
- v4's packet framing for its own lines: `K>` + 4-letter tag + arguments +
  `<KCOM` (`vconsole_dissector.lua`), instead of "contains KCOM".
- v4's VConsole reader scans for known 11-byte header templates byte by byte
  (`src/backend/VConsole.cs`), but still writes the length as one byte.

## What broke with game updates

Known and suspected causes, best evidence first. Cause 1 has since been
checked in the real game (HM-4) and ruled out; the others are still untested.

1. **The start-up trigger text does not exist in today's game files.**
   KCOM starts its in-game half only when it sees a console line containing
   "has joined the game". That text (and the old Source token
   `Game_connected`) is not in any of today's game libraries
   (`bin/win64/*.dll`, `hlvr/bin/win64/*.dll`) as ASCII or UTF-16, nor in any
   of the game's `.vpk` archives (47 GB searched for ASCII; `pak01_005.vpk`
   also re-counted for each form, ASCII and UTF-16, all zero). One early
   combined search reported a hit in `pak01_005.vpk` that the per-form
   recount did not reproduce, so treat this as "very likely absent", not
   proven. If the game no longer prints that line, KCOM never starts: no
   `INIT`, no Lua, no sync, and no error. Text could also be built at run
   time from pieces, so only a real run settles it. [game, KCOM, untested]
   **Settled by a real run (HM-4): the line is still printed.** Today's game
   prints `Player <name> has joined the game` on every map load, over VConsole
   and in the `-condebug` log (`testing-without-vr.md`, section 3). So this is
   **not** what broke KCOM; the causes below are the stronger leads. Note the
   log file can glue it onto the previous line (`** Duplicate Hammer Node IDs:
   Player <name> has joined the game`), so match it anywhere in a line.
2. **VConsole framing breaks on long lines.** KCOM's reader uses one byte of
   the 16-bit length (`hla-modding.md`, section 2). Any `PRNT` packet of 256
   bytes or more desynchronises the stream, and every later packet is
   garbage. The packet is the line plus about 40 bytes of header, so a line
   of about 215 characters is enough: a long engine warning or map-load
   message, or KCOM's own `HAND` line (12 numbers at Lua's default 14-digit
   precision, up to about 16 characters each, so roughly 200-215 characters).
   Any game update that made console output longer or chattier would make
   this happen sooner. [KCOM, untested]
3. **Command buffer full.** Every pose line becomes 2-3 console commands on
   every other player's game, plus `PHYS` and `FIRE` traffic; KCOM sends them
   one packet each, with no rate limit, and hides the engine's
   "Command buffer full... ignoring!" warning. Dropped commands mean missed
   doors, triggers and breaks, silently. [KCOM, game]
4. **Locale.** C# parses `PHYS` floats with the PC's number format and
   `Vector.ToString()` writes them that way, so on a PC that uses a decimal
   comma the commands carry `1,5` and the Lua's `tonumber` fails. The
   `-language english` requirement covers only the join text. [KCOM]
5. **Workshop and addon loading.** Everything assumes the Workshop item
   2739356543 is subscribed and that `addon_enable <workshop id>` mounts it in
   a running campaign game. Whether that still works for a non-tools game is
   untested (see `hla-modding.md` on addon loading). [KCOM, untested]
6. **Not the scripting API.** Every engine function and class KCOM's Lua uses
   still exists by name in today's `server.dll` (`hla-modding.md`), as do the
   game events `item_pickup` and `player_drop_resin_in_backpack`, and
   `GetListenServerHost` used by its utility library. A changed *behaviour*
   (for example `RedirectOutput` or `FireOutput` on certain classes) can't be
   ruled out offline. [game]
7. **Not checked: upstream reports.** Issues, release notes and Workshop
   comments could not be read (no web access). They may name a specific
   update. [upstream, untested]

Beyond game updates, the design itself made KCOM unreliable: the id scheme
(above) breaks as soon as worlds drift, outputs echo between machines, and
nothing resyncs a late joiner.

## Reuse as ideas

- The two-half shape: a Lua addon that prints tagged lines and registers
  console commands, driven over VConsole. It needs no game patching.
- `RedirectOutput` + `FireOutput` to replay buttons, triggers and puzzle
  outputs on every machine, with a per-class list of outputs.
- Per-class "freeze while someone else moves it" inputs (`DisableMotion`,
  `Lock`, `Disable`) plus an ownership timeout.
- Drawing players with pre-spawned, non-solid `prop_dynamic` headset and
  glove models and a `point_worldtext` name tag.
- Teleporting a VR player by moving the HMD anchor (`GetHMDAnchor`).
- `GetHandFromController` (find the `hlvr_prop_renderable_glove` child) for
  real hand poses.
- `point_template:SetSpawnCallback` and the `item_pickup` event to find
  entities that appear after load.
- `buddha 1` plus a health watch for "downed, not dead" respawn.
- An API version in the first line (`MAPN ... 4`) so app and addon can refuse
  a mismatch.
- From v4: the game's autosaves as checkpoints, SteamID identity, host-only
  saves, a `K>...<KCOM` style framing. (Not v4's "don't sync enemy
  positions": HLA-MP keeps enemies in sync, see the note above.)

## Avoid

- Detecting game state by matching English console text ("has joined the
  game"); start from the addon itself (it should announce itself) and from
  our own tagged lines.
- "Line contains KCOM" as the packet test; use a strict prefix and suffix,
  and a version.
- Locale-dependent number formatting anywhere in the pipeline.
- One console command per update per player with no batching or rate limit,
  and hiding "Command buffer full" instead of measuring it.
- A VConsole codec without a full 16-bit length and short-read handling
  (`hla-modding.md`).
- Ids from floored spawn positions, rebuilt at fire time; ids need to be
  assigned once per entity, ideally from the map's own data (name +
  hammer id or spawn order), checked on join, with a resync for late joiners.
- Replaying outputs without marking them, so they echo back.
- Sending every player's raw console output to the server, and letting the
  server type arbitrary commands into every client's console (a server can
  run any console command on a client's game). HLA-MP's messages should be
  typed and the client should build the commands itself.
- Player slots from "count so far"; free slots on leave.
- Plain-text passwords over unencrypted WebSockets, and port forwarding
  (P-1 uses Steam networking instead).
- `sv_cheats 1` unless a test shows a command really needs it.
