# HLA-MP player guide

covers: docs/guide.md

> **Work in progress:** HLA-MP is not thoroughly tested yet. Expect bugs, and
> expect things to change.

HLA-MP lets friends play Half-Life: Alyx together in VR. This early version
puts two or more players in the same map, where each sees the others' head
and hands, and shares the world of chapter 2, The Quarantine Zone: doors,
objects, enemies, puzzles, checkpoints and level changes (see
[Play a chapter](#play-a-chapter)). Other chapters load and show the other
players, but only chapter 2 has been checked from start to end.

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
4. Under **Start at**, pick where to start. The first choice is the start
   of the game (chapter 1); to play chapter 2 together, pick
   **Chapter 2, The Quarantine Zone: start**.
5. Click **Host a game**.
6. The status at the top shows, in turn:
   - `Steam: starting`, then `relays ready`, then `lobby ready, join code ABC-DEFG`;
   - `Game: found in ...`, `addon installed` (or `addon up to date`), then
     `started in VR`, then `loading <map> with the addon`, then
     `playing <map>` (for example `playing a1_intro_world`);
   - `Session: hosting: share the join code`.

   The **Log** starts with `host: starting at <map>`, the map you picked.
7. Click **Copy code** and send the code to your friend (Steam chat,
   Discord, anything). Or click **Invite friends (Steam)** and pick them in
   Steam's invite dialog (in this version it may not open; the code always
   works).
8. Put on the headset. You start in the map you picked. When a friend joins,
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
   and loads the host's map (for example `Game: playing a1_intro_world`).
   Joining after the host has started playing is fine: you get the world
   as it is now.
6. Put on the headset. You see the host's head and hands (their fingers
   and the weapon in their hand too), and they see yours.

Keep the HLA-MP window open while you play. **Leave** takes you out of the
game; Half-Life: Alyx stays open.

## Play a chapter

Chapter 2, The Quarantine Zone, is the chapter HLA-MP shares. It has three
maps (`a2_quarantine_entrance`, `a2_pistol`, `a2_hideout`) and ends where
chapter 3 starts (`a2_headcrabs_tunnel`).

### Start

