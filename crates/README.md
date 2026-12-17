# crates: the HLA-MP desktop app (Rust)

covers: Cargo.toml, Cargo.lock, crates/README.md, tools/cargo_test_parallel.py, tools/test_cargo_test_parallel.py, tools/run_tests.py, tools/test_run_tests.py

The desktop half of HLA-MP is a cargo workspace. `Cargo.toml` at the top of
the repo lists the crates (each is a folder here) and the settings they
share; `Cargo.lock` pins the exact version of every dependency, so every
build and test run uses the same ones. Run every `cargo` command on this
page from the top of the repo.

This page is how to set up, build, test and run the crates. What each part
does and how it works is on its own page, linked below and from the map in
[docs/README.md](../docs/README.md).

## The workspace

`Cargo.toml` holds only the `[workspace]`: resolver 2, the member crates,
and the `[workspace.package]` settings each crate takes with
`version.workspace = true` and so on: version 0.1.0, edition 2021, license
MIT and `rust-version` 1.75. The two crates that use the `steamworks` crate
(`steam` and `steam-probe`) ask for Rust 1.80 instead, which that crate
needs. There is no `default-members`, so a plain `cargo build` or
`cargo test` at the top covers every crate.

| Crate (package) | What it is | Page |
| --- | --- | --- |
| `vconsole` | The link to the game's developer console (VConsole, TCP 127.0.0.1:29000): the packet codec and a threaded client that reconnects on its own. | [Console link](../docs/systems/console-link.md) |
| `fake-console` | A fake game console for tests that speaks the same protocol, replays scripted lines and records every command. | [Console link](../docs/systems/console-link.md) |
| `check` (`hlamp-check`) | The scripted in-game check: installs the addon, starts the game without VR, loads a map, checks poses and avatars and prints PASS or FAIL. Also reads and writes the addon's protocol for the other crates, and has the `entdump` example. | [In-game check](../docs/systems/check.md) |
| `bench` (`hlamp-bench`) | Measures what the game's console carries. | [Console measuring](../docs/systems/bench.md) |
| `net` (`hlamp-net`) | The players' session: protocol, slots, the `Transport` trait, the local transport, and the shared world. No Steam code. | [Session protocol](net/README.md); Shared world and Level changes (on the map) |
| `steam` (`hlamp-steam`) | The session over Steam: Steam Networking Messages, friends-only lobbies, join codes and invites. The Steam parts are behind the cargo feature `steam`. | [Steam](steam/README.md) |
| `steam-probe` (`hlamp-steam-probe`) | A one-off probe of using Half-Life: Alyx's Steam App ID. | [Steam](steam/README.md) |
| `app` (`hlamp`) | The app players run: the launcher window and command line, and the core that connects the game's console to the session. | [Launcher](../docs/systems/launcher.md), [App core](../docs/systems/app-core.md) |
| `bot` (`hlamp-bot`) | Fake players, the two-game pair check, and chapter runs from route files. | [Bots and chapter runs](../docs/systems/bots.md) |

How the crates depend on each other: `vconsole` and `net` depend on nothing
of ours; `fake-console` uses `vconsole`; `check` uses `vconsole` and `net`;
`bench` and `steam-probe` use `check`; `steam` uses `net`; `app` uses
`vconsole`, `net`, `check` and `steam`; `bot` uses `net`, `check` and `app`.
Outside crates are few: `steamworks` 0.13 (in `steam`, only with the
`steam` feature, and in `steam-probe`) and `windows-sys` 0.59 (the launcher
window, Windows only).

## Setting up

