//! A [`Transport`] over a message service addressed by Steam ID, such as
//! Steam Networking Messages.
//!
//! Steam Networking Messages has no "connect" step: a peer just sends to a
//! Steam ID and Steam sets up a session (over the relays) on the way. The
//! session code wants explicit `Connected` and `Disconnected` events, so this
//! layer adds a tiny handshake. Everything travels on one channel so reliable
//! packets stay in order with the handshake; the first byte says what a
//! message is:
//!
//! | first byte | meaning |
//! |---|---|
//! | 0 | a session packet (the rest) |
//! | 1 | hello: `HLAMP` and the transport version; client to host, resent until welcomed |
//! | 2 | welcome: host to client, the client is connected |
//! | 3 | bye: the sender closed the connection |
//!
//! The host only admits Steam IDs its `admit` check allows (the members of
//! its lobby). The message service itself is a [`Wire`], so this logic is
//! tested without Steam (see [`memory`]).

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::time::{Duration, Instant};

use hlamp_net::{PeerId, Reliability, Transport, TransportEvent, HOST_PEER};

/// The one channel HLA-MP uses.
pub const CHANNEL: u32 = 0;

const DATA: u8 = 0;
const HELLO: u8 = 1;
const WELCOME: u8 = 2;
const BYE: u8 = 3;
/// The transport's own version, in the hello.
const TRANSPORT_VERSION: u8 = 1;
const HELLO_MAGIC: &[u8] = b"HLAMP";

/// How often a client resends its hello until welcomed.
const HELLO_EVERY: Duration = Duration::from_millis(500);
/// How long a client tries to reach its host by default.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// A message service addressed by 64-bit Steam ID.
pub trait Wire {
    /// Sends one message to `to` on `channel`.
    fn send(&mut self, to: u64, channel: u32, data: &[u8], reliable: bool) -> io::Result<()>;
    /// Runs the service's callbacks, then returns the messages waiting on
    /// `channel` as (sender, bytes).
    fn receive(&mut self, channel: u32) -> Vec<(u64, Vec<u8>)>;
    /// Steam IDs whose session failed since the last call.
    fn failed(&mut self) -> Vec<u64>;
    /// Forgets the session with `who` (after a bye).
    fn close(&mut self, _who: u64) {}
}

fn hello() -> Vec<u8> {
    let mut m = vec![HELLO];
    m.extend_from_slice(HELLO_MAGIC);
    m.push(TRANSPORT_VERSION);
    m
}

