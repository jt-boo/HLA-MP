# hlamp-net: the session protocol

The players' session: who is in the game, in which slot, where their head and
hands are, and which map the host is on. It has no Steam code: the session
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
| `client` | `Client`: says hello, then keeps the player list and each player's latest pose. |

`cargo test -p hlamp-net` runs, among others, a host and 10 clients in one
process that exchange poses, leave (on purpose and by dropping the
connection), rejoin and churn, checking that every player agrees who is in
which slot and no two share one; a full session (16) refusing the next
player; and refusals of a different addon version and a different protocol.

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
| 2 | `Welcome` | host to the newcomer | slot u8, map string, count u8, then count x (slot u8, name string) |
| 3 | `Refused` | host to a client it won't take | reason string |
| 4 | `Joined` | host to everyone else | slot u8, name string |
| 5 | `Left` | host to everyone else | slot u8 |
| 6 | `Pose` | client to host, host to everyone else | slot u8, seq u32, hands u8 (bit 0 left, bit 1 right), head, then left and right if present |
| 7 | `Map` | host to everyone | map string |
| 8 | `Bye` | client to host | none |
| 9 | `Ping` | host to each client, once a second | id u32 |
| 10 | `Pong` | client to host, answering `Ping` | id u32 |
| 11 | `Pings` | host to everyone, once a second | count u8, then count x (slot u8, round trip ms u16) |

All are reliable except `Pose` (reliable only for the poses sent with a
`Welcome`), `Ping`, `Pong` and `Pings`.

**Pings** (protocol 2, HM-19): about once a second the host sends every
client a `Ping`, times the matching `Pong` (an older unanswered ping no longer
counts), and sends everyone the round trips measured so far (the host itself
as 0). `Host::pings()` and `Client::pings()` give them by slot, for the
launcher's player list.

A head or hand is 18 bytes: position as three f32 (game units), then pitch,
yaw and roll as three u16 (degrees times 65536/360; read back in
(-180, 180], about 0.0055 degrees a step). A pose with both hands is 61
bytes; head only (no VR) is 25.

`PROTOCOL` is 2 (2 added the pings). Change it whenever any message's encoding changes.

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
