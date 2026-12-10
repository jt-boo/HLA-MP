# addon/: the in-game half of HLA-MP (Lua, VScript)

`addon/hlamp/` is a Half-Life: Alyx addon. It runs inside the game as VScript
(Lua), reports to the desktop app with tagged console lines and takes orders
through console commands. The desktop app (`hlamp/`, Rust) talks to it over
VConsole. See `docs/projects/P-1.md` for the plan.

```
addon/hlamp/addoninfo.txt                     name and version
addon/hlamp/scripts/vscripts/hlamp_main.lua   the script
addon/hlamp/scripts/vscripts/hlamp_bench.lua  a measuring script, only for hlamp-bench
```

## Loading it

No Workshop Tools are needed for a script-only addon
(`docs/research/testing-without-vr.md`, section 4):

1. Copy `addon/hlamp` to `<game folder>\game\hlvr_addons\hlamp`
   (`hlamp-check` does this for you, and removes it afterwards).
2. With the game at the main menu, over VConsole:
   ```
   addon_enable hlamp
   addon_play a1_intro_world
   ```
   and wait for `Player ... has joined the game`.
3. Start the script:
   ```
   ent_create logic_script {targetname hlamp_main vscripts hlamp_main}
   ```

Running step 3 again is harmless: the game prints
`RegisterCommand replacing command already registered: hlamp_ping` and the
new copy answers.

## Tagged lines (protocol 1)

Every line meant for the desktop app looks like

```
HLAMP <protocol> <TAG> key=value key=value ...
```

- `<protocol>` is `HLAMP_PROTOCOL` in `hlamp_main.lua`, now `1`. The Rust side
  (`hlamp/check/src/protocol.rs`, `PROTOCOL`) must match; a `cargo test`
  checks that they do. Change both together when the format changes.
- `<TAG>` is upper case.
- Values never contain spaces or `=` (the addon turns them into `_`), are at
  most 64 characters, and an empty value is printed as `_`.

| Line | When |
| --- | --- |
| `HLAMP 1 HELLO version=<addon version> map=<map>` | The script has started. `version` is `HLAMP_VERSION`, which matches `addonversion` in `addoninfo.txt` (a test checks this too). |
| `HLAMP 1 PONG id=<id> map=<map>` | Answer to the console command `hlamp_ping <id>`. |

## Console commands

| Command | Does |
| --- | --- |
| `hlamp_ping <id>` | Prints `HLAMP 1 PONG id=<id> map=<map>`. Used by `hlamp-check` to prove the addon is loaded and answering. |

## The measuring script (`hlamp_bench.lua`)

Not part of normal play: `hlamp-bench` (HM-12) starts it with
`ent_create logic_script {targetname hlamp_bench vscripts hlamp_bench}` to
measure the console. It prints `HLAMP 1 BREADY` and registers `hlamp_b_*`
commands: `hlamp_b <seq>` (count one command), `hlamp_b_poses` and
`hlamp_b_packed` (count pose numbers sent as separate arguments or packed with
commas in one), `hlamp_b_len` and `hlamp_b_args` (report how much of a long
line or how many arguments arrived), `hlamp_b_print` (print numbered `TICK`
lines from a think function), `hlamp_b_spawn` and `hlamp_b_move` (spawn props
and move them), `hlamp_b_reset` and `hlamp_b_report` (zero and print the
counters as a `BENCH` line). The results are in
`docs/research/hla-modding.md`, "Console throughput".

## License

MIT, keeping KCOM's credit: see `LICENSE.md` at the repo root. No game files
are copied into this folder.
