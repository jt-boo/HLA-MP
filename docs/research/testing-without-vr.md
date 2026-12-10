# Running and checking Half-Life: Alyx without a headset

What HM-4 found by actually running the game on the development PC
(2026-12-09, game build 10946, Windows 11, Steam client running and signed in,
no headset plugged in, SteamVR not running). Every answer below comes from a
real run; the console excerpts are short and trimmed. The player's Steam name
and ID are replaced with `<name>` and `<steamid>`.

Paths below are relative to the game folder,
`C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx`.

## Short answers

| Question | Answer |
| --- | --- |
| Does the game run without a headset? | **Yes**, with `-novr`. SteamVR is not needed and was never started. |
| Does a campaign map load far enough for VScript? | **Yes.** `a1_intro_world` loads, the player spawns, VScript runs. |
| Can two copies run on one machine? | **Yes, with a workaround.** `-allowmultiple` is not enough; closing the first copy's instance lock (`tools/close_instance_lock.py`) is. Same Steam account, both signed in to Steam, both reach the relay network. No second account or PC is needed to run two copies. |
| How do we read results? | VConsole on port 29000 (`tools/vconsole_probe.py`), and/or `-condebug`, which writes `game/hlvr/console.log`. |
| How do we know a map has loaded? | The line `Player <name> has joined the game`. |
| Does a local addon load without the Workshop Tools? | **Yes**, for a script-only addon: `addon_enable` + `addon_play` over VConsole, then `ent_create logic_script`. The Workshop Tools were not installed. |
| Can it run without disturbing someone using the PC? | **Yes** (HM-6): `-nowindow -nosound`, started on a separate hidden desktop: no window, no sound, never the keyboard focus. See section 5. |

## 1. Running without VR

Command (PowerShell; starting `hlvr.exe` directly works while Steam is
running, it does not relaunch through Steam):

```powershell
& "C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx\game\bin\win64\hlvr.exe" `
  -novr -console -vconsole -condebug -novid +map a1_intro_world
```

What proved it (VConsole output):

```
SteamAPI_Init succeeded.  SteamID is <steamid>, AppID is 546560
Loading map "a1_intro_world"
SV:  Spawn Server: a1_intro_world
Initializing script VM...
	HSCRIPT loaded successfully
