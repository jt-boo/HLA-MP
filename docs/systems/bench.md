# Console measuring

covers: crates/bench/, addon/hlamp/scripts/vscripts/hlamp_bench.lua

> This page starts from the sections that were moved here from
> [Workspace and building](../../crates/README.md); it doesn't cover the whole
> part yet.

## Measuring the console (`bench`)

`hlamp-bench` measured, for HM-12, how much the game's console carries before
it drops commands, so the pose rate and line format are based on numbers. It
starts the game the same quiet way as `hlamp-check` (always quiet: no window,
no sound, no focus; it ignores watch mode), loads `a1_intro_world` with the
addon, starts the measuring script `hlamp_bench.lua` from the addon
(`addon/README.md`) and prints one row per measurement, then closes the game
and removes the addon. A run takes about 3-4 minutes.

```
cargo run --release -p hlamp-bench > bench.txt
cargo run --release -p hlamp-bench -- --attach   # a game already running with -vconsole
```

Options: `--game-dir DIR`, `--port N`, `--map MAP`, `--seconds N` (how long
each rate step sends, default 2). The last line is `DONE` or `FAIL`. The
numbers and what they mean are in `docs/research/hla-modding.md`, "Console
throughput".
