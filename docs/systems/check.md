# In-game check

covers: crates/check/, tools/entcompare.py

> This page starts from the sections that were moved here from
> [Workspace and building](../../crates/README.md); it doesn't cover the whole
> part yet.

## Running the in-game check

`hlamp-check` runs the real game once, end to end. It needs Half-Life: Alyx
installed and Steam running and signed in; no headset, no SteamVR and no
Workshop Tools. The game must not be running already (close it first).

From the top of the repo:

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

After the ping it checks poses and avatars in the same game (HM-15; skip
with `--ping-only`): a `POSE` line of the player must come, without VR and
without hands; two avatars are added (slot 0 with hands, slot 2 without, as
for a player not in VR), moved by 15 updates at 30 a second (each one packet
of `hlamp_pose` commands joined with `;`, built by `protocol::pose_commands`),
and `hlamp_dump` must find them at their last pose within 0.5 units and 1
degree; a 100-unit step sent in the same packet as a dump must not have
arrived yet (the avatar glides) and must have after 600 ms; then slot 2 is
removed and the next dump has only slot 0. A model the map hasn't loaded
(`is not loaded`), a dropped command (`Command too long`, `Command buffer
full`), a Lua error or the addon's own `ERROR`/`POSE_BAD` lines fail the
step they appear in.

The last line starts with `PASS` (exit code 0) or `FAIL: <step>: <why>`
(exit code 1; 2 for a setup problem such as the game already running). The
game it started is closed either way, and the addon is taken out of the game
folder again (along with `game\hlvr_addons` if the check created it).

**It stays out of the way.** By default the game runs with `-nosound` and
`-nowindow`, on a separate hidden Windows desktop, so it plays no sound, shows
no window and never takes the keyboard focus: the PC can be used normally
while it runs. (With `-nowindow` alone the game still took the focus with an
invisible window; the hidden desktop is what stops that. See
`docs/research/testing-without-vr.md`, section 5.) The game's own start-up
output, which contains the Steam ID, is not passed through.

**Pictures in a quiet run (HM-65).** With `-nowindow` the game draws
nothing, so `jpeg_screenshot` saves blank pictures. With the environment
variable `HLAMP_QUIET_WINDOW` set (to anything but empty), a quiet game
gets a 960x540 window instead, on the same hidden desktop: still no sound,
nothing on screen and never the focus, but it draws, so pictures are real
(for example `HLAMP_QUIET_WINDOW=1 hlamp-bot pair --enemies --shots DIR`).
It costs the GPU work of drawing, so it is off by default.

### Watch mode

To watch the tests instead, turn **watch mode** on. It is a remembered
switch: every later run of `hlamp-check` and `hlamp-steam-probe` follows it
until it is turned off again. Quiet stays the default.

```
hlamp-check mode watch   # show the game in tests from now on
hlamp-check mode quiet   # back to hidden (the default)
hlamp-check mode         # say which is on
```

(With `cargo run`: `cargo run --release -p hlamp-check -- mode watch`.) When a
player tells Claude "let me watch" or "go quiet", this is the command to run.
The choice is kept in `%LOCALAPPDATA%\hlamp\view.txt`, outside the repo
(`HLAMP_VIEW_FILE` names another file).

In watch mode:
- the game opens in a normal window (`-windowed -w W -h H`), on the normal
  desktop, and is moved into place as soon as its window appears; it plays
  sound;
- when a test runs several copies of the game (host and client), each is
  started with `--copy I/N` (`--copy 1/2`, `--copy 2/2`). The windows are then
  laid out side by side on the main screen (a grid for more than two), so all
  can be seen at once, and only copy 1 has sound: the others get `-nosound`.
  `--copy` with a number above 1 also lets the tool start while another copy
  runs; the second copy still needs the first one's instance lock closed
  (`tools/close_instance_lock.py`, see `docs/research/testing-without-vr.md`);
- the copies share the game's addon folder: a copy started with `--copy`
  (N above 1) while another copy runs keeps the addon that copy already put
  there (and fails at setup if a different addon is there), and a copy that
  ends while another still runs leaves the addon in place, so the last one to
  close removes it. Replacing or removing the addon under a running copy
  breaks that copy's check. If two copies close at the same moment, the
  addon may be left behind; the next run replaces it;
- the game saves the window size in its `game\hlvr\cfg\video.txt`, so a
  watch run keeps the player's own copy (`video.txt.hlamp-saved`) and puts it
  back when the last copy closes;
- the game ignores the tester's mouse and keyboard, so a test that moves
  players isn't disturbed while the tester uses the PC (HM-24). The windows
  are still normal windows the tester can click or pick from the taskbar.
  The game brings itself to the front as it starts; for 15 s after its
  window appears, the tool gives the focus back to the window that had it
  (asking Windows, and if Windows refuses, minimizing the game's window and
  showing it again without activating it). In a test run each copy held the
  focus for about 4 s as it started, then let go. The game is started with `+mouse_disableinput 1 +cl_mouseenable 0`
  (no mouse look or clicks) and `+unbindall` (no key does anything). The
  game saves `unbindall` in its key files (`game\hlvr\cfg\user_keys*.vcfg`),
  so a watch run keeps the player's own (in `cfg\hlamp-saved-keys`) and puts
  them back when the last copy closes, as with `video.txt`. Not blocked: a
  gamepad (its bindings stay), and probably Escape and the console key,
  which the engine handles itself.

The layout and the switch are in `check/src/view.rs`.

Options (`--help` lists them):

| Option | Does |
| --- | --- |
| `--game-dir DIR` | The game folder. Default: `HLAMP_GAME_DIR`, else Steam's default `C:\Program Files (x86)\Steam\steamapps\common\Half-Life Alyx`. |
| `--map NAME` | The map to load (default `a1_intro_world`). |
| `--port N` | VConsole port (default 29000). |
| `--show` | Watch this run (window and sound), whatever the remembered mode. Also `--watch`. |
| `--quiet` | Keep this run hidden, whatever the remembered mode. |
| `--copy I/N` | This is copy I of N copies of the game in one test: sets its place in the window layout and mutes all but copy 1 (watch mode only); with N above 1 the copies also share the addon (see above). Default `1/1`. |
| `--attach` | Use a game already running with `-vconsole` instead of starting one; it is left running. |
| `--keep-addon` | Leave the addon in the game folder afterwards. |
| `--addon DIR` | Test another copy of the addon (default `addon/hlamp` in this repo). |

The steps it runs are in `check/src/check.rs`; the addon and its tagged lines
are described in `addon/README.md`.

## Dumping a map's entities (`entdump`)

A research tool (HM-26), kept as an example of `hlamp-check`. It starts the
game the way `hlamp-check` does (quiet, or the saved watch mode with input
blocked), then runs a small script of steps over the console: `map NAME`,
`start` (the addon), `dump LABEL` (the addon's `hlamp_entdump`, one line per
entity), `wait SECONDS`, `cmd TEXT`, `expect SECONDS TEXT` and `ping`. With
`--copies 2` a second copy starts while the first still runs and runs the
same script. It writes `<tag>-<copy>-<label>.ent` per dump and
`<tag>-<copy>.log` with every console line.

```
cargo run -p hlamp-check --example entdump -- --script steps.txt --out DIR --tag run1 [--copies 2]
python tools/entcompare.py same A.ent B.ent    # also: change, spawned, order, keys, counts
```

The console log can show the Steam name and home folder, so `DIR` belongs
outside the repo (the board's `.board/tmp/`). What the dumps showed is in
`docs/research/chapter.md`.
