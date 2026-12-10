//! `hlamp`: the HLA-MP app. It connects the local game's console (VConsole)
//! to a multiplayer session (`hlamp-net`), so players in different copies of
//! the game see each other. There is no window yet; it runs in a terminal.
//!
//! - [`app`]: the bridge itself ([`App`]): our poses out, other players'
//!   poses and avatars in, loading the host's map, surviving console drops.
//! - [`cli`]: the command line (`hlamp host`, `hlamp join`).
//!
//! See `hlamp/README.md`, "Running the app".

pub mod app;
pub mod cli;

pub use app::{App, Config, ConsoleStats, ConsoleTap, GameState, Session, ADDON_VERSION};
