# P-1: the plans and decisions as they were made

history: see docs/systems/shared-world.md

The dated record of P-1 ([its plan](P-1.md)): the finished m2 and m3 plans
and every decision with the ticket and evidence behind it, in the order they
were made. HM-228 moved them out of the plan so a ticket reads only the goal,
the milestones and the active plan. What holds now is on the pages of the
parts these shaped (P-1.md's Decisions lists them); this file is not
added to.

## m2 plan

The tester has one PC and one Steam account, so almost all of m2 is proven
without Steam and without a headset; only the gate uses two accounts (the
tester and a friend, each with a headset).

1. **HM-12 (research): VConsole throughput.** Measure how many commands per
   second the game takes before "Command buffer full", whether several
   commands in one `CMND` packet or one registered command carrying many
   poses is cheaper, and how often the addon can print. This sets the pose
   rate and the line format.
2. **HM-13: `net` crate.** The session protocol (hello with versions, slot
   assignment that reuses freed slots correctly, poses, join/leave, map) and
   a `Transport` trait with a **local transport** (plain loopback sockets), so
   up to 10 players can run on one machine. Host relays to everyone.
3. **HM-14: Steam transport.** The same trait over Steam Networking Messages
   (SDR relays) plus lobbies: the host makes a friends-only lobby; others join
   by lobby code or a Steam invite. What one account can test is tested
   (init, relays, lobby, join code, connecting to itself if Steam allows);
   two-account traffic is left to the gate. Done as crate `hlamp-steam`:
   with one account, everything up to the connection works (relays, a
   friends-only lobby, joining it by code from a second process, its data),
   but Steam delivers messages to your own Steam ID back to the sending
   process, so one account can't connect two processes; the gate proves the
   connection with a friend.
4. **HM-15: addon poses and avatars.** The addon reports the local player's
   head and hands (VR: `GetHMDAvatar`, `GetVRHand`; without VR: the eye
   position, no hands) and draws other players as headset and glove props
   with a name, spawned per slot on demand and smoothed between updates.
   A dump command reports where each avatar is, for checks. Done: protocol
   2, `hlamp_pose` takes up to 3 slots per command (19 arguments each, `-`
   for a missing hand) and the app joins commands with `;`, one packet per
   update; avatars glide (half the remaining distance every 20 ms); the
   models load through the script's `Precache` in `a1_intro_world`. The VR
   path (`GetHMDAvatar`, `GetVRHand`) and how the avatars look are first
   seen at the gate.
5. **HM-16: the `hlamp` app core.** Bridges the local game's console and the
   session: sends our poses, writes others' poses to the game in batches at
   the measured rate, spawns and removes avatars on join and leave, and makes
   a joining client load the host's map with the addon. Tested with two fake
   consoles over the local transport. Done as crate `hlamp` (`crates/app`):
   `hlamp host [--map M]` / `hlamp join ADDR`, local transport only (Steam
   is wired in with the launcher). On every console (re)connect it pings the
   addon: a `PONG` means the addon survived (avatars re-synced), silence
   means a fresh game (map loaded again). The host follows its addon's map
   when started without `--map`. Real-game runs come with HM-17 and HM-18.
6. **HM-17: bot client.** `hlamp-bot` joins a session as 1-10 fake players
   with scripted head and hand motion. An in-game check starts one real game
   quietly as host, adds bots, and checks every avatar follows its bot.
   Done as crate `hlamp-bot` (`crates/bot`): `hlamp-bot join` (bots playing
   circle, wave or walk in front of the host player) and `hlamp-bot check`
   (the app hosts for one quiet game; 1 bot, then 9: 10 players). It reads
   and writes the game through the app (`App::tap_console`, `App::command`),
   since the game takes one console client. Measured: avatars follow their
   bots within 0.2 units; 10 players take about 65 commands a second in 22
   packets, none dropped. Found: avatars added in the first moments after
   the addon starts sometimes get "model still pending" (HM-22), and the app
   writes 22 updates a second instead of 30 (HM-23). HM-22 fixed: the addon
   holds `hlamp_add` in its first second (game time) and spawns those
   avatars when it is over, so `hlamp-bot check` adds bots the moment the
   addon starts (`--join-after` default 0; six runs clean). HM-23 fixed: the
   app's pose writes keep a steady beat (each due one `pose_interval` after
   the last was due), so it writes 31 packets a second (83 commands with 10
   players), none dropped.
7. **HM-18: two real copies.** Two quiet copies of the game on one PC, host
   and client over the local transport, each sees the other's avatar.
   Done as `hlamp-bot pair` (`bot/src/pair.rs`): the host's game loads the
   map first; 2 seconds after its addon starts the tool closes that copy's
   instance lock and starts the second, whose app joins and loads the
   host's map (starting both at once made the host add the client's avatar
   the moment its addon started, which hit HM-22). Both players are moved
   with `setpos` (a cheat: ignored without `sv_cheats 1`), and each game
   draws the other's head where that player's own `POSE` says (0.00 units
   after 4 moves); with 2 bots both games draw 3 others. About 56 s a run;
   both games closed and the addon removed afterwards. The tools follow the
   saved watch/quiet mode (asked by the tester during HM-18); keeping
   watch-mode windows from taking the tester's mouse and keyboard is HM-24.
8. **HM-19: launcher and window.** A small window: Host (makes the lobby,
   shows the join code and an invite button) and Join (code or invite);
   installs the addon, starts the game in VR with the console link, loads the
   map, lists who is connected.
   Done in `crates/app` (`src/launcher.rs`, `setup.rs`, `window.rs`):
   `hlamp` alone opens the window; `hlamp launch` does the same from the
   command line (`--no-window`, `--status-log`, `--novr`, `--transport
   local` for checks). The game folder comes from Steam's registry entry and
   `libraryfolders.vdf` (the library listing 546560, its
   `appmanifest_546560.acf` `installdir`). The addon is copied only when its
   files differ, never under a running game. Pings: session protocol 2 adds
   `Ping`/`Pong`/`Pings` (the host times each player once a second and shares
   the list). Checked with `cargo test` (library folders, manifest, registry
   output, addon install/update, launch options, players and pings, a hidden
   window run) and one quiet `--novr` host on the local transport with a bot
   joining, read from the status log. The Steam path (lobby, code, invite
   dialog, invites reaching the app) is first used for real at the gate.
9. **HM-20: gate bundle.** A zip-able build (app, `steam_api64.dll`, addon)
   and a short step-by-step for the tester and the friend (the first draft of
   the player guide). Done: `tools/make_bundle.py` builds
   `target/bundle/HLA-MP-<version>-<commit>.zip` (`hlamp.exe` with
   Steam, `steam_api64.dll`, `addon/hlamp`, the guide as `README.txt`,
   `LICENSE.txt` with KCOM's credit), checks it holds nothing else and that
   the exe needs only Windows' DLLs and the Steam DLL; `docs/guide.md` is the
   guide (install, host, join, problems, uninstall). Checked from a fresh
   clone: the unzipped bundle hosted a quiet `--novr` game on the local
   transport, installed its own addon and listed a bot.
10. **HM-21: gate.** Everything above end to end, then the two-player VR check
    with a friend.

## m3 plan

m2 shares only players. m3 shares the world, which is where KCOM broke
(`docs/research/kcom.md`: ids that drift, outputs that echo, no late join).
The chapter is **chapter 2, The Quarantine Zone** (`a2_quarantine_entrance`,
`a2_pistol`, `a2_hideout`), unless HM-26 finds it lacks something the
doneWhen needs: chapter 1 (`a1_intro_world`, `a1_intro_world_2`) is a
gentle start with few or no enemies and puzzles, while chapter 2 should hold
the first headcrabs and zombies, the first multitool puzzles, physics props,
doors, autosaves and two level changes. As in m2, almost everything is proven
on one PC: two quiet real games plus bots make the four players, and the
tester's VR run with a friend is only at the gate.

Three research tickets come first, since each decides how its part is built:

1. **HM-26 (research): the chapter and entity ids.** Confirm the chapter;
   dump every entity of each of its maps in quiet games (twice, and in two
   copies at once) and decide a stable id scheme from the evidence (for
   example the entity index at map load for map-placed entities, host-given
   ids for spawned ones); record level-change triggers, autosaves, what
   happens to our addon on a level change, and counts per class.
   `docs/research/chapter.md`.
2. **HM-27 (research): enemies on clients.** Whether a client's game can stop
   its own AI and show the host's enemies (keep the NPC with its AI stopped,
   or hide it and draw a puppet), what the host can read (sequence, cycle,
   pose parameters, health), how a client's damage reaches the host, death
   and ragdolls, and how the host's AI can see and attack the other players.
   `docs/research/enemies.md`.
3. **HM-28 (research): puzzles and physics.** Each puzzle kind in the
   chapter (which entity, what it fires when solved, whether replaying that
   solves it elsewhere, whether its progress can be watched), and physics
   props (read and set position and velocity, freeze, pickup and gravity
   glove events, the cost of many). `docs/research/puzzles-and-physics.md`.

Then the build, each part checked with `hlamp-bot pair` style runs (two quiet
games over the local transport) and `cargo test`, both also under a simulated
bad network (HM-39: `--net bad`, 80 ms +/- 30, lost, reordered and duplicated
unreliable packets, late reliable ones), since desyncs hide there:

4. **HM-29: world sync core (protocol 3).** Shared entity ids, world
   messages in `net` (events, transforms, removals, map changes,
   checkpoints), host authority with requests from clients, replayed events
   marked so they never echo, the app routing them, bots still working.
5. **HM-30: doors, buttons and triggers.** Outputs replayed once on every
   game; a player's press or trigger touch is a request the host applies.
6. **HM-31: physics objects.** The host simulates by default; whoever holds
   or throws a prop owns it until it settles; breakables break everywhere.
7. **HM-32: enemies.** As HM-27 recommends, plus the host's enemies seeing
   and attacking the other players.
