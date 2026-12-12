# hlamp-net: the session protocol

The players' session: who is in the game, in which slot, where their head and
hands are, which map the host is on, and (protocol 3) the shared world. It has no Steam code: the session
talks to a `Transport` trait, so the same code runs over Steam for real play
and over plain loopback sockets for tests on one PC (see
`docs/projects/P-1.md`, "Networking sits behind a transport layer").

| Module | What it is |
| --- | --- |
| `msg` | The messages below and their binary form. |
| `transport` | The `Transport` trait: send a packet to a peer (reliable or unreliable), poll for events (connected, packet, disconnected), disconnect a peer. |
| `local` | `LocalHost` and `LocalClient`: a `Transport` over loopback TCP, for any number of players on one PC. |
| `conditions` | `Conditions` and the `Shaper`: optional latency, jitter, loss, reordering and duplication for the local transport, seeded. |
| `host` | `Host`: accepts players, hands out slots, keeps everyone's latest pose and relays it to everyone else. |
| `client` | `Client`: says hello, then keeps the player list and each player's latest pose, and a copy of the host's world. |
| `world` | The shared world (HM-29): `World` (map generation, load-time list, every entity's version and state), `EntState`, fixed-point `QTransform`, `Action` (a client's request), `MatchReport`. |
| `matching` | Matching a game's own entities to the host's load-time list (HM-26's scheme). |

`cargo test -p hlamp-net` runs, among others, a host and 10 clients in one
process that exchange poses, leave (on purpose and by dropping the
connection), rejoin and churn, checking that every player agrees who is in
which slot and no two share one; a full session (16) refusing the next
player; refusals of a different addon version and a different protocol; and
(`tests/world.rs`) a host changing hundreds of entity states, sending motion
and moving to a new map while clients join, over a bad network, with every
client ending on exactly the host's world.

## Players and slots

- Up to 16 players (`MAX_PLAYERS`), slots 0-15. **Slot 0 is the host's own
  player.**
- A client that is accepted gets the **lowest free slot**.
- **A slot is free only after its `Left` has been sent** to every remaining
  player. Reliable packets to one peer arrive in order, so everyone sees the
  `Left` before any `Joined` that reuses the slot, and no two players are ever
  shown in one slot. (KCOM could give two players one body.)
- A player leaves by sending `Bye`, or by the connection dropping; both are
  handled the same way.

## Joining

1. The client's transport connects; the client sends `Hello` with
   `PROTOCOL`, its addon version and the player's name.
2. The host refuses, with `Refused` and a reason a person can read, then
   closes the connection, when:
   - the protocol differs ("HLA-MP version mismatch: you have session
     protocol N, the host has M ..."). The protocol number is the first field
     of `Hello` in every version, so a host can always read it, even when the
     rest of a newer hello is unreadable to it;
   - the addon version differs ("addon version mismatch: you have X, the
     host has Y ...");
   - the session is full;
   - the first message is not a readable `Hello`.
3. Otherwise the host sends `Joined` to everyone already there, then
   `Welcome` (the new slot, the map, everyone already in) to the newcomer,
   then the latest pose of each player who has one, so the newcomer sees
   everyone at once even if no one is moving.

Names are cut to 32 bytes; an empty name becomes "Player N".

## Poses

A client sends its own pose (`Pose`, unreliable) as often as the app likes.
The host ignores the slot field in it (it uses the sender's own slot), drops
a pose older than the last one it took from that player, keeps it as that
slot's latest and relays it to everyone else, unreliable.

The host renumbers relayed poses per slot with a counter that is never reset,
even when the slot changes hands. Clients drop a pose that is not newer than
the one they have, so a late pose from a slot's previous player can't hide
the new player's poses. A pose for a slot the client doesn't know (a late
one from a player who left) is ignored.

## Messages

One message per transport packet: a tag byte, then the fields.
Numbers are little-endian. A string is a length byte and that many bytes of
UTF-8 (at most 255).

| Tag | Message | Direction | Fields |
| --- | --- | --- | --- |
| 1 | `Hello` | client to host | protocol u16, addon string, name string |
| 2 | `Welcome` | host to the newcomer | slot u8, map string, gen u32, count u8, then count x (slot u8, name string) |
| 3 | `Refused` | host to a client it won't take | reason string |
| 4 | `Joined` | host to everyone else | slot u8, name string |
| 5 | `Left` | host to everyone else | slot u8 |
| 6 | `Pose` | client to host, host to everyone else | slot u8, seq u32, hands u8 (bit 0 left, bit 1 right), head, then left and right if present |
| 7 | `Map` | host to everyone | gen u32, map string |
| 8 | `Bye` | client to host | none |
| 9 | `Ping` | host to each client, once a second | id u32 |
| 10 | `Pong` | client to host, answering `Ping` | id u32 |
| 11 | `Pings` | host to everyone, once a second | count u8, then count x (slot u8, round trip ms u16) |
| 12 | `WorldList` | host to everyone | gen u32, part u16, parts u16, count u16, then count x (id u32, class string, name string, pos 3 x i32) |
| 13 | `WorldState` | host to everyone | gen u32, id u32, ver u32, state |
| 14 | `Motion` | host to everyone | gen u32, tick u32 (the host's clock, ms), count u8, then count x moving |
| 15 | `Request` | client to host | gen u32, id u32, ver u32, action u8 (0 remove, 1 event + output string, 2 damage + i32, 3 claim + epoch u16, 4 rest + epoch u16 + qtransform, 5 hold + epoch u16 + u8 (0 let go, 1 held: hand u8, qtransform), 8 resin + u16 (HM-43), 9 swing + qtransform: a prop still held by its constraints swung there by the player (HM-74)) |
| 16 | `Match` | client to host | gen u32, matched, client leftovers, host leftovers, ties (u32 each), count u8, then count x sample string |
| 17 | `Checkpoint` | host to everyone | gen u32, ver u32, name string, qtransform |
| 18 | `Restate` | host to one client | gen u32, id u32, ver u32, state (as `WorldState`): the host refused that client's request (HM-41) |
| 19 | `OwnerMotion` | client to host | gen u32, seq u32, count u8, then count x moving: the props the client's game simulates (HM-31) |
| 20 | `Hurt` | host to one client | gen u32, id u32, amount i32: the host's enemy hit that client's player (HM-32) |
| 21 | `LevelChange` | host to everyone | gen u32 (the map being left), map string, landmark string, qtransform (where the host's player stood): the host's game began a level change; clients follow it at once (HM-34) |
| 22 | `Digest` | host to everyone | gen u32, count u8, then count x u64: the digest of the host's world, one hash per bucket (HM-40) |
| 23 | `DigestReply` | client to host | gen u32, count u8, then count x bucket u8, then count u16 and count x id u32 (at most 200): the buckets where the client's digest differs, and the entities its game shows otherwise (HM-40) |
| 24 | `Resin` | host to everyone | campaign u64, ver u32, total u32: the resin every player has found this campaign (HM-43); not tied to a map generation |
| 25 | `Loaded` | client to host | gen u32: the client's game has this map generation loaded, its list matched and the host's states written (HM-46) |
| 26 | `LevelWait` | host to everyone | gen u32, count u8, then count x slot u8: after a level change the host's game is held until these players have loaded; none: everyone goes (HM-46). Not dropped for another generation |

All are reliable except `Pose` (reliable only for the poses sent with a
`Welcome`), `Ping`, `Pong`, `Pings`, `Motion` (reliable only for the
motion sent with a `Welcome`) and `OwnerMotion`.

**Pings** (protocol 2, HM-19): about once a second the host sends every
client a `Ping`, times the matching `Pong` (an older unanswered ping no longer
counts), and sends everyone the round trips measured so far (the host itself
as 0). `Host::pings()` and `Client::pings()` give them by slot, for the
launcher's player list.

A head or hand is 18 bytes: position as three f32 (game units), then pitch,
yaw and roll as three u16 (degrees times 65536/360; read back in
(-180, 180], about 0.0055 degrees a step). A pose with both hands is 61
bytes; head only (no VR) is 25.

`PROTOCOL` is 17 (2 added the pings; 3 the world messages and `gen` in
`Welcome` and `Map`; 4 `Restate`; 5 `ver` in `Request` and `count` in an
entity state; 6 physics props: `epoch` and `hold` in a state, the epoch and
velocity in `Motion`, `OwnerMotion`, and the claim, rest and hold requests;
7 enemies: an animation code in each moving entry, and `Hurt`; 8 puzzles:
the `Progress` request, a wheel or handle turned to so many thousandths;
9 level changes: `LevelChange`; 10 the desync digest: `Digest` and
`DigestReply`; 11 the `Shot` request and an enemy's `look` in a state; 12 an
enemy's scripted animation, `script`, in a state, HM-55; 13 resin: `Resin`
and the `Resin` request, HM-43; 14 `Loaded` and `LevelWait`, HM-46; 15 the `Swing` request and the
`TIED` flag in a prop's state, HM-74; 16 a second byte of what an
entity's state carries, and a story `cue` in it, HM-51: see "Story cues";
17 the `Loose` request and the `LOOSE` flag, HM-79).
Change it whenever any message's encoding changes.

## The world (protocol 3, HM-29)

The rules behind it are in `docs/projects/P-1.md`, "Replication rules".

- **One structure.** The host's `World` holds the map generation (`gen`),
  the load-time list of shared entities and every entity's version and
  state; a client's `Client::world()` is its copy of the host's. The routing
  reads it, and so do the snapshot (HM-35) and the desync digest (HM-40).
- **Map generations.** `Host::new_map` (every map load, level change or
  reload) bumps `gen`, empties the world and sends `Map`; `Host::set_list`
  sends the host game's list in parts of 200 (`WorldList`). Every world
  message carries `gen`; a client drops anything from another one, and the
  host drops requests for another one (`Host::stale_requests`).
- **STATE, reliable.** `Host::set_state(id, state)` bumps the entity's `ver`
  only when the state differs, and sends the whole state once
  (`WorldState`). A client takes it only when `ver` is newer than its own,
  so duplicates, late copies and repeats change nothing; each new one comes
  out once as `ClientEvent::State`. `Host::spawn` gives an entity the host's
  game made later the next id (after the list's) and sends its state with
  how to make it (`Spawn`: class, name, model, place, template). Checkpoints
  are versioned the same way (`Checkpoint`).
- **MOTION, unreliable.** `Host::send_motion` stamps a batch with the host's
  clock (milliseconds since it started, always going up) and sends it in
  messages of at most 32 entities (one packet under Steam's 1,200-byte
  limit). A client takes a sample only when its tick is newer than the last
  one it took for that entity, and only under the ownership epoch the
  entity's state has (HM-31).
- **Physics props (HM-31).** `props` holds the rules (`docs/projects/P-1.md`,
  "Physics props"): `props::claim`, `rest`, `hold`, `host_rest` and
  `orphaned` give a prop's new state or why not; `takes_motion` says whose
  samples count; `Budget` picks which samples to send each beat;
  `Clock` and `Playback` play other games' samples back 100 ms behind.
  A client sends the props its game owns with `Client::send_owner_motion`;
  the host keeps a sample only from the prop's owner under its current
  epoch (`Host::stale_motion` counts the rest), passes it to everyone else
  as `Motion` and gives it to its app as `HostEvent::OwnerMotion`.
- **Requests.** A client never changes the world itself:
  `Client::request(id, Action)` asks the host (`HostEvent::Request`); the
  host's app checks it and applies it to the host's game, and the result
  comes back to everyone as a state. A client's app asks only for what its
  own player did (HM-41; see `app/src/world.rs`). A request carries the
  `ver` of the host's state the client had for the entity when its player
  acted (HM-30), so the host can tell a press or a door push made against
  a state it has since changed: two players pressing the same button at
  once is one press.
- **Refused requests (HM-41).** When the host's app refuses a request
  (unknown entity, wrong class, already in that state, player out of
  reach), `Host::restate(slot, id)` sends that client alone the entity's
  state again (`Restate`). The client takes it like a state when it is
  newer, and either way reports `ClientEvent::Restate` with its newest
  state, so its app puts the entity back even when nothing is newer.
- **Fixed point.** `QTransform`: positions in 1/32 units (i32), angles in
  hundredths of a degree (i16, in (-180, 180]). The host stores its state
  quantised, so every game ends on the same numbers.
- **A newcomer** gets, right after `Welcome`, the host's snapshot
  (HM-35): `World::snapshot` read from the same `World` the routing uses,
  sent as ordinary world messages (`host::snapshot_messages`): the list,
  every state (doors, fired one-shot logic, solved puzzles, removed and
  broken entities, props' rests, enemies' health, what the host made), the
  checkpoint and the newest motion (moving props, living enemies), all
  reliable and in that order. The client takes them with the same
  versioned apply as live messages (`World::apply_snapshot` does the same
  in one call), so a snapshot that crosses live changes can't take
  anything back, and a repeat changes nothing. The motion of a removed or
  broken entity is dropped from the world when it goes, so a newcomer
  never gets an old sample of it. `Host::snapshot_to(slot, only)` sends it
  again to one player, all of it or just some entities (the desync repair,
  HM-40, sends a partial one this way). A player who comes back after a
  crash joins again and gets the same snapshot. The client's session keeps
  the newest state per entity while its game loads; its app writes all of
  it into the game once its list is matched (`WREADY`), so no second
  snapshot is needed on "map ready".

An entity state is: flags u16 (`world::flags`: 1 removed, 2 open, 4 locked,
8 fired, 16 solved, 32 broken, 64 on, 128 moving, 256 tied: a prop still
held by its constraints in the host's game at its rest, HM-74 (since HM-79
also its first rest at load); 512 loose: a prop that was held by
constraints and came loose, which the host's game saw (or the owner's game,
whose player pulled it off, with the `Loose` request); only this breaks a
client's copy loose, HM-79), owner u8 (255 none), has
u8 (bit 0 health, bit 1 rest, bit 2 spawn, bit 3 count, bit 4 epoch, bit 5
hold), then health i32, rest qtransform, spawn (class, name, model strings,
qtransform, template string), count u32 (a button's presses, HM-30), epoch
u16 (a prop's ownership epoch, HM-31), hold (hand u8, qtransform: where a
held prop sits in its holder's hand) if present. A moving entry is 32
bytes: id u32, epoch u16, qtransform, velocity 3 x i16 (units a second),
anim u16 (an enemy's animation code, `enemies::anim`; 0 for props).

Enemies (HM-32, `enemies`): zombies and headcrabs move as moving entries
like props, with their animation code in every entry, and their health and
death are entity state. `Hurt { gen, id, amount }` goes reliably from the
host to one client (`Host::hurt`): the host's enemy `id` hit that client's
player for `amount`; the client gets `ClientEvent::Hurt`. A client's hit on
its copy of an enemy is an ordinary `Damage` request. A puzzle (HM-33) is
an entity state like any other: solved and powered are flags, a wheel's
turn is its `count` in thousandths; a client's turn of one is a
`Progress(thousandths)` request. A door's state
(HM-30) is its flags (closed: none; open: 2; opening: 2 + 128; closing:
128; locked adds 4) and, once it has settled, `rest`: where it stopped. A
qtransform is 18 bytes: position 3 x i32, angles 3 x i16.

## The desync digest (protocol 10, HM-40)

Games drift even with the host in charge: a lost or late message, map logic
that ran in one game, a prop nudged by physics, something a script made or
removed. So every 2 s (`digest::DIGEST_EVERY`) `Host::pump` sends everyone
the digest of its world (`Digest`, reliable, so it comes after every state
it covers): 32 hashes (`digest::BUCKETS`), each the sum of
`digest::entity_hash(id, ver, state)` (FNV-1a over the id, version and whole
state) of the entities whose id falls in that bucket (`id % 32`). A client
gets it as `ClientEvent::Digest` once the host's list is complete there.

The client's app works out its own: `digest::digest_with(world, differs)`
over its copy of the host's world, where each entity its game shows
otherwise than that state (the app reads the game back through the addon)
adds a different hash. It answers with `Client::send_digest_reply(buckets,
ids)`: the buckets that differ and the entities it found different. The
host gets `HostEvent::Desync` and answers with `Host::repair_to(slot,
buckets, ids)`: every state in those buckets again through the snapshot path
(`snapshot_to` with `digest::ids_in`, versioned, so a missed state is made
good and nothing newer is taken back) and each named entity as a `Restate`,
which the client's game is put back to even when the version is not newer.
A `Restate` of version 0 (an entity the host never changed) makes no entry
in the client's copy, so the copies stay equal.

`digest::unknown_goes(class, model)` says which entities a client's game
made by itself (with no id) are removed there: enemies and physics objects,
except break pieces and gibs; ragdolls, items, the player's own things and
other classes stay. `digest::REPAIR_TRIES` (3) is the most repairs of one
entity in a map. An entity still different after them, one gone that can't
be made again here (a door, logic), or one the client's game could not make
again (`WREVIVED ok=0`) is never given up silently (HM-119): it becomes
stuck for the map, the client's app logs one `ERROR desync: entity N (class
name) is stuck: ...` line with both values and what was tried, keeps the
line in `WorldStats::stuck_log` (across maps), and still reports it in its
digest reply (its bucket, and asks for it again when it can be put back)
once in `STUCK_EVERY` (15) look passes, about every 30 s. The chapter run
and `pair --world` count each stuck line as a difference, so the run fails.
What the client's app compares and how it repairs is in
`app/src/desync.rs` and `app/src/world.rs`.

## Resin (protocol 13, HM-43)

Every player gets all the resin anyone finds (`hlamp_net::resin`). A
client whose player stored a resin item in the backpack sends a `Request`
with the action `Resin` (tag 8, then u16: what its game counted); the item's
removal is its own `Remove` request. The host's app checks it
(`check_resin` in `app/src/world.rs`: resin, an amount one item can be
worth, the player within reach of where the item was; the item may already
be gone) and counts it with `Host::count_resin`, once per item
(`World::resin_key`: the map, class and load-time place of a listed item,
so a reload can't count it again; the generation and id of one the host's
game made later). The new total goes to everyone as `Resin` (reliable,
versioned like a state, kept across map generations, and sent to a late
joiner with the snapshot once anything is found; `ClientEvent::Resin`).
`campaign` is a random id per host session, so a game's `Ledger` (what it
has given its own player of the total, saved in `save/hlamp_<slot>`) is
never held against another host's total.

## Story cues (protocol 16, HM-51)

`cues.rs`. A scene, sound, music cue, radio line, fade, moving part or
teleport the host's story starts is part of that entity's state: `cue`,
the text `n,input,param,at,d,kind` (how many cues the host started on it,
the last one's input and percent-encoded parameter, the host's clock when
its game reported it, the wiring's delay in ms, and `once`, `music` or
`state`). It is the second byte of an entity state's encoding (protocol
16), and the digest covers it. `cues::decide` says what a game does with
one: nothing when its count isn't newer than the last it played (a
duplicate, a repeat), play it after its delay when it comes as news, and
for what a joining game catches up on, play it only if it is still to come
or under 2 s old (`once`), under 3 minutes old (`music`) or always
(`state`); an age the joiner's clock can't tell yet counts as old.

## Level changes (protocol 9, HM-34)

The host's game leads level changes. When it begins one, `Host::level_change`
tells everyone at once (`LevelChange`: the generation being left, the new
map, the landmark and where the host's player stood) and `Host::map` is the
new map from then on, so a client joining meanwhile is sent there. A client
takes a `LevelChange` only for its current generation
(`ClientEvent::LevelChange`; `Client::map` becomes the new map). Once the
host's game has loaded the new map, `Host::new_map` starts its generation as
for any load (`Map`, then the list); the checkpoint the host's game saves on
arrival follows as `Checkpoint` in the new generation. HM-46: a client
sends `Loaded` (`Client::send_loaded`; `HostEvent::Loaded`, only for the
current generation) once its game has the generation loaded and matched;
the host says who it still waits for after a level change, and then that
everyone may go, with `LevelWait` (`Host::level_wait`;
`ClientEvent::LevelWait`, passed on whatever the client's generation, since
a game still loading needs to hear the go). What the apps do with
these is in `crates/README.md` ("Running the app") and `docs/projects/P-1.md`
("Level changes, checkpoints and respawn").

## The local transport

Loopback TCP: each packet is framed as a u32 little-endian length and the
bytes, at most 64 KiB; the length's top bit marks an unreliable packet.
`LocalHost::bind("127.0.0.1:0")` picks a free port (`local_addr()`);
`LocalClient::connect(addr)` joins it, and the host is peer `HOST_PEER` (0)
on the client. By default unreliable packets travel the same way and are
never dropped, which a transport may do. Disconnecting a peer closes only the
sending side first, so packets already sent (such as a `Refused`) still
arrive.

### Network conditions (HM-39)

A perfect loopback hides what Steam's relays do, so `LocalHost::bind_with`
and `LocalClient::connect_with` take `Conditions`: each end holds what it
receives and lets it out the way a poor network would.

- Every packet waits `latency`, plus or minus up to `jitter`.
- An unreliable packet may be lost (`loss`), held back 2 x jitter (at least
  40 ms) so later ones overtake it (`reorder`), or arrive twice
  (`duplicate`).
- A reliable packet is only ever late: never lost or duplicated, and never
  ahead of an earlier reliable packet from the same peer.
- A peer's disconnect comes after everything it sent.

Each peer's choices come from its own generator seeded from `seed`, so the
same seed and the same packets give the same losses and delays.
`Conditions::for_end(n)` gives each end of a run (the host, the client app,
each bot) a seed of its own from the run's seed. `Conditions::parse` reads
the command-line form: `off`, `good` (30 ms +/- 5, 0.5% loss), `bad` (80 ms
+/- 30 one way, 5% loss, 5% reordered, 2% duplicated), or
`latency=80,jitter=30,loss=5,reorder=5,dup=2,seed=7` (ms and percent), after
a preset or alone; without `seed=` one is picked and printed. `net_stats()`
on either end counts what it did. `hlamp-bot check` and `pair` take it as
`--net`.
