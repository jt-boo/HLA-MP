//! A [`Transport`] over loopback TCP sockets, so a host and many clients can
//! run on one PC (in one process for tests, or as separate programs).
//!
//! Each packet is framed as a 4-byte little-endian length and the bytes; the
//! length's top bit marks an unreliable packet. By default nothing is
//! dropped, delayed or reordered. With [`Conditions`] (`bind_with`,
//! `connect_with`) each end holds what it receives and lets it out late,
//! lost, reordered or twice, as a real network would (see
//! [`crate::conditions`]). Each connection has a reader thread; sending
//! writes straight to the socket from the caller's thread.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::conditions::{Conditions, Held, Shaper, ShaperStats};
use crate::transport::{PeerId, Reliability, Transport, TransportEvent, HOST_PEER};

/// Largest packet accepted, in bytes.
pub const MAX_PACKET: usize = 64 * 1024;

/// How long a closing connection waits for the other side to close too.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// The length's top bit: the packet was sent unreliably.
const UNRELIABLE_BIT: u32 = 1 << 31;

enum Internal {
    Connected(PeerId, TcpStream, Arc<AtomicBool>),
    Packet(PeerId, Vec<u8>, Reliability),
    Disconnected(PeerId),
}

struct Writer {
    stream: TcpStream,
    closing: Arc<AtomicBool>,
}

/// The parts shared by both ends: the event queue and the open writers.
struct Core {
    rx: Receiver<Internal>,
    writers: HashMap<PeerId, Writer>,
    /// Holds what arrives when network conditions are set.
    shaper: Option<Shaper>,
    /// Writers of connections whose `Connected` is still held.
    pending: HashMap<PeerId, Writer>,
}

impl Core {
    fn new(rx: Receiver<Internal>, cond: Conditions) -> Core {
        Core {
            rx,
            writers: HashMap::new(),
            shaper: (!cond.is_none()).then(|| Shaper::new(cond)),
            pending: HashMap::new(),
        }
    }

    fn send(&mut self, peer: PeerId, packet: &[u8], how: Reliability) -> io::Result<()> {
        if packet.len() > MAX_PACKET {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "packet too large",
            ));
        }
        let w = self
            .writers
            .get_mut(&peer)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "no such peer"))?;
        let mut frame = Vec::with_capacity(4 + packet.len());
        let mut len = packet.len() as u32;
        if how == Reliability::Unreliable {
            len |= UNRELIABLE_BIT;
        }
        frame.extend_from_slice(&len.to_le_bytes());
        frame.extend_from_slice(packet);
        w.stream.write_all(&frame)
    }

    fn poll(&mut self, timeout: Duration) -> Option<TransportEvent> {
        if self.shaper.is_some() {
            return self.poll_shaped(timeout);
        }
        let ev = match self.rx.recv_timeout(timeout) {
            Ok(ev) => ev,
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => return None,
        };
        Some(match ev {
            Internal::Connected(peer, stream, closing) => {
                self.writers.insert(peer, Writer { stream, closing });
                TransportEvent::Connected(peer)
            }
            Internal::Packet(peer, bytes, _) => TransportEvent::Packet(peer, bytes),
            Internal::Disconnected(peer) => {
                self.writers.remove(&peer);
                TransportEvent::Disconnected(peer)
            }
        })
    }

    /// Hands what arrived to the shaper.
    fn admit(&mut self, ev: Internal) {
        let now = Instant::now();
        let shaper = self.shaper.as_mut().expect("shaped");
        match ev {
            Internal::Connected(peer, stream, closing) => {
                self.pending.insert(peer, Writer { stream, closing });
                shaper.admit(now, Held::Connected(peer));
            }
            Internal::Packet(peer, bytes, how) => shaper.admit_packet(now, peer, bytes, how),
            Internal::Disconnected(peer) => shaper.admit(now, Held::Disconnected(peer)),
        }
    }

    /// `poll` with network conditions: everything waits in the shaper until
    /// it is due.
    fn poll_shaped(&mut self, timeout: Duration) -> Option<TransportEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            while let Ok(ev) = self.rx.try_recv() {
                self.admit(ev);
            }
            let now = Instant::now();
            let shaper = self.shaper.as_mut().expect("shaped");
            if let Some(held) = shaper.pop_due(now) {
                return Some(match held {
                    Held::Connected(peer) => {
                        if let Some(w) = self.pending.remove(&peer) {
                            self.writers.insert(peer, w);
                        }
                        TransportEvent::Connected(peer)
                    }
                    Held::Packet(peer, bytes) => TransportEvent::Packet(peer, bytes),
                    Held::Disconnected(peer) => {
                        self.writers.remove(&peer);
                        self.pending.remove(&peer);
                        TransportEvent::Disconnected(peer)
                    }
                });
            }
            if now >= deadline {
                return None;
            }
            let until = shaper.next_due().map_or(deadline, |d| d.min(deadline));
            match self.rx.recv_timeout(until.saturating_duration_since(now)) {
                Ok(ev) => self.admit(ev),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    // Nothing more can arrive: wait only for what is held.
                    let rest = until.saturating_duration_since(Instant::now());
                    if self.shaper.as_ref().map_or(true, |s| s.is_empty()) {
                        return None;
                    }
                    thread::sleep(rest);
                }
            }
        }
    }

    fn stats(&self) -> Option<ShaperStats> {
        self.shaper.as_ref().map(|s| s.stats)
    }

    fn disconnect(&mut self, peer: PeerId) {
        if let Some(w) = self.writers.get(&peer) {
            // Shut only our sending side: what was sent still arrives, and the
            // reader thread drains until the other side closes (or a timeout).
            w.closing.store(true, Ordering::SeqCst);
            let _ = w.stream.shutdown(Shutdown::Write);
        }
    }

    fn close_all(&mut self) {
        for w in self.writers.values().chain(self.pending.values()) {
            w.closing.store(true, Ordering::SeqCst);
            let _ = w.stream.shutdown(Shutdown::Write);
        }
    }
}

