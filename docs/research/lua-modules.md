# Loading the addon's Lua from several files

history: see docs/projects/P-5.md

Research for P-5 m1 (`docs/projects/P-5.md`, "Approach" step 1 and
"Risks"), ticket HM-170. It answers how `hlamp_main.lua` can load its code
from several files in the game, so the script can be split into modules.

**Answer: load each module with `DoIncludeScript("name", scope)`, where
`scope` is `hlamp_main`'s own scope (`getfenv(1)` in its main chunk).** It
runs the file every time, into the script entity's scope, so a module sees
`thisEntity`, `HLAMP` and the names `hlamp_main` set, can set thinks and
define `Precache`, and each file has its own 200-locals limit. `require` is
cached for the whole map and runs in the global table, where neither
`thisEntity` nor `HLAMP` is visible.

One finding changes P-5's plan: **`HLAMP` does not survive a second
`ent_create`.** Globals a script sets land in its entity's scope, not in the
global table, so a second `ent_create logic_script ... vscripts hlamp_main`
starts with an empty `HLAMP` (shown below for both the probe and the real
addon). The comment above `HLAMP = HLAMP or {}` in `hlamp_main.lua` and
P-5's "Shared state stays in `HLAMP`... survives a second `ent_create`" were
wrong. One shared state table across modules still works (every module
included into the same scope sees the same `HLAMP`); keeping state across a
restart would need `rawset(_G, ...)`, which survives `ent_create` but not a
map change.

## How it was measured

Every run was a quiet game (no window, no sound, on a hidden desktop),
started by `cargo run -p hlamp-check --example entdump -- --script STEPS
--out DIR --tag NAME --quiet` ([In-game check](../systems/check.md),
"Dumping a map's entities"), on 2026-12-13. The script loaded
`a1_intro_world`, sent `ent_create logic_script {targetname hlprobe vscripts
hlamp_probe_mod}`, sent it again, then loaded `a1_intro_world_2` and sent it
once more. A third run sent it twice with the same targetname, and a fourth
started the real addon twice (`start`, `hlamp_add 0 probe`, `hlamp_dump`,
`start`, `hlamp_dump`). Raw console logs stay in the board's `.board/tmp/`,
outside the repo.

The probe files were written into `addon/hlamp/scripts/vscripts/` by a
small generator for the runs and removed afterwards (not committed):

| File | What it holds |
| --- | --- |
| `hlamp_probe_mod.lua` | The entity script: 180 top-level locals, then each test below, printing `HLPROBE ...` lines. Counters it keeps across runs use `rawset(_G, ...)`. |
| `hlamp_probe_a.lua` | 180 top-level locals; prints its run count, its environment, `thisEntity`, `HLAMP` and `Precache`; sets a think through `HLAMP.probe_entity` when it can see it. |
| `hlamp_probe_b.lua` | Defines `ProbeBFunc` and `Precache`, has one top-level local, and sets a think on `thisEntity`. |
| `hlamp_probe_c.lua` | Prints its environment and defines `ProbeCFunc`. |
| `hlamp_probe_syntax.lua`, `hlamp_probe_rt.lua`, `hlamp_probe_over.lua` | A syntax error, a run-time error (indexing nil) and 205 top-level locals. |
| `hlamp_probe_raw.lua`, `hlamp_probe_raw2.lua` | Entity scripts that `require` the run-time and syntax error files without `pcall`. |
| `hlamp_probe_big01.lua` to `big15` | 15 files of 1,001 lines each: 100 top-level locals and about 180 functions put on `HLAMP or {}`. |

The build's Lua is `Lua 5.1` (no LuaJIT), and it has no wall clock: `os` is
nil, and `Plat_FloatTime` and `GetSystemTime` don't exist. The only
time-like globals are `Time`, `FrameTime`, `LocalTime` (whole seconds),
`TimeOfDay` and `ScriptDebugTextTime`. `Time()` doesn't move inside one
script run. Load times below therefore come from the console log's own
timestamps (0.1 s steps) over many loads.

## Answers

