# hlamp: the HLA-MP desktop app (Rust)

The desktop half of HLA-MP, rewritten in Rust (see `docs/projects/P-1.md`).
It is a cargo workspace. So far it has:

| Crate | What it is |
| --- | --- |
| `vconsole` | The link to the game's developer console (VConsole, TCP 127.0.0.1:29000). `codec` frames packets (`CMND` out, `PRNT` in, every other kind passed through); `client` is a threaded client that reconnects on its own and turns console output into events. |
| `fake-console` | A fake game console for tests: a TCP server that speaks the same protocol, sends game-like startup packets and buffered output, replays scripted lines, answers commands and records every command it gets. |

## Setting up

Install Rust with [rustup](https://rustup.rs). On this project's Windows PC it
was installed with the GNU toolchain, which needs no Visual Studio:

```
rustup-init.exe -y --default-host x86_64-pc-windows-gnu --profile minimal -c clippy -c rustfmt
```

The MSVC toolchain works too if the Visual Studio C++ build tools are
installed. Open a new terminal afterwards so `cargo` is on the PATH (or add
`%USERPROFILE%\.cargo\bin` to it).

## Running the tests

From this folder (`hlamp/`):

```
cargo test
```

No game, headset or network is needed: everything runs against the fake
console on a free local port. A run takes a few seconds and ends with every
`test result:` line saying `ok`. What is covered:

- `vconsole/src/codec.rs` (unit tests): the exact bytes of a `CMND`, long
  commands and lines (over 256 bytes, the size that broke KCOM), the 65535-byte
  limit, `PRNT` text starting at byte 40, unknown packet kinds, bytes arriving
  one at a time, and a broken length.
- `fake-console/tests/client.rs` (integration tests, real TCP):
  - the round trip: the client sends a command, the fake console records it
    and answers with `PRNT` lines the client decodes;
  - `echo`, unknown commands and commands joined with `;`;
  - the game's startup burst (thousands of `CVAR` packets) and the
    "Buffered Messages" replay, which is marked so it isn't taken as new output;
  - packets split into small pieces, and a 2,000-character command;
  - reconnecting after the game drops the connection or sends bad data;
  - waiting for the game to start, and closing cleanly.
- The example in `fake-console/src/lib.rs` runs as a doc test.

Also worth running before a commit:

```
cargo fmt --check
cargo clippy --all-targets
```

## Using the client

```rust
use std::time::Duration;
use vconsole::{Client, Event, Options};

let client = Client::connect(Options::default()); // 127.0.0.1:29000
client.wait_connected(Duration::from_secs(60));
client.send_command("echo hello")?;
let line = client.wait_for_line(Duration::from_secs(5), |l| l == "hello");
```

The game must be started with `-vconsole`, and it serves one VConsole client
at a time, so close the `vconsole2.exe` window first. See
`docs/research/testing-without-vr.md` and `docs/research/hla-modding.md`
(section 2) for what the game sends.

## License

MIT, keeping KCOM's credit: see `LICENSE` here and `LICENSE.md` at the repo
root.
