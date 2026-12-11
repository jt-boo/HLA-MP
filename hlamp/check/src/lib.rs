//! `hlamp-check`: the scripted in-game check.
//!
//! It copies the HLA-MP addon (`addon/hlamp`) into the game's addon folder,
//! starts Half-Life: Alyx without VR (quietly: no window, no sound), loads a
//! map with the addon over VConsole, pings the addon and reads its answer,
//! then closes the game it started. See `hlamp/README.md` for how to run it.
//!
//! - [`protocol`]: the addon's tagged console lines (`HLAMP 1 PONG ...`).
//! - [`addon`]: copying the addon in and out of `game/hlvr_addons`.
//! - [`game`]: starting and stopping the game.
//! - [`maps`]: a map's entities read from its `.vpk` (HM-55: what its
//!   scripted sequences play).
//! - [`check`]: the steps over VConsole (tested against the fake console).
//! - [`view`]: watch mode, the remembered switch between hidden and watched
//!   runs, and the side-by-side window layout.
//! - [`world`]: the addon's world lines and commands (protocol 3): listed
//!   entities, reports, and world commands by id.

pub mod addon;
pub mod check;
pub mod game;
pub mod maps;
pub mod protocol;
pub mod view;
pub mod world;

use std::path::PathBuf;

/// The addon in this repo (`addon/hlamp`), found from where this crate was
/// built.
pub fn repo_addon_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("addon")
        .join(addon::NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lua() -> String {
        std::fs::read_to_string(repo_addon_dir().join("scripts/vscripts/hlamp_main.lua")).unwrap()
    }

    /// The Lua side and the Rust side must speak the same protocol version.
    #[test]
    fn addon_protocol_matches() {
        let want = format!("HLAMP_PROTOCOL = {}", protocol::PROTOCOL);
        assert!(lua().contains(&want), "hlamp_main.lua should say `{want}`");
    }

    /// The version the addon prints is the one in its addoninfo.txt.
    #[test]
    fn addon_version_matches_addoninfo() {
        let info = std::fs::read_to_string(repo_addon_dir().join("addoninfo.txt")).unwrap();
        let line = lua()
            .lines()
            .find(|l| l.starts_with("HLAMP_VERSION = "))
            .expect("HLAMP_VERSION line")
            .to_string();
        let version = line
            .trim_start_matches("HLAMP_VERSION = ")
            .trim_matches('"');
        assert!(
            info.contains(&format!("\"addonversion\"\t\"{version}\"")),
            "addoninfo.txt should have addonversion {version}"
        );
    }
}
