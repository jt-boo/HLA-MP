# Console measuring

covers: crates/bench/, addon/hlamp/scripts/vscripts/hlamp_bench.lua

## What it does

`hlamp-bench` measures how much the game's developer console carries, so
the app knows how many commands it can send and how many lines the addon
can print back. It starts Half-Life: Alyx hidden, loads the HLA-MP addon in a
map, runs the measurements and prints one row per measurement, then closes
the game and removes the addon from the game folder. The last line is
`DONE (Ns in all)` or `FAIL: ...`. A full run takes 3 to 4 minutes:

```
cargo run --release -p hlamp-bench > bench.txt
```

It measures five parts (`--only PART` runs one of them):

| Part | What it measures |
|------|------------------|
| `rates` | Commands sent, received and dropped: one per packet at rising rates (50 a second up to as fast as possible), bursts of 100 to 4,000 sent at once, and 5 to 100 commands joined with `;` in one packet. |
| `lines` | The longest line one command can be (payloads from 100 to 60,000 characters, finely around 488 to 500) and the most arguments it can take (8 to 200). |
| `poses` | Player poses (19 numbers each) for 1 to 10 players, sent as separate arguments, packed with commas in one argument, or one command per player joined with `;`, at rising rates. |
| `print` | How many lines a think function can print: 1 to 200 lines on each of 90 thinks, counting how many reach the tool. |
| `props` | What moving 30 props costs (`SetAbsOrigin`, with and without `SetAbsAngles`), for spawned `prop_dynamic` props and for physics props the map already has. |

The results, and what the app does with them (the pose line format, the pose
rate and the command budget), are written up in
[the modding research](../research/hla-modding.md), "Console throughput".
Re-run the tool after a game update that might change the console.

Options: `--game-dir DIR` (default `$HLAMP_GAME_DIR`, or Steam's default
install folder), `--port N` (VConsole port, default 29000), `--map MAP`
(default `a1_intro_world`), `--seconds N` (how long each rate step sends,
default 2), `--only PART`, and `--attach` (use a game already running with
`-vconsole`, and leave it running). It won't start a second game: with the
game already running and no `--attach`, it stops with `FAIL: setup`.

## How it works

**Setup is the in-game check's.** The tool copies the addon into the game
folder, starts the game hidden on the VConsole port, connects, and loads the
map through the same steps `hlamp-check` uses (the `hlamp-check` library's
`addon`, `game` and `check` modules; see [In-game check](check.md)). It always
runs hidden; the check's remembered watch mode doesn't apply. The VConsole
connection itself is the [Console link](console-link.md).

**The measuring script.** Once the map is in, the tool sends
`ent_create logic_script {targetname hlamp_bench vscripts hlamp_bench}`.
`hlamp_bench.lua` prints `HLAMP 1 BREADY clock=1|0` (whether this build's Lua
has `os.clock`) and registers its `hlamp_b_*` commands; the list is in
[the addon](../../addon/README.md), "The measuring script". Its lines are
tagged like the addon's (`HLAMP <protocol> <TAG> key=value ...`), with its
own protocol number 1. Its counters live in `HLAMP_BENCH`, which lands in the
script entity's own scope, not in `_G` (see
[Lua modules](../research/lua-modules.md)), so a second `ent_create` starts
with fresh counters. Nothing relies on them surviving: the tool sends
`ent_create` once, the script zeroes them when it loads, and every rate step
zeroes them again with `hlamp_b_reset`.

**A rate step** (`Bench::rate_phase`): zero the script's counters
(`hlamp_b_reset`, answered by `BRESET`), wait 200 ms and drain the console, then
send the step's packets at the asked rate. `due()` says how many packets
should be out by now; the tool sends up to that, reads what has arrived and
sleeps 1 ms. Every command carries a sequence number. When all are sent, it
asks for the counters (`hlamp_b_report`, answered by a `BENCH` line with
`count`, `values`, `badvalues` and so on) and reads warnings for another
300 ms. The row shows commands sent and received, the difference as dropped,
the `Command buffer full` warnings seen, the packet rate actually reached,
how long the game took to work through the queue after the last packet, and
for poses the numbers parsed and any command whose number count was wrong.