/// Reads frames until the connection ends, then reports it gone.
fn reader(peer: PeerId, mut stream: TcpStream, closing: Arc<AtomicBool>, tx: Sender<Internal>) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut close_started: Option<Instant> = None;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                loop {
                    if buf.len() < 4 {
                        break;
                    }
                    let raw = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
                    let how = if raw & UNRELIABLE_BIT != 0 {
                        Reliability::Unreliable
                    } else {
                        Reliability::Reliable
                    };
                    let len = (raw & !UNRELIABLE_BIT) as usize;
                    if len > MAX_PACKET {
                        let _ = stream.shutdown(Shutdown::Both);
                        let _ = tx.send(Internal::Disconnected(peer));
                        return;
                    }
                    if buf.len() < 4 + len {
                        break;
                    }
                    let packet = buf[4..4 + len].to_vec();
                    buf.drain(..4 + len);
                    if tx.send(Internal::Packet(peer, packet, how)).is_err() {
                        return;
                    }
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
        if closing.load(Ordering::SeqCst) {
            let started = *close_started.get_or_insert_with(Instant::now);
            if started.elapsed() > CLOSE_WAIT {
                break;
            }
        }
    }
    let _ = tx.send(Internal::Disconnected(peer));
}

fn start_conn(peer: PeerId, stream: TcpStream, tx: &Sender<Internal>) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let writer = stream.try_clone()?;
    let closing = Arc::new(AtomicBool::new(false));
    // Queue Connected before the reader can queue any packet.
    let _ = tx.send(Internal::Connected(peer, writer, closing.clone()));
    let tx = tx.clone();
    thread::Builder::new()
        .name(format!("hlamp-net-local-{peer}"))
        .spawn(move || reader(peer, stream, closing, tx))?;
    Ok(())
}

/// The host end: listens on a loopback port and takes any number of clients.
pub struct LocalHost {
    core: Core,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
}

impl LocalHost {
    /// Listens on `addr`; use `"127.0.0.1:0"` for any free port, then
    /// [`LocalHost::local_addr`] to find it.
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<LocalHost> {
        LocalHost::bind_with(addr, Conditions::none())
    }

    /// [`LocalHost::bind`], with what clients send passing through `cond`.
    pub fn bind_with(addr: impl ToSocketAddrs, cond: Conditions) -> io::Result<LocalHost> {
        let listener = TcpListener::bind(addr)?;
        let addr = listener.local_addr()?;
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        thread::Builder::new()
            .name("hlamp-net-local-accept".into())
            .spawn(move || {
                let mut next: PeerId = 1;
                for stream in listener.incoming() {
                    if stop2.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = stream {
                        if start_conn(next, stream, &tx).is_ok() {
                            next += 1;
                        }
                    }
                }
            })?;
        Ok(LocalHost {
            core: Core::new(rx, cond),
            addr,
            stop,
        })
    }

    /// Where clients connect.
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// What the network conditions did so far (`None` without any).
    pub fn net_stats(&self) -> Option<ShaperStats> {
        self.core.stats()
    }
}

impl Transport for LocalHost {
    fn send(&mut self, peer: PeerId, packet: &[u8], how: Reliability) -> io::Result<()> {
        self.core.send(peer, packet, how)
    }
    fn poll(&mut self, timeout: Duration) -> Option<TransportEvent> {
        self.core.poll(timeout)
    }
    fn disconnect(&mut self, peer: PeerId) {
        self.core.disconnect(peer)
    }
}

impl Drop for LocalHost {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.core.close_all();
        // Wake the accept loop so it sees `stop`.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
    }
}

/// The client end: one connection to a host, which is peer [`HOST_PEER`].
pub struct LocalClient {
    core: Core,
}

impl LocalClient {
    pub fn connect(addr: impl ToSocketAddrs) -> io::Result<LocalClient> {
        LocalClient::connect_with(addr, Conditions::none())
    }

