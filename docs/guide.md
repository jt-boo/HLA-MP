# HLA-MP player guide (first draft)

HLA-MP lets friends play Half-Life: Alyx together in VR. This early version
puts two or more players in the same map, where each sees the others' head
and hands. Nothing else is shared yet (enemies, doors, objects and the story
are still your own).

Players connect through Steam. Nobody needs to open ports on their router.

## What you need

- Windows, Steam (running and signed in), and Half-Life: Alyx installed.
- A VR headset that works with Half-Life: Alyx.
- To be friends on Steam with the player who hosts. The game is
  friends-only.
- The HLA-MP zip (`HLA-MP-<version>.zip`). Every player needs the same
  version.

## Install

1. Unzip `HLA-MP-<version>.zip` anywhere, for example into `Documents`. You
   get a folder `HLA-MP` with `hlamp.exe`, `steam_api64.dll`, an `addon`
   folder, this guide (`README.txt`) and `LICENSE.txt`. Keep them together.
2. Close Half-Life: Alyx if it is running.

That's all. `hlamp.exe` finds the game through Steam and puts the HLA-MP
addon into it by itself (into the game's `game\hlvr_addons\hlamp` folder).
It never changes the game's own files.

The first time you open `hlamp.exe`, Windows may say it "protected your PC",
because the program isn't signed. Click **More info**, then **Run anyway**.

## Host a game

1. Put on or connect your headset, and close Half-Life: Alyx if it is open.
2. Open `hlamp.exe`. The window **HLA-MP: co-op Half-Life: Alyx** opens.
3. Type **Your name** (or leave it empty to use your Steam name).
4. Click **Host a game**.
5. The status at the top shows, in turn:
   - `Steam: starting`, then `relays ready`, then `lobby ready, join code ABC-DEFG`;
   - `Game: found in ...`, `addon installed` (or `addon up to date`), then
     `started in VR`, then `loading a1_intro_world with the addon`, then
     `playing a1_intro_world`;
   - `Session: hosting: share the join code`.
6. Click **Copy code** and send the code to your friend (Steam chat,
   Discord, anything). Or click **Invite friends (Steam)** and pick them in
   Steam's invite dialog (in this version it may not open; the code always
   works).
7. Put on the headset. You start in the first map. When a friend joins,
   they appear in the **Players** list with their ping, and you see their
   head and hands in the game.

Keep the HLA-MP window open while you play. Closing it, or clicking
**Leave**, ends the game for everyone.

## Join a friend's game

1. Put on or connect your headset, and close Half-Life: Alyx if it is open.
2. Open `hlamp.exe`.
3. Type **Your name** (or leave it empty to use your Steam name).
4. Paste the join code your friend sent into the box under **Join**, and
   click **Join**.
   Or click **Wait for a Steam invite**, then accept your friend's invite in
   Steam (in this version invites may not reach HLA-MP; the code always
   works).
5. The status shows `Steam: in the host's lobby`, then
   `Session: joined as player 1` (or another number). The game starts in VR
   and loads the host's map: `Game: playing a1_intro_world`.
6. Put on the headset. You see the host's head and hands, and they see
   yours.

Keep the HLA-MP window open while you play. **Leave** takes you out of the
game; Half-Life: Alyx stays open.

## If something goes wrong

The **Log** at the bottom of the window says what happened. The last line
starts with `finished:` when the session ended, and says why.

- **`Half-Life: Alyx was not found`.** Steam can't tell HLA-MP where the game
  is. Check that the game is installed and starts from Steam. If it is in an
  unusual place, start HLA-MP from a command prompt with its folder:
  `hlamp.exe launch --host --game-dir "D:\Games\Half-Life Alyx"` (or
  `--join CODE` instead of `--host`).
- **`Steam did not start`** or Steam never says `relays ready`. Steam must be
  running and signed in before you open HLA-MP. Close HLA-MP, start Steam,
  and try again.
- **`Game: already running: using it ...`, and it never says `playing`.**
  Half-Life: Alyx was already open when you clicked Host or Join, and was
  started without HLA-MP's console link. Click **Leave**, close the game,
  click **Back**, and click Host or Join again: HLA-MP starts the game itself.
- **`the game is running with another copy of the addon`.** Close the game
  and start again, so HLA-MP can update its addon.
- **The join code doesn't work.** Check that you typed it exactly (for
  example `ABC-DEFG`), that the host's window still shows it, and that you
  and the host are friends on Steam. A new Host makes a new code.
- **`could not reach the host`** or **`the connection to the host is
  gone`.** The host may have left, or Steam's relays are slow to connect.
  Ask the host to check their window still says `hosting`, click **Back**,
  then join again.
- **The game starts but not in VR.** Start SteamVR first, check the headset
  works in SteamVR, then try again.
- **Windows asks whether `hlamp.exe` may use the network.** HLA-MP talks to
  Steam and to the game on your own PC. Players connect through Steam's
  relays, so no ports need opening.
- **`HLA-MP version mismatch`** or **`addon version mismatch`.** Everyone
  must use the same HLA-MP version. Get the same zip as the host.

Still stuck: copy the **Log** text and send it to whoever gave you HLA-MP. It
may show your Steam name and folder paths, so don't post it publicly.

## Uninstall

1. Close Half-Life: Alyx and HLA-MP.
2. Delete the addon folder from the game:
   `<Half-Life Alyx folder>\game\hlvr_addons\hlamp`
   (normally
   `C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx\game\hlvr_addons\hlamp`).
3. Delete the `HLA-MP` folder you unzipped.
4. Optional: delete `%LOCALAPPDATA%\hlamp`, if it exists (a saved setting
   for testing).

The game's own files were never changed, so nothing else needs undoing.

## Credits

HLA-MP is a rewrite of Kiwi's Co-Op Mod (KCOM) by KiwifruitDev, MIT
licensed. The licenses are in `LICENSE.txt`.
