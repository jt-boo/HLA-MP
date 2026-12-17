//! The HLA-MP session: who is in the game, where their head and hands are,
//! and which map the host is on.
//!
//! - [`msg`]: the session messages and their compact binary form.
//! - [`transport`]: the [`Transport`] trait the session talks to, and
//!   [`local`], an implementation over plain loopback TCP sockets so many
//!   players can run on one PC (the Steam transport is a separate crate),
//!   optionally under [`conditions`]: latency, jitter, loss, reordering and
//!   duplication like a real network's.
//! - [`host`]: the host side. It hands out slots, refuses version
//!   mismatches, keeps the latest pose of every player and relays it to
//!   everyone else.
//! - [`client`]: the joining side. It keeps the list of players and their
//!   latest poses.
//! - [`world`] (protocol 3): the shared world, by state the host owns:
//!   entity ids, versions, map generations and fixed-point transforms; and
//!   [`matching`], how a game matches its entities to the host's list;
//!   [`props`] (HM-31), physics props: ownership, what is sent, playback;
//!   [`enemies`] (HM-32), which enemies are shared and what they are doing;
//!   [`digest`] (HM-40), the desync digest that finds and repairs games
//!   that drifted from the host's world.
//!
//! The protocol is described in `net/README.md`.

pub mod client;
pub mod conditions;
pub mod cues;
pub mod digest;
pub mod enemies;
pub mod host;
pub mod local;
pub mod matching;
pub mod msg;
pub mod props;
pub mod resin;
pub mod transport;
pub mod world;

pub use client::{Client, ClientEvent, Player};
pub use conditions::Conditions;
pub use host::{Host, HostEvent};
pub use msg::{
    held, DecodeError, Fingers, Hand, Held, Message, Pose, Transform, MAX_PLAYERS, PROTOCOL,
};
pub use transport::{PeerId, Reliability, Transport, TransportEvent, HOST_PEER};
pub use world::{
    Action, Applied, EntState, Hold, Listed, MatchReport, Moving, QTransform, Resin, Snapshot,
    Spawn, World,
};