    /// [`LocalClient::connect`], with what the host sends passing through
    /// `cond`.
    pub fn connect_with(addr: impl ToSocketAddrs, cond: Conditions) -> io::Result<LocalClient> {
        let stream = TcpStream::connect(addr)?;
        let (tx, rx) = channel();
        start_conn(HOST_PEER, stream, &tx)?;
        Ok(LocalClient {
            core: Core::new(rx, cond),
        })
    }

    /// What the network conditions did so far (`None` without any).
    pub fn net_stats(&self) -> Option<ShaperStats> {
        self.core.stats()
    }
}

impl Transport for LocalClient {
    fn send(&mut self, peer: PeerId, packet: &[u8], how: Reliability) -> io::Result<()> {
        self.core.send(peer, packet, how)
    }
    fn poll(&mut self, timeout: Duration) -> Option<TransportEvent> {
        self.core.poll(timeout)
    }
    fn disconnect(&mut self, peer: PeerId) {
        self.core.disconnect(peer)
    }
}

impl Drop for LocalClient {
    fn drop(&mut self) {
        self.core.close_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(t: &mut impl Transport) -> TransportEvent {
        t.poll(Duration::from_secs(5)).expect("an event within 5 s")
    }

    #[test]
    fn packets_travel_both_ways_and_close_is_seen() {
        let mut host = LocalHost::bind("127.0.0.1:0").unwrap();
        let mut c = LocalClient::connect(host.local_addr()).unwrap();
        assert_eq!(next(&mut c), TransportEvent::Connected(HOST_PEER));
        let peer = match next(&mut host) {
            TransportEvent::Connected(p) => p,
            e => panic!("{e:?}"),
        };
        c.send(HOST_PEER, b"hi", Reliability::Reliable).unwrap();
        let big = vec![7u8; 20_000];
        c.send(HOST_PEER, &big, Reliability::Unreliable).unwrap();
        assert_eq!(
            next(&mut host),
            TransportEvent::Packet(peer, b"hi".to_vec())
        );
        assert_eq!(next(&mut host), TransportEvent::Packet(peer, big));
        host.send(peer, b"bye", Reliability::Reliable).unwrap();
        host.disconnect(peer);
        assert_eq!(
            next(&mut c),
            TransportEvent::Packet(HOST_PEER, b"bye".to_vec())
        );
        assert_eq!(next(&mut c), TransportEvent::Disconnected(HOST_PEER));
        drop(c);
        assert_eq!(next(&mut host), TransportEvent::Disconnected(peer));
        assert!(host.send(peer, b"x", Reliability::Reliable).is_err());
    }

    #[test]
    fn conditions_delay_reliable_in_order_and_drop_only_unreliable() {
        let mut cond = Conditions::bad(5);
        cond.loss = 0.3;
        let mut host = LocalHost::bind_with("127.0.0.1:0", cond).unwrap();
        let mut c = LocalClient::connect(host.local_addr()).unwrap();
        assert_eq!(next(&mut c), TransportEvent::Connected(HOST_PEER));
        let peer = match next(&mut host) {
            TransportEvent::Connected(p) => p,
            e => panic!("{e:?}"),
        };
        let sent = Instant::now();
        for i in 0..200u32 {
            let how = if i % 2 == 0 {
                Reliability::Reliable
            } else {
                Reliability::Unreliable
            };
            c.send(HOST_PEER, &i.to_le_bytes(), how).unwrap();
        }
        drop(c);
        let mut got = Vec::new();
        let mut first_at = None;
        loop {
            match next(&mut host) {
                TransportEvent::Packet(p, b) => {
                    assert_eq!(p, peer);
                    first_at.get_or_insert_with(|| sent.elapsed());
                    got.push(u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                }
                TransportEvent::Disconnected(p) => {
                    assert_eq!(p, peer);
                    break;
                }
                e => panic!("{e:?}"),
            }
        }
        assert!(
            first_at.unwrap() >= Duration::from_millis(45),
            "{first_at:?}"
        );
        let reliable: Vec<u32> = got.iter().copied().filter(|i| i % 2 == 0).collect();
        assert_eq!(reliable, (0..200).step_by(2).collect::<Vec<_>>());
        let unreliable = got.iter().filter(|i| *i % 2 == 1).count();
        assert!(
            unreliable < 95,
            "about 30% of 100 lost: {unreliable} arrived"
        );
        let stats = host.net_stats().unwrap();
        assert_eq!(stats.reliable, 100);
        assert_eq!(stats.unreliable, 100);
    }

    #[test]
    fn oversized_packets_are_refused() {
        let mut host = LocalHost::bind("127.0.0.1:0").unwrap();
        let mut c = LocalClient::connect(host.local_addr()).unwrap();
        next(&mut c);
        next(&mut host);
        let err = c
            .send(HOST_PEER, &vec![0; MAX_PACKET + 1], Reliability::Reliable)
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}