8. **HM-33: puzzles.** Shared as HM-28 found possible; any kind that can't be
   is written down with why and kept per player.
9. **HM-34: level changes, checkpoints and respawn.** The host leads level
   changes and everyone follows; the host's autosaves are the checkpoints,
   and when one is reached every player is teleported to it (the tester's
   request); a player who dies comes back without reloading anyone else.
10. **HM-35: joining mid-chapter.** A snapshot of the world (map, doors,
    fired one-shot logic, solved puzzles, removed entities, props, living
    enemies) for a player who joins or rejoins late.
11. **HM-36: chapter run.** A check that drives two quiet games and two bots
    through the whole chapter from a route file (`setpos` and `ent_fire` for
    what a no-VR player can't do) and compares the worlds at every step.
12. **HM-37: bundle and guide.** The window lets the host pick the chapter;
    the guide says what is shared and what stays per player.
13. **HM-38: gate.** All of the above end to end, then the tester and a friend
    play the chapter in VR (and re-check m2's unrecorded items). HM-55 asks
    for one gate check: in `a2_pistol` both players watch a scripted zombie
    together (the one pounding its head at the fence, then the one leaning
    on the pillar, which starts when shot) and see it in the same pose,
    facing the same way, and stop together. HM-65 asks for another: the
    friend's headcrab zombies look like the host's, with no human head
    showing through the headcrab. HM-46 asks for another: after a level
    change, whoever's game loads first waits with the world held still, and
    in VR the view must keep drawing and following the head (no black or
    frozen view) until the other player's game has loaded and both go on
    together; the HLA-MP window says who is still loading. HM-51 asks for
    two more, watched together: chapter 2's opening (arriving by the level
    change from chapter 1, the train stops outside the Quarantine Zone) and
    chapter 1's elevator in `a1_intro_world` (the doors close, the lights
    flicker, the screen fades and both players come out at the street):
    the same timing, the same sound (the radio lines, the music, the
    train's and the elevator's sounds at the same moments), and nobody left
    behind or stuck. The elevator is outside m3's chapter, but every
    chapter's scenes must work for m4.

## Decisions

- **KCOM stays in the repo as a reference, untouched.** New code goes in
  `crates/` (Rust) and `addon/` (Lua). HM-98 moved KCOM, unchanged, into
  `reference/kcom/` and put HLA-MP at the top of the repo; its MIT credit
  is in the top-level `LICENSE`, and its own license in
  `reference/kcom/LICENSE.md`.
- **Rust toolchain: GNU for now.** The MSVC toolchain needs the Visual Studio
  build tools (a large install), so HM-5 used `x86_64-pc-windows-gnu`. The
  Steamworks link works with it: HM-7 built the `steamworks` crate (0.13.1)
  against its bundled `steam_api64.lib` with the GNU toolchain, no MSVC.
- **The VConsole client is threaded (std only, no async runtime)** and has no
  outside dependencies. Output lines from the game's replay of earlier output
  are marked `buffered`, so checks only react to new output.
- **In-game checks run quietly by default** (HM-6): the tester uses the PC
  while checks run, so `hlamp-check` starts the game with `-nowindow
  -nosound` on a separate hidden Windows desktop (no window, no sound, never
  the keyboard focus). Later in-game checks (bot clients, several copies)
  should start the game the same way (`hlamp_check::game`). A round summary
  says so when a check has to show the game.
- **A round's tests run on what is committed** (HM-61): an uncommitted
  `world.rs` was carried from round to round, so `cargo test` passed in the
  working tree while the commits didn't build. A worker checks `git status`,
  names any file it didn't touch in its summary, and runs `cargo test` on a
  clean checkout of its commit (see "Before handing back a round" in
  `crates/README.md`).