enum Role {
    Host {
        admit: Box<dyn FnMut(u64) -> bool + Send>,
        by_id: HashMap<u64, PeerId>,
        by_peer: HashMap<PeerId, u64>,
        next: PeerId,
    },
    Client {
        host: u64,
        state: ClientState,
        started: Instant,
        last_hello: Option<Instant>,
        timeout: Duration,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClientState {
    Connecting,
    Connected,
    Closed,
}

/// A host's or a client's end of an HLA-MP connection over a [`Wire`].
pub struct MessagesTransport<W: Wire> {
    wire: W,
    role: Role,
    events: VecDeque<TransportEvent>,
}

impl<W: Wire> MessagesTransport<W> {
    /// A host. A Steam ID's hello is answered only if `admit` allows it;
    /// each admitted Steam ID becomes a peer (ids from 1, never reused).
    pub fn host(wire: W, admit: impl FnMut(u64) -> bool + Send + 'static) -> Self {
        MessagesTransport {
            wire,
            role: Role::Host {
                admit: Box::new(admit),
                by_id: HashMap::new(),
                by_peer: HashMap::new(),
                next: 1,
            },
            events: VecDeque::new(),
        }
    }

    /// A client of the host with Steam ID `host`. It starts saying hello at
    /// the first `poll`; `Connected(HOST_PEER)` follows the host's welcome,
    /// or `Disconnected(HOST_PEER)` if none comes within `timeout`.
    pub fn client(wire: W, host: u64, timeout: Duration) -> Self {
        MessagesTransport {
            wire,
            role: Role::Client {
                host,
                state: ClientState::Connecting,
                started: Instant::now(),
                last_hello: None,
                timeout,
            },
            events: VecDeque::new(),
        }
    }

    /// The wire underneath.
    pub fn wire(&mut self) -> &mut W {
        &mut self.wire
    }

    /// The Steam ID behind a peer (on a client, the host's).
    pub fn steam_id(&self, peer: PeerId) -> Option<u64> {
        match &self.role {
            Role::Host { by_peer, .. } => by_peer.get(&peer).copied(),
            Role::Client { host, state, .. } => {
                (peer == HOST_PEER && *state == ClientState::Connected).then_some(*host)
            }
        }
    }

    /// Whether a client is connected (always false on a host).
    pub fn is_connected(&self) -> bool {
        matches!(
            self.role,
            Role::Client {
                state: ClientState::Connected,
                ..
            }
        )
    }

    /// Sends hellos, reads the wire and turns what came in into events.
    fn step(&mut self) {
        let now = Instant::now();
        if let Role::Client {
            host,
            state,
            started,
            last_hello,
            timeout,
        } = &mut self.role
        {
            if *state == ClientState::Connecting {
                if now.duration_since(*started) >= *timeout {
                    *state = ClientState::Closed;
                    self.events
                        .push_back(TransportEvent::Disconnected(HOST_PEER));
                } else if last_hello.map_or(true, |t| now.duration_since(t) >= HELLO_EVERY) {
                    *last_hello = Some(now);
                    // A failed send is retried with the next hello.
                    let _ = self.wire.send(*host, CHANNEL, &hello(), true);
                }
            }
        }
        for (from, msg) in self.wire.receive(CHANNEL) {
            self.incoming(from, &msg);
        }
        for who in self.wire.failed() {
            self.lost(who);
        }
    }

    fn incoming(&mut self, from: u64, msg: &[u8]) {
        let Some((&kind, rest)) = msg.split_first() else {
            return;
        };
        match &mut self.role {
            Role::Host {
                admit,
                by_id,
                by_peer,
                next,
            } => match kind {
                HELLO => {
                    if rest.len() != HELLO_MAGIC.len() + 1
                        || &rest[..HELLO_MAGIC.len()] != HELLO_MAGIC
                        || rest[HELLO_MAGIC.len()] != TRANSPORT_VERSION
                    {
                        return;
                    }
                    if let Entry::Vacant(slot) = by_id.entry(from) {
                        if !admit(from) {
                            return;
                        }
                        let peer = *next;
                        *next += 1;
                        slot.insert(peer);
                        by_peer.insert(peer, from);
                        self.events.push_back(TransportEvent::Connected(peer));
                    }
                    // Also answers a repeated hello whose welcome was lost.
                    let _ = self.wire.send(from, CHANNEL, &[WELCOME], true);
                }
                DATA => {
                    if let Some(&peer) = by_id.get(&from) {
                        self.events
                            .push_back(TransportEvent::Packet(peer, rest.to_vec()));
                    }
                }
                BYE => {
                    if let Some(peer) = by_id.remove(&from) {
                        by_peer.remove(&peer);
                        self.wire.close(from);
                        self.events.push_back(TransportEvent::Disconnected(peer));
                    }
                }
                _ => {}
            },
            Role::Client { host, state, .. } => {
                if from != *host {
                    return;
                }
                match (kind, *state) {
                    (WELCOME, ClientState::Connecting) => {
                        *state = ClientState::Connected;
                        self.events.push_back(TransportEvent::Connected(HOST_PEER));
                    }
                    (DATA, ClientState::Connected) => {
                        self.events
                            .push_back(TransportEvent::Packet(HOST_PEER, rest.to_vec()));
                    }
                    (BYE, ClientState::Connecting | ClientState::Connected) => {
                        *state = ClientState::Closed;
                        self.wire.close(from);
                        self.events
                            .push_back(TransportEvent::Disconnected(HOST_PEER));
                    }
                    _ => {}
                }
            }
        }
    }

    /// The session with `who` failed.
    fn lost(&mut self, who: u64) {
        match &mut self.role {
            Role::Host { by_id, by_peer, .. } => {
                if let Some(peer) = by_id.remove(&who) {
                    by_peer.remove(&peer);
                    self.events.push_back(TransportEvent::Disconnected(peer));
                }
            }
            Role::Client { host, state, .. } => {
                // While connecting, a failed session is retried by the next
                // hello until the timeout.
                if who == *host && *state == ClientState::Connected {
                    *state = ClientState::Closed;
                    self.events
                        .push_back(TransportEvent::Disconnected(HOST_PEER));
                }
            }
        }
    }

    fn target(&self, peer: PeerId) -> io::Result<u64> {
        self.steam_id(peer).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotConnected,
                format!("peer {peer} is not connected"),
            )
        })
    }
}

