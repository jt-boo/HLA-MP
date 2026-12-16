# Console link

covers: crates/vconsole/, crates/fake-console/, tools/vconsole_probe.py

## What it does

The console link is how the desktop app talks to Half-Life: Alyx. The game,
started with `-vconsole`, serves its developer console (VConsole) over TCP on
127.0.0.1:29000 (another port with `-vconport N`). Over that one connection
the game sends every line of console output, and takes console commands.
Everything else in HLA-MP that drives the game (the [App core](app-core.md),
the [In-game check](check.md), [Console measuring](bench.md), the bots) does it
through this link: it sends commands to the addon and reads the tagged lines
the addon prints (see [The addon](../../addon/README.md)).

The part has three pieces:

- `vconsole`: the packet codec and a client that keeps a connection open in
  the background, reconnects on its own and turns output into events.
- `fake-console`: a fake game console for tests. It speaks the same protocol
  on a free local port, replays scripted output and records every command, so
  everything above it can be tested without the game.
- `tools/vconsole_probe.py`: a small stand-alone Python client for checking
  the game by hand: print its console, send commands, wait for a line.

## How it works

### Packets

Every packet starts with a 12-byte big-endian header:

| bytes | field   | notes |
|-------|---------|-------|
| 0-3   | kind    | four ASCII letters: `CMND`, `PRNT`, `CVAR`, ... |
| 4-7   | version | the game sends `0x00D30000` (protocol 211) |
| 8-9   | length  | the whole packet, header included (so at most 65535 bytes) |
| 10-11 | handle  | `0` in everything seen so far |

The kinds that matter:

- `CMND` (to the game): the command text and a NUL byte. Several commands can
  be joined with `;`.
- `PRNT` (from the game): 28 bytes of fields (channel, colour and so on; not
  read yet), then the text and a NUL. The text starts at byte 40 of the packet,
  often ends with a newline and may hold several lines.
- On every connect the game first sends a burst: `AINF`, `ADON`, a 6.4 KB
  `CHAN` list, about 5,900 `CVAR` packets and some `CFGV`. Then it replays the
  output it printed before anyone connected, between the lines
  `=== VConsole Buffered Messages ===` and
  `=== End VConsole Buffered Messages ===`.
- `VFCS` (window focus) is what KCOM sent on connect; the client can send it,
  but the game doesn't need it.

`codec::Decoder` takes bytes however the socket splits them and hands back
whole packets: it keeps a partial packet until the rest arrives. A length
smaller than the header means the stream is out of step; the decoder then
returns `DecodeError::BadLength` on that call and every later one, because
nothing after it can be trusted. `Packet::command` and `Packet::print` refuse
text with a NUL byte in it (it would cut the command short in the game) and
packets over 65535 bytes.

### The client

`vconsole::Client::connect(options)` returns at once and starts one
background thread (std only, no async runtime, no outside crates). The thread:

1. connects (giving up on one try after `connect_timeout`, 2 s by default);
2. sends `Event::Connected` (and a `VFCS` packet first if `send_focus` is on);
3. reads packets and turns each line of each `PRNT` into
   `Event::Line { text, buffered }`. `buffered` is true from the
   `Buffered Messages` line to the `End` line, both included, so a check never
   mistakes old output for something that just happened. Other packets are
   dropped, unless `raw_packets` is on, when they come as `Event::Packet`
   (off by default because of the `CVAR` burst);
4. when the game closes the socket, a read fails or the decoder reports bad
   data, sends `Event::Disconnected { reason }`, waits `retry_delay` (500 ms by
   default) and connects again. With `reconnect` off it stops after the first
   disconnect. The same happens when the game isn't running yet: the client
   keeps trying until it starts.

Commands are written straight to the socket from the caller's thread
(`send_command`, `send_packet`); with no connection open they return
`SendError::NotConnected` rather than queueing. `recv_timeout` and `try_recv`
read events; `wait_connected` and `wait_for_line` wait for a connection or for
a new (not buffered) line a test accepts, and drop the other events they see
while waiting. `close`, or dropping the client, shuts the socket and joins the
thread, which sees the stop within about 100 ms. The one exception is a
connect attempt in progress: it can't be cut short, and on Windows a connect to
a port nothing listens on (the game has quit) takes about 2 s, so `close`
returns at once and leaves the thread to exit on its own when the attempt ends
(HM-221; before, every run that closed the client after the game quit waited
out that attempt).

```rust
use std::time::Duration;
use vconsole::{Client, Event, Options};

let client = Client::connect(Options::default()); // 127.0.0.1:29000
client.wait_connected(Duration::from_secs(60));
client.send_command("echo hello")?;
let line = client.wait_for_line(Duration::from_secs(5), |l| l == "hello");
```

### The fake console

