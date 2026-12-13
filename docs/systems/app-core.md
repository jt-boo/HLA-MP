# App core

covers: crates/app/src/lib.rs, crates/app/src/app.rs, crates/app/tests/players.rs, crates/app/tests/two_apps.rs

> This page starts from the sections that were moved here from
> [Workspace and building](../../crates/README.md); it doesn't cover the whole
> part yet.

## Running the app (`hlamp`)

`hlamp` bridges the local game and a session. One player hosts, the others
join; each runs their own copy next to their own game (started with
`-vconsole`, so the console link is open). For now players connect over the
local transport (loopback sockets, for testing on one PC); over Steam,
players use the [launcher](launcher.md).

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
