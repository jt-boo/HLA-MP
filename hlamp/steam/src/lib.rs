//! HLA-MP over Steam: players connect through Steam's relays (no port
//! forwarding) and find each other through a friends-only Steam lobby.
//!
//! - [`code`]: join codes, a lobby id short enough to read out.
//! - [`lobby`]: what the host writes into its lobby (session version, its
//!   Steam ID) and the App ID setting.
//! - [`messages`]: a [`hlamp_net::Transport`] over any message service
//!   addressed by Steam ID, with an in-memory one for tests.
//! - `steam` (cargo feature `steam`): the real thing over the `steamworks`
//!   crate: start the Steam API, wait for the relays, host or join a lobby,
//!   Steam invites, and the transport over Steam Networking Messages.
//!
//! Without the `steam` feature nothing here touches Steam, so `cargo test`
//! runs anywhere. See `steam/README.md`.

pub mod code;
pub mod lobby;
pub mod messages;
#[cfg(feature = "steam")]
pub mod steam;

pub use lobby::{LobbyError, LobbyInfo, HLA_APP_ID, TEST_APP_ID};
pub use messages::{MessagesTransport, Wire};