1. The host picks **Chapter 2, The Quarantine Zone: start** under
   **Start at** and clicks **Host a game** (see [Host a game](#host-a-game)).
2. Everyone else joins with the join code. They can join before the host
   has moved or later; a player who joins late, or joins again after a
   crash, gets the world as the host's game has it.
3. To carry on another day, the host picks the map the group had reached
   (**Chapter 2: second map** or **third map**). That map starts fresh:
   doors and puzzles are as the map begins, and you have what the game
   gives when that map is loaded directly, not what you carried before.
   Don't load a save from the game's menu in a session.

### What is shared

The host's game decides; everyone else's game follows it.

- **Doors, buttons and triggers.** A door one player opens opens for
  everyone. A trigger (a place that starts something when you walk in)
  works for any player, but only if it would have worked for a player in
  single player: a trigger meant only for objects, such as the ones under
  the hanging shotgun in chapter 3, does nothing when a player walks into
  it. What a trigger does to the player who walked in (an elevator
  carrying you, a room changing what can hurt you) happens to that player
  only.
- **Physics objects.** Whoever picks up, pulls or throws an object moves
  it for everyone until it lands; then it rests in the same place in every
  game. Glass and other breakables break for everyone.
- **Enemies** (headcrabs and zombies). Only the host's game runs them; the
  others see the host's enemies, and can shoot and kill them. Shots land
  where you see the enemy, and head shots count as in single player: the
  enemy flinches at once in your game, and its health and death come from
  the host's. They chase and attack any player.
- **Puzzles.** A solved hacking puzzle, the multitool wire puzzle, the
  Combine console, crank wheels and the winch buttons are solved for
  everyone, and whatever they open opens everywhere.
- **Resin.** Resin anyone puts in their backpack goes to every player: the
  piece is gone for everyone, and each player's resin goes up by what it
  was worth, so nobody has to race for it. You spend your own resin as
  you like. A friend who joins later gets all the resin found so far, and
  nobody is given the same resin twice, even after a crash or a restart.
  The host can turn this off by unticking **Everyone gets all resin found**
  next to **Host a game** (or `--resin first`): then whoever stores a piece
  keeps it.
- **Weapons you find.** When anyone picks up a weapon lying in the world
  (the pistol at Russell's lab, the shotgun in the tunnel, and later the
  SMG), it is gone for everyone and every player gets that weapon in their
  own game, so nobody has to race for it. What picking it up sets off in
  the story (Russell stops nagging, the shotgun zombies wake up) happens
  once, for everyone, as if the host had picked it up.
  Only a real pickup counts: if the weapon disappears from one player's
  game for some other reason (that game's own map logic, physics), it comes
  back from the host's game and nobody is given it.
- **Russell's glove training.** Whoever finishes the gravity-glove
  training in Russell's lab finishes it for everyone: Russell hands over
  the pistol once, in every game.
- **Checkpoints.** When the host's game autosaves, everyone else is moved
  to where the host stands.
- **Level changes.** The host leads (see below).

### What stays each player's own

- Your health, ammo, weapons and items, and the resin you spend.
- The crafting station (weapon upgrades): each player upgrades their own
  weapons.
- The hacking puzzle itself: whoever hacks plays it in their own game; the
  others see it solved.
- Barnacles, ragdolls and the pieces of broken things.
- Saves: in a session each game saves in a folder of its own, so HLA-MP
  never replaces your own saves.

### When someone falls behind

- **Checkpoints bring everyone together.** Each time the host's game
  autosaves, every other player is moved to the host. If a friend is lost,
  the host can carry on to the next checkpoint and they come along.
- **The host leads level changes.** If you reach the end of a map before the
  host, you wait there: nothing happens until the host gets there too. When
  the host's game changes map, every other game follows (at once on another
  PC; after the host's has loaded when two games share one PC), and you
  arrive where the host did, with your own health and items.
- **Everyone arrives together.** Whoever finishes loading the new map first
  waits there with the game held still: enemies, objects and the map's
  scripts stand still, but you can still look around (the game keeps
  drawing and follows your head). The HLA-MP window says who is still
  loading. When the last player's game has loaded, everyone's game goes on
  at the same moment. A player whose game hasn't loaded after 90 seconds
  (the host can change this with `--hold-limit`) is not waited for: they
  come in when their game is ready, as a late joiner does.

### When someone dies

Nobody dies in a session. When your health runs out it stops at 1, and
HLA-MP brings you back with full health at the last checkpoint (or next to
another player, if there hasn't been one yet in this map). Nobody's game
loads a save, so the shared world stays as it is. To do this HLA-MP turns
the game's cheats on, so Steam achievements don't count during a session.

### Known limits

- **Not yet played in VR with friends.** Everything above was checked with
  games running without VR on one PC; some parts done with the hands
  (holding objects, the multitool, how enemies fight several players) are
  first tried in VR now. Tell whoever gave you HLA-MP what went wrong, with
  the **Log**.
- **Only chapter 2 is shared fully.** Other chapters load and you see each
  other, but their doors, enemies and puzzles have not been checked from
  start to end. Combine soldiers (from chapter 3 on) are run by the host's
  game like the other enemies, and the grenades they throw fly, explode and
  hurt in every game alike, but this was only checked in `a2_train_yard`.
- **Small differences can appear** (for example nailed wooden boards in
  `a2_pistol` that fall in one game only, or crank wheels after a level
  change). HLA-MP checks every few seconds and puts most of them back to how
  the host's game has them.
- **Scripted scenes and voices** play in each game on its own, so they may
  not line up between players.
- **The host leaving ends the game for everyone.** Choose a host who will
  stay to the end of the chapter.
- **A friend who joins after a weapon was found may not get it** (the
  pistol in particular). Each player keeps their own weapons from map to
  map, so they would go on without it: join before the weapons are found.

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

## History

This guide ships in the player zip as `README.txt` (built by
`tools/make_bundle.py`, which leaves out the `covers:` line and this
History heading). It was first written with the bundle (HM-20) for
two players seeing each other, and grew with what became shared: picking
where to start and playing chapter 2 (HM-37), shots at enemies (HM-53),
resin for everyone, which used to go only to whoever stored it (HM-43),
level changes that wait for every player (HM-46), weapons found in the
world (HM-91, HM-111), object-only triggers (HM-110) and the
work-in-progress note (HM-106). Combine soldiers' grenades came with
HM-113.
