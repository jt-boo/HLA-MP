//! `hlamp`: the HLA-MP app. It connects the local game's console (VConsole)
//! to a multiplayer session (`hlamp-net`), so players in different copies of
//! the game see each other.
//!
//! - [`app`]: the bridge itself ([`App`]): our poses out, other players'
//!   poses and avatars in, loading the host's map, surviving console drops.
//! - [`world`]: the shared world between the addon and the session (HM-29):
//!   lists and ids at map load, reports in, host states out, echoes
//!   stopped.
//! - [`desync`]: what our game really shows against the host's state, for
//!   the desync repair (HM-40).
//! - [`levels`]: level changes led by the host, checkpoints at the host's
//!   autosaves, and players brought back instead of dying (HM-34).
//! - [`setup`]: finding the game through Steam's library folders, installing
//!   the addon, the game's launch options.
//! - [`launcher`]: Host or Join from start to play (Steam lobby or the local
//!   transport, the game, the app), reporting [`launcher::Status`].
//! - `window` (feature `gui`): the launcher window.
//! - [`cli`]: the command line (`hlamp`, `hlamp launch`, `hlamp host`,
//!   `hlamp join`).
//!
//! See `docs/systems/app-core.md` and `docs/systems/launcher.md`.

pub mod app;
pub mod cli;
pub mod cmdport;
pub mod desync;
pub mod launcher;
pub mod levels;
pub mod setup;
#[cfg(all(feature = "gui", windows))]
pub mod window;
pub mod world;

pub use app::{
    App, Config, ConsoleStats, ConsoleTap, GameState, PlayerRow, Session, ADDON_VERSION,
};
pub use world::WorldStats;
