# Player bundle

covers: tools/make_bundle.py

## What it does

`tools/make_bundle.py` builds what players download: one folder, `HLA-MP/`,
and a zip of it. A player unzips it anywhere and runs `hlamp.exe`; nothing
else needs installing beyond Steam and the game.

```
python tools/make_bundle.py [--out DIR] [--no-build] [--no-zip]
```

Run it from anywhere (it finds the repo from its own path). It prints each
command it runs, then `bundle folder: ...`, `bundle zip: ...` and `DONE`.

| In the folder | Where it comes from |
|---|---|
| `hlamp.exe` | the release build with Steam: `cargo build --release -p hlamp --features steam` |
| `steam_api64.dll` | Valve's Steamworks redistributable, as the `steamworks` crate's build leaves it under `target/release/build/` |
| `addon/hlamp/` | the in-game half, copied whole from `addon/hlamp` ([The addon](../../addon/README.md)) |
| `README.txt` | the player guide, [docs/guide.md](../guide.md), without its `covers:` line and History heading |
| `LICENSE.txt` | HLA-MP's MIT `LICENSE`, then KCOM's `reference/kcom/LICENSE.md`, then a note that the Steam DLL is Valve's and not under the MIT license |

The zip is `HLA-MP-<version>-<commit>.zip` beside the folder, with every
file under `HLA-MP/` inside it. `<version>` is the first `version` line in
the top-level `Cargo.toml`; `<commit>` is `git rev-parse --short HEAD`, or
`nogit` outside a git checkout.

| Option | Effect |
|---|---|
| `--out DIR` | where the folder and zip go (default `target/bundle`, or `$CARGO_TARGET_DIR/bundle`; git ignores it) |
| `--no-build` | skip `cargo build` and use the release build already there |
| `--no-zip` | make only the folder |

## How it works

1. **Check `--out`.** Before building (and again just before deleting),
   `folder_problem` looks at `<--out>/HLA-MP`. The folder has the same name
   as a default clone of the repo, so `--out ..` from the repo, or `--out`
   naming the folder that holds the clone, would name the repo itself. The
   script stops with a message when that folder is the repo or holds it, is
   a file, or exists but doesn't look like a bundle it made: only
   `hlamp.exe`, `steam_api64.dll`, `addon`, `README.txt` and `LICENSE.txt`
   at its top, with `hlamp.exe` and `addon/hlamp` among them (an empty
   folder is fine too). Anything else is left alone, for you to move.
2. **Build.** Unless `--no-build`, it runs the cargo command above at the
   repo root. The build for players turns on the `steam` feature; how the
   workspace builds and which toolchain it needs is on
   [Workspace and building](../../crates/README.md).
3. **Find the parts.** `target/release/hlamp.exe` (or under
   `CARGO_TARGET_DIR`) must exist, and so must `addon/hlamp/addoninfo.txt`.
   `steam_api64.dll` is searched for under
   `release/build/steamworks-sys-*/out/` and
   `release/build/steamworks-sys/*/out/` (older and newer cargo layouts); if
   several builds left one, the newest file wins. Any of these missing stops
   the script with a message naming it.
4. **Check the program's DLLs.** It reads `hlamp.exe`'s PE headers itself
   (plain and delay-loaded imports, no extra tools) and stops if the program
   needs any DLL other than `steam_api64.dll`, an `api-ms-win-*` name, or one
   on its list of DLLs every Windows PC has (`SYSTEM_DLLS`: kernel32, user32,
   ws2_32, bcrypt, ucrtbase and the like). This catches, for example, a
   MinGW runtime DLL that would make the program fail on a player's PC.
5. **Fill the folder.** It deletes the old `HLA-MP/` under `--out`, then
   copies the program, the DLL and the addon, and writes `README.txt` and
   `LICENSE.txt` with Windows line endings so Notepad shows the lines.
6. **Check the folder.** The files in it must be exactly the expected set:
   the four top-level files plus every file under `addon/hlamp` in the repo.
   Anything extra or missing stops the script and lists the difference. So
   no game file, log or stray build output can end up in what players get.
7. **Zip.** Unless `--no-zip`, it replaces any zip of the same name and
   writes the folder's files into it, deflated, in sorted order.

The launcher finds the addon at `addon/hlamp` next to `hlamp.exe` by
default and installs it into the game, so the folder's layout is what
[The launcher](launcher.md) expects; nothing in the bundle is placed into the
game folder by hand.

## Limits

- Windows only: it bundles `hlamp.exe` and the 64-bit Steam DLL.
- It doesn't test the result. The import and file checks only say the
  folder holds the right files; running the bundled `hlamp.exe` (for example
  the one-PC check on [The launcher](launcher.md)) is a separate step.
- With `--no-build` it takes whatever release build is there, even an old
  one or one built without `--features steam`; the file name's commit is
  HEAD's, not necessarily the build's.
- The version comes from the first line starting with `version` in
  `Cargo.toml`, read as plain text, not from cargo.
- The DLL list is fixed in the script: a new Windows DLL the program starts
  to import has to be added to `SYSTEM_DLLS` by hand, after checking every
  Windows PC has it.
- `README.txt` is the guide's Markdown as text; links and tables show as
  Markdown source.

## Where it lives

- `tools/make_bundle.py`: the whole script. `main` runs the steps;
  `folder_problem` is step 1's check;
  `find_steam_dll`, `pe_imports` and `check_imports` do steps 3 and 4;
  `readme_text` and `license_text` write the two text files;
  `expected_files` and `bundle_files` make the step 6 check.
- What it packs: `crates/hlamp` (the program, see
  [The launcher](launcher.md)), `addon/hlamp`, `docs/guide.md`, `LICENSE`
  and `reference/kcom/LICENSE.md`.
- Output: `target/bundle/HLA-MP/` and `target/bundle/HLA-MP-*.zip`, never
  committed.

## Decisions

- **Only files from this repo, the build and the Steamworks redistributable.**
  The bundle never carries game files; the exact-set check in step 6 makes
  that a rule the script enforces rather than a habit.
- **Check the program's imports at bundle time.** A build that quietly needs
  a toolchain DLL works on the developer's PC and fails on a player's; the
  script reads the PE import table itself so it needs no extra tools.
- **The guide is the README.** Players get `docs/guide.md` as `README.txt`,
  so there is one guide to keep up to date. The living docs' `covers:` line
  and History heading are left out because they mean nothing to a player.
- **Licenses travel with the program.** HLA-MP is a rewrite of KCOM, so
  `LICENSE.txt` carries KCOM's license and credit, and says the Steam DLL is
  Valve's.
- **Version and commit in the zip's name,** so two zips from different
  builds can't be mixed up.

## History

- HM-20: the script and the first player guide, for the first two-player
  test; checked by unzipping the bundle into an empty folder and hosting a
  quiet `--novr` game from it with a bot joining.
- HM-98: the project moved to the top of the repo, so the output went from
  `hlamp/target/bundle` to `target/bundle`.
- HM-140: `README.txt` leaves out the guide's `covers:` line and History
  heading.
- HM-141: the bundle's section moved here from
  [Workspace and building](../../crates/README.md); HM-154 made this the
  whole page.
- HM-227 (audit P-6, finding F-19): the script refuses an `--out` whose
  `HLA-MP` folder is the repo, holds it, or isn't a bundle it made, instead
  of deleting it; `tools/test_make_bundle.py` covers it.