impl<W: Wire> Transport for MessagesTransport<W> {
    fn send(&mut self, peer: PeerId, packet: &[u8], how: Reliability) -> io::Result<()> {
        let to = self.target(peer)?;
        let mut msg = Vec::with_capacity(packet.len() + 1);
        msg.push(DATA);
        msg.extend_from_slice(packet);
        self.wire
            .send(to, CHANNEL, &msg, how == Reliability::Reliable)
    }

    fn poll(&mut self, timeout: Duration) -> Option<TransportEvent> {
        let end = Instant::now() + timeout;
        loop {
            if let Some(e) = self.events.pop_front() {
                return Some(e);
            }
            self.step();
            if let Some(e) = self.events.pop_front() {
                return Some(e);
            }
            let now = Instant::now();
            if now >= end {
                return None;
            }
            std::thread::sleep((end - now).min(Duration::from_millis(2)));
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        let Ok(to) = self.target(peer) else {
            return;
        };
        let _ = self.wire.send(to, CHANNEL, &[BYE], true);
        match &mut self.role {
            Role::Host { by_id, by_peer, .. } => {
                by_id.remove(&to);
                by_peer.remove(&peer);
            }
            Role::Client { state, .. } => *state = ClientState::Closed,
        }
        self.events.push_back(TransportEvent::Disconnected(peer));
    }
}

impl<W: Wire> Drop for MessagesTransport<W> {
    /// Says bye to everyone still connected.
    fn drop(&mut self) {
        let ids: Vec<u64> = match &self.role {
            Role::Host { by_id, .. } => by_id.keys().copied().collect(),
            Role::Client {
                host,
                state: ClientState::Connected,
                ..
            } => vec![*host],
            Role::Client { .. } => Vec::new(),
        };
        for id in ids {
            let _ = self.wire.send(id, CHANNEL, &[BYE], true);
        }
    }
}

/// An in-memory [`Wire`] for tests: any number of Steam IDs on one shared
/// "network", with optional loss of unreliable messages.
pub mod memory {
    use super::Wire;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::io;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Net {
        inbox: HashMap<u64, VecDeque<(u64, u32, Vec<u8>)>>,
        failed: HashMap<u64, Vec<u64>>,
        offline: HashSet<u64>,
        drop_unreliable: bool,
    }

    /// The shared network.
    #[derive(Clone, Default)]
    pub struct MemoryNet(Arc<Mutex<Net>>);

    impl MemoryNet {
        pub fn new() -> MemoryNet {
            MemoryNet::default()
        }

        /// The wire for Steam ID `me`.
        pub fn wire(&self, me: u64) -> MemoryWire {
            self.0.lock().unwrap().inbox.entry(me).or_default();
            MemoryWire {
                me,
                net: self.clone(),
            }
        }

        /// Drops every unreliable message from now on.
        pub fn drop_unreliable(&self, on: bool) {
            self.0.lock().unwrap().drop_unreliable = on;
        }

        /// Takes `who` off the network: messages to it are lost, and
        /// everyone with a session to it is told it failed.
        pub fn cut(&self, who: u64) {
            let mut n = self.0.lock().unwrap();
            n.offline.insert(who);
            let others: Vec<u64> = n.inbox.keys().copied().filter(|&k| k != who).collect();
            for o in others {
                n.failed.entry(o).or_default().push(who);
            }
        }
    }

    /// One Steam ID's end of a [`MemoryNet`].
    pub struct MemoryWire {
        me: u64,
        net: MemoryNet,
    }