- **The addon's console protocol is versioned**: `HLAMP <protocol> <TAG>
  key=value ...`, protocol 3 now (HM-15 added poses and avatars, HM-29 the
  world lines and commands). The session protocol is 9 (HM-29: world
  messages, `gen` in `Welcome` and `Map`; HM-41: `Restate`; HM-30: `ver` in
  a request, a press count in an entity's state; HM-31: prop epochs, holds,
  velocities, owner motion and the claim, rest and hold requests; HM-32:
  an animation code in each moving entry, `Hurt`; HM-33: `Progress`;
  HM-34: `LevelChange`). Lua (`HLAMP_PROTOCOL`) and Rust
  (`protocol::PROTOCOL`) are kept equal by a test.
- **Research is done as m1's first tickets** and written to `docs/research/`
  (one doc per subject), kept current as later work learns more.
- **The Steam App ID probe asks first.** Running anything that initialises the
  Steam API under the user's logged-in account counts as touching their Steam
  account, so the probe ticket asks the user before it runs.
- **Steam App ID: 546560 works from our own process** (HM-7, probe results in
  `docs/research/steam-networking.md`). Steam lets our Rust process start the
  Steam API as Half-Life: Alyx with the game closed, with the game already
  running, and before the game starts; relays come up in about 6 seconds and
  a private lobby can be created, and the game keeps working throughout. So
  the Steam side is built on 546560 (as a setting, so 480 stays usable for
  tests); 243750 and 480 are not needed as fallbacks. Still to measure with
  two accounts (m2): P2P over the relays, invites and friends-list "Join
  game", and what Steam shows friends while only our app runs.
- **Host authority:** the host's game is the source of truth for the shared
  world; clients report their own player state and requests (for example "I
  pressed this button"). Per-player state is never overwritten by others.
- **Enemies are kept in sync (a requirement; m3, carried to the whole
  campaign in m4).** Every player sees the same enemies: their positions,
  animation and state (alert, attacking, crouched, and so on), the damage they
  take and their death (ragdoll) are shared. The host owns the AI: enemies
  think only in the host's game, and the other players' games show copies
  that follow the host's. Damage a client deals is sent to the host as a
  request, the host applies it, and the result goes back to everyone. This is
  a deliberate break from KCOM's own v4 plan, which syncs only damage and
  death and not enemy positions "to avoid issues"
  (`docs/research/kcom.md`). It is harder: the game runs its AI separately in
  every copy, so the clients' own AI has to be stopped or overridden for
  enemies to follow the host, and many moving enemies add to the console
  traffic (see Risks).
- **Networking sits behind a transport layer (m2).** The session code talks to
  a `Transport` trait with two implementations: Steam (SDR relays, for real
  play) and local loopback sockets (for tests). The tester has one PC and one
  Steam account, so up to 10 simulated players and two real game copies are
  tested on one machine over the local transport; the Steam transport is
  tested as far as one account allows, and two accounts only at gates. A
  direct-IP mode stays a test tool, never the way players connect.
- **A bot client tests the game with one copy running (m2).** `hlamp-bot`
  joins as fake players with scripted motion, so syncing players (and later
  physics and puzzles) can be checked against one real game. The tester's
  request, 2026-12-10.
- **Single-account Steam tests need no extra ask.** The tester asked for what
  one account can do through Steam to be tested early (init, relays, private
  or friends-only lobbies, join codes). Anything that reaches another person
  (sending a real invite, a public lobby) still asks first.
- **Game checks never disturb the tester (m2 on).** Every check that starts
  the game uses the quiet start from `hlamp_check::game` (no window, no
  sound, no focus), including bots and two-copy checks. The tester asked for
  this again on 2026-12-10, while using the PC as checks run. Watch mode
  windows stay normal windows the tester can focus, but the game ignores
  their mouse and keyboard (in-engine, HM-24: `mouse_disableinput`,
  `cl_mouseenable 0`, `unbindall` with the key files put back after); the
  tester asked for in-engine blocking rather than unfocusable windows.
- **Join codes before invites.** The friends-list "Join game" for 546560
  launches `hlvr.exe +connect_lobby`, not our app, so m2's reliable path is a
  lobby code the host shares, with Steam invites to our running app as the
  nicer path if they arrive there (checked at the gate).
- **The launcher window is plain Win32 (`windows-sys`), not egui (HM-19).**
  eframe/egui was the first choice, but its current Windows crates
  (`windows-link`) need `dlltool.exe` on the PATH under the GNU toolchain,
  which a plain rustup install doesn't put there. `windows-sys` 0.59 links
  through import libraries shipped with the crate, so the window builds with
  the GNU toolchain as it is, adds one small dependency, and its few
  controls (edit boxes, buttons, lists) look like any Windows tool. The
  window only reads the launcher's status; all the work is in
  `launcher.rs`, which checks drive without a window.
- **m3's chapter is chapter 2, The Quarantine Zone (confirmed by HM-26).**
  The doneWhen needs enemies, puzzles, checkpoints and level changes in one
  chapter; chapter 1 is mostly a walk-through with few of them, and chapter 2
  is the first with all of them in a short run of three maps. HM-26's dumps
  found every kind (`docs/research/chapter.md`): physics props, doors,
  triggers, barnacles, zombies and headcrabs, the multitool wire puzzle and
  holo hacking plugs, 12 autosave entities and two level changes inside the
  chapter.
- **The world is shared by state the host owns, not by echoing events.**
  KCOM replayed every output on every machine with nothing to stop echoes,
  and matched entities by rounded positions that drift. HLA-MP gives each
  shared entity an id that every game agrees on at map load, clients send
  requests, the host applies them and tells everyone the result once, and
  replayed results are marked so they are not reported back. A late joiner
  gets the host's state as a snapshot (HM-35).
- **Entity ids are the host's, matched by class, name and place (HM-26).**
  The entity index is the same in two games only when both loaded exactly
  the same maps since starting (a reload or a level change gives other
  indices), so it is never sent as an id. At each map load every game lists
  its entities; clients match theirs to the host's list by class and name,
  nearest place within 16 units, then by the game's walk order for what is
  left; leftovers are reported for the host to decide. Entities made later
  get ids the host hands out. In every dump comparison this matched every
  entity correctly (`docs/research/chapter.md`).
- **Replication rules (HM-29).** The tester asked for replication to be
  checked carefully so physics and game state never drift apart. Every world
  part of m3 follows these; `hlamp_net::world` and `app/src/world.rs` hold
  the core, `net/README.md` and `addon/README.md` the details.
  1. **Two kinds of world message.** STATE (removed, open, locked, fired
     one-shot, solved, broken, health, owner, rest transform, spawn; map
     changes; checkpoints) is reliable and ordered. MOTION (moving props,
     later enemy poses) is unreliable, newest wins. A one-shot event is never
     sent unreliably.
  2. **State, not events.** A STATE message carries (id, ver, the entity's
     whole shared state), never a change or "fire this output". The host
     bumps an entity's `ver` on every change; a game takes a message only
     when its `ver` is newer, so duplicates, late copies, repairs and
     snapshots are harmless. MOTION carries a host tick per batch, and older
     positions are dropped.
  3. **Map generations.** The host bumps `gen` on every map load, level
     change or reload, and every world message carries it; anything from
     another `gen` is dropped, so ids of the old map never land on the new
     map's entities.
  4. **Clients never run shared logic by themselves.** At map load a
     client's addon disables its `trigger_changelevel`, `trigger_once`,
     `trigger_multiple` and `trigger_autosave` and removes its
     `logic_autosave`, `npc_maker`, `npc_template_maker`, `point_template`
     and `env_entity_maker` (after listing them, so ids still match; later the
     AI, HM-32). A client's change becomes a request; only the host's result
     changes the client's world.
  5. **Echo guard by state.** A game reports a change only when the entity's
     new state differs from the last state the host gave it (the addon's
     `known` state, and again in the client app against the host's world).
     A `replaying` flag covers outputs that fire at once; the comparison
     covers what fires later (output delays, `logic_relay`, `logic_timer`).
  6. **Runtime spawns get ids from the host only** (the state carries class,
     name, model, place and template); clients never hand out ids.
  7. **Fixed point.** Positions in 1/32 units, angles in hundredths of a
     degree; the host stores its own state quantised, so every game ends on
     the same numbers and the desync digest (HM-40) can compare exactly.
  8. **One structure.** The host's world (`World`: gen, load-time list,
     id -> ver and state, checkpoint, newest motion) is what the routing,
     the snapshot (HM-35) and the digest (HM-40) read.
  9. **A client asks only for what its own player did (HM-41).** Much of
     what happens in a client's game is not its player: map logic still
     running there, its own AI, physics knocks, cleanup. If every
     difference became a request, the client would drive the host. So the
     addon marks each report `by=player` or `by=world` (the output's
     activator or the attacker is the player, a hand or weapon, or an
     object the player holds or threw in the last 5 seconds), and a client
     sends a request only for `by=player`, and only when a player could do
     that to that class. Anything else is **local drift**: counted, logged,
     and put back to the host's state (a removal can't be there; the
     desync repair, HM-40, makes a lost prop or enemy again).
     **A teleport is the game's doing (HM-59).** For 0.5 s after HLA-MP
     moves a client's player (`hlamp_tp`: a checkpoint, arriving, a
     respawn, following a level change), what the player sets off only by
     being there is `by=world`: the triggers it was put inside (no
     `OnStartTouch` request, and no `OnEndTouch` when it walks out of
     one), props it bumps (frozen and put back, not claimed) and puzzles
     it stands next to. What it does on purpose (an output whose
     activator is the player or a hand, what it held, threw or hit)
     still counts as its own. Found when a checkpoint put the test client inside a sound
     trigger and its touch went to the host as a request.
  10. **The host checks every request** before its game does it: the entity
      is in this map generation and not gone, the action fits its class (no
      removing a door, no firing logic: the host's own logic runs as a
      result of what the player did), it isn't already in that state, and
      the asking player's head is within reach (256 units for a press, use
      or touch; 1,024 for a removal, which can be a throw; 4,096 for damage,
      which can be a shot). A refused request is logged with the reason, and
      the host sends that client the entity's state again (`Restate`), which
      puts it back. Requests for another map generation are dropped by the
      session before they get here.

  With HM-26's id scheme: the host keeps its load-time list (places at map
  load) for the whole generation, and a client that loads later matches
  against it, never against where things moved since; each client sends the
  host a match summary (matched, leftovers on both sides, ties), which the
  host logs, so a mismatch shows at load. Only classes HLA-MP shares are
  listed (in the runs: 976 in `a1_intro_world`, 526 in
  `a2_quarantine_entrance`, all matched, none left over). What HM-29 leaves
  to the build tickets: which outputs each kind hooks and how a client's
  press or touch becomes a request (HM-30), prop ownership and freezing
  client copies (HM-31), enemies (HM-32), puzzles (HM-33), checkpoints
  applied (HM-34), the snapshot's game side and what the host does with a
  client's leftovers (HM-35; HM-29 only logs them).
- **Doors are state, presses are counted, triggers are the host's (HM-30).**
  A script can't read a door's state, so every game reads it from where the
  door is (moving, which way, open, where it stopped); the host shares it
  versioned, and a client applies it with inputs that end the same from any
  start (`Unlock` and `Open`, `Close`, `Lock`, each only when the door isn't
  already that way), then puts its door where the host's stopped (a closed
  host door with no resting place is where the map spawned it, even one
  spawned ajar: HM-122). A button
  press is a count, each new press replayed once in every other game. A
  client's touch triggers stay disabled; its addon tests whether its player
  is inside one and asks the host, whose addon fires it only if that
  player's avatar is inside and its own trigger is enabled (`TouchTest`).
  Two players pressing a button or pushing a door at once is one action: a
  request names the version of the state the client had, and the host
  refuses one made against an older version (rule 10), or drops a client's
  press that comes within 0.3 s of its own. What is shared how, and the
  evidence, is in `docs/research/chapter.md`.
- **A level change restarts the addon's script (HM-26).** The console link
  and the mounted addon survive it, but the script VM is new and our
  commands are gone until the app starts the script again after `has joined
  the game`.
- **Clients draw enemies as puppets (HM-27).** A stopped enemy also stops
  animating (sleeping or `ai_disable 1`), and one left thinking fights the
  numbers it is given, so on a client each enemy is drawn by a
  `prop_dynamic` with its model, moved between the host's samples and
  playing the model's named animations chosen from the host's animgraph
  parameters (sequences and cycles can't be read: these enemies are
  animgraph-driven). The client's own copy stays stopped and hidden as the
  thing shots hit; its damage outputs become requests to the host, and a
  death replaces both with a local ragdoll. Numbers and the open parts are
  in `docs/research/enemies.md`.
- **Puppets wear the host's look; animation stays approximate (HM-52).**
  The game picks each enemy's body parts, material group and clothing at
  random in every game, so the host sends its enemy's look as state and
  each client sets it on the puppet, the copy and the ragdoll. The exact
  pose can't be shared: an animgraph enemy's sequence and frame can't be
  read, and a `prop_dynamic` running the enemy's own animgraph
  (`use_animgraph 1`) from the host's parameters came out no closer than
  the puppet, so the puppets stay (`docs/research/enemies.md`, "Looks and
  exact animation").
- **A headcrab zombie's head is hidden by its material group (HM-65).**
  The zombie model shrinks the human head under the headcrab with a morph
  its `classic_headcrab` (or `armoredHeadcrab`) material group turns on, so
  HM-52's look already hides it; a puppet now wears its own hidden copy's
  material group until the host's look comes. Quiet games can take real
  pictures with `HLAMP_QUIET_WINDOW=1` (`docs/research/enemies.md`,
  "Headcrab zombies' heads (HM-65)").
- **Scripted animations are shared by name (HM-55).** The enemy's own
  animation can't be read, but a map's `scripted_sequence` says what it
  plays. The app reads the sequences that pose enemies from the map's
  `.vpk`; the host's addon hooks their begin, end and cancel and reports
  the enemy's script (idle or action, the animation names, loop, start,
  yaw and place) as versioned state (protocol 12), so a late joiner gets
  it mid-way through. A client removes its own copies of those sequences
  and its puppet plays the host's named animations from the same point,
  then goes back to the animation codes. Act-busy zombies (HM-60) are
  shared the same way: the host reads the animgraph parameters the game's
  act-busy entry sets and reports the loop and exit the graph plays for
  them (read from the graph file).
  Inventory and numbers in `docs/research/enemies.md` ("Scripted
  animations (HM-55)").
- **Windows break in every game (HM-69).** A window's (`func_shatterglass`)
  `OnBroken` is reported as `OnBreak` in every game; the host's sets the
  shared broken state and each client shatters its own pane (the shards
  are its own). A client removes its copies of the map's scripted
  sequences (HM-55), so a window an enemy's scripted action breaks, like
  `a2_hideout`'s glass-smasher zombie, broke only in the host's game before
  this (`docs/research/enemies.md`, "The glass-smasher zombie (HM-69)").
  A window the client's player breaks (HM-70) becomes a request too: a
  thrown prop is the break's activator, and a window that breaks within
  0.5 s of the player's shot (`player_shoot_weapon`), in plain sight, is
  the player's; the host takes it from as far as a shot reaches.
- **Shots land on the puppet and count by part (HM-53).** The stopped copy
  doesn't move, so shots at what the player sees missed it. The puppet is
  now solid and takes the shots on its animated hitboxes, with the copy
  bone merged onto it. The client works out the part hit (head or body from
  the model's attachments) and sends an `Action::Shot` (protocol 11): the
  damage, the part, the point relative to it and the direction. The host
  checks it (a living enemy, a known part, the shooter not facing away) and
  applies it with its own skill values for that part at the same point of
  its enemy, so head shots kill in as many shots as in single player. The
  shooter's puppet flinches at once; a client shows the death as soon as
  the host's health reaches 0. Numbers in `docs/research/enemies.md`
  ("Shots (HM-53)").
- **Thrown objects hurt enemies (HM-56).** A prop thrown at a puppet does
  no damage in a client's game, so the client follows each prop its player
  lets go of. When the prop's velocity changes sharply and the way it was
  going meets a puppet, that is a hit. The damage is what one game deals at
  that speed (measured: 5 from 600 units a second, 100 from 680, 500 from
  1100). It goes to the host as plain damage, once per throw. The host
  deals it as the game's own damage, like a shot. The puppet stays solid:
  no setting tried keeps props out while letting shots in. How much it
  shoves props in a client's game is HM-62. Numbers in
  `docs/research/enemies.md` ("Thrown objects (HM-56)").
- **Enemies (HM-32).** Only the host's enemies think. Their place and an
  animation code go out as MOTION (with props' 100 ms playback, the code in
  every message); health and death as reliable STATE. A client's copy is
  asleep, hidden and padded with 100000 health, so it never dies by itself;
  a hit on it is a request with the damage it saw, applied once by the host
  (HM-53: shots hit the puppet instead, by part).
  The host's addon sends its enemies after the nearest other player's
  avatar (`aiscripted_schedule` to a target at the avatar's feet) and their
  hits go to that player's game as `Hurt`. Zombies and headcrabs in m3;
  barnacles keep their own AI in each game. Measured numbers in
  `docs/research/enemies.md` ("As built").
- **Puzzles are shared by replaying their outputs; physics copies are
  frozen and placed (HM-28).** Every puzzle in chapter 2 ends in outputs the
  map wires to doors, lights and relays, and `FireOutput` in another game
  makes the same things happen, so the host hooks them and the others replay
  them (shared as solved). The winch buttons and crank wheels are also
  watched (their steps replay); holo hacks (random, run in the hacker's game)
  and the wire puzzle's junctions (no input) show only their result; the
  crafting station is per player. Physics props: velocity can't be read
  (`GetVelocity` reads 0), so it comes from position samples; a client's
  copy of a moving prop is frozen (`DisableMotion`) and placed with
  `SetAbsOrigin`, which pushes props but not players, and released with
  `EnableMotion` when the host's prop fires `OnAsleep`. Numbers and runs in
  `docs/research/puzzles-and-physics.md`.
- **Puzzles are state the host owns (HM-33).** Each puzzle is an entity
  state, sent reliably and versioned like a door: solved (a holo hack, the
  Combine console, a wheel turned all the way), powered (each wire path),
  and a wheel's or handle's turn (`count`, in thousandths). A game applies
  the host's state only when its own puzzle isn't already that way, and
  then fires the puzzle's own output once (`FireOutput`; a wheel with
  `SetCompletionValue` and its `Position` output), so the map's wiring opens
  the same things in every game, and a duplicate, a late copy, the desync
  repair (HM-40) or a late joiner's snapshot (HM-35) can never fire a solve
  twice; a puzzle a client solved by its own play is left alone. Watched
  steps are progress states, not events: a wheel's turn is the number it
  is at, and the winch panel's buttons are press counts (HM-30). A client's
  solve or turn is a request (`Event`, or `Progress` for a turn, protocol
  8); while it waits, the client keeps what it shows; refused, it takes the
  host's state (a solve it already showed can't be undone, as with a
  refused press). A hacking plug solved by a replay has its trigger taken
  away so it can't be hacked again. **Per player:** the crafting station
  (each player's own resin and weapons; its hack can't be replayed) and
  holo hacks' puzzles themselves (random, run in the hacker's game; others
  see the result). **Not watched:** holo hacks and the wire puzzle's
  junctions (no input turns one; others see the paths' power, lights and
  hum follow). Runs and numbers in `docs/research/puzzles-and-physics.md`
  ("As built (HM-33)"). **Made after the list (HM-47):** a puzzle, door,
  button or trigger that gets its id later (the host's spawn, a client's
  copy of it, one the desync repair made again) is set up the same way as
  it gets the id (`WLATE`); a client whose own game already made it (its
  template ran before its list, the host's after) gives the host's id to
  that one, which keeps the map's wiring, instead of making a copy
  (`WBOUND`). A copy a client makes has no map wiring (a crank wheel's
  copy turns but drives no roller door); since HM-57's wait both games list
  after the maps' `OnMapSpawn` templates have run, so chapter 2's wheels
  and console are listed, not spawned.
- **Physics props: whoever holds one moves it (HM-31).** The tester asked
  for physics and game state never to drift apart, so props follow these
  rules (`hlamp_net::props`, `app/src/world.rs`, the addon's "Physics
  props"; measured in `docs/research/puzzles-and-physics.md`):
  1. **Ownership with an epoch.** Each prop's state has an owner (the
     host's game by default) and an epoch. A player's game takes a prop at
     once when its player picks it up, pulls, catches or pushes it (VR
     can't wait a round trip) and asks the host with the epoch it had; the
     host grants the first claim for that epoch, and only while nobody else
     holds it, and bumps the epoch. A loser's game drops the prop and
     follows the owner. Motion from a game that isn't the owner, or under an
     older epoch, is ignored everywhere (host and clients).
  2. **Rest is the truth.** The owner keeps a thrown prop until it settles
     (still for 0.5 s, or 5 s after it was let go), then sends where it
     rests (reliable, quantised); ownership goes back to the host, the
     epoch goes up, and every game, the owner's and the host's included,
     sets exactly that transform (angles, then origin, then motion on). A
     game whose copy then settles more than 0.1 units or 0.1 degree off puts
     it back while it sleeps (an asleep prop moved stays put). A game's own
     settle never becomes the truth unless it is the owner's. A copy that
     still won't stay (something in that game holds it off) is kept frozen
     at the rest until the host moves it or its player touches it (HM-101:
     not merely within 72 units; `a2_pistol`'s crafting-room pile was let
     go, knocked, frozen and put back every second while the players stood
     by it, and a copy put back is now let go asleep); when the
     host's own copy won't stay, where it stays becomes the new rest.
     **The first rest is the host's load-time place (HM-73).** When the
     host's game lists a map, each `prop_physics` comes with its exact
     place and angles (`WENT ... at=`), and the host's app makes that its
     rest (a state like any other, the epoch unchanged; the host's own game
     is told nothing). A client's copy is set there when its game is ready,
     and a late joiner's from the snapshot, unless it already stands there.
     Such a prop gets only its `hlamp_wown` then, not a `hlamp_wset` too,
     which would change nothing: two commands a prop overran the game's
     console as `a2_headcrabs_tunnel` (412 props) became ready.
     Before, a prop nobody moved had no rest: a client's copy that settled
     2.3 units away as `a2_pistol` loaded under `--net bad` stayed so for
     the whole map, and the digest (HM-40) never saw it, since an entity
     with no state has no entry and a look is compared only against a rest.
     The same gap left `a2_pistol`'s paper cup (`prop_physics` 392, on the
     table by the zombie that `pair --late` kills) 1.42 units apart in a
     late join under `--net bad` (HM-64: 3 failures in 3 runs before
     HM-73). Since HM-73, `pair --world --late --map a2_pistol --net bad
     --bots 2` never had the cup apart in 6 runs (props compared within 1
     unit); the one failure in those runs was a nailed board (HM-79).
  3. **Other games play it back.** A moving prop another game simulates is
     frozen and placed from that game's samples, played 100 ms behind
     (stamped with the host's clock), interpolated, carried on with the
     sent velocity for at most 200 ms, then held; small corrections blend
     in, jumps over 32 units snap. Two games never simulate one moving prop
     freely. Between beats the shown place is carried along the samples'
     own path, so beats far apart on a busy machine still land exactly on
     it (HM-99); a client's trail marks the places shown off the path
     (carried on past a late sample, or easing back after one), as the
     playback's own branch decided it. The moving-prop check
     (`props::check_shown`, HM-100) bounds every place, those off the path
     too: on the path within 0.5 units of the host's; carried on no further
     than the newest sample's speed times the carry (at most 200 ms); back
     within 0.5 units by the 7th beat of easing; no beat's jump larger than
     the host's path that beat plus half of how far off it was (a snap
     takes all of it); and at least 80% of places on the path.
     **A prop afloat (HM-76).** `a2_hideout`'s kitchen props, knocked into
     the water as the players pass, float on in the host's game, rocking
     and tumbling, and the chapter run flagged them 2 to 90 "units or
     degrees" apart. The console captures showed the client's copies frozen
     and on the host's samples throughout (`mode=host frozen=1`, places
     within 0.5 units, the client's angles exactly an earlier sample's): the
     gap was the run comparing a copy played 100 ms behind with the host's
     newest place, on a prop turning hundreds of degrees a second. Now the
     run compares such a prop with the host's place at the client's
     playback time (`hlamp-bot`'s chapter run). Two holes closed in the
     sending: a moving prop is sent at least every 0.5 s even when it rocks
     within a step of its last sample (a copy that hears nothing for 1 s
     goes back to its old rest with its own physics on), and a moving prop
     not held goes out 10 times a second as meant, not every fourth look
     (7.5 a second: three looks came a hair under 0.1 s). What is left:
     past the newest sample a copy carries its place on but keeps its last
     turn, so a prop tumbling fast shows a few degrees behind for a moment
     (positions stay within a unit).
     **A prop that falls out of the world (HM-75).** Once in six chapter
     runs, `a2_hideout`'s headcrab tease (a headcrab that runs over loose
     debris, set off as the players go down to the hideout) landed on a
     `headcrab_runner_tease_debris` piece the map lays a unit deep in the
     floor, and it dropped straight through into the void in the host's
     game, to below z -16000; the client's copy followed the host's samples
     down, so both games lost it. HLA-MP hadn't touched it (the host's log:
     never frozen, set or put back; in another run the same headcrab
     kicked it aside): the game's own physics. Now the game that simulates
     a prop puts it back at its last rest, asleep, once it is falling (100
     units a second), 64 units below that rest, and a trace straight down
     from it meets nothing at all (nothing would ever catch it; a real fall
     always has something below). It sends a last sample at the rest, so
     copies playing the fall end there, and the rest again (`WFELL` in its
     log); the host's app forgets the samples on the way down, so a late
     joiner isn't sent the last one.
  4. **Resting props stay live.** On a client, props at rest keep motion on
     (asleep) so a player can touch them. One that starts moving there by
     itself is frozen at once and waits for the host's samples (the host's
     own copy was pushed the same way, and the host sends it); none within
     1 s and it goes back to its rest. If our player caused it, its game
     claims it. **Only explicit causes count (HM-101):** a hold, pull,
     catch, hit or throw from our player's own input lately, or our
     player's own body or hands touching the prop (its box, grown by 4
     units, meets the player's hull or a box at a VR hand). Everything
     else is this game's own drift, frozen at once and set back at its
     rest on the same beat (not at the next digest): an enemy's puppet
     touching the prop (HM-62), our player just teleported by HLA-MP
     (HM-59), down, or hit by an enemy in the last 2 s (the attack, not our
     push), and anything not touching our player. Before HM-101 a prop that
     started moving within 72 units of our player was taken as its push;
     in chapter 2's `--net bad` runs zombies attacking and killing the
     client's player by `a2_pistol`'s first train cars moved the client's
     copies there (one ended 596 units away), and the desync repair put
     them back again and again. "Lately" starts only from a hold, pull,
     catch, hit or throw, never from the claim itself (HM-42: a refused
     claim on a copy that kept wobbling renewed itself, every 1.5 s, from
     2,200 units away). Each such decision is logged (`WSTIR id= by=
     did=`: by player, touch, puppet, moved, down, hurt, world or wait;
     did claim, frozen, back, swing), and the chapter run prints them
     after each step and keeps them with a step that differed in its
     results file (`client_moves`).
  5. **Held props ride the hand.** In VR, a held prop is sent once as a
     place in the holder's hand and drawn riding that player's avatar glove
     in other games, instead of a stream. Without VR (every check so far)
     there are no hands and the stream is used; riding is a gate check.
  6. **Budget.** Only props that moved are sent: held and thrown ones each
     beat (30 a second), others 10 a second, at most 32 a beat, picked by a
     priority that grows with the time since a prop was last sent and how
     far it moved. Velocity comes from the owner's own consecutive looks,
     clamped to 2,000 units a second, so a late or duplicated sample can't
     fling a prop when another game takes it over.
  7. **Breakables.** The host decides the break: a client's break or hit is
     a request; the host's game breaks its prop and every game breaks its
     copy; the pieces are each game's own and never shared.
  A player who leaves gives their props back to the host where they were
  last seen.
- **Reaching a checkpoint teleports every player to it** (the tester's
  request, 2026-12-10), as KCOM did, so nobody is left behind in an area
  the others have moved past.
- **Level changes, checkpoints and respawn (HM-34).** Measured in quiet
  games (`docs/research/chapter.md`, "Level changes, checkpoints and death
  (HM-34)"); the code is `app/src/levels.rs`, the addon's "Level changes,
  checkpoints and respawn" and `Message::LevelChange`.
  1. **The host leads level changes; clients follow with a real level
     change.** The host's app reads its game's `Transitioning -- setpos`
     and `Changelevel <map> <landmark>` lines and tells everyone at once
     (`LevelChange`, reliable, in the generation being left). A second
     after the host's game has loaded the new map (the session's `Map`), a
     client whose game is in the old map moves its player to where the
     host's stood and
     fires `ChangeLevel` on its own (disabled) trigger there, with its
     player as the activator (a disabled trigger refuses the console's
     `changelevel` but takes the input; without an activator it never
     changes level), so
     its game carries its player across the same landmark: each player
     keeps their own health, ammo and inventory, and arrives where the
     host's did. HM-46: it starts at once, unless another game on the same
     PC is changing level: a level change goes
     through files every game on a PC shares (`save/*.hl?`, whatever save
     folder is set), and changing level at the same moment, the host's
     player arrived with the client's health. So games on one PC take turns
     through a lock file next to the saves
     (`save/hlamp_levelchange.lock`, `levels::ChangeLock`), each app
     holding it from its game's level change until a second after it has
     arrived (one left by an app that died is taken over after 2 minutes);
     on other PCs the client's load overlaps the host's. And the game's own save right after
     a level change writes the new map's state there, which crashed a
     client's game changing level into that map afterwards; so clients run
     with `sv_autosave 0`, and the host turns it off while changing level
     and back on 4 s after arriving (`sv_autosave 0` also stops the map's
     `logic_autosave`s, so the host can't keep it off). The cost is the
     host's load time (about 10 s) on a client: a level change took 27 s
     for both games in the two-game check. On two PCs these files are not
     shared, but the order is kept the same. A client not in that map
     loads the new one with `addon_play`. Each game also saves in a folder
     of its own while in a session (`save_set_subdirectory hlamp_<slot>`),
     so HLA-MP's saves never replace the player's own. The host's game then loads, its addon starts again, and
     the new map generation starts as for any load (rule 3: every game
     drops the old generation's traffic). The host's world is sent to a
     client only through the session, which keeps the newest state per
     entity of the new generation while the client loads and writes it into
     its game once its list is matched (`WREADY`); HM-35 found no separate
     snapshot on "map ready" is needed (see "Joining late").
  1a. **Everyone arrives together (HM-46, the tester's request).** Once the
     host's game has loaded the new map and listed it (`WREADY`), it is
     held still until every client whose game takes part (it has said
     `Loaded` before; bots never do) has said `Loaded` for the new
     generation, which a client sends once its list is matched and the
     host's states are written. The host says who it waits for, and then
     go, with `LevelWait` (protocol 14); a client's game that lists the new
     map before the go is held the same way, so everyone is let go at
     once (within 62 ms in the two-game check under `--net bad`). A player
     who leaves while loading no longer counts; after `--hold-limit`
     (default 90 s) the others go on and the late one joins as a late
     joiner does (HM-35). The host's arrival save stays off until the go,
     so it can't crash a game still loading. The window's Game line and
     the log say who is still loading. **How a game is held:**
     `host_timescale 0` (the game takes it as 0.001: one frame about every
     11 s), chosen over the game's own pause and over stopping enemies and
     physics one by one: it stops game time for everything at once (AI,
     physics, scripts, the map's logic) with one command, the game keeps
     drawing frames and answering its console, and KCOM held its players'
     games with it in VR while waiting for players. The pause
     (`setpause`) stops time the same way, but it is the game's own pause
     (in VR it may bring up the pause menu, which can't be checked without
     a headset). Whether the view keeps following the head in VR is left
     to the gate (HM-38): if it doesn't, the hold must change. The world
     sync's own messages keep running; nothing in the world changes while
     everyone is held.
  2. **A client that reaches a level change first waits.** Its level
     change triggers are off (rule 4); its addon says so (`WAITLEVEL`) and
     its app logs that the host's player leads. Teleporting the host, or
     letting a client ask for the change, would pull the host's player away
     from what they are doing; the checkpoint after the change brings
     everyone together anyway.
  3. **The host's autosaves are the checkpoints**, all of them (the 12
     autosave entities, and arriving after each level change, which the
     host's app marks itself since that save is off): on `ExecuteSave(
     autosave )` the host's app asks its addon where its player stands
     (`hlamp_spot`) and sends that place (`Checkpoint`, per generation). Every other player's game moves its player there
     (`hlamp_tp`; in VR the play space moves by the same amount), and a
     client arriving in a map is put at the generation's checkpoint, or
     next to the host's player when there is none yet. Clients' own saves
     stay off (rule 4); the save the engine writes during a followed level
     change is that game's own and is never loaded.
  4. **Nobody dies, so nobody reloads.** A death pauses the game and loads
     its last save, which would undo that game's shared world. So every
     game runs `sv_cheats 1;buddha 1` (health stops at 1; `buddha` is a
     server cvar), the addon says `DOWN` at 1 health, and the app sends
     `hlamp_respawn`: full health at the generation's checkpoint, or next
     to another player (the host first) when there is none. The host's
     player is treated the same way, so the host's death doesn't reload
     everyone either. Cheats being on disables the game's achievements for
     that session (KCOM did the same).
  5. **The host follows its own game.** A map the host's game loads by
     itself (a level change, or a save the host loads from the menu) becomes
     the session's map: its app starts the addon again there instead of
     loading `--map` over it.
- **Joining late (HM-35).** A player who joins mid-chapter, or comes back
  after a crash (a new connection, so the same path), gets the host's world
  as a snapshot built from the one `World` (rule 8): the load-time list,
  every entity's (id, ver, whole state) for the current generation (doors,
  fired one-shot logic, solved puzzles, removed and broken entities, props'
  rests, enemies' health, what the host made), the checkpoint, and the
  newest motion of what still moves (living enemies, props in flight).
  It goes right after `Welcome` as ordinary reliable world messages and is
  taken with the same versioned apply as live ones (rule 2), so a snapshot
  crossing live changes can't go back, and a repeat does nothing. The
  motion of a removed or broken entity is forgotten when it goes, so a
  newcomer never brings it back. A second snapshot on the client's "map
  ready" is not needed: the client's session keeps the newest state per
  entity while its game loads, and its app writes all of it into the game
  once the list is matched (`WREADY`), as on any map load. The desync
  repair (HM-40) sends a partial snapshot through the same path
  (`Host::snapshot_to` with the ids). A client's leftovers (its entities the
  host's list lacks) stay logged only: a fresh late joiner had none in the
  runs, and a leftover enemy is already a sleeping, hidden copy there.
  Checked with two quiet games (`hlamp-bot pair --late --map a2_pistol`,
  also `--net bad --bots 2`): every shared entity the same in both after the
  host had fired a trigger, opened a door, solved the crank wheel, knocked a
  prop, broken a breakable, killed an enemy and made a zombie. Those runs
  found two things the snapshot doesn't cause: a client's game lost the
  clip a zombie carries when the addon replaced the zombie with its
  sleeping copy (fixed here: the copy is handed it, and a dead enemy lets
  go of it), and nailed wooden boards in `a2_pistol` fall by themselves in
  one game (HM-44). The same runs showed the host sharing debris as
  spawns: a broken board's six pieces and the dead enemies' ragdolls
  became shared entities, so a client had two sets of pieces and two
  ragdolls. Since HM-45 the host's app gives no id to a spawn that is a
  `prop_ragdoll` or whose model names a piece or gib (the words
  `unknown_goes` uses: piece, gib, chunk, shard, debris, broken;
  `digest::spawn_shared`), so it stays the host's game's own; enemies are
  always shared. `pair --late` fails if the host's world has such a spawn
  after a prop was broken and an enemy killed.
- **The chapter run (HM-36).** `hlamp-bot chapter` proves the chapter
  works together before anyone plays it in VR: two quiet games and two bots
  (four players) are driven through chapter 2 from a route file
  (`crates/bot/routes/chapter2.route`, 39 steps): players moved with
  `setpos` through the maps' own `trigger_once` and `trigger_autosave`
  volumes in the order a player meets them, doors, hacks, the wire puzzle,
  the console, the locker, the wheels and the winch panel done by console
  (some in the client's game, so they go as requests), and every level
  change out to `a2_headcrabs_tunnel`. After each step it compares the two
  games directly (map and generation, avatars, every shared entity with the
  `--late` comparison) rather than through a digest (HM-40 later added its
  repair counts and a list of what it repaired, by name, to every step). What the
  client's own game removes is listed apart and grouped by name, so a group
  like HM-44's boards is found by the run. Two things the first runs
  taught: the middle of `change_level_to_headcrabs_tunnel` is in the air,
  and a level change from there dropped both players out of the next map
  (the route now fires that trigger from its landmark), and a button's
  `count` in the host's game is only what the host's state wrote there (the
  host's state is never written back into the host's game), so the client's
  count is compared with the host's state. Four runs (three on the normal
  local transport, one with `--net bad`) all reached the end; the first
  map had no difference in any run, and what differed elsewhere became
  HM-47 (crank wheels spawned after a level change aren't shared puzzles),
  HM-48 (more shared things the client's own logic removes), HM-49 (a
  sleeping enemy copy killed by the client's world) and HM-50 (a spawned
  trigger's removal and props' rests under a bad network), with HM-44's
  boards seen again. The run is clean once those are done; the gate's own
  end-to-end run is this command.
- **Finding and repairing desyncs (HM-40).** Even with host authority,
  games drift: a message lost or late, map logic that ran in one game, a
  prop nudged by physics, a script that made or removed something (HM-44's
  boards fall by themselves in a client's game). The tester asked that
  physics objects and game state never stay out of sync, so:
  1. **The host's digest.** Every 2 s the host sends everyone (reliable, so
     after every state it covers) 32 hashes of its world for the current
     map generation, each the sum of FNV-1a hashes of (id, version, whole
     state) of the entities whose id falls in that bucket (`id % 32`). The
     state is fixed point already (rule 7), so equal worlds hash equal.
  2. **What the client's game really shows.** The client's app then asks
     its addon how every shared entity looks now, read from the game, not
     from what it was told (`hlamp_wobs`: there or gone, a door open, shut
     or on its way, a puzzle solved or powered, a wheel's turn, a button's
     presses, where a resting prop is; only changed looks are printed, all
     of them every 30 s). Each look is held against the entity's state in
     the client's copy of the host's world: where they differ (outside 3 s
     of a state written there, a door moving, a prop moving or held; a
     wheel 10 thousandths and a prop 0.5 units and 1 degree of slack, since
     a released prop settles a little) the entity adds a different hash, so
     its bucket can't match. The client answers with the buckets that
     differ and the entities its game shows otherwise; a bucket can also
     differ with no entity named, when the client's copy missed a state.
     A prop's place is compared against its rest only, so since HM-73 every
     listed `prop_physics` has one from the start (its load-time place,
     rule 2 of the physics props).
  3. **The repair.** The host sends that client every state in those
     buckets again through the snapshot path (versioned: a missed state is
     made good, nothing newer is taken back) and each named entity as a
     `Restate`, which is put back whatever the version. The client's game:
     a door opened or shut again, a prop parked frozen at the host's rest
     (a nailed board would fall again otherwise; our player coming near
     lets it go), an entity the host has gone removed, and one its game
     lost made again from what its addon knew of it at load (class, model,
     name) at the host's rest and bound to the host's id; logic or a door
     can't be made again and is logged once. Each is logged with the
     entity, the field and both values, and counted in the app's world
     stats. One entity is repaired at most 3 times a map, so a game whose
     physics won't hold something can't loop.
     **An id the client's game has nothing for (HM-82).** The addon looks
     only at ids it holds an entity for, so an id it never bound was never
     compared and never repaired: in chapter runs `a2_headcrabs_tunnel`'s
     shotgun bar (a puzzle item that jams the wheel) went from the
     client's game between its list and its ids, and stayed missing. Now a
     listed entity gone before its id came keeps the id with what the
     listing saw (class, model, name, place; `WLOST`), so every look
     reports it gone and the repair makes it again (or binds the client's
     own copy of it nearby, as `WBOUND` does). The client's app also takes
     the host's matching leftovers that can be made again (props, items,
     enemies) as ids its game lacks, and counts any such id no look
     reports as gone; the repair then sends what the host's world knows of
     it (class, name, and a spawn's model) so the addon can bind or make
     it.
     **Why the bar went (HM-82).** Rule 4 disables a client's triggers at
     its list, and disabling a trigger ends its touches at once: its
     `OnEndTouch` runs the map's logic in that game alone. The wheel's
     trigger, disabled with the bar resting in it, unlocked the wheel and
     enabled the trigger that removes the bar. A client now leaves enabled
     a trigger that a listed physics object or item is touching
     (`IsTouching`; `WSTRIP kept=`): one in `a2_headcrabs_tunnel`, none in
     `a2_hideout`.
  4. **What the host doesn't know.** Entities of a shared class a client's
     game made by itself (no id) are reported once each; enemies and
     physics objects are removed there (only the host's game runs AI and
     makes shared things), except break pieces and gibs (by model);
     ragdolls, items, the player's own things and other classes (a hacking
     puzzle's own entities) stay, logged.
  Checked with `hlamp-bot pair --world --desync` on
  `a2_quarantine_entrance` (a door opened, a prop moved, one removed and a
  headcrab made in the client's game behind the sync's back, all put back
  in 3.1 to 3.7 s; also with `--net bad --bots 2`). Since HM-71 the check
  gives the door it opens 2.5 s to start, and passes over a shut door that
  doesn't open for the next one: `a2_pistol`'s physics doors
  (`prop_door_rotating_physics`) start over a second after `Open`, so 0.3 s
  saw them still shut, and the check failed there on every run. A door still swinging
  at the first look is looked at again 0.8 s later, not at the next digest.
  In `pair --late --map a2_pistol` the boards the client's game loses by
  itself (HM-44) are made again and parked where the host's are; the
  `logic_relay`s and the `npc_bullseye` that go with them can't be.
- **Props held by a constraint are left to each game's physics (HM-44).**
  The nailed boards by the train in `a2_pistol` fell in the client's game
  by themselves, 0.3 s after the host's states were written. That was the
  addon itself: each board hangs on `phys_genericconstraint`s (board to
  wall, nail to board), and freezing a nail for a few seconds and letting
  it go broke two of eight board groups in a plain game, with no addon
  running. That is what the addon did to a prop that moved by itself, or
  was put back at a rest. The `OnBreak` outputs then fire `relay_removed_board`, which drops the board
  in that game only. So a prop with a constraint in or next to its box is
  tied: while the constraint is there, no game freezes it or parks it
  frozen, and a client doesn't claim it for moving near its player. Its
  motion and rest are still the host's: where it settles since HM-74, and
  its motion while it moves since HM-107 (both below). When the host's board really falls
  (its constraints gone), its motion and rest reach the clients as for any
  prop, and setting the copy there breaks the copy's constraints too. A
  board damaged in one game only (a puppet's shove, a shot) ran that game's
  random `logic_case` (break or fall) by itself until HM-63, below. Where
  a tied prop swings to (a lid opened) is the host's since HM-74, below.
- **Only the host's game picks at random (HM-63).** Map logic that picks at
  random (a `logic_case` sent `PickRandom` or `PickRandomShuffle`, a
  `logic_timer` with a random interval, a `logic_random_outputs`) gives a
  different answer in each game, which the desync repair could only paper
  over. A client's game removes these pickers at map load (rule 4), from a
  table `tools/randomlogic.py` makes from the maps' entity lumps for the
  whole campaign. What the host's pick changes in shared entities arrives
  as state; a client's tied copy whose host's prop came loose has its
  constraints broken before it is set (since HM-79 only on the host's
  `LOOSE`, below); and a client's player's hit on a
  prop that makes one pick (the nailed boards' `OnTakeDamage`) is a request
  the host's game fires itself. A line a random case starts (the
  vortigaunt's nags) plays only in the host's game. The list for chapter 2
  is in `docs/research/chapter.md`, "Random map logic".
- **Looks are the host's; a client's crates and cages break only by its
  player or the host (HM-48).** The chapter run's last three things a
  client's game lost by itself: a `trigger_look` the client's player looked
  into (their outputs start relays, scenes and templates across the
  campaign, so a client now disables them and asks the host's game to fire
  one when its own player looks, tested from a `MAP_KEYS.looks` table that
  `tools/mapkeys.py` makes); a template's ammo crate the client made with no
  contents, which the game deletes (it now gets them from
  `MAP_KEYS.crates`); and a cardboard cage a shove broke in the client's
  game only. Whole, the crate was then knocked apart by an enemy's puppet
  beside it, so a client's crates and `func_physbox`es take damage only
  from its own player (its player's break is still sent to the host).
  Details in `docs/research/chapter.md`, "Looks, crates and the cardboard
  cage".
- **Damage and constraint breaks are the host's (HM-72).** The rebar on
  `a2_pistol`'s train door was the fourth case of one pattern (after the
  nailed boards, the crates and the cardboard cage): something other than a
  client's player hurt or shoved it there, and its wiring broke a
  constraint, removed a trigger and unlocked two doors in that game only.
  So the pattern is fixed as a rule: `tools/mapkeys.py --damage` lists
  every entity in the campaign whose damage or break outputs drive map
  logic (962 props and breakables, 588 constraints), and a client gives
  all of them HM-48's treatment at load: hurt only by its own player,
  that player's hit sent to the host, everything else arriving as the
  host's state. Listed constraints are held by unbreakable stand-ins and
  break only when the map's own wiring or the host's prop coming loose
  says so; a client's player holding the prop can still pull it loose.
  Details in `docs/research/chapter.md`, "Damage and constraint breaks".
- **A client's enemy copies are hurt only by its player (HM-49).** The
  chapter run lost a client's copy of `a2_pistol`'s fence zombie (and the
  clip it carries) to something in the client's own game. A big enough
  blow there killed a copy through its padded health, so a client's copy
  now takes damage only from its own player (HM-48's filter; that hit is
  still a request to the host), and the client's barnacles are told to
  ignore the enemy classes it has copies of (the map feeds that zombie to a
  barnacle, and barnacles keep their own AI in each game). Details in
  `docs/research/enemies.md`, "Nothing in a client's world hurts a copy".
- **A tied prop's swing is the host's (HM-74).** HM-44 left props held by
  a constraint to each game's physics, so anything that swings on one (a
  hinged lid, a hanging sign) could end up different in each game: in a
  chapter run (`--net bad`, seed 520135) `a2_pistol`'s hazmat crate lid
  swung open about 76 degrees in the client's game only, shoved by the
  crafting-room zombie's puppet walking up to the client's player, and
  nothing reported it. Now a tied prop's pose is the host's state like any
  prop's, and only freezing it stays left out:
  1. **The host's swing is a rest.** When the host's tied prop settles
     anywhere but its last rest (HM-104: exactly, after quantising; it was
     4 units or 10 degrees, and `a2_pistol`'s locker doors rested up to 11
     degrees apart in the two games), that is its new rest, marked
     `TIED` in its state (a new flag, so the digest covers it). A client
     sets its tied copy there with motion on (along the constraint, so it
     holds), instead of breaking it loose as for a prop that came loose
     (HM-63).
  2. **A client's player's swing is a request.** A client's tied copy that
     its own player swung (held, hit or thrown lately, or the player's body
     within reach and no enemy's puppet touching it) sends a `Swing`
     request once it settles, checked by reach like a claim; the host's
     game sets its own there and that is the rest everyone gets. Tied props
     are still never claimed.
  3. **Any other swing goes back.** A client's tied copy swung by anything
     else is set back at the host's rest once it settles (at most 3 times a
     rest), and past that the desync repair parks it there with motion on
     (`hlamp_wpark ... tied`), never frozen or broken loose.
  Protocol 15 (the `Swing` request, the `TIED` flag). Checked with
  `hlamp-bot pair --world --map a2_pistol --tied` (the lid opened in the
  host's game, knocked in the client's, swung by the client's player),
  plain and with `--net bad --bots 2`, and the chapter run with seed
  520135 and a new seed.
- **Only the host's word unties a copy (HM-79).** A late join under `--net
  bad` once ended with `a2_pistol`'s nailed board `5823` fallen in the
  client's game only. Its nails had been flung far off there, the desync
  repair sent the host's rest for them (the host's never swung, so it
  wasn't marked `TIED`), and the client took "a tied copy far from the
  host's rest" to mean "the host's came loose" and broke them loose, and
  with them the board's own constraints next to the nails. Coming loose
  is now explicit host state, never guessed from distance:
  1. **Every rest of a tied prop is marked `TIED`**, the first one at load
     (HM-73's) included: the host's list says which props hang
     (`WENT ... tied=1`).
  2. **`LOOSE` is a flag of its own.** The host's game reports a prop whose
     constraints all broke (`WLOOSE`); so does a client's for a prop it
     simulates (its player pulled it off; the `Loose` request, under the
     prop's epoch). The prop is `LOOSE` from then on. A client breaks its
     copy loose on that alone (`hlamp_wloose`, once, before the copy is set
     anywhere, and before a repair parks it); any rest further off, with
     `TIED` or without, puts a tied copy back there on its constraints.
  3. **A tied copy plays no samples.** The flinging was a client's tied
     nail played back along the host's samples (the host's nail came loose
     and fell) while still locked to its hanging board: frozen and dragged,
     it fought the board's unbreakable stand-ins and threw it and the nails
     around it hundreds of units. A client's tied copy was made to ignore
     samples; once the host's `LOOSE` unties it, it follows them as any
     prop. (Since HM-107 a tied copy plays the host's samples of a prop
     that still hangs, with motion on and never frozen, and only within
     its own size of its rest, below.)
  Protocol 17 (the `Loose` request, the `LOOSE` flag). Checked with
  `hlamp-bot pair --world --late --map a2_pistol`, which also repairs a
  tied nail to a place 40 units off without `LOOSE` and needs its board
  still hanging, plain and with `--net bad --bots 2`.
  The same flinging explains an earlier plain `pair --late --map a2_pistol`
  failure (HM-67): board `5825`, shot by the client's player, fell in both
  games but rested 18.7 units apart, after its nails had been thrown about
  290 units in the client's game and repaired. With HM-73 (the paper cup,
  the run's other failure) and HM-79 in, plain `pair --late --map
  a2_pistol` passed 5 runs in a row, with no desync of any board or nail
  and `5825` fallen or gone the same in both games; the 16-unit allowance
  for a fallen board stays.
- **A tied prop's motion is the host's too (HM-107).** P-2's chapter 1 runs
  found `a1_intro_world_2`'s playground carousel (a `prop_physics` on a
  `phys_hinge_local`, turned by a `phys_thruster` that starts on) turning
  in both games for minutes, 20 to 130 degrees apart at every look: HM-74
  shared only where a tied prop settles, and this one never settled. The
  same holds for anything that keeps moving on its constraints (a swinging
  sign, a hanging lamp, a lid mid-swing), so it is fixed for every tied
  prop, not by name:
  1. **The host sends its motion.** While the host's tied prop moves it is
     sent like any moving prop (10 a second once it is a step, 0.5 units
     or 1 degree, from the last pose sent or its rest; every 0.5 s while it
     keeps moving), under the same budget. A sway within a step of its
     rest sends nothing.
  2. **A client's copy plays it.** Each sample, at the client's playback
     time, sets the tied copy there with motion on and puts it to sleep, so
     its own speed doesn't carry it on; it is never frozen (HM-79). A
     sample further from the copy's rest than the prop's own size (its
     box's diagonal plus 2 units each way) is of a prop that came loose
     before its `LOOSE` arrived, and is left until `LOOSE` unties the copy.
     A copy moved by samples isn't taken for a swing of its own (HM-74's
     requests and set-backs wait until a second after the last sample).
  3. **Where it settles is the rest, exactly.** When the host's prop
     settles after its motion went out (a swing settling, or no step for
     a second, which also catches a slow creep), that pose is the new rest
     whenever it isn't exactly the last one, and a client sets its copy at
     that rest exactly, with no 10-degree slack. HM-104 takes the same
     rule everywhere: a swing that never went out as samples, a creep under
     a step that is still for a second (more than 0.1 units or degrees off
     its rest), a client's copy found off the host's rest (by more than 0.1
     units or degrees: set back and put to sleep there, as a sample is),
     and `hlamp_wobs`, which leaves a tied copy's place out only
     while it swings or plays samples, so the repair sees a settled copy
     that is off.
  4. **A client's copy at rest isn't simulated (HM-131).** Asleep, a copy
     still sagged a little on the client's own constraint (0.1 to 0.7
     units or degrees, and the 3 set-backs a rest ran out). So a client's
     copy of a host-owned tied prop, once still, is held at the host's rest
     with its motion off, set there once for each new rest, and its motion
     comes back only for the host's samples, our player taking it or
     reaching for it (hands within 72 units), the host's `LOOSE`, or its
     constraints going. The set-backs have no cap any more.
  The chapter run compares a tied prop at the client's playback time like
  any other moving prop (HM-109: within 1 unit or degree, and 0.1 at the
  host's rest; it allowed 8 until then). Checked with
  `intro-load.route` and `pistol-zombies.route`, each plain and with
  `--net bad` under both of its seeds.
- **A prop the host's game makes riding something is the host's too
  (HM-108).** P-2's chapter 1 runs found `a1_intro_world_2`'s two van
  grenade handles 60 to 127 units apart: the van's template
  (`van_grenade_template`) makes an `item_hlvr_grenade_frag` with a
  `prop_physics` `grenade_handle` on it, riding the scanner's animation
  (`scanner_grenade`, a `generic_actor`). A prop with a move parent was
  never a shared prop (HM-33: it moves with its parent), but a client makes
  its copy of a host spawn standing alone, so the copy stayed where it was
  made while the host's moved with the animation, and once let go fell on
  the van's floor or out of the world. So, for every moving prop
  (`prop_physics`, `func_physbox`, `item_*`) the host's game makes after the
  map loaded riding something that is neither an enemy (HM-77/HM-105) nor
  its player's (hands, weapons):
  1. **The host sends its motion** as HM-105 does for an enemy's held prop
     (every 0.1 s once it is 0.25 units or degrees from the last pose sent),
     and once it has gone 0.5 s without one, that pose is its rest
     (`WREST`) whenever it is off the last rest sent by more than 0.1. No
     keep-alive sample while still: a client's copy, a host prop like any
     other, plays the samples back and then goes back to that rest.
  2. **Let go, it is a shared prop** (HM-77's `S.carriedTick`): moving, so
     its fall goes out, it settles to a rest, and one that falls out of the
     world is put back (HM-75).
  Map props with a move parent are unchanged: each game has the parent and
  moves them the same way. Checked with `intro-load.route` plain and with
  `--net bad` under seeds 901 and 902.
- **Story cues play from the host's game (HM-51).** The tester found that
  a map's opening scene wasn't the same in every game, and asked that
  audio be in sync. A client's game doesn't run the story (rule 4), so a
  scene, sound, music cue, radio line or fade that only a trigger or the
  host's logic starts played only in the host's game, and one the client's
  own logic started (its arrival trigger fired at load, before rule 4 turned
  it off) played there by itself, at its own moment.
  1. **What a story cue is.** An input to a choreographed scene
     (`logic_choreographed_scene`), a sound or music entity
     (`point_soundevent`, `snd_event_point`, `ambient_generic`), a radio or
     speech line (`point_player_speak`), a screen fade (`env_fade`), a
     scene's moving part (`func_movelinear`: the train) or a teleport a scene
     turns on (`trigger_teleport`: the elevator). `tools/storycues.py` reads
     every map's wiring to them (3,511 wirings in the campaign) into
     `hlamp_storycues.lua`, which the addon loads; every cue target is a
     shared entity, whatever its class.
  2. **The host's game reports each one.** Its addon hooks every output
     wired to a cue and, when it fires, reports the cue (`WCUE`: entity,
     input, parameter, the wiring's delay); a scene is reported from its
     own `OnStart` and `OnCanceled`, whatever started it.
  3. **STATE, counted.** The host's app puts the cue in the entity's state
     (`cue`: how many the host started, the last one's input and
     parameter, when it was reported and its delay; protocol 16), so a lost
     or doubled message can't play a line twice or skip it: a game plays a
     cue only when the count is newer than the last it played.
  4. **A client's own copy can't start by itself.** When a client lists the
     map, its addon renames every cue target, so its own logic (even an
     input already queued, such as the arrival trigger's scene start 5.5 s
     after load) misses it; it plays the host's cues on them by handle
     (`hlamp_wcue`), after the wiring's delay, as they come. A scene the
     client's game plays runs its own outputs there (the train's door, the
     smoke, the skybox), whose cues go nowhere: the host's arrive instead.
  5. **A late joiner doesn't replay old cues.** What a joining game catches
     up on is aged by the host's clock: a line, sound or scene already over
     is skipped (more than 2 s old, past its delay), music younger than
     3 minutes plays from its start (a sound can't be sought), and what
     leaves something set (a moving part's last input, a teleport on or off,
     a sound stopped) is always applied, so the train and the players end
     where the host's did. A scene the joiner missed isn't played part way.
  6. **What stays per player:** hints (`point_instructor_event`,
     `env_instructor_hint`), the player's own sounds, soundscapes and
     anything a game starts at its own map load (a `logic_auto`'s cue fires
     in each game before the addon starts; one still to come when the host
     lists the map is reported then).
  Checked with the chapter run's new routes (`crates/bot/routes/`):
  `arrival.route` (chapter 1's level change into chapter 2's train),
  `arrival-direct.route` (the map loaded directly) and `elevator.route`
  (`a1_intro_world`'s elevator), plain and with `--net bad --bots 2`. The
  chapter run now lists every cue the host started that the client's game
  didn't play, or played more than 200 ms plus the network's delay late,
  and every scene a client's game started by itself; `near` and `same`
  route lines check where a scene leaves the players and its moving parts.
  Measured (2026-12-11, quiet games, real time): by the level change, the
  scene started in both games within 16 ms (plain) and 137 ms (`--net bad
  --bots 2`) of each other, every one of the host's 12 and 13 cues played
  in the client's game, the train stopped at the same place (0.0 units
  apart) and both players stood 7 units from the platform point; loaded
  directly, the client's game, ready after the scene began, played only
  what stays set and both players still ended on the platform (38 units,
  moved by the checkpoint); the elevator's 38 and 34 cues played within
  62 and 153 ms and both players came out at the street (6 units).
  The whole chapter's route (`chapter2.route`, plain): 524 of the host's 524
  cues played in the client's game, one radio line 252 ms late (a hitch of
  the client's game: the others were within about 20 ms), and no scene
  started by itself.
- **Citizens are the host's, drawn by puppets (HM-97).** Chapter 1 has 34
  citizens (`npc_vr_citizen_male`, `_female`) in 26 scripted sequences
  and many scenes. Measured first (P-2's `citizens.route`, quiet, plain,
  before the change): where both games had a citizen they stood 0.0 to
  0.4 units apart, and the run's comparison (which compared only whether
  each was there) flagged nothing about their places, but a client's own
  citizens ran their own scripted sequences: `citizen_cautious` was
  removed in the client's game by its sequence's end (`OnEndSequence` ->
  `Kill`) while the host's still stood, and the desync repair can't make a
  citizen again. So, by rule 4 (a client's own map logic is off) and
  HM-51 (scenes are the host's): citizens are an enemy class
  (`hlamp_net::enemies`) with a passive puppet kind. The host's AI and
  scripted sequences alone move them; a client's copy sleeps under a
  `prop_dynamic` puppet that follows the host's place, idles, walks or
  runs by the host's speed, and plays the host's scripted sequences by
  name (HM-55's sharing, which also removes a client's own copies of those
  sequences); the host never sends one after a player; one the map removes
  while alive goes without a ragdoll; the puppet wears the host's
  citizen's clothing (its look, which now fits four tinted models), and the
  clothing a template's citizen wears is no longer a shared spawn (each
  client made it standing alone where the citizen was made). They stay in
  the comparison, now as puppets where the host's stand. What a puppet can't show is a
  choreographed scene's own gestures and face (the graph's sequence reads
  `idle_subtle` throughout, probe s75): the client's game still starts the
  host's scene cues on its sleeping copies (the runs count them), and the
  puppet stands or walks where the host's citizen is; whether the lines
  are heard from it is for a headset (quiet games have no sound). `docs/research/enemies.md`, "Citizens
  (HM-97)", has the numbers; `npc_furniture` and `generic_actor`, sequence
  driven too, are HM-120.
- **The host picks where to start; the guide says how to play (HM-37).**
  The launcher window has a **Start at** list under Host a game
  (`launcher::START_MAPS`): chapter 1's start (still the default, as for
  `--map`), then chapter 2's three maps, so a group can pick up at the map
  it reached (that map starts fresh). A host's status log starts with
  `host: starting at <map>`. `docs/guide.md` gained "Play a chapter": how
  to start, what is shared, what stays each player's own, falling behind
  (checkpoints, the host leading level changes), dying (nobody dies:
  buddha, back at the checkpoint; achievements off) and known limits.
  Checked from a fresh clone: `tools/make_bundle.py` built a clean zip,
  and the bundled `hlamp.exe`, run from an empty folder, hosted a quiet
  `--novr` game on `a2_quarantine_entrance` (`--map`, local transport):
  `game: playing a2_quarantine_entrance` 22 s in, a bot joined and was
  listed with its ping, the first checkpoint went out, and the addon was
  taken out again at the end.
- **Every player gets all the resin found (HM-43).** The tester asked that
  players never race for resin: each spends it on their own upgrades, so
  each has their own pool, and every piece anyone finds goes to everyone.
  A resin item is still shared like any item (whoever stores it removes it
  for everyone); what it was worth is counted by the host
  (`hlamp_net::resin`, `Message::Resin`, protocol 13):
  1. **A find is a request, counted once per item.** The game whose player
     stored the item says so (`WRESIN`: the item, gone while the player held
     it, and the rise in the player's count, read from the response
     criterion `current_crafting_currency`, the only way a script reads it);
     a client asks the host (`Action::Resin`, checked like any request:
     resin, an amount one item can be worth, within reach). The host counts
     each item once, keyed by map, class and load-time place (a reload
     can't count it again), and sends everyone the campaign's total, a
     versioned state kept across level changes and sent to a late joiner.
  2. **Each game gives its player the difference.** Each app keeps a ledger
     of how much of the total its player has been given (its own finds
     count as given), saved in that game's own save folder
     (`save/hlamp_<slot>/hlamp_resin.txt`, with the host's random campaign
     id), and gives what is missing with `hlvr_addresources` (cheats are on,
     HM-34) through the addon, which confirms it; only a confirmed give is
     written down, and a give never confirmed is given again. So a level
     change, crash or restart never gives the same resin twice, and a
     player who joins mid-campaign gets everything found so far.
  3. **Spending stays each player's own**: the ledger counts what was
     given, not what the player has. Resin a player takes back out of the
     backpack is theirs: the host's game doesn't share it as a new item.
  4. **A setting.** The host's window has **Everyone gets all resin found**
     (on by default; `--resin everyone|first`); off, whoever stores an item
     keeps it, as before.
  Without VR nobody can store anything (the item's `LateInsertIntoBackpack`
  input crashed a `-novr` game), so `hlamp_wresin` stands in: the player's
  count goes up by what the item is worth (1 for a small one, 5 for a large
  one, a guess used only by the stand-in) and the item is gone. Whether a
  real store in VR is seen the same way is a gate check. Known limits: two
  players storing the same item at the same moment each keep it, and it
  counts once for everyone else; a client that rejoins under another slot
  reads another ledger.
- **Research before each hard part of m3** (enemies, puzzles, physics), as
  m3's first tickets, so the build tickets follow evidence from real runs.
- **The VR path of the addon is first seen at the gate.** Head and hand
  reading in VR can't be run without a headset; it is kept small, falls back
  cleanly without VR, and the gate's first check covers it.
