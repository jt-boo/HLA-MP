# hlamp-net: the session protocol

covers: crates/net/Cargo.toml, crates/net/src/lib.rs, crates/net/src/msg.rs, crates/net/src/host.rs, crates/net/src/client.rs, crates/net/src/transport.rs, crates/net/src/local.rs, crates/net/src/conditions.rs, crates/net/tests/session.rs

The players' session: who is in the game, in which slot, where their head and
hands are, which map the host is on, and the messages that carry all of it
(the shared world's messages included). The crate has no Steam code and no
dependencies: the session talks to a `Transport` trait, so the same code runs
over Steam for real play ([Steam](../steam/README.md)) and over plain loopback
sockets for tests and bots on one PC.

This page is the session half of the crate. The shared world that rides on
it (`world`, `matching`, `props`, `enemies`, `cues`, `resin`, `digest`: map
generations, entity states, motion, requests, snapshots and the desync
digest) has its own page, Shared world (`docs/systems/shared-world.md`, see
the [map](../../docs/README.md)). How the app drives a `Host` or `Client` is
in [App core](../../docs/systems/app-core.md); the workspace and how to build
it are in [Workspace and building](../README.md).

| Module | What it is |
| --- | --- |
| `msg` | Every message and its binary form; `PROTOCOL`, `MAX_PLAYERS`, `MAX_NAME`, `MAX_MOTION`, `LIST_PART`, `MAX_REPAIR_IDS`. |
| `transport` | The `Transport` trait: send a packet to a peer (reliable or unreliable), poll for events (connected, packet, disconnected), disconnect a peer. |
| `local` | `LocalHost` and `LocalClient`: a `Transport` over loopback TCP, for any number of players on one PC. |
| `conditions` | `Conditions` and the `Shaper`: optional latency, jitter, loss, reordering and duplication for the local transport, seeded. |
| `host` | `Host`: accepts players, hands out slots, keeps everyone's latest pose and relays it, measures pings, and owns the world it sends. |
| `client` | `Client`: says hello, then keeps the player list, each player's latest pose and ping, and its copy of the host's world. |

## Players and slots

- Up to 16 players (`MAX_PLAYERS`), slots 0-15. **Slot 0 is the host's own
  player.**
- A client that is accepted gets the **lowest free slot**.
- **A slot is free only after its `Left` has been sent** to every remaining
  player. Reliable packets to one peer arrive in order, so everyone sees the
  `Left` before any `Joined` that reuses the slot, and no two players are ever
  shown in one slot.
- A player leaves by sending `Bye` (`Client::leave`), or by the connection
  dropping; the host handles both the same way.
- `Host::players()` and `Client::players()` give everyone by slot;
  `Host::slot_of(peer)` maps a transport peer to its slot.

## Joining

1. The client's transport connects; `Client::new` sends `Hello` with
   `PROTOCOL`, its addon version and the player's name.
2. The host refuses, with `Refused` and a reason a person can read, then
   closes the connection, when:
   - the protocol differs ("HLA-MP version mismatch: you have session
     protocol N, the host has M ..."). The protocol number is the first field
     of `Hello` in every version, so a host can always read it, even when the
     rest of a newer hello is unreadable to it;
   - the addon version differs ("addon version mismatch: you have X, the
     host has Y ...");
   - the session is full ("the session is full (16 players)");
   - the first message is not a readable `Hello`.
   The host's app gets `HostEvent::Refused`; the client gets
   `ClientEvent::Refused` with the reason.
3. Otherwise the host sends `Joined` to everyone already there, then
   `Welcome` (the new slot, the map, its generation, everyone already in) to
   the newcomer, then the latest pose of each player who has one, so the
   newcomer sees everyone at once even if no one is moving, then the world
   snapshot (see Shared world).

Names are cut to 32 bytes (`MAX_NAME`, at a character boundary); an empty
name becomes "Player N".

## Poses

A client sends its own pose (`Client::send_pose`, `Pose`, unreliable) as
often as the app likes; the host's own player goes in with `Host::set_pose`.
The host ignores the slot field in a client's pose (it uses the sender's own
slot), drops a pose older than the last one it took from that player, keeps
it as that slot's latest and relays it to everyone else, unreliable.

The host renumbers relayed poses per slot with a counter that is never reset,
even when the slot changes hands. Clients drop a pose that is not newer than
the one they have, so a late pose from a slot's previous player can't hide
the new player's poses. A pose for a slot the client doesn't know (a late
one from a player who left) is ignored.

A pose also carries, in VR, each hand's fingers and the weapon in a hand
(HM-357; `Pose::left_fingers`, `right_fingers`, `held`), so they travel and
are relayed with the hands at no extra cost; `None` for a player without VR
or an empty hand.

## Pings and the map

About once a second (`host::PING_EVERY`) the host sends every client a
`Ping`, times the matching `Pong` (an older unanswered ping no longer
counts), and sends everyone the round trips measured so far (`Pings`, the
host itself as 0). `Host::pings()` and `Client::pings()` give them by slot,
for the launcher's player list.

`Host::set_map` and `Host::new_map` tell everyone the host's map (`Map`,
with its generation); `Client::map()` is the map the client was last told,
and a newcomer gets it in `Welcome`.

## Messages

One message per transport packet: a tag byte, then the fields.
Numbers are little-endian. A string is a length byte and that many bytes of
UTF-8 (at most 255). Bytes that don't read as a message are a `DecodeError`
(empty, unknown tag, truncated, trailing bytes); a client reports one as
`ClientEvent::ProtocolError`.

| Tag | Message | Direction | Fields |
| --- | --- | --- | --- |
| 1 | `Hello` | client to host | protocol u16, addon string, name string |
| 2 | `Welcome` | host to the newcomer | slot u8, map string, gen u32, count u8, then count x (slot u8, name string) |
| 3 | `Refused` | host to a client it won't take | reason string |
| 4 | `Joined` | host to everyone else | slot u8, name string |
| 5 | `Left` | host to everyone else | slot u8 |
| 6 | `Pose` | client to host, host to everyone else | slot u8, seq u32, flags u8 (bit 0 left hand, bit 1 right hand, bit 2 left fingers, bit 3 right fingers, bit 4 a held weapon), head, then left and right if present, then the left and right fingers if present (5 x u8 each), then the held weapon if present (kind u8, hand u8: 0 left, 1 right, then a head-or-hand transform relative to that hand) |
| 7 | `Map` | host to everyone | gen u32, map string |
| 8 | `Bye` | client to host | none |
| 9 | `Ping` | host to each client, once a second | id u32 |
| 10 | `Pong` | client to host, answering `Ping` | id u32 |
| 11 | `Pings` | host to everyone, once a second | count u8, then count x (slot u8, round trip ms u16) |
| 12 | `WorldList` | host to everyone | gen u32, part u16, parts u16, count u16, then count x (id u32, class string, name string, pos 3 x i32); at most 200 a part (`LIST_PART`) |
| 13 | `WorldState` | host to everyone | gen u32, id u32, ver u32, entity state |
| 14 | `Motion` | host to everyone | gen u32, tick u32 (the host's clock, ms), count u8, then count x moving entry; at most 32 (`MAX_MOTION`) |
| 15 | `Request` | client to host | gen u32, id u32, ver u32, action (below) |
| 16 | `Match` | client to host | gen u32, matched, client leftovers, host leftovers, ties (u32 each), count u8, then count x sample string |
| 17 | `Checkpoint` | host to everyone | gen u32, ver u32, name string, qtransform |
| 18 | `Restate` | host to one client | gen u32, id u32, ver u32, entity state: the host refused that client's request |
| 19 | `OwnerMotion` | client to host | gen u32, seq u32, count u8, then count x moving entry: the props the client's game simulates |
| 20 | `Hurt` | host to one client | gen u32, id u32, amount i32: the host's enemy hit that client's player |
| 21 | `LevelChange` | host to everyone | gen u32 (the map being left), map string, landmark string, qtransform (where the host's player stood) |
| 22 | `Digest` | host to everyone | gen u32, count u8, then count x u64: one hash per bucket |
| 23 | `DigestReply` | client to host | gen u32, count u8, then count x bucket u8, then count u16 and count x id u32 (at most 200, `MAX_REPAIR_IDS`) |
| 24 | `Resin` | host to everyone | campaign u64, ver u32, total u32; not tied to a map generation |
| 25 | `Loaded` | client to host | gen u32: the client's game has this generation loaded, matched and written |
| 26 | `LevelWait` | host to everyone | gen u32, count u8, then count x slot u8: the players the host's game waits for; none: everyone goes |
| 27 | `Act` | host to one client | gen u32, input string, param string (percent-encoded, `-` for none), delay ms u32: a trigger output aimed at that client's player (`Host::act`, `ClientEvent::Act`) |

All are reliable except `Pose` (reliable only for the poses sent with a
`Welcome`), `Ping`, `Pong`, `Pings`, `Motion` (reliable only for the motion
sent with a `Welcome`) and `OwnerMotion`.

What the world messages (12 to 27) mean, and when each is sent or dropped,
is on the Shared world page; this table is only their form.

### Parts of messages

- **A head or hand** is 18 bytes: position as three f32 (game units), then
  pitch, yaw and roll as three u16 (degrees times 65536/360; read back in
  (-180, 180], about 0.0055 degrees a step). A pose with both hands is 61
  bytes; head only (no VR) is 25; with both hands' fingers and a held
  weapon (HM-357) 91.
- **Fingers** (`Fingers`, HM-357) are five bytes per hand: thumb, index,
  middle, ring and pinky, each 0 (open) to 255 (closed).
- **A held weapon** (`Held`, HM-357): its kind (`msg::held`: 1 the pistol,
  2 the shotgun, 3 the SMG, 4 the multitool; a code a build doesn't know
  travels unchanged), the hand holding it, and where it sits in that hand's
  own axes, so it moves with the hand as drawn.
- **A qtransform** is 18 bytes: position 3 x i32 (1/32 units), angles
  3 x i16 (hundredths of a degree).
- **A moving entry** is 32 bytes: id u32, epoch u16, qtransform, velocity
  3 x i16 (units a second), anim u16 (an enemy's animation code; 0 for
  props).
- **An entity state** is flags u16 (`world::flags`: 1 removed, 2 open,
  4 locked, 8 fired, 16 solved, 32 broken, 64 on, 128 moving, 256 tied,
  512 loose), owner u8 (255 none), a byte of what follows (bit 0 health
  i32, bit 1 rest qtransform, bit 2 spawn: class, name, model strings,
  qtransform, template string; bit 3 count u32; bit 4 epoch u16; bit 5 hold:
  hand u8 and qtransform; bit 6 look string; bit 7 script string), those
  fields in that order, then a second byte (bit 0: a story cue string
  follows) and the cue.
- **A request's action** is a code byte, then:

  | Code | Action | Then |
  | --- | --- | --- |
  | 0 | `Remove` | none |
  | 1 | `Event` | output string |
  | 2 | `Damage` | amount i32 |
  | 3 | `Claim` | epoch u16 |
  | 4 | `Rest` | epoch u16, qtransform |
  | 5 | `Hold` | epoch u16, u8 (0 let go; otherwise held: hand u8, qtransform) |
  | 6 | `Progress` | thousandths u32 |
  | 7 | `Shot` | damage i32, hit group u8, where 3 x i16, direction 3 x i16 |
  | 8 | `Resin` | amount u16 |
  | 9 | `Swing` | qtransform |
  | 10 | `Loose` | epoch u16 |
  | 11 | `Blast` | where 3 x i32 (1/32 units), HM-339; the request's id is the grenade's, or `NO_ENTITY` (u32 max) for one only the player's game has |

### The protocol number

`PROTOCOL` is 20. A host refuses a hello carrying any other number, so both
players need the same build. Raise it whenever any message's encoding
changes, a new message or request action included, so an older peer is
refused with a clear reason instead of failing on an unknown tag.

## The transport

`transport::Transport` is all the session needs from a network:

- `send(peer, packet, how)`: one packet, `Reliable` (arrives, in order with
  the other reliable packets to that peer) or `Unreliable` (may be dropped
  or arrive out of order). An error means the peer is gone.
- `poll(timeout)`: the next `TransportEvent` (`Connected`, `Packet`,
  `Disconnected`), waiting up to `timeout`.
- `disconnect(peer)`: close after the packets already sent to it.

A `PeerId` is a u64, never reused while a transport lives; on a client the
host is always `HOST_PEER` (0). `Host::pump(timeout)` and
`Client::pump(timeout)` poll the transport and turn what came in into
`HostEvent`s and `ClientEvent`s; the app calls them in its loop.

## The local transport

Loopback TCP: each packet is framed as a u32 little-endian length and the
bytes, at most 64 KiB (`local::MAX_PACKET`); the length's top bit marks an
unreliable packet. `LocalHost::bind("127.0.0.1:0")` picks a free port
(`local_addr()`); `LocalClient::connect(addr)` joins it, and the host is
peer `HOST_PEER` on the client. By default unreliable packets travel the
same way and are never dropped. Disconnecting a peer closes only the sending
side first, so packets already sent (such as a `Refused`) still arrive.

### Network conditions

A perfect loopback hides what Steam's relays do, so `LocalHost::bind_with`
and `LocalClient::connect_with` take `Conditions`: each end holds what it
receives in a `Shaper` and lets it out the way a poor network would.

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
`--net` ([Bots](../../docs/systems/bots.md)).

## Tests

`cargo test -p hlamp-net` runs the unit tests in each module (every message
encodes and decodes to itself, conditions and the shaper) and
`tests/session.rs`, a host and clients in one process over the local
transport:

- a host and 10 clients exchange poses, leave (on purpose and by dropping
  the connection), rejoin and churn, and every player agrees who is in which
  slot, with no two sharing one;
- a different protocol and a different addon version are refused with a
  reason;
- a full session (16) refuses the next player;
- map changes reach everyone, and newcomers get the current map;
- a newcomer gets the latest poses at once;
- every player learns everyone's ping.

The shared world's tests (`tests/world.rs`) are on the Shared world page.

## History

- The crate began in the KCOM-based project and came across whole when
  HLA-MP moved to the top of the repo (HM-98); the protocol was 17 then.
- What each protocol number added: 2 the pings (HM-19); 3 the world
  messages and `gen` in `Welcome` and `Map` (HM-29); 4 `Restate`; 5 `ver` in
  `Request` and `count` in an entity state; 6 physics props: `epoch` and
  `hold` in a state, the epoch and velocity in `Motion`, `OwnerMotion`, and
  the claim, rest and hold requests (HM-31); 7 enemies: an animation code in
  each moving entry, and `Hurt` (HM-32); 8 puzzles: the `Progress` request
  (HM-33); 9 level changes: `LevelChange` (HM-34); 10 the desync digest:
  `Digest` and `DigestReply` (HM-40); 11 the `Shot` request and an enemy's
  `look` in a state; 12 an enemy's scripted animation, `script`, in a state
  (HM-55); 13 resin: `Resin` and the `Resin` request (HM-43); 14 `Loaded`
  and `LevelWait` (HM-46); 15 the `Swing` request and the `TIED` flag
  (HM-74); 16 the second byte of an entity state and a story `cue` in it
  (HM-51); 17 the `Loose` request and the `LOOSE` flag (HM-79); 18 the
  `Act` message (HM-110; HM-110 itself left the number at 17, and HM-167
  raised it, so a build from before `Act` is refused at the hello instead
  of failing on tag 27); 20 each hand's fingers and the held weapon in
  `Pose` (HM-357).
- Network conditions came with HM-39; the shared-world sections that used
  to be on this page (the world, the desync digest, resin, story cues,
  level changes) moved to the Shared world page in the living docs project
  (HM-143).
- HM-136: `ClientEvent::LevelChange` carries `from` and `gen`, the map and
  map generation being left as they were when the message came, since a
  `Map` read in the same pump moves `Client::world` on first. The wire
  message is unchanged.