SV:  Game started
MovementType: Non-VR Walk
Player <name> has joined the game
ET:  'CHAPTER 1 Entanglement stats 100 0 -1 -1 -1 -1 -1 0:00:49'
```

- No SteamVR process (`vrserver`, `vrmonitor`, `vrcompositor`) started at any
  point. Running with SteamVR open was not tried: it isn't needed.
- The game opens a normal desktop window (titled "Half-Life: Alyx") and plays
  with keyboard and mouse movement ("Non-VR Walk").
- From launch to "has joined the game" took about 20 seconds.
- The intro map autosaves about 50 s in (`Saving game to save\autosave.sav`).
  That writes `game/hlvr/save/autosave.*` and `a1_intro_world.hl1..3`. The
  player's own save slot (`game/hlvr/save/s0`) was not touched.
- Starting through Steam also connected Steam's relay network from inside the
  game: `SDR RelayNetworkStatus:  avail=OK  config=OK  anyrelay=OK`. Useful
  background for `steam-networking.md`.
- `+map` only takes the map name. `+addon_play <map>` on the command line loads
  the map **without** the addon (see section 4).

## 2. Two copies on one machine

- `-allowmultiple` alone does **not** work. The second copy stops with a
  dialog box, "Source2 - Warning: Only one instance of the game can be running
  at one time." (text in `engine2.dll`), and waits for OK. This happened both
  when only the second copy had the option and when both had it.
- The lock is a named mutex, `hlvr_singleton_mutex`, in the Windows session's
  local namespace (`\Sessions\1\BaseNamedObjects\hlvr_singleton_mutex`).
- **Workaround that worked:** start copy A, close that one handle inside it,
  then start copy B on another VConsole port:

```powershell
$exe = "C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx\game\bin\win64\hlvr.exe"
$a = Start-Process $exe -ArgumentList "-novr -console -vconsole -vconport 29000 -novid +map a1_intro_world" -PassThru
# wait until copy A is up (its VConsole answers), then:
python tools/close_instance_lock.py $a.Id
#   closed \Sessions\1\BaseNamedObjects\hlvr_singleton_mutex (handle 0x1c4) in process 1856
$b = Start-Process $exe -ArgumentList "-novr -console -vconsole -vconport 29001 -novid +map a1_intro_world" -PassThru
```

  Copy B's VConsole (port 29001):

```
SteamAPI_Init succeeded.  SteamID is <steamid>, AppID is 546560
-novr -console -vconsole -vconport 29001 -novid +map a1_intro_world
SDR RelayNetworkStatus:  avail=OK  config=OK  anyrelay=OK   (OK.  Relays: 25 valid, ...)
Player <name> has joined the game
```

  Both copies then answered `echo HLAMP_PORT_29000` / `echo HLAMP_PORT_29001`
  on their own ports. Each copy used about 2.4-2.6 GB of memory.
- The script changes nothing on disk; it only closes one handle in a game
  process we started. If a third copy is needed, run it again on copy B.
- **Same Steam account in both copies:** Steam let both initialise as the same
  user. Whether two copies can then join each other's game (and whether Steam
  networking between two copies of the same account works) is not answered
  here; that is for the networking tickets. **Answered later:** over the
  local transport, yes (HM-18, `hlamp-bot pair`: each copy draws the other
  player). Over Steam, one account can't connect two processes (HM-14).
- **Moving a player without VR:** `setpos X Y Z` (sets the origin; the eyes
  are 64 units above it) is a cheat command. Without `sv_cheats 1` the game
  ignores it and prints nothing; with `sv_cheats 1;setpos X Y Z` it works
  (HM-18). For a real two-account test
  (milestone gates) a second Steam account that owns the game would be needed
  (for example a friend's, as the plan already says). No account was created
  or used.
- Not tried: running the second copy under a different Windows user, or with
  `-vconmaxlisten`.

## 3. Reading results

### VConsole (port 29000)

`tools/vconsole_probe.py` connects, prints console output, sends commands and
waits for a line:

```
python tools/vconsole_probe.py --send "echo HLAMP_TWO" --wait HLAMP_TWO --timeout 15
  connected to 127.0.0.1:29000
  >>> echo HLAMP_TWO
  HLAMP_TWO
  === matched 'HLAMP_TWO'
