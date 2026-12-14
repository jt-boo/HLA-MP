# HLA-MP

covers: README.md

> **Work in progress:** HLA-MP is not thoroughly tested yet. Expect bugs, and
> expect things to change.

HLA-MP is a co-op mod for Half-Life: Alyx: friends play the campaign together
in VR. Each player sees the others' head and hands, and the world is shared:
doors, objects, enemies, puzzles, checkpoints and level changes. Health, ammo
and inventory stay each player's own. Players connect through Steam (relays,
no port forwarding): one player hosts and friends join with a short code or a
Steam invite.

It is early work. Chapter 2, The Quarantine Zone, has been checked from start
to end; other chapters load and show the other players. See the player guide
for what works today.

## For players

Read the [player guide](docs/guide.md): what you need, how to install, host,
join and play a chapter. HLA-MP never copies or ships any game files.

## What is in this repo

| Folder | What it is |
| --- | --- |
| `crates/` | The desktop app, in Rust: a cargo workspace (`Cargo.toml` is at the top of the repo). The `hlamp` launcher, the console link to the game, the session over Steam, the in-game check and the bots that test without a headset. See [crates/README.md](crates/README.md). |
| `addon/` | The in-game half, in Lua (VScript): the `hlamp` addon the app installs into the game. See [addon/README.md](addon/README.md). |
| `tools/` | Python helpers: the player bundle (`make_bundle.py`), map and route tools that make the addon's per-map tables and the routes for automated chapter runs, and small probes. See the [docs map](docs/README.md) for each one's page. |
| `docs/` | The [docs map](docs/README.md) (one line per part of the project, with its page), the player guide, pages on how each part works (`docs/systems/`), and, as history, earlier project plans (`docs/projects/`) and research notes (`docs/research/`). |
| `reference/kcom/` | Kiwi's Co-Op Mod, which HLA-MP is a rewrite of, kept unchanged as a reference. |

## Docs for developers

Start at the [docs map](docs/README.md): it lists every part of the project,
what it does, the paths it covers and the page that says how it works now.

## Building and testing

Install Rust with [rustup](https://rustup.rs), then from the top of the repo:

```
cargo test --workspace
```

or, the same tests with every test binary running at once (about 13 s
instead of about 55 s on a warm build; needs Python 3):

```
python tools/cargo_test_parallel.py
```

The project's one test command runs those Rust tests and then every Python
suite in `tools/` (`tools/test_*.py`), and is what every change is checked
with:

```
python tools/run_tests.py
```

No game, headset or network is needed. Building the app, the player bundle
and the checks that run the real game are described in
[crates/README.md](crates/README.md).

## History: where it comes from (KCOM)

HLA-MP started as a fork of [Kiwi's Co-Op Mod for Half-Life:
Alyx](https://github.com/TeamPopplio/KCOM) (KCOM) v3.1.0.0, by KiwifruitDev,
MIT licensed. KCOM no longer works with the current game. Its code is kept,
untouched, in [reference/kcom/](reference/kcom/) with its own README and
license, and [docs/research/kcom.md](docs/research/kcom.md) describes how it
works and what broke.

HLA-MP is a rewrite, not a patch: none of KCOM's C# runs here. What it took
from KCOM:

- The two-half shape: a Lua addon in the game that prints tagged lines and
  takes console commands, driven by a desktop app over the game's developer
  console (VConsole). No game patching.
- The VConsole protocol (`CMND` and `PRNT` packets on 127.0.0.1:29000), from
  KCOM's `VConsole.cs` and `StreamWatcher.cs`, with a codec fixed to read the
  full 16-bit length (`crates/vconsole`).
- Replaying buttons, triggers and puzzle outputs on every machine with
  `RedirectOutput` and `FireOutput`.
- Drawing other players as non-solid headset and glove models.

What it does differently: Steam lobbies and relays instead of direct IP and
port forwarding, a versioned protocol with strict framing, and the host
holding the shared world.

## License

MIT. See [LICENSE](LICENSE), which keeps KCOM's copyright notice next to
HLA-MP's. KCOM's own license and its third-party licenses are in
[reference/kcom/LICENSE.md](reference/kcom/LICENSE.md).
