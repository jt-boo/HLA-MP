# In-game check

covers: crates/check/, tools/entcompare.py

## What it does

`hlamp-check` runs the real game once, end to end, with no headset: it copies
the addon into the game, starts Half-Life: Alyx without VR, loads a map with
the addon, pings it, checks that the player's pose line comes and that other
players' avatars can be added, moved and removed, then closes the game and
takes the addon out again. The last line says `PASS` or `FAIL: <step>: <why>`.

It needs Half-Life: Alyx installed and Steam running and signed in; no
headset, no SteamVR and no Workshop Tools. The game must not be running
already (close it first). From the top of the repo:

```
cargo run --release -p hlamp-check
```

or build once (`cargo build --release -p hlamp-check`) and run
`target\release\hlamp-check.exe`. It takes about 25 to 30 seconds and prints:

```
hlamp-check: addon copied to <game folder>\game\hlvr_addons\hlamp
hlamp-check: started the game (quiet: no window, no sound), process 28548
hlamp-check: connected to the game's console
hlamp-check: main menu is up
hlamp-check: addon enabled
hlamp-check: map a1_intro_world loaded with the addon
hlamp-check: addon 0.2.0 said hello
hlamp-check: pong 979780 from a1_intro_world in 34 ms
hlamp-check: local pose line: head at -256.31,1984.00,-1833.93,0.00,90.00,0.00 (no VR, no hands)
hlamp-check: added avatars in slots 0 and 2
hlamp-check: sent 15 pose updates to both
hlamp-check: both avatars are where they were sent (within 0.00 units)
hlamp-check: a 100-unit step glides: 0.00 units in the first frame, there after 600 ms
hlamp-check: removed slot 2; slot 0 is still there
hlamp-check: closed the game
hlamp-check: addon removed from the game folder
PASS: addon 0.2.0 answered ping 979780 on a1_intro_world in 34 ms; pose line seen, 2 avatars moved by 15 updates and found within 0.00 units, one removed (25s in all)
```

The exit code is 0 on `PASS`, 1 on `FAIL`, and 2 for a usage or setup
problem (the game already running, the addon can't be copied, the game can't
be started).

**It stays out of the way.** By default the game plays no sound, shows no
window and never takes the keyboard focus, so the PC can be used normally
while it runs. **Watch mode** shows the game instead (see below).

The crate is also a library the other programs share (`hlamp_check`): the
[App core](app-core.md), the [launcher](launcher.md),
[Console measuring](bench.md), the [bots](bots.md) and the
[Steam probe](../../crates/steam/README.md) use it to find the repo and the
addon, copy the addon in, start and place the game, and read and write the
addon's console lines.

### Options

`--help` lists them.

| Option | Does |
| --- | --- |
| `--game-dir DIR` | The game folder. Default: `HLAMP_GAME_DIR`, else Steam's default `C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx`. |
| `--addon DIR` | Test another copy of the addon (default `addon/hlamp` in this repo). |
| `--map NAME` | The map to load (default `a1_intro_world`). |
| `--port N` | VConsole port (default 29000). |
| `--show` | Watch this run (window and sound), whatever the remembered mode. Also `--watch`. |
| `--quiet` | Keep this run hidden, whatever the remembered mode. |
| `--copy I/N` | This is copy I of N copies of the game in one test: sets its place in the window layout and mutes all but copy 1 (watch mode only); with N above 1 the copies also share the addon (see below). Default `1/1`. |
| `--attach` | Use a game already running with `-vconsole` instead of starting one; it is left running. |
| `--keep-addon` | Leave the addon in the game folder afterwards. |
| `--ping-only` | Stop after the ping (skip the pose and avatar check). |

### Watch mode

Watch mode is a remembered switch: every later run of `hlamp-check` and
`hlamp-steam-probe` (and the other tools that start the game) follows it
until it is turned off again. Quiet stays the default.

