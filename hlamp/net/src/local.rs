//! A [`Transport`] over loopback TCP sockets, so a host and many clients can
//! run on one PC (in one process for tests, or as separate programs).
//!
//! Each packet is framed as a 4-byte little-endian length and the bytes.
//! Unreliable packets travel the same way: nothing is dropped, which a
//! transport is allowed to do. Each connection has a reader thread; sending
//! writes straight to the socket from the caller's thread.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::transport::{PeerId, Reliability, Transport, TransportEvent, HOST_PEER};

/// Largest packet accepted, in bytes.
pub const MAX_PACKET: usize = 64 * 1024;

/// How long a closing connection waits for the other side to close too.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

enum Internal {
    Connected(PeerId, TcpStream, Arc<AtomicBool>),
    Packet(PeerId, Vec<u8>),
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
}

impl Core {
    fn send(&mut self, peer: PeerId, packet: &[u8]) -> io::Result<()> {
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
        frame.extend_from_slice(&(packet.len() as u32).to_le_bytes());
        frame.extend_from_slice(packet);
        w.stream.write_all(&frame)
    }

    fn poll(&mut self, timeout: Duration) -> Option<TransportEvent> {
        let ev = match self.rx.recv_timeout(timeout) {
            Ok(ev) => ev,
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => return None,
        };
        Some(match ev {
            Internal::Connected(peer, stream, closing) => {
                self.writers.insert(peer, Writer { stream, closing });
                TransportEvent::Connected(peer)
            }
            Internal::Packet(peer, bytes) => TransportEvent::Packet(peer, bytes),
            Internal::Disconnected(peer) => {
                self.writers.remove(&peer);
                TransportEvent::Disconnected(peer)
            }
        })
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
        for w in self.writers.values() {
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
                    let len = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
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
                    if tx.send(Internal::Packet(peer, packet)).is_err() {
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
            core: Core {
                rx,
                writers: HashMap::new(),
            },
            addr,
            stop,
        })
    }

    /// Where clients connect.
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }
}

impl Transport for LocalHost {
    fn send(&mut self, peer: PeerId, packet: &[u8], _how: Reliability) -> io::Result<()> {
        self.core.send(peer, packet)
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
        let stream = TcpStream::connect(addr)?;
        let (tx, rx) = channel();
        start_conn(HOST_PEER, stream, &tx)?;
        Ok(LocalClient {
            core: Core {
                rx,
                writers: HashMap::new(),
            },
        })
    }
}

impl Transport for LocalClient {
    fn send(&mut self, peer: PeerId, packet: &[u8], _how: Reliability) -> io::Result<()> {
        self.core.send(peer, packet)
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