| Question | Answer | Console lines that show it |
| --- | --- | --- |
| Where does an entity script run? | In its own scope (a table, not `_G`). `thisEntity` is there, not in `_G`; a global it assigns lands in the scope. | `HLPROBE scope env_is_G=false thisEntity=table: 0x001ae088 thisEntity_in_G=false` / `HLPROBE global_assign in_G=false in_scope=true` |
| Does `HLAMP` survive a second `ent_create`? | **No**, not even with the same targetname: the new entity has a new scope. Values put in `_G` with `rawset` do survive. | Run 2: `HLPROBE HLAMP_before visible=nil in_G=nil G_table_runs=1`. The real addon: `HLAMP 3 AVATAR slot=0 name=probe ok=1 ...` / `HLAMP 3 DUMP count=1`, then after the second start `CScriptConvarAccessor::RegisterCommand replacing command already registered: hlamp_dump` / `HLAMP 3 HELLO version=0.9.0 map=a1_intro_world` / `HLAMP 3 DUMP count=0` |
| Does anything survive a map change? | No: the game starts a new script VM, so `_G`, `package.loaded` and every scope start empty. | `Initializing script VM...` on the new map, then `HLPROBE main run=1 map=a1_intro_world_2 ...` / `HLPROBE a_cached_at_start=false` / `HLPROBE HLAMP_before visible=nil in_G=nil G_table_runs=nil` |
| Does `require("name")` run the file again? | Once per map: a second `require` in the same run and on a second `ent_create` returns the cached value without running it. After a map change it runs again (new VM). | `HLPROBE a run=1 ...` / `HLPROBE require#1 ok=true ret=a1` / `HLPROBE require#2 ok=true ret=a1`; second `ent_create`: `HLPROBE a_cached_at_start=true` / `HLPROBE require#1 ok=true ret=a2` (no `a run=` line) |
| Does `package.loaded["name"] = nil` first make it run again? | Yes. | `HLPROBE a run=2 ...` / `HLPROBE require#3_after_clear ok=true ret=a2` |
| Does a required file see `HLAMP` and the entity scope? | No. It runs in `_G`: `thisEntity`, `HLAMP` (which lives in the scope), `Precache` and the main file's locals are all nil, and functions it defines go into `_G`. It could only reach the entity if it were handed it. | `HLPROBE a run=1 a_locals=180+ env_is_G=true env_is_main_scope=false thisEntity=nil HLAMP.probe_main=nil main_local_say=nil Precache=nil` / `HLPROBE a: ProbeAFunc in_G=true` |
| Do `DoIncludeScript` and `IncludeScript` exist? | `DoIncludeScript` does; `IncludeScript` is nil in Lua (the name is only a string in `server.dll`). `loadfile` and `dofile` exist too. | `HLPROBE api DoIncludeScript=function IncludeScript=nil require=function package=table loadfile=function dofile=function os=nil ...` |
| Does `DoIncludeScript(name, scope)` run the file every time? | Yes, every call, also on a second `ent_create`; it returns `true`. | `HLPROBE b run=1 ...` / `HLPROBE DoIncludeScript(b,scope) ok=true ret=true` / `HLPROBE b run=2 ...` / `HLPROBE DoIncludeScript(b,scope)#2 ok=true ret=true`; second `ent_create`: `HLPROBE b run=3 ...` |
| Into which scope? | The scope passed: with the entity's scope the file sees `thisEntity`, `HLAMP` and globals the main file set, and the functions it defines land in that scope, not `_G`. With `nil` it runs in `_G`. | `HLPROBE b run=1 env_is_G=false env_is_main_scope=true thisEntity=table: 0x001ae088 HLAMP.probe_main=1 main_local_say=nil` / `HLPROBE after DoIncludeScript: ProbeBFunc in_scope=true in_G=false Precache_in_scope=function`; `HLPROBE c env_is_G=true env_is_main_scope=false thisEntity=nil` / `HLPROBE after DoIncludeScript nil: ProbeCFunc in_scope=false in_G=true` |
| Can an included file reach `Precache` and the think? | Yes. A `Precache` defined in an included file is called by the game, and a think it sets on `thisEntity` runs. A file reached through `HLAMP.probe_entity` can set one too. | `HLPROBE Precache defined in b was called` / `HLPROBE think from b (thisEntity) ran` / `HLPROBE think from a (via HLAMP.probe_entity) ran` (a included into the scope) |
| Are top-level locals shared between files? | No: each file's locals are its own; the main file doesn't see `b`'s, nor `b` the main file's. Helpers must be handed across through `HLAMP` (`S`) or scope globals. | `HLPROBE after DoIncludeScript: ... b_local_seen_by_main=nil` / `HLPROBE b run=1 ... main_local_say=nil` |
| Does each file get its own 200-locals limit? | Yes. A file with 180 top-level locals loads (by `require` and by `DoIncludeScript`) from a main file that has 180 of its own; a file with 205 fails to compile. | `HLPROBE main run=1 ... main_locals=180+` / `HLPROBE a run=3 a_locals=180+ env_is_G=false env_is_main_scope=true ...` / `HLPROBE DoIncludeScript(a,scope) ok=true ret=true`; `scripts\vscripts\hlamp_probe_over.lua:201: main function has more than 200 local variables` |
| How long does loading 15 files of about 1,000 lines take? | About 0.55 ms a file either way, so about 8 ms for 15, once per start. 1,500 loads (100 passes of 15) took 0.8 to 0.9 s with `require` (cleared each time) and 0.8 s with `DoIncludeScript`, in both runs. | `[23.1s] HLPROBE big start` / `[24.0s] HLPROBE big require 100 passes x15` / `[24.8s] HLPROBE big DoIncludeScript 100 passes x15`; again `[27.8s]` / `[28.6s]` / `[29.4s]` |
| What does a syntax error in a loaded file look like? | `DoIncludeScript` prints the game's own error and raises `Failed to include script "<name>"`, which `pcall` catches. `require` raises a confusing `module '<name>' not found:` with the real error at the end. | `Script load error for script` / ` @<game>\hlvr_addons\hlamp\scripts\vscripts\hlamp_probe_syntax.lua:` / `...hlamp_probe_syntax.lua:2: unexpected symbol near '='` / `LoadAndCompileScriptFile: Failed to compile script file "scripts/vscripts/hlamp_probe_syntax.lua"` / `HLPROBE DoIncludeScript(syntax) ok=false ret=Failed to include script "hlamp_probe_syntax"` |
| What does a run-time error look like? | The game prints `Script Runtime Error:`, a traceback and `Error running script named <name>`; `DoIncludeScript` then raises `Failed to include script "<name>"`. Lines the file ran before the error stay done. Through `require` the error message comes back as is, but a second `require` of the same failed file in that VM says `loop or previous error loading module` until `package.loaded` is cleared. Without `pcall` the error stops the calling script. | `HLPROBE runtime file started` / `Script Runtime Error: ...hlamp_probe_rt.lua:3: attempt to index local 't' (a nil value)` / `...hlamp_probe_mod.lua:246: in main chunk` / `Error running script named hlamp_probe_rt` / `HLPROBE DoIncludeScript(runtime) ok=false ret=Failed to include script "hlamp_probe_rt"`; `HLPROBE require(runtime) ok=false ret=loop or previous error loading module 'hlamp_probe_rt'`; without `pcall`: `Error running script named hlamp_probe_raw` and no `after require` line |
| And a missing file? | `DoIncludeScript` prints `Script not found (...)` and returns `false` without raising. | `Script not found (scripts/vscripts/hlamp_probe_nosuch)` / `HLPROBE DoIncludeScript(missing) ok=true ret=false` |
| Can the main script report a failed module as a tagged line? | Yes: wrap the call in `pcall` and treat anything but `ok` with `true` as a failure (the error text for a raise, "not found" for `false`), then `emit` an `ERROR` line. The game's own lines above still name the file and line. | The `ok=false ret=Failed to include script ...` and `ok=true ret=false` lines above |

