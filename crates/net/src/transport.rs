//! The layer between the session and the network.
//!
//! The session code (host and client) only talks to a [`Transport`]: send
//! bytes to a peer, reliably or not, and receive events. One implementation
//! runs over loopback sockets ([`crate::local`]) for tests on one PC; the
//! Steam implementation (Steam Networking Messages over the relays) lives in
//! its own crate so this one has no Steam dependency.

use std::io;
use std::time::Duration;

/// Identifies a connected peer within one transport. On a client the host
/// is always [`HOST_PEER`]; on a host each connection gets its own id, never
/// reused while the transport lives.
pub type PeerId = u64;

/// The peer id a client uses for its host.
pub const HOST_PEER: PeerId = 0;

/// How a packet must travel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reliability {
    /// Arrives, in order with the other reliable packets to that peer.
    Reliable,
    /// May be dropped or (on some transports) arrive out of order. Poses use
    /// this; a late pose is ignored by its sequence number.
    Unreliable,
}

/// Something that happened on the transport.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportEvent {
    /// A peer connected (on a client: the host, once connected).
    Connected(PeerId),
    /// A packet from a peer.
    Packet(PeerId, Vec<u8>),
    /// A peer is gone (closed, dropped or cut off).
    Disconnected(PeerId),
}

/// A way to exchange packets with peers.
pub trait Transport {
    /// Sends one packet. An error means the peer is gone or unknown; a
    /// [`TransportEvent::Disconnected`] for it follows if it was connected.
    fn send(&mut self, peer: PeerId, packet: &[u8], how: Reliability) -> io::Result<()>;

    /// The next event, waiting up to `timeout` for one. `None` when nothing
    /// happened in that time.
    fn poll(&mut self, timeout: Duration) -> Option<TransportEvent>;

    /// Closes the connection to a peer after the packets already sent to it.
    /// A `Disconnected` event for it follows.
    fn disconnect(&mut self, peer: PeerId);
}