**Lines and arguments.** `hlamp_b_len <n> xxxx...` and
`hlamp_b_args <n> a a ...` each answer with how much arrived (`BLEN`,
`BARGS`). No answer means the game threw the command away; the tool then
prints the game's own lines (`game said: ...`), which name why.

**Printing.** `hlamp_b_print <per_think> <thinks>` prints numbered
`HLAMP 1 TICK n=...` lines from a think function that returns 0 (runs again
next think), then a `TICKEND` line with the game time, frames and Lua clock
the phase took. The tool counts the distinct `TICK` numbers that reached it.

**Moving props.** `hlamp_b_spawn` spawns 30 props near the player (or, with
model `map`, `hlamp_b_take` uses 30 already in the map) and answers with
`BSPAWN`. The tool prints what the game said about the new props, then times
`hlamp_b_move <id> <rounds> <angles>`, which moves every prop `rounds` times
in one call and answers with `BMOVED` (props still alive, and the Lua clock
time if there is one). Each timing is the median of 7 tries; a 0-round move
is the baseline, and the cost per round is the difference divided by the
rounds. If the game removed the props, the row says so instead.

The pure helpers in `crates/bench/src/lib.rs` (command text, pose numbers,
pacing, medians) have unit tests, run with `cargo test -p hlamp-bench`; the
parts that talk to the game run only against the real game.

## Limits

- **It needs the real game.** There is no fake for it: the measurements are
  of the engine's console, so they only mean something against Half-Life:
  Alyx itself. It runs on Windows with the game installed.
- **The numbers are from a hidden game without VR** (`-novr`, about 40 frames
  a second). The console's limits are per frame and per command, so a game
  drawing more frames a second takes more commands a second.
- **"As fast as possible" rows depend on frame timing.** A burst sent in one
  go lands in one or two frames; where a frame boundary falls changes how
  many arrive.
- **It takes over the game.** It can't run while the game is running, unless
  `--attach` is used, and it leaves the measuring script's commands
  registered in an attached game.
- **Prop models must be loaded in the map.** Props spawned with a model the
  map doesn't use print errors, physics ones are removed, and the game
  writes a crash file to Steam's dumps folder ("SetModel to nonresident
  asset") while it keeps running. The `props` part used to spawn such a
  model on purpose; it no longer does (HM-373), so a full run leaves no
  crash file.

## Where it lives

```
crates/bench/Cargo.toml          the hlamp-bench crate (library and binary)
crates/bench/src/lib.rs          command text, pacing, medians, rows, and
                                 Bench: talks to the measuring script
crates/bench/src/main.rs         options, setup, the five parts, closing the game
addon/hlamp/scripts/vscripts/hlamp_bench.lua
                                 the measuring script (only for hlamp-bench)
```

It uses `vconsole` (the [Console link](console-link.md)) and `hlamp-check`
([In-game check](check.md)). The crate list is in
[crates/README.md](../../crates/README.md).

## Decisions

- **Measure before choosing the line format.** The app's pose format and
  rate were picked from these numbers, not guessed (HM-12): the research's
  "Console throughput" has the findings and the recommendation.
- **Count in the game, not from the console's echo.** The script counts what
  actually ran, so a dropped command shows up as a missing count, whether
  the game warned about it or not (past 62 arguments it doesn't).
- **Sequence numbers and a report after each step,** so every step starts
  from zero and leftovers from the step before can't be counted twice.
- **A baseline move with 0 rounds,** so the cost of sending a command and
  reading its answer is taken out of the props' cost.
- **Reuse the in-game check's setup** rather than a second way of starting
  the game, so both tools install the addon and load a map the same way.

## History

- HM-12 (2026-12-10): `hlamp-bench` and `hlamp_bench.lua` were added to
  measure console throughput; the results went into the modding research.
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-151 (2026-12-13): this page was written as the Console measuring page
  of the living docs.