(`<game>` stands for the game's install folder in the quoted path.)

## What P-5 should use

`DoIncludeScript(name, scope)` from `hlamp_main.lua`, with the scope taken
once in its main chunk. This is how the split was built (HM-174 to HM-181;
the sketch below is the code as it now is, shortened):

```lua
S.SCOPE = getfenv(1)
S.include = function(name)
    local ok, res = pcall(DoIncludeScript, name, S.SCOPE)
    if not ok or res ~= true then
        S.emit("ERROR", { { "where", "module" }, { "name", name },
            { "what", ok and "not found" or tostring(res) } })
    end
end
S.include("hlamp_core")
S.include("hlamp_players")
-- ... then the think starts, then hlamp_commands and the systems,
-- ending with S.include("hlamp_items")
```

The loader and the list live in `S` (`S.SCOPE`, `S.include`) rather than in
main-chunk locals, and the real one prints a bare
`HLAMP <protocol> ERROR where=module name=<name>` when `hlamp_core` (which
holds `emit`) is the module that failed. The modules as built are listed in
[The addon](../../addon/README.md), "Modules".

Why:
- **It re-runs every module on every start,** which P-5 needs (state such
  as `S.holdUntil = Time() + HOLD` and command registration are set at load
  time). `require` would run a module once per map unless every module's
  `package.loaded` entry were cleared first.
- **Modules share one `HLAMP`** without any change to how it is made: it is
  a global of the entity's scope, and every module included into that scope
  sees the same table, as `local S = HLAMP` in each module.
- **Modules see `thisEntity`, can set thinks and could define `Precache`**,
  so the think and `Precache` can stay in `hlamp_main.lua` or move, as the
  split needs. Through `require` they would have to be handed the entity.
- **Each file has its own 200-locals limit**, as the split needs, and the
  locals of one file aren't visible in another, so each module takes the
  helpers it uses from `S` (`local emit = S.emit`), as P-5's approach says.
- **Errors are clearer**: the game names the file and line, and the main
  script can print one `ERROR` line per failed module.
- Loading costs about 0.55 ms per 1,000 lines, the same either way: about
  8 ms for the whole addon once per start, inside a frame or so, and never
  during play.

Notes for the split:
- Modules load in order, and a module that calls another's function at load
  time must come after it, as P-5's "Order" risk says.
- `hlamp_storycues.lua` returns a table and is loaded with `require`; it
  can stay that way (it holds data only, and being cached is fine).
- A restart (`ent_create` again) starts from an empty `HLAMP`, as it already
  does today. Whether the addon should keep its state across a restart is a
  separate question from the split; the split only has to keep today's
  behaviour.
