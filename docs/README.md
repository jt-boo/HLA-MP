# HLA-MP docs: the map

HLA-MP lets several players play the Half-Life: Alyx campaign together. It has
two halves: a desktop app in Rust (`crates/`) that runs the session between
players, and an addon in Lua (`addon/`) that runs inside each player's game and
talks to the app over the game's developer console.

Read this map first. Each line below is one part of the project: its page, what
it is, and the paths it covers. Pages under `systems/` say how a part works now.

## Using HLA-MP

- [Project overview](../README.md): what HLA-MP is, where it stands and how the repository is laid out. covers: `README.md`
- [Player guide](guide.md): how a player installs HLA-MP, hosts or joins a game and plays a chapter, what is shared and what goes wrong. covers: `docs/guide.md`

## The desktop app (Rust)

- [Workspace and building](../crates/README.md): the cargo workspace, how to build, test and run every crate, and the developer workflows. covers: `Cargo.toml`, `Cargo.lock`, `crates/README.md`, `tools/cargo_test_parallel.py`, `tools/test_cargo_test_parallel.py`, `tools/run_tests.py`, `tools/test_run_tests.py`
- [Console link](systems/console-link.md): the link to the game's developer console (VConsole over TCP), its packet codec and reconnecting client, and the fake console tests use. covers: `crates/vconsole/`, `crates/fake-console/`, `tools/vconsole_probe.py`
- [Session protocol](../crates/net/README.md): the players' session: hello and versions, slots, joining and leaving, poses, the messages, the transport trait, the local transport and simulated network conditions. covers: `crates/net/Cargo.toml`, `crates/net/src/lib.rs`, `crates/net/src/msg.rs`, `crates/net/src/host.rs`, `crates/net/src/client.rs`, `crates/net/src/transport.rs`, `crates/net/src/local.rs`, `crates/net/src/conditions.rs`, `crates/net/tests/session.rs`
- [Steam](../crates/steam/README.md): the session over Steam: the Steam Networking Messages transport, friends-only lobbies, join codes and invites, and the one-off Steam probe. covers: `crates/steam/`, `crates/steam-probe/`
- [Launcher](systems/launcher.md): the window players use to host or join, find the game, install or update the addon and start the game in VR, plus the app's command line. covers: `crates/app/Cargo.toml`, `crates/app/src/main.rs`, `crates/app/src/cli.rs`, `crates/app/src/launcher.rs`, `crates/app/src/window.rs`, `crates/app/src/setup.rs`, `crates/app/src/cmdport.rs`, `tools/game_cmd.py`, `tools/test_game_cmd.py`
- [App core](systems/app-core.md): connects the local game's console to the session, sends this player's head and hands and draws everyone else as avatars. covers: `crates/app/src/lib.rs`, `crates/app/src/app.rs`, `crates/app/tests/players.rs`, `crates/app/tests/two_apps.rs`
- [Shared world](systems/shared-world.md): how props, enemies, doors, puzzles, resin and story cues are kept the same in every player's game: the host's copy, matching entities, and the desync digest. covers: `crates/net/src/world.rs`, `crates/net/src/props.rs`, `crates/net/src/enemies.rs`, `crates/net/src/cues.rs`, `crates/net/src/matching.rs`, `crates/net/src/resin.rs`, `crates/net/src/digest.rs`, `crates/net/tests/world.rs`, `crates/app/src/world.rs`, `crates/app/src/desync.rs`, `crates/app/tests/world.rs`
- [Level changes](systems/levels.md): how every player's game follows the host from map to map, and a joining player loads the host's map. covers: `crates/app/src/levels.rs`, `crates/app/tests/levels.rs`

## The addon (Lua, in the game)

- [The addon](../addon/README.md): the in-game half: the tagged lines it prints, the console commands it takes, the shared world in the game, and the research probes. covers: `addon/`

## Testing and measuring

- [In-game check](systems/check.md): the scripted check that installs the addon, starts the game without VR, loads a map and checks poses and avatars; also reads the addon's protocol and dumps entities. covers: `crates/check/`, `tools/entcompare.py`
- [Console measuring](systems/bench.md): measures what the game's console carries: commands per second, bursts, line length, lines per think and the cost of moving props. covers: `crates/bench/`, `addon/hlamp/scripts/vscripts/hlamp_bench.lua`
- [Bots and chapter runs](systems/bots.md): fake players, the two-game pair check, and driving two games through a chapter from a route file, with recorded runs. covers: `crates/bot/`, `tools/close_instance_lock.py`

## Tools

- [Map tools](systems/map-tools.md): Python tools that read the game's maps and models to draft routes and make the addon's per-map tables (map keys, story cues, random logic, campaign overview, the campaign inventory). covers: `tools/entlump.py`, `tools/mapkeys.py`, `tools/test_mapkeys.py`, `tools/routedraft.py`, `tools/test_routedraft.py`, `tools/storycues.py`, `tools/randomlogic.py`, `tools/campaign.py`, `tools/modelseqs.py`, `tools/inventory.py`, `tools/test_inventory.py`
- [Player bundle](systems/bundle.md): builds the folder and zip players download: the release program with Steam and the addon. covers: `tools/make_bundle.py`

## Not covered

These tracked files belong to no part, on purpose:

- `docs/research/` - research notes and run logs from earlier tickets: history, not how things work now.
- `docs/projects/` - design docs of earlier projects: history, not how things work now.
- `docs/audits/` - reports of the board's audit projects (what was looked at, the findings and their fixes, numbers before and after): history, not how things work now.
- `reference/kcom/` - another project's code, kept only to read from; HLA-MP doesn't build or run it.
- `.github/` - GitHub issue templates and funding links, not part of the program.
- `LICENSE` - the license text.
- `.gitignore` - git settings.
- `.gitattributes` - git settings.