```

Exit code 0 when `--wait` matched, 1 when it timed out, 2 when it couldn't
connect. Options: `--port`, `--connect-timeout` (keeps retrying while the game
starts), `--send` (repeatable, 0.5 s apart), `--log FILE`, `--dump` (show
non-text packets).

What the game sends (confirms and extends `hla-modding.md`, section 2):

- Header: 4-letter type, 4-byte version (`0x00D30000`), 2-byte length of the
  whole packet, 2-byte handle, big-endian. `PRNT` text starts 28 bytes into
  the payload and ends with a NUL. Both checked against real traffic.
- On connect the game sends `AINF` (app info, contains `hlvr`), `ADON` (addon
  list), `CHAN` (channel list, 6.4 KB), then **about 5,900 `CVAR` packets**
  (one per console variable) and some `CFGV`, then the buffered output between
  `=== VConsole Buffered Messages ===` lines. A reader must expect this burst.
- Long lines (6.4 KB `CHAN`, 300+ byte lines) framed correctly with the
  16-bit length, which confirms KCOM's one-byte reader was wrong.
- **Only one client at a time.** With one client connected, a second one is
  accepted at TCP level but gets no output and its commands are ignored (tried
  twice). As soon as the first disconnects, a new client works. So the
  `vconsole2.exe` window and our app can't both be connected.
- `quit` over VConsole closes the game cleanly (`Source2Shutdown`, then the
  socket closes).
- There is no `script <lua>` command in this game (`Unknown command: script`).
  Lua is run from files: `script_reload_code <file.lua>` (needs `sv_cheats 1`)
  or `ent_create logic_script {targetname x vscripts <file>}` (works with
  cheats off).

### The log file

`-condebug` writes `game/hlvr/console.log`. It is **rewritten at each start**,
not appended. Lines carry a time and the channel:

```
12/09 23:38:43 [Client] Player <name> has joined the game
12/09 23:43:08 [VScript] HLAMP_PROBE ok map=a1_intro_world time=8.9777784347534
```

It is written while the game runs (lines appeared within seconds). Two lines
are sometimes glued together, for example
`** Duplicate Hammer Node IDs: Player <name> has joined the game`, so search
for text anywhere in a line rather than at its start. The file is inside the
game folder; with two copies running, only one should use `-condebug`.

### Knowing the map has loaded

In order, during a load:

```
Loading map "a1_intro_world"
SV:  Spawn Server: a1_intro_world
SV:  Game started
CL:  CNetworkGameClient::OnSwitchLoopModeFinished( game : success )
Player <name> has joined the game
```

`Player ... has joined the game` is the one to wait for: VScript commands
sent after it worked every time. (So KCOM's start-up trigger still exists;
`kcom.md` is updated.) `addon_play` from VConsole printed `addons
[hlamp_probe]` / `Mounting addon 'hlamp_probe'` before it.

## 4. A local addon without the Workshop Tools

The Workshop Tools are **not** installed on this PC (no `content/` or
`game/sdktools` folder), and they weren't needed. Steps that worked:

1. Create the addon (this is what was added to the game folder):

   ```
   game/hlvr_addons/hlamp_probe/addoninfo.txt
   game/hlvr_addons/hlamp_probe/scripts/vscripts/hlamp_probe.lua
   ```

   `addoninfo.txt`: `"AddonInfo" { "addontitle" "HLA-MP probe" "addonversion" "0" }`.
   `hlamp_probe.lua`: one line,
   `print("HLAMP_PROBE ok map=" .. tostring(GetMapName()) .. " time=" .. tostring(Time()))`.
   The game sees it at start-up (`addon_list` shows `local: hlamp_probe`).
2. Start the game with `-novr -console -vconsole` (no `+map`) and wait for the
   main menu.
3. Over VConsole:

   ```
   addon_enable hlamp_probe
     Addon 'hlamp_probe' enabled
   addon_play a1_intro_world
     SwitchToLoop levelload requested:  id [4] addons [hlamp_probe]
     Mounting addon 'hlamp_probe'
     Player <name> has joined the game
   ent_create logic_script {targetname hlamp_probe_ent vscripts hlamp_probe}
     HLAMP_PROBE ok map=a1_intro_world time=4.9777779579163
   ```

   The last step also worked with `sv_cheats 0`.

What didn't work:

- `script_reload_code hlamp_probe.lua` before the addon was mounted:
  `Script not found (scripts/vscripts/hlamp_probe.lua)`. The addon's files are
  only reachable after `addon_play` mounts it.
- `+addon_enable hlamp_probe +addon_play a1_intro_world` on the command line:
  the map loaded with `addons []` and the script wasn't found. Send
  `addon_play` over VConsole instead.
- `addon_enable` is remembered while the game runs
  (`default_enabled_addons_list = hlamp_probe`); `addon_disable hlamp_probe`
  clears it. No file in `game/hlvr/cfg` or `game/core/cfg` mentions the addon
  afterwards.

So the Workshop Tools are only needed later, for maps, models or sounds.

## 5. Running quietly while someone uses the PC

Added by HM-6 (2026-12-10, same PC and build). The tester uses the PC while
checks run, and a normal `-novr` start opens a window, plays sound and takes
the keyboard focus. What a real run showed:

- `engine2.dll` knows `-nosound` and `-nowindow` (both are in its strings),
  and both work in this game.
- **`-nowindow`**: the game starts, loads `a1_intro_world` with the addon,
  runs VScript and answers on VConsole exactly as before, with no visible
  window (`MainWindowHandle` 0, no visible top-level window of the process).
  It still renders with DirectX 11 (`CRenderMicroBenchmark` lines), about the
  same 2.5 GB of memory.
- **`-nosound`**: the game still opens a Windows audio session, but it stays
  *inactive* (Core Audio session state 0) for the whole run, while a browser
  playing at the same time showed *active* (1). So nothing is played.
- **But `-nowindow` alone still takes the focus.** Watching
  `GetForegroundWindow()` every half second during a run: the foreground
  window belonged to the game for 22 of 25 samples, although none of its
  windows was visible. Keys typed elsewhere would have gone to the game.
- **Fix that worked: a separate desktop.** Started with
  `STARTUPINFO.lpDesktop` set to a desktop made with `CreateDesktopW`
  (`hlamp_check`), the game ran the whole check the same way, and in 44
  samples the foreground window was never the game's, it had no visible
  window, and its audio session stayed inactive. The desktop is never shown
  or switched to. `hlamp-check` does this by default (`--show` turns it, and
  the two options, off). Watch mode (HM-9, `hlamp-check mode watch`, see
  `hlamp/README.md`) turns them off for every run until it is switched back,
  and lays several copies' windows out side by side with sound from one.
- **Start-up order matters.** The game loads a `startup` map for the main
  menu after VConsole already answers. `addon_enable` / `addon_play` sent
  before that map's `has joined the game` line were lost (the next map loaded
  with `addons []`). Wait for that first `has joined the game` (it may
  arrive in the buffered replay when connecting late), then send them.
- The game writes some start-up lines to its standard output, including the
  Steam ID. Start it with no standard handles (as `hlamp-check` does) so they
  can't end up in a tool's output or a log.
- From start to PASS took 14 to 24 s.

## What was added to the game folder, and how to remove it

| Added | By | State now | To remove |
| --- | --- | --- | --- |
| `game/hlvr_addons/` with `hlamp_probe/` | HM-4 | **Removed** after the test (`addon_disable hlamp_probe` first) | Delete the folder |
| `game/hlvr_addons/hlamp/` | `hlamp-check` (HM-6), each run | **Removed** at the end of each run, with `game/hlvr_addons/` if the run created it (`--keep-addon` leaves it) | Delete the folder |
| `game/hlvr/console.log` | the game, because of `-condebug` | Left (rewritten each start) | Delete the file |
| `game/hlvr/save/autosave.*`, `a1_intro_world.hl1..3` | the game's own autosave in the intro map | Left (the game's normal save files; slot `s0` untouched) | Leave them; the game manages them |
| `game/hlvr/cfg/video.txt` (re-saved) | the game at every start | Normal | Nothing to do |

No game file was changed or deleted by hand. The game and the two copies were
closed afterwards with `quit` over VConsole (the one copy stuck on the warning
dialog was ended by its process id).

## What this means for automated checks

- Built as `hlamp-check` (HM-6, `hlamp/README.md`). The check runner can:
  start `hlvr.exe -novr -console -vconsole -novid` (plus `-nowindow
  -nosound` on a hidden desktop, section 5), wait for VConsole to answer and
  the main menu's `has joined the game`, send `addon_enable hlamp` and `addon_play <map>`,
  wait for `has joined the game`, spawn the addon's script with
  `ent_create logic_script`, read tagged lines back over VConsole, then send
  `quit`.
- Our Rust VConsole client must be the only client, must skip the start-up
  burst (CVAR, CFGV, buffered output) and must frame with the full 16-bit
  length.
- Two local copies are possible for multiplayer tests on one PC (with the lock
  workaround), at about 2.5 GB of memory each. Ten copies would need about
  25 GB plus a GPU share each (not tried), which fits the plan of a bot client
  for most fake players.
