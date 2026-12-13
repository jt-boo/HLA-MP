# Player bundle

covers: tools/make_bundle.py

> This page starts from the sections that were moved here from
> [Workspace and building](../../crates/README.md); it doesn't cover the whole
> part yet.

## The player bundle

`python tools/make_bundle.py` (from the repo root) builds what players get:
it runs `cargo build --release -p hlamp --features steam`, then puts
`hlamp.exe`, `steam_api64.dll` (from the steamworks crate's build), the addon
(`addon/hlamp`), the player guide (`docs/guide.md`, as `README.txt`) and
`LICENSE.txt` (the top-level MIT `LICENSE`, KCOM's `reference/kcom/LICENSE.md` and a note on
the Steam DLL) into `target/bundle/HLA-MP/`, and zips that folder as
`target/bundle/HLA-MP-<version>-<commit>.zip`. It refuses to finish if the
folder holds anything else (never any game files), or if `hlamp.exe` needs a
DLL other than Windows' own and `steam_api64.dll`. Options: `--out DIR`,
`--no-build`, `--no-zip`.

Checked by unzipping it into an empty folder and running the one-PC check
from [the launcher page](launcher.md) in it: the bundled `hlamp.exe` found
the game, installed the bundled addon and listed the bot.