    impl Wire for MemoryWire {
        fn send(&mut self, to: u64, channel: u32, data: &[u8], reliable: bool) -> io::Result<()> {
            let mut n = self.net.0.lock().unwrap();
            if n.offline.contains(&self.me) {
                return Err(io::Error::new(io::ErrorKind::NotConnected, "offline"));
            }
            if (!reliable && n.drop_unreliable) || n.offline.contains(&to) {
                return Ok(());
            }
            match n.inbox.get_mut(&to) {
                Some(q) => {
                    q.push_back((self.me, channel, data.to_vec()));
                    Ok(())
                }
                // Like Steam: sending to nobody "works" and goes nowhere.
                None => Ok(()),
            }
        }

        fn receive(&mut self, channel: u32) -> Vec<(u64, Vec<u8>)> {
            let mut n = self.net.0.lock().unwrap();
            let q = n.inbox.entry(self.me).or_default();
            let (mine, rest): (Vec<_>, Vec<_>) = q.drain(..).partition(|m| m.1 == channel);
            q.extend(rest);
            mine.into_iter().map(|(from, _, d)| (from, d)).collect()
        }

        fn failed(&mut self) -> Vec<u64> {
            let mut n = self.net.0.lock().unwrap();
            n.failed.remove(&self.me).unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::memory::{MemoryNet, MemoryWire};
    use super::*;

    const HOST: u64 = 100;
    const A: u64 = 201;
    const B: u64 = 202;
    const STRANGER: u64 = 999;
    const T: Duration = Duration::from_millis(50);

    fn host(net: &MemoryNet) -> MessagesTransport<MemoryWire> {
        MessagesTransport::host(net.wire(HOST), |id| id != STRANGER)
    }

    fn client(net: &MemoryNet, me: u64) -> MessagesTransport<MemoryWire> {
        MessagesTransport::client(net.wire(me), HOST, Duration::from_secs(2))
    }

    /// Polls both ends until `t` gives an event.
    fn next(
        t: &mut MessagesTransport<MemoryWire>,
        other: &mut MessagesTransport<MemoryWire>,
    ) -> TransportEvent {
        for _ in 0..200 {
            if let Some(e) = t.poll(Duration::from_millis(1)) {
                return e;
            }
            other.poll(Duration::from_millis(1));
        }
        panic!("no event");
    }

    #[test]
    fn connect_exchange_and_close() {
        let net = MemoryNet::new();
        let mut h = host(&net);
        let mut a = client(&net, A);
        assert!(a.send(HOST_PEER, b"early", Reliability::Reliable).is_err());
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        assert!(a.is_connected());
        assert_eq!(h.steam_id(1), Some(A));
        assert_eq!(a.steam_id(HOST_PEER), Some(HOST));

        a.send(HOST_PEER, b"ping", Reliability::Reliable).unwrap();
        assert_eq!(
            next(&mut h, &mut a),
            TransportEvent::Packet(1, b"ping".to_vec())
        );
        h.send(1, b"pong", Reliability::Unreliable).unwrap();
        // An empty packet is still a packet.
        h.send(1, b"", Reliability::Reliable).unwrap();
        assert_eq!(
            next(&mut a, &mut h),
            TransportEvent::Packet(HOST_PEER, b"pong".to_vec())
        );
        assert_eq!(
            next(&mut a, &mut h),
            TransportEvent::Packet(HOST_PEER, Vec::new())
        );

        // The host closes after a last packet: it still arrives, in order.
        h.send(1, b"last", Reliability::Reliable).unwrap();
        h.disconnect(1);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Disconnected(1));
        assert!(h.send(1, b"x", Reliability::Reliable).is_err());
        assert_eq!(
            next(&mut a, &mut h),
            TransportEvent::Packet(HOST_PEER, b"last".to_vec())
        );
        assert_eq!(
            next(&mut a, &mut h),
            TransportEvent::Disconnected(HOST_PEER)
        );
        assert!(!a.is_connected());
        assert_eq!(a.poll(T), None);
        assert_eq!(h.poll(T), None);
    }

