//! `hlamp-bot`: fake players for testing HLA-MP with one game running.
//!
//! - [`pattern`]: the scripted head and hand motions (circle, wave, walk),
//!   pure functions of time, so a check knows where an avatar should be.
//! - [`bot`]: one fake player ([`Bot`]) in a session: joins, plays its
//!   pattern 30 times a second in front of the host player, and keeps the
//!   poses it receives from everyone else.
//! - [`scenario`]: the one-game check: the `hlamp` app hosts for a real game,
//!   bots join in stages (up to 10 players) and the addon's dump must show
//!   every avatar following its bot.
//! - [`pair`]: the two-game check: two real copies of the game on one PC,
//!   host and client, each drawing the other player (and bots).
//! - [`route`]: route files for the chapter run (`hlamp-bot chapter`): the
//!   two games and the bots driven through a chapter, the worlds compared
//!   after every step.
//! - [`runs`]: a chapter's three runs (`hlamp-bot runs`, HM-85): results
//!   files and a row for the table in `docs/projects/P-2.md`.
//! - [`known`]: the known-differences list next to the routes (HM-215): a
//!   difference with an open ticket is labelled known, and only new ones
//!   fail a chapter run.
//! - [`tracks`]: the whole-world compare over time (P-7, HM-262): both
//!   games' entity tracks for a step, matched and compared, with the rules
//!   for what is meant to differ (`routes/expected.txt`).
//!
//! See `crates/README.md`, "Bots".

pub mod bot;
pub mod known;
pub mod pair;
pub mod pattern;
pub mod route;
pub mod runs;
pub mod scenario;
pub mod tracks;

use std::io;
use std::net::SocketAddr;

pub use bot::Bot;
pub use pattern::Pattern;

use hlamp_net::local::LocalClient;

/// Connects `count` bots to the session at `addr` over the local transport,
/// named `<prefix>_1`, `<prefix>_2`, ...; each plays `pattern`, or with
/// `None` the one its slot gives.
pub fn connect_local(
    addr: SocketAddr,
    count: usize,
    prefix: &str,
    pattern: Option<Pattern>,
) -> io::Result<Vec<Bot<LocalClient>>> {
    (1..=count)
        .map(|i| {
            let t = LocalClient::connect(addr)?;
            Ok(Bot::new(t, &format!("{prefix}_{i}"), pattern))
        })
        .collect()
}
