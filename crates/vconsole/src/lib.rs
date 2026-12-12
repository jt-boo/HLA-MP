//! The VConsole link between HLA-MP and Half-Life: Alyx.
//!
//! The game, started with `-vconsole`, listens on 127.0.0.1:29000. Over that
//! TCP connection it sends console output (`PRNT` packets) and takes console
//! commands (`CMND` packets). [`codec`] frames the packets; [`client`] keeps a
//! connection open and turns output into [`Event`]s.
//!
//! The protocol notes come from KCOM (Kiwi's Co-Op Mod, MIT, KiwifruitDev),
//! `reference/kcom/KiwisCoOpMod/VConsole.cs` and `StreamWatcher.cs`, checked against the real
//! game in `docs/research/testing-without-vr.md`.

pub mod client;
pub mod codec;

pub use client::{default_addr, Client, Event, Options, SendError, BUFFERED_END, BUFFERED_START};
pub use codec::{DecodeError, Decoder, EncodeError, Kind, Packet, Print};