```
hlamp-check mode watch   # show the game in tests from now on
hlamp-check mode quiet   # back to hidden (the default)
hlamp-check mode         # say which is on
```

(With `cargo run`: `cargo run --release -p hlamp-check -- mode watch`.) When a
player tells Claude "let me watch" or "go quiet", this is the command to run.
The choice is kept in `%LOCALAPPDATA%\hlamp\view.txt`, outside the repo
(`HLAMP_VIEW_FILE` names another file; a missing or unreadable file means
quiet).

In watch mode:
- the game opens in a normal window, on the normal desktop, and is moved into
  place as soon as its window appears; it plays sound;
- when a test runs several copies of the game (host and client), each is
  started with `--copy I/N` (`--copy 1/2`, `--copy 2/2`). The windows are
  laid out side by side on the main screen (a grid for more than two), so all
  can be seen at once, and only copy 1 has sound;
- the game ignores the tester's mouse and keyboard, so a test that moves
  players isn't disturbed while the tester uses the PC. The windows are still
  normal windows the tester can click or pick from the taskbar. For 15 s
  after its window appears, the tool gives the focus back to the window that
  had it; in a test run each copy held the focus for about 4 s as it started,
  then let go.

### Dumping a map's entities (`entdump`)

A research tool, kept as an example of the crate. It starts the game the way
`hlamp-check` does (quiet, or the saved watch mode with input blocked), then
runs a small script of steps over the console: `map NAME`, `start` (the
addon), `dump LABEL` (the addon's `hlamp_entdump`, one line per entity),
`wait SECONDS`, `cmd TEXT`, `expect SECONDS TEXT` (noted, never fails the run)
and `ping`. With `--copies 2` a second copy starts while the first still runs
and runs the same script. It writes `<tag>-<copy>-<label>.ent` per dump and
`<tag>-<copy>.log` with every console line.

```
cargo run -p hlamp-check --example entdump -- --script steps.txt --out DIR --tag run1 [--copies 2] [--quiet]
python tools/entcompare.py same A.ent B.ent
```

`tools/entcompare.py` compares the dumps (standard library only):

| Command | Says |
| --- | --- |
| `same A B` | Two dumps of the same map, matched by entity index: how many hold the same class, name, model and parent, and how far places differ. |
| `change A B` | What changed in one game from A to B: spawned, removed, moved. |
| `spawned LOAD_A SPAWNED_A LOAD_B SPAWNED_B` | Entities that appeared between the two dumps of each run: same indices, classes and places in both runs? |
| `order A B` | Matched by class, name and their count in index and walk order: an id that survives different indices. |
| `match A B` | The id scheme the world sync uses: class and name, nearest place within 16 units. Counts matches, close calls and leftovers. |
| `keys A` | How unique other id candidates are in one dump. |
| `counts A` | Entities per class and per kind. |

The console log can show the Steam name and home folder, so `DIR` belongs
outside the repo (the board's `.board/tmp/`). What the dumps showed is in
[the chapter research](../research/chapter.md).

## How it works

`main.rs` puts the pieces together for one run:

1. **Setup.** Unless `--attach`, it refuses to start when `hlvr.exe` is
   already running (`tasklist`), except for a later copy of a multi-copy
   test.
2. **Copy the addon in** (`addon.rs`). The game loads local addons from
   `game\hlvr_addons\<name>\`; the addon is copied there as `hlamp`, replacing
   an old copy, and the folder `hlvr_addons` is created if needed and
   remembered. With several copies (`--copy` with N above 1) and another copy
   already running, `install_shared` keeps the copy that is there when its
   files match and fails at setup when they differ.
3. **Start the game** (`game.rs`). The command line is always
   `-novr -console -vconsole -vconport <port> -novid`. Quiet adds `-windowed
   -w 64 -h 36 -nosound` and starts the process on a separate hidden Windows
   desktop (`hlamp_check`), so the tiny window is never seen and never takes
   the keyboard focus (HM-269: it replaced `-nowindow`, which wrote a crash
   file at every start; see the design notes). With `HLAMP_QUIET_WINDOW` set
   (to anything but empty) a quiet game gets a 960x540 window on that hidden
   desktop instead, so `jpeg_screenshot` saves pictures worth looking at.
   Every game it starts saves its window size in `video.txt`, so the
   player's own copy is kept and put back when the last copy closes, quiet
   or watch. Watch adds `-windowed -w W -h H` from the layout, `-nosound` for
   copies after the first, and `+mouse_disableinput 1 +cl_mouseenable 0
   +unbindall`. The game's own start-up output, which contains the Steam ID,
   is not passed through: it is started with no standard handles.
4. **The check** (`check.rs`, `run`), over a [console link](console-link.md)
   client to `127.0.0.1:<port>`. Each step waits for a line, with a time
   limit, and stops at once if the game process has gone:
   - connect (up to 120 s while the game starts);
   - main menu: the start-up map's `has joined the game` line (up to 120 s;
     lines replayed from before the connection count);
   - `addon_enable hlamp`, then `Addon 'hlamp' enabled`;
   - `addon_play <map>`, then `Mounting addon 'hlamp'` and `has joined the
     game` (up to 180 s; no mount line means the addon isn't in
     `hlvr_addons`);
   - `ent_create logic_script {targetname hlamp_main vscripts hlamp_main}`
     starts the addon, which must print `HELLO` naming the same map;
   - `hlamp_ping <id>` must answer `PONG` with that id and map, within 15 s
     like every answer. A tagged line of another protocol version fails the
     step.

   A failure says what happened, so a crashed game isn't mistaken for a slow
   one: a game that exits before its console answers fails connect with `the
   game exited before its console answered (after Ns)`, not a timeout, and a
   connect timeout names the last failed attempt. The check keeps the console
   link's last disconnect reason, and a step that times out after the link
   dropped adds it (`nothing came within 180s; the console link dropped: read
   failed: ...`, or `... dropped (...) and reconnected`). With `--attach` this
   is the only sign the game went away, since there is no process to watch.
5. **Poses and avatars** (`check.rs`, `avatars`; skipped with
   `--ping-only`). A `POSE` line of the player must come, with no VR and no
   hands. Two avatars are added (slot 0 with hands, slot 2 without, as for a
   player not in VR), moved by 15 updates at 30 a second (each one packet of
   `hlamp_pose` commands joined with `;`, built by
   `protocol::pose_commands`), and `hlamp_dump` must find them at their last
   pose within 0.5 units and 1 degree. A 100-unit step sent in the same packet
   as a dump must not have arrived yet (the avatar glides) and must have after
   600 ms. Then slot 2 is removed and the next dump has only slot 0. A model
   the map hasn't loaded (`is not loaded`), a dropped command (`Command too
   long`, `Command buffer full`), a Lua error (`attempt to `) or the addon's
   own `ERROR`/`POSE_BAD` lines fail the step they appear in.
6. **Close up**, pass or fail: `addon_disable hlamp` and `quit`, then the
   process is ended if it hasn't quit within 30 s. The addon is removed again,
   with `hlvr_addons` if this run created it and it is empty, unless
   `--keep-addon`, or another copy of a multi-copy test is still running (the
   last copy to close removes it).

**Watch mode's pieces** (`view.rs`, `game.rs`). `view::load` and
`view::save` read and write the remembered mode; `--show` and `--quiet`
override it for one run. `view::layout` splits the main screen's work area
(less the taskbar) into side-by-side windows, a grid for more than two, each
kept to the game's shape. `game::place_window` and `keep_window_at` move the
game's window into its place once it appears and give the focus back. The
game saves its window size in `game\hlvr\cfg\video.txt` and the `unbindall`
in its key files (`game\hlvr\cfg\user_keys*.vcfg`), so a watch run keeps the
player's own copies (`video.txt.hlamp-saved`, `cfg\hlamp-saved-keys`) and
puts them back when the last copy closes.

**Several copies on one PC.** A second copy can start only once the first
copy's instance lock is closed: `game::close_instance_lock` runs
`tools/close_instance_lock.py` (see [bots and chapter runs](bots.md)) with
`python`, or the program `HLAMP_PYTHON` names, every half second until it
works. `game::running_command_lines` reads the running copies' command lines
through PowerShell (`Get-CimInstance Win32_Process`), and `is_desktop_copy`
tells a copy started with `-novr` (HM-350: the launcher lets a VR launch
start its own copy beside desktop ones). The ignored test
`running_command_lines_live` checks it against copies that are running.

**The shared library parts:**
- `lib.rs`: `repo_root` finds the top of the repo when the program runs
  (above `CARGO_MANIFEST_DIR` as cargo sets it, then above the folder the
  crate was built from, then above the running program), so a build reused
  from another copy of the repo doesn't point at that copy; `repo_addon_dir`
  is `addon/hlamp` there.
- `protocol.rs`: the addon's tagged lines, `HLAMP <protocol> <TAG>
  key=value ...` (protocol 3), parsed into `Tagged`; the player's `POSE` lines
  (`LocalPose`, with each hand's fingers and the held weapon when the line
  has them, HM-357), `AVATAR` lines from `hlamp_dump`, and the `hlamp_pose`,
  `hlamp_gear`, `hlamp_add` and `hlamp_remove` commands (up to 3 slots per
  `hlamp_pose`, one slot per `hlamp_gear`, slots 0 to 15), and
  `hlamp_notice` for the notice panel (HM-374: quoted, no quotes, `;` or
  control characters inside, at most `NOTICE_MAX` 60 characters). The lines themselves are described in
  [the addon](../../addon/README.md).
- `world.rs`: the world lines (`WENT`, `WLIST`, `WREADY` and the reports) and
  world commands by id, each kept under the console's 480-character limit
  (HM-377: `refused_own_command` is `hlamp_wown` ending in `refused`, for a
  claim the host refused). What they are for is the [Shared world](shared-world.md).
- `maps.rs`: a map's entities read from its own `.vpk` (the `.vents_c`
  lumps: a VPK directory, LZ4 blocks, binary KeyValues3 and hashed key
  names), the same reader as `tools/entlump.py` (the map tools on
  [the map](../README.md)) written again in Rust. The app uses it to learn
  what each `scripted_sequence` plays, which a script in the game can't read.

**Tests.** `cargo test -p hlamp-check` needs no game. `tests/fake_game.rs`
plays the game's part on the fake console (the
[console link](console-link.md)'s `fake-console`), the way a real run did,
and checks both steps pass against a working addon and fail at the right step
when the addon isn't mounted, no pong comes, the protocol or map is wrong, the
game exits, the menu never comes, avatars don't move or jump, a removed avatar
stays, a model isn't loaded or hands come without VR. A test that expects a
step to time out gives that step a short timeout of its own (300 ms), so the
binary doesn't sit out the passing tests' 5 s. `tests/fmt.rs` fails
`cargo test --workspace` when the workspace isn't formatted
(`cargo fmt --all --check`). Each module has its own unit tests.

**Tests that read the addon's Lua.** `addon_lua_files()` and `addon_lua()`
(`lib.rs`) read every `addon/hlamp/scripts/vscripts/*.lua` file, sorted,
with CRLF made LF. The tests that look for strings the Rust side must match
use them, so code can move between the addon's files (P-5) without breaking
them: `HLAMP_PROTOCOL` and `HLAMP_VERSION` (`lib.rs`, and the app's
`addon_version_matches_lua`), the `WF_*`, `G_*` and `A_*` numbers and the
`SHARED` list (`world.rs`), and `S.WEAPON` (hlamp-bot's
`found_weapon_classes_match_the_addon`). A block such as `SHARED` is found in
whichever file holds it. `addon_commands_are_registered_once` checks no
console command is registered twice across the files.

**The locals limit.** Lua refuses a chunk with more than 200 locals active
at once; one more top-level local in `hlamp_main.lua` once stopped the addon
from starting (HM-115). `addon_lua_files_stay_under_the_locals_limit` counts
each addon Lua file's top-level locals (`lua_top_level_locals`: every name a
column-0 `local` line declares, outside comments and long strings; one in a
column-0 `do` block counts too, to err on the safe side) and fails at 150,
naming the file and its count. `LUA_LOCALS_EXCEPTIONS` is empty:
`hlamp_main.lua` had one while P-5 split it (220 when the check came in),
and it went when the file became only the entry point (HM-181). Over the
limit: move locals into a table such as `S`, or into another file.

**Modules load.** `addon_modules_loaded_by_main_exist` reads each
`S.include("name")` line in `hlamp_main.lua` (P-5's modules, see
[The addon](../../addon/README.md), "Modules") and fails when
`scripts/vscripts/<name>.lua` isn't there or a module is loaded twice: in
the game a missing module shows only as an `ERROR where=module` line.

**Module headers and the file list.** `addon_modules_have_a_header` fails,
naming the file, when a module `hlamp_main.lua` loads doesn't open with a
header: a comment whose first line starts `-- HLA-MP:`, saying it is
`a module of hlamp_main.lua`, with a `What it holds:` part
(`lua_module_header_problem` reads the opening comment lines as one, so the
words may wrap). `addon_readme_lists_every_lua_file` fails when the file
list under "Files" in [The addon](../../addon/README.md) (its lines that
start `addon/hlamp/scripts/vscripts/`) leaves out an addon Lua file, or
names one that isn't there. A new module needs both (P-5, HM-182).

**No line pointers into the entry script.** `nothing_points_at_a_line_of_hlamp_main`
reads every tracked text file (`git ls-files`) and fails, naming the file
and the words around it, when one points at a line of `hlamp_main.lua`: the
file name followed by `:` and a number, `#L` and a number or `line` and a
number, or `line` and a number followed by `of` or `in` and the file name
(`hlamp_main_line_pointers`, whitespace read as one space so a pointer
split across lines counts). P-5 split that file into modules, so such a
pointer goes stale: name the module and the function instead. Dated
history is left out (`LINE_POINTER_HISTORY`): projects' docs under
docs/projects/ and the research run logs in docs/research/*-runs/. Outside
a git checkout the test says so and checks nothing (HM-186).

**Design docs stay short.** `project_docs_stay_short` fails when a
project's design doc (`docs/projects/P-<n>.md`) is over 40,000 bytes
(`PROJECT_DOC_MAX_BYTES`), naming it. Every ticket in a project reads its
design doc first, so it holds the goal, the milestones, the active
milestone's plan and its open decisions; settled rules go on the living
pages and the dated record in `docs/projects/P-<n>-history.md`, which the
test leaves out (HM-228: P-1.md had grown to 112 KB of decisions).

## Limits

- It needs the real game, Steam running and signed in, and the PC it runs on;
  nothing in it runs in CI.
- It starts the game only on Windows (elsewhere starting it fails with "the
  game only runs on Windows"); the hidden desktop, window placement and focus
  handling are Windows code too. The tests that start a real process on a
  hidden desktop each use a desktop of their own (`hlamp_test_<pid>_<test>`),
  not `hlamp_check`, so they don't race a real quiet run or each other
  (HM-247).
- Watch mode doesn't block a gamepad (its bindings stay), and probably not
  Escape or the console key, which the engine handles itself.
- If two copies of a multi-copy test close at the same moment, the addon may
  be left in the game folder; the next run replaces it. Replacing or removing
  the addon under a running copy breaks that copy's check.
- One map, one game: it checks the addon starts and draws avatars, not two
  players together; that is the [bots](bots.md)' pair check.
- `entcompare.py` reads only the `ENT` and `ENTDONE` lines of the addon's
  `hlamp_entdump` and only reports: its exit code is 0 unless a file can't be
  read, so it never fails on a difference.

## Where it lives

| Path | What |
| --- | --- |
| `crates/check/src/main.rs` | The `hlamp-check` program: options, `mode`, the run from setup to close. |
| `crates/check/src/check.rs` | The steps over the console: ping, poses and avatars. |
| `crates/check/src/addon.rs` | Copying the addon into `game\hlvr_addons` and out again. |
| `crates/check/src/game.rs` | Starting, placing and closing the game; the hidden desktop; saving the player's settings in watch mode; the instance lock. |
| `crates/check/src/view.rs` | Watch mode: the remembered switch, `--copy` and the window layout. |
| `crates/check/src/protocol.rs` | The addon's tagged lines, poses and avatar commands. |
| `crates/check/src/world.rs` | The world lines and world commands. |
| `crates/check/src/maps.rs` | A map's entities from its `.vpk`, and its scripted sequences. |
| `crates/check/src/lib.rs` | The modules, finding the repo and the addon, reading the addon's Lua files, and the locals check. |
| `crates/check/examples/entdump.rs` | The `entdump` research tool. |
| `crates/check/tests/fake_game.rs` | The check against the fake console. |
| `crates/check/tests/fmt.rs` | The workspace formatting test. |
| `tools/entcompare.py` | Compares `entdump`'s dumps. |

## Decisions

The research behind them is in
[testing without VR](../research/testing-without-vr.md) (running without a
headset, two copies on one PC, reading results, a local addon without the
Workshop Tools, running quietly), and the plan in [P-1](../projects/P-1.md).

- **The check doesn't start or stop the game itself.** `check::run` and
  `check::avatars` only talk to a console connection, so the same steps run
  against the fake console in tests and against the real game.
- **The addon is copied, not linked:** a symbolic link needs extra rights on
  Windows.
- **Quiet by default, on a hidden desktop.** `-nowindow` alone still took the
  keyboard focus with an invisible window; only a separate desktop stops the
  game taking the focus, so the PC can be used while checks run.
- **A tiny hidden window, not `-nowindow` (HM-269).** With `-nowindow` the
  game made a 0 x 0 picture buffer about 8 s in (`CreateTexture2D FAILED`,
  `Width = 0`, then an assert in `dxfunctions.h(118)`, "logging minidump"),
  so every quiet start wrote a 2 MB `crash_hlvr` file to Steam's dumps folder
  and buried real crashes. Measured with `hlamp-check --ping-only` and
  `-condebug`: windows of 320 x 180, 64 x 64, 64 x 36 and 16 x 16 all started
  with no such line and no crash file (the game saved the size asked for in
  `video.txt`); 64 x 36 keeps the 16:9 shape with some margin. Cost, on
  `hlamp-bot chapter --route crates/bot/routes/arrival.route --quiet` (two
  games, three map loads), three runs each: 144, 145 and 144 s with the
  64 x 36 window against 138, 137 and 138 s with `-nowindow`, so about 6 s
  (4%) more, all of it in the map loads (about 2 s each: 31 against 29 s,
  27 against 24.5 s); the GPU sat at 30% and 22 W either way (`nvidia-smi`
  every second). A 16 x 16 window cost the same (146 s), so the cost is
  drawing at all, not its size. Next to P-6's baselines
  (`docs/audits/P-6.md`: a map load of 46 s, whole chapters of 363 to
  646 s) that is a few percent. Every `-nowindow` run of the route added a
  crash file; no windowed one did. `-nowindow` is gone: nothing measured
  called for it beyond those 2 s a map.
- **Watch mode is remembered in a file outside the repo**, so one command
  switches every later test run, of every tool, and nothing personal is
  committed.
- **Copies share one addon folder** instead of each replacing it, since
  replacing it under a running copy breaks that copy.
- **The repo is found when the program runs,** not when it was built: cargo
  reuses builds from a shared target folder, which pointed at another copy of
  the repo.
- **The map reader is written again in Rust** rather than calling
  `tools/entlump.py`, so the app needs no Python to read a map's scripted
  sequences.
- **The game's start-up output isn't passed through,** since it contains the
  Steam ID.

## History

- HM-6 (2026-12-10): the addon and the `hlamp-check` in-game check runner.
- HM-9 (2026-12-10): watch mode, the remembered switch.
- HM-10 (2026-12-10): copies of the game in one test share the addon.
- HM-15 (2026-12-10): the pose and avatar check.
- HM-18, HM-19 (2026-12-10): the pair check and the launcher use the
  library.
- HM-24 (2026-12-10): watch-mode games ignore the tester's mouse and
  keyboard.
- HM-26 (2026-12-10): `entdump` and `tools/entcompare.py`.
- HM-29 (2026-12-10): protocol 3 and the world lines and commands; the
  world sync tickets after it (HM-30 to HM-110) added to `world.rs`.
- HM-55 (2026-12-10): `maps.rs`, a map's entities from its `.vpk`.
- HM-65 (2026-12-11): quiet games can take real pictures
  (`HLAMP_QUIET_WINDOW`).
- HM-78 (2026-12-11): the repo is found when the program runs.
- HM-80 (2026-12-11): `cargo test --workspace` fails on unformatted code.
- HM-98 (2026-12-11): the repo moved to the top level; the code moved with
  it.
- HM-141 (2026-12-13): the check's sections moved here from
  [Workspace and building](../../crates/README.md).
- HM-150 (2026-12-13): this page was written as the In-game check page of the
  living docs.
- HM-171 (2026-12-13): the tests that read the addon's Lua read every addon
  Lua file, and a check guards Lua's locals limit.
- HM-173 (2026-12-13): a test checks that every module `hlamp_main.lua`
  loads is a file in the addon.
- HM-176 (2026-12-13): `hlamp_main.lua`'s locals exception lowered to 168
  after the enemies moved into `hlamp_npcs.lua`.
- HM-177 (2026-12-13): lowered to 139 after who caused it and physics props
  moved into `hlamp_cause.lua` and `hlamp_props.lua`.
- HM-178 (2026-12-13): lowered to 116 after puzzles and the desync repair
  moved into `hlamp_mechanisms.lua` and `hlamp_repair.lua`; it is under
  the limit now, and the exception stays until m2's last move.
- HM-179 (2026-12-13): lowered to 100 after doors, buttons and triggers
  moved into `hlamp_doors.lua`.
- HM-180 (2026-12-13): lowered to 36 after the shared world moved into
  `hlamp_world.lua`.
- HM-181 (2026-12-13): the exception removed: `hlamp_main.lua` is only the
  entry point now, its code in `hlamp_core.lua`, `hlamp_players.lua` and
  `hlamp_commands.lua`.
- HM-182 (2026-12-13): tests that every module has a header saying what it
  holds and that addon/README.md's file list names every addon Lua file.
- HM-186 (2026-12-14): a test that no tracked text file outside dated
  history points at a line of `hlamp_main.lua`.
- HM-339 (2026-12-15): `world.rs` reads `WBLAST` (a client's own grenade
  exploded) and writes `hlamp_wblast` for the host's blast.
- HM-361 (2026-12-17): `world::puzzle_kind` names `point_grabbable` as
  `aim` (a grab point steering a `point_aimat`, such as the tripod camera).
- HM-374 (2026-12-17): `protocol::notice_command` builds `hlamp_notice` for
  the addon's notice panel.
