# hlamp-steam: HLA-MP over Steam

Players connect through Steam's relay network (no port forwarding) and find
each other through a friends-only Steam lobby. The session itself (slots,
poses, join and leave) is `hlamp-net`'s; this crate gives it a `Transport`
over Steam and the lobby around it.

| Module | What it does |
|---|---|
| `code` | Join codes. A lobby id is a 64-bit Steam ID whose top half is always `0x01860000` for matchmaking lobbies, so the code is the low 32 bits in 7 Crockford base32 characters, shown `ABC-DEFG`. Reading ignores case, dashes and spaces, takes `I`/`L` as 1 and `O` as 0, and also accepts the lobby id in decimal. A lobby with other top bits gets a long form (`L` + 13 characters). |
| `lobby` | The lobby data the host writes (`hlamp` = session protocol version, `host` = the host's Steam ID) and the checks a joiner makes (not an HLA-MP lobby, other version, no host). The App ID setting: 546560 (Half-Life: Alyx) unless `HLAMP_STEAM_APP_ID` or `--app` says otherwise (480, Spacewar, for tests). `+connect_lobby <id>` launch options. |
| `messages` | `MessagesTransport`: the `Transport` over any message service addressed by Steam ID (a `Wire`), with an in-memory `Wire` for tests. |
| `steam` (feature `steam`) | The real thing over the `steamworks` crate: `Steam::init`, `wait_relays`, `host_lobby` (friends-only), `join_code` / `join_lobby`, `invites` (Steam's `GameLobbyJoinRequested`), and `host_transport` / `client_transport` over Steam Networking Messages. |

## The cargo feature

Everything that touches Steam is behind the `steam` feature, off by default,
so `cargo test` builds and runs without Steam or `steam_api64.dll`. Build the
Steam side with `--features steam`.

## How the transport works

Steam Networking Messages has no connect step: a peer sends to a Steam ID and
Steam sets up a session over the relays. The session wants `Connected` and
`Disconnected` events, so the transport adds a small handshake. Everything
travels on channel 0, so reliable packets stay in order with it; the first
byte of each message says what it is:

| First byte | Meaning |
|---|---|
| 0 | a session packet (the rest of the message) |
| 1 | hello: `HLAMP` and the transport version (1). Client to host, resent every 0.5 s until welcomed, for up to 20 s. |
| 2 | welcome: the host took the client; both sides report `Connected` |
| 3 | bye: the sender closed the connection |

- The host admits only Steam IDs that are in its lobby: Steam session
  requests from anyone else are rejected, and so are their hellos. Each
  admitted Steam ID gets a peer id from 1, never reused.
- A client only listens to its host.
- `disconnect` (and dropping a transport) sends a bye after what was already
  sent, so a last `Refused` still arrives. A failed Steam session is a
  `Disconnected` too.
- Reliable sends use `RELIABLE_NO_NAGLE`, unreliable ones
  `UNRELIABLE_NO_NAGLE`, both with `AUTO_RESTART_BROKEN_SESSION`.

## Trying it for real (`hlamp-steam-try`)

Runs under the signed-in Steam account (Steam may show it as playing
Half-Life: Alyx while it runs). It makes a **friends-only** lobby, which
friends can see on their friends list while it exists; it never sends an
invite and never makes a public lobby.

```
cargo run --release -p hlamp-steam --features steam --bin hlamp-steam-try -- host --code-file code.txt
cargo run --release -p hlamp-steam --features steam --bin hlamp-steam-try -- join --code-file code.txt
cargo run --release -p hlamp-steam --features steam --bin hlamp-steam-try -- join ABC-DEFG
cargo run --release -p hlamp-steam --features steam --bin hlamp-steam-try -- join --invite
```

`host` prints the join code and runs a session host for `--secs` seconds
(default 60); `join` joins by code (or waits for an invite), connects to the
host over Steam and passes when the host welcomes it and a pose is sent. The
last line is `PASS` or `FAIL`. The Steam API's own start-up lines include the
account's Steam ID: don't paste them anywhere public.

**One account can't connect to itself.** A message to your own Steam ID comes
back to the process that sent it, not to another process on the same
account, so `join` against your own `host` fails after 20 s (it says how many
of its own messages came back). Everything up to that point (relays, lobby,
join code, lobby data) works with one account. Results are in
`docs/research/steam-networking.md`, "One account: lobby, join code and
transport (HM-14)".

## The Steam probe (`steam-probe`)

`hlamp-steam-probe` answered one question for HM-7: can our own process use
Half-Life: Alyx's Steam App ID (546560) for Steam's relay network and lobbies?
It starts the Steam API as 546560 under the signed-in Steam account, waits
for the relay network, creates a private lobby (nobody invited, never listed)
and leaves it. Nothing is bought or changed on the account, but Steam may
show the account as playing Half-Life: Alyx while it runs, so ask the
account's owner before running it.

```
cargo run --release -p hlamp-steam-probe              # game closed
cargo run --release -p hlamp-steam-probe -- --game        # starts the game first
cargo run --release -p hlamp-steam-probe -- --game-after  # starts the game after attaching
```

The game follows the watch mode switch, as `hlamp-check` does (quiet by
default); `--show`, `--quiet` and `--copy I/N` work as there. Run it with
`cargo run` (which finds the bundled `steam_api64.dll`); the exe alone needs
that DLL next to it. The last line is `PASS` or `FAIL`. Results are in
`docs/research/steam-networking.md` ("Probe results (HM-7)"). Its output
includes a line from the Steam API with the account's Steam ID: don't paste
that anywhere public.