`fake_console::FakeConsole::start()` (or `FakeConsole::builder()...start()`)
listens on 127.0.0.1 on a free port (`addr()`). Tests that need a port nothing
listens on hold one with `closed_port()` (a live connection's local end), not
a dropped listener's port, which another test's fake could be given (HM-247).
The fake serves one client at a time
like the game, and records every packet and command. The builder sets what it
does:

- `startup_packets(n)`: the game-like burst on connect (`AINF`, `ADON`, a
  6.4 KB `CHAN`, then `n` `CVAR` packets);
- `buffered(lines)`: a replay between the `Buffered Messages` lines;
- `on_connect(lines)`: lines printed right after connecting;
- `reply(command, lines)` and `respond(fn)`: scripted answers. Commands joined
  with `;` are split and answered one by one, as the game runs them. With no
  answer, `echo <text>` prints `<text>` and anything else prints
  `Unknown command: <name>`, like the game; `no_default_replies()` turns that
  off.

While it runs, a test can `print` a line, `send_packet`, `send_raw` bytes,
`send_in_pieces` (to check partial reads), `kick` the client, and wait with
`wait_for_command`, `wait_for_client` and `wait_for_connections`. A client
sending bad data is dropped, as the game would. The tests of the
[In-game check](check.md), the [App core](app-core.md) and the bots run against
it.

### The probe

`python tools/vconsole_probe.py` connects to the game (retrying for
`--connect-timeout`, 120 s by default), prints every console line, sends each
`--send "cmd"` (`--send-delay` apart), and with `--wait REGEX` stops as soon as
a line matches. `--log FILE` also appends the lines to a file, and `--dump`
prints the other packets too. It exits 0 when `--wait` matched (or when there
was no `--wait` and `--timeout` ran out), 1 when `--wait` never matched and 2
when it could not connect. For example:

```
python tools/vconsole_probe.py --send "echo HLAMP_TWO" --wait HLAMP_TWO --timeout 15
```

Its output shows the tester's Steam name and paths: keep captures in
`.board/tmp/`, never in the repo.

## Limits

- **One client at a time.** The game accepts a second connection at the TCP
  level but sends it nothing and ignores its commands. Close the
  `vconsole2.exe` window (and any probe) before the app or a check connects.
  To reach a game during a launch, go through the launcher's command port
  (`--command-port`, see the [Launcher](launcher.md) page).
  The fake console does the same: a second client waits until the first
  leaves.
- **The game drops commands past its limits** (measured in HM-12, see
  [Console measuring](bench.md)): about 1,024 commands per frame ("Command
  buffer full") and 510 characters per command. The client doesn't check
  either; callers keep their commands short and spread out. The fake console
  takes anything up to the 65535-byte packet limit.
- **No queue while disconnected.** A command sent while the connection is down
  fails with `NotConnected`; the caller decides whether to send it again.
- **The `PRNT` fields are not read**, so the client can't tell channels or
  colours apart; it only sees the text.
- **Buffered output is told apart only by its marker lines.** If the game ever
  stops printing them, old output would arrive as new.
- **The probe is separate code**: it frames packets itself (in Python) and
  doesn't share the Rust codec.

## Where it lives

- `crates/vconsole/src/codec.rs`: the header, `Kind`, `Packet`, `Print`,
  `Decoder`, and its unit tests (exact `CMND` bytes, long packets, the 65535
  limit, text at byte 40, unknown kinds, one byte at a time, a broken length).
- `crates/vconsole/src/client.rs`: `Client`, `Options`, `Event`, `SendError`,
  the buffered markers and the background thread. Its own test
  `close_does_not_wait_for_a_connect_attempt` checks that closing during a
  long connect attempt returns within 500 ms.
- `crates/vconsole/src/lib.rs`: what the crate exports.
- `crates/fake-console/src/lib.rs`: `FakeConsole` and its `Builder`.
- `crates/fake-console/tests/client.rs`: the client against the fake console
  over real sockets: round trip, `echo` and joined commands, the startup burst
  and buffered replay, raw packets, long lines and short reads, reconnecting
  after a drop and after bad data, waiting for the game to start, the focus
  packet, and a clean close. How to run them is on
  [Workspace and building](../../crates/README.md).
- `tools/vconsole_probe.py`: the hand-run probe.

## Decisions

- **The codec reads the full 16-bit length.** KCOM (`reference/kcom`, its
  `VConsole.cs` and `StreamWatcher.cs`, where the protocol notes come from)
  read only one byte of it, so any packet of 256 bytes or more broke its
  framing. Real traffic (6.4 KB `CHAN`, 300-byte lines) confirmed the 16-bit
  reading.
- **A threaded client with std only** (no async runtime, no outside crates),
  so every tool and test can use it without pulling in more.
- **Reconnecting is built in**, because the game is often started after the
  app, and a check or the app must survive the game closing the console.
- **Old output is marked `buffered`**, so checks react only to new output.
- **Non-`PRNT` packets are dropped by default**, because of the thousands of
  `CVAR` packets on every connect.
- **A fake console instead of mocks**, so tests go over real TCP sockets and
  catch framing and timing bugs the game would show.

## History

- HM-4 (research, `docs/research/testing-without-vr.md`): checked the protocol
  against the real game, found the one-client rule and the startup burst, and
  wrote `tools/vconsole_probe.py`.
- HM-5: the Rust workspace with the `vconsole` crate (codec and reconnecting
  client) and `fake-console`.
- HM-12: measured the console's limits (commands per frame, command length).
- HM-98: the workspace moved from `hlamp/` to `crates/`.
- HM-141 and HM-142: this page, first with the client example moved from
  [Workspace and building](../../crates/README.md), then the whole part.