    #[test]
    fn client_leaves_and_ids_are_not_reused() {
        let net = MemoryNet::new();
        let mut h = host(&net);
        let mut a = client(&net, A);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        a.disconnect(HOST_PEER);
        assert_eq!(a.poll(T), Some(TransportEvent::Disconnected(HOST_PEER)));
        assert_eq!(h.poll(T), Some(TransportEvent::Disconnected(1)));
        drop(a);

        // The same Steam ID comes back: a new peer id.
        let mut a2 = client(&net, A);
        assert_eq!(next(&mut h, &mut a2), TransportEvent::Connected(2));
        let mut b = client(&net, B);
        assert_eq!(next(&mut h, &mut b), TransportEvent::Connected(3));
        assert_eq!(h.steam_id(3), Some(B));
    }

    #[test]
    fn dropping_a_transport_says_bye() {
        let net = MemoryNet::new();
        let mut h = host(&net);
        let mut a = client(&net, A);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        drop(h);
        assert_eq!(a.poll(T), Some(TransportEvent::Disconnected(HOST_PEER)));
    }

    #[test]
    fn strangers_and_noise_are_ignored() {
        let net = MemoryNet::new();
        let mut h = host(&net);
        let mut s = MessagesTransport::client(net.wire(STRANGER), HOST, T * 4);
        let mut raw = net.wire(B);
        // Data before any hello, a bad hello, an empty message.
        raw.send(HOST, CHANNEL, &[DATA, 1, 2], true).unwrap();
        raw.send(HOST, CHANNEL, &[HELLO, b'X'], true).unwrap();
        raw.send(HOST, CHANNEL, &[], true).unwrap();
        raw.send(
            HOST,
            CHANNEL,
            &[HELLO, b'H', b'L', b'A', b'M', b'P', 9],
            true,
        )
        .unwrap();
        // The stranger is never admitted and gives up after its timeout.
        let mut got = None;
        for _ in 0..100 {
            assert_eq!(h.poll(Duration::from_millis(1)), None);
            if let Some(e) = s.poll(Duration::from_millis(2)) {
                got = Some(e);
                break;
            }
        }
        assert_eq!(got, Some(TransportEvent::Disconnected(HOST_PEER)));
        // A client ignores packets from anyone but its host.
        let mut a = client(&net, A);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        raw.send(A, CHANNEL, &[DATA, 7], true).unwrap();
        raw.send(A, CHANNEL, &[BYE], true).unwrap();
        assert_eq!(a.poll(T), None);
        assert!(a.is_connected());
    }

    #[test]
    fn hello_is_resent_until_the_host_is_there() {
        let net = MemoryNet::new();
        let mut a = client(&net, A);
        // No host yet: the first hellos go nowhere.
        assert_eq!(a.poll(Duration::from_millis(100)), None);
        let mut h = host(&net);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        // Extra hellos still in flight don't make a second peer.
        assert_eq!(h.poll(Duration::from_millis(600)), None);
    }

    #[test]
    fn a_failed_session_disconnects() {
        let net = MemoryNet::new();
        let mut h = host(&net);
        let mut a = client(&net, A);
        let mut b = client(&net, B);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        assert_eq!(next(&mut h, &mut b), TransportEvent::Connected(2));
        assert_eq!(next(&mut b, &mut h), TransportEvent::Connected(HOST_PEER));
        net.cut(A);
        assert_eq!(h.poll(T), Some(TransportEvent::Disconnected(1)));
        assert_eq!(h.poll(T), None);
        net.cut(HOST);
        assert_eq!(b.poll(T), Some(TransportEvent::Disconnected(HOST_PEER)));
    }

    #[test]
    fn unreliable_packets_may_be_lost() {
        let net = MemoryNet::new();
        let mut h = host(&net);
        let mut a = client(&net, A);
        assert_eq!(next(&mut h, &mut a), TransportEvent::Connected(1));
        assert_eq!(next(&mut a, &mut h), TransportEvent::Connected(HOST_PEER));
        net.drop_unreliable(true);
        a.send(HOST_PEER, b"pose", Reliability::Unreliable).unwrap();
        a.send(HOST_PEER, b"hello", Reliability::Reliable).unwrap();
        assert_eq!(
            h.poll(T),
            Some(TransportEvent::Packet(1, b"hello".to_vec()))
        );
    }
}