Install Rust with [rustup](https://rustup.rs). The GNU toolchain needs no
Visual Studio:

```
rustup-init.exe -y --default-host x86_64-pc-windows-gnu --profile minimal -c clippy -c rustfmt
```

The MSVC toolchain works too if the Visual Studio C++ build tools are
installed. Open a new terminal afterwards so `cargo` is on the PATH (or add
`%USERPROFILE%\.cargo\bin` to it).

## Building

```
cargo build --release                               # every crate, without Steam
cargo build --release -p hlamp --features steam     # the app as players get it
```

Programs land in `target\release\` (`hlamp.exe`, `hlamp-check.exe`,
`hlamp-bot.exe`, ...). The app's Steam support is the cargo feature `steam`,
off by default so building and testing need no Steam; a build with it needs
`steam_api64.dll` next to `hlamp.exe` (`cargo run` finds the one the
`steamworks` crate's build leaves). The launcher window is the default
feature `gui`: plain Win32 controls through `windows-sys`, which builds with
the GNU toolchain as it is.

`python tools/make_bundle.py` builds the folder and zip players download:
see [Player bundle](../docs/systems/bundle.md).

## Running the tests

```
cargo test
```

No game, headset or network is needed: everything runs against the fake
console on a free local port. A run takes a few seconds and ends with every
`test result:` line saying `ok`. `cargo test -p <package>` runs one crate's
tests. What is covered:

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
- `check/src/` (unit tests): the addon's tagged lines and pose commands
  (`protocol.rs`: POSE and AVATAR lines, broken ones refused, pose commands
  for 10 players within the console's 510-character and 62-argument limits),
  copying the addon in and out of a game folder (`addon.rs`), the game's
  launch options and command line, and starting and ending a process on the
  hidden desktop (`game.rs`); and that the Lua addon and the Rust side agree
  on the protocol and addon version (`lib.rs`).
- `check/tests/fake_game.rs` (integration tests): every step of the in-game
  check against a fake console playing the game, passing, and failing at the
  right step when the addon isn't mounted, no PONG comes, the addon speaks
  another protocol, the PONG names another map, the game has exited, or the
  main menu never comes; and the avatar check passing, and failing when
  avatars don't move, jump instead of gliding, stay after removal, a model
  isn't loaded, or hands are reported without VR.
- `steam/src/` (unit tests) and `steam/tests/session.rs`: join codes (round
  trips, forgiving reading, bad codes), the lobby data a joiner checks
  (missing, other version, no host), the App ID setting, and the Steam
  transport's handshake on an in-memory network (connect, packets in order,
  bye, peer ids not reused, strangers and stray messages ignored, lost
  unreliable packets, failed sessions), plus a full session (three players
  join, a pose is relayed, one leaves, the host goes away) over it.
- `net/tests/`, `app/tests/` and `bot/tests/`: the session, the shared world,
  level changes and the bots, each also over a simulated bad network; their
  pages say what they cover.
- Story cues: `net/src/cues.rs` (a cue plays once, a doubled one never, a
  lost one is made up by the next state, news keeps the wiring's delay
  whatever the clock, a late joiner skips old lines and scenes but keeps
  music and what stays set, and a joiner whose clock can't tell yet skips
  lines), `check/src/world.rs` (`WCUE` read, `hlamp_wcue` written) and
  `bot/src/route.rs` (the `near` and `same` route lines, and the story cue
  routes read).
- The desync repair: `net/src/digest.rs` (equal worlds give equal digests in
  any order; a changed field, a missed version or an entity a game shows
  otherwise marks exactly its bucket; what a client's game made by itself
  goes or stays), `net/tests/world.rs` (the digest reaches every client
  after the states it covers, a reply comes back to the host, and the repair
  reaches the asking client only, under a bad network), `app/src/desync.rs`
  (reading `WOBS` lines; doors, props, puzzles, buttons and enemies compared
  with their slack) and `app/src/world.rs` (a changed field found and
  repaired, a missed state asked for again, a lost prop made again and an
  entity the host has gone removed, a door on its way looked at again, three
  repairs at most, unknown entities removed or kept).
- `hlamp-check`'s tests also guard the addon's scripts: every
  `Convars:RegisterCommand` in `addon/hlamp/scripts/vscripts/*.lua` must use
  its own name, because a second registration silently replaces the first.

### All test binaries at once

`cargo test --workspace` runs its 25 test binaries (and the doc tests) one
after another; only the tests inside one binary run side by side. The slow
ones (`bot/tests/pair.rs` and `bot/tests/bots.rs` about 11 s each,
`app/src/lib.rs` 6 s, `app/tests/world.rs` and `two_apps.rs` 4 s) mostly
wait on timers, so running them together saves most of the time:

```
python tools/cargo_test_parallel.py
```

runs the same tests with every binary at once: about 13 s on a warm build
against about 55 s for `cargo test --workspace --no-fail-fast` (393 tests
either way, measured for HM-225 on a 12-thread PC). It builds the tests with
`cargo test --no-run`, starts each test binary from its package folder with
what cargo would set (`CARGO`, `CARGO_MANIFEST_DIR`, the build scripts' link
folders on `PATH`, which `steam-probe` needs for `steam_api64.dll`), and runs
`cargo test --doc` as one more job. It prints a line per binary as it ends,
the whole output of each that failed, and a `PASS`/`FAIL` total; the exit
code is 0 only when everything passed, so it stands in for
`cargo test --workspace --no-fail-fast` in the worker's and the reviewer's
checks. Cargo arguments pass through (`-p hlamp-bot` runs one crate), and
`--jobs N` caps how many binaries run at once (default: the number of CPUs).

To run a few named tests, or see one binary's output as it comes, use
`cargo test` itself. `python tools/test_cargo_test_parallel.py` tests how it
reads cargo's output and the result lines.

**Tests run side by side with every other binary's.** A test can't count on
having the machine to itself, so (HM-247, after the parallel runner made three
tests fail about one run in four):

- **A port that nothing listens on** is not "bind port 0, then drop the
  listener": the freed port can be handed straight to another test's server,
  which then answers. Hold it instead: keep a live loopback connection open and
  use its local port (`closed_port()` in `fake-console/tests/client.rs`).
- **Order over a network:** the host gives slots in the order the hellos
  arrive, and on a shaped network the second client's can arrive first. Read
  the slot a client got (`client.slot()`) instead of assuming it.
- **Shared Windows objects:** a test that starts a real process on a hidden
  desktop uses a desktop of its own (`own_desktop()` in `check/src/game.rs`),
  never the checks' `hlamp_check` one, which other tests and real quiet runs
  open and close at the same time.
- **Wait for the condition, not a fixed time** (HM-371): pump and check
  until what the test expects has happened, with a generous deadline (20 s or
  more), instead of sleeping 100 ms and hoping. Something sent unreliably
  (poses, prop motion) is sent again every few beats while waiting, as a game
  sends one every frame, rather than counting on one copy arriving
  (`exchange_poses` in `net/tests/session.rs`, "the client follows" in
  `app/tests/world.rs`). A short sleep after the wait is fine for "nothing
  else arrives" checks.

No binary needs to run on its own: the fixes are in the tests, not in
retries or a separate pass in the runner.

### The one test command

```
python tools/run_tests.py
```

is the project's test command: the board's `testCommand`, the run every
worker and reviewer does before a hand-back, and what runs before a push. It
runs `tools/cargo_test_parallel.py` (the whole workspace, the format check
included), then every Python suite in `tools/` whose name starts with
`test_` (the map tools' `test_mapkeys.py` and `test_routedraft.py`,
`test_cargo_test_parallel.py`, `test_run_tests.py`, and `test_wtrack.py`,
which runs the addon's track recorder in Lua through `lupa` and is skipped
without it), so a new suite there is
picked up without being listed. Every step runs even after one fails; it
ends with one line per step (`ok`/`FAIL` and seconds) and exits 0 only when
all passed. The whole run prints about 65 lines (one per test binary and
suite, plus the output of anything that failed) and takes about 15 s on a
warm build. `--jobs N` passes on to `cargo_test_parallel.py`.
`python tools/test_run_tests.py` tests it with a fake runner.

### Formatting and lints

Before a commit, format the workspace and commit the result with the round:

```
cargo fmt --all
cargo fmt --all --check
```

`cargo fmt --all --check` has to pass on what is committed; a round that
leaves it failing leaves the next worker unrelated changes. The whole
workspace is formatted, so `cargo fmt` only ever changes the files a round
touched. `cargo test --workspace` runs the format check too
(`check/tests/fmt.rs`) and fails naming the unformatted files; it is
skipped, with a printed note, only when rustfmt isn't installed. Also worth
running:

```
cargo clippy --all-targets
```

### Before handing back a round

The tests have to pass on what is committed, not on the working tree:

1. Run `git status` before and after the work. A modified file the round
   didn't touch is named in the round summary (what it is, who it seems to
   be from); it is never assumed to be the tester's and quietly left.
2. After committing, run the tests on a clean checkout of the commit, so
   nothing uncommitted can make them pass:

   ```
   git worktree add --detach <scratch>/hlamp-check HEAD
   cd <scratch>/hlamp-check
   cargo fmt --all --check
   CARGO_TARGET_DIR=<repo>/target/checkout python tools/cargo_test_parallel.py
   cd <repo> && git worktree remove --force <scratch>/hlamp-check
   ```

   (`cargo test --workspace --no-fail-fast` in place of the Python line runs
   the same tests one binary at a time.)

   A copy of the repo builds into its own target folder, never the one
   `cargo test` in `<repo>` uses: cargo can reuse a crate built from the
   copy, and anything that crate fixed at build time (`env!`) then names the
   copy, which is deleted afterwards. `target/checkout` is kept between
   checks, so only what changed is built again. The same goes for routes,
   checks or bots run from any other copy or scratch folder: give them their
   own `CARGO_TARGET_DIR`.

   Code that needs a file in the repo (the addon, `tools/`, a bot route)
   finds the repo with `hlamp_check::repo_root()`, which looks when the
   program runs, never with `env!("CARGO_MANIFEST_DIR")` alone.

   A fresh Windows checkout has CRLF line ends (`core.autocrlf`), so a test
   that reads repo files must not depend on `\n`.

## Running each crate

Each program runs with `cargo run --release -p <package> -- <arguments>`,
or from `target\release\` after a build. Those that start the game need
Half-Life: Alyx installed and Steam running and signed in. The details are
on each part's page.

### Using the client

`vconsole::Client::connect(Options::default())` connects to the game's
console (the game started with `-vconsole`, and no `vconsole2.exe` window
open). See [Console link](../docs/systems/console-link.md).

### Running the in-game check

`cargo run --release -p hlamp-check` installs the addon, starts the game
quietly without VR, loads a map and checks the addon answers, in about half
a minute. `hlamp-check mode watch` switches to a visible window. See
[In-game check](../docs/systems/check.md).

### The Steam probe

`cargo run --release -p hlamp-steam-probe` checks that our process can use
Half-Life: Alyx's Steam App ID under the signed-in account; ask the
account's owner first. See [Steam](steam/README.md).

### Measuring the console

`cargo run --release -p hlamp-bench > bench.txt` measures what the game's
console carries, in 3 to 4 minutes. See
[Console measuring](../docs/systems/bench.md).

### Dumping a map's entities

`cargo run -p hlamp-check --example entdump -- --script steps.txt --out DIR
--tag run1` dumps a map's entities through the addon, and
`tools/entcompare.py` compares dumps. See
[In-game check](../docs/systems/check.md).

### The launcher

`hlamp` with no arguments opens the launcher window (host or join, find the
game, install the addon, start it in VR); `hlamp launch` does the same
without clicking. See [Launcher](../docs/systems/launcher.md).

### Running the app

`hlamp host` and `hlamp join` bridge a game and a session over the local
transport, for testing on one PC. See
[App core](../docs/systems/app-core.md).

### Bots

`hlamp-bot join`, `check`, `pair`, `chapter` and `runs` add fake players,
run the one-game and two-game checks, and drive two games through a chapter
from a route file. See [Bots and chapter runs](../docs/systems/bots.md).

## History

- The desktop app was rewritten from KCOM in Rust under project P-1
  (`docs/projects/P-1.md`); this workspace is that rewrite.
- HM-68 formatted the whole workspace once, and HM-80 made `cargo test`
  check the formatting (`check/tests/fmt.rs`).
- HM-78: a copy of the repo built into the shared target folder left crates
  pointing at the deleted copy, so copies now use their own
  `CARGO_TARGET_DIR` and code finds the repo with
  `hlamp_check::repo_root()`.
- HM-61: a test that assumed `\n` line ends failed on a fresh Windows
  checkout.
- HM-63 registered a second console command under an existing name and
  broke `hlamp_whurt`, so the tests now refuse duplicate names.
- HM-40 (desync repair) and HM-51 (story cues) added the test groups named
  above.
- HM-225 (audit P-6, finding F-16): `cargo test --workspace` ran its test
  binaries one after another, most of the time spent waiting on timers;
  `tools/cargo_test_parallel.py` runs them all at once, about 13 s instead
  of 55 s.
- HM-226 (audit P-6, finding F-18): there was no one test command, so each
  worker and reviewer picked their own `cargo test` run (often one crate),
  and the map tools' Python tests ran only when someone remembered them.
  `tools/run_tests.py` runs the lot and is the board's `testCommand`.
- HM-141 moved each crate's long "how to run it" section from this page to
  its part's page (the Steam probe to [Steam](steam/README.md)), leaving a
  short pointer here under the same heading.

## License

MIT, keeping KCOM's credit: see `LICENSE` at the top of the repo and
`reference/kcom/LICENSE.md`.
