# Console link

covers: crates/vconsole/, crates/fake-console/, tools/vconsole_probe.py

> This page starts from the sections that were moved here from
> [Workspace and building](../../crates/README.md); it doesn't cover the whole
> part yet.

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
