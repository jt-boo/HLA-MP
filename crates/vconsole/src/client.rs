//! A threaded VConsole client that reconnects on its own.
//!
//! One background thread connects to the game (by default 127.0.0.1:29000),
//! reads packets and turns them into [`Event`]s on a channel. Commands are
//! written straight to the socket from the caller's thread. If the game closes
//! the connection, or is not running yet, the thread keeps retrying until the
//! client is closed (unless [`Options::reconnect`] is off).
//!
//! The game accepts one VConsole client at a time: a second one is let in at
//! the TCP level but gets no output (HM-4). Close the `vconsole2.exe` window
//! before connecting.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::codec::{Decoder, EncodeError, Kind, Packet};

/// The line the game prints before replaying output saved from before we
/// connected.
pub const BUFFERED_START: &str = "=== VConsole Buffered Messages ===";
/// The line the game prints after that replay.
pub const BUFFERED_END: &str = "=== End VConsole Buffered Messages ===";

/// The game's default VConsole address.
pub fn default_addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 29000))
}

/// How the client connects.
#[derive(Clone, Debug)]
pub struct Options {
    pub addr: SocketAddr,
    /// Keep retrying after a failed connect or a dropped connection.
    pub reconnect: bool,
    /// Wait between connection attempts.
    pub retry_delay: Duration,
    /// Give up on one connection attempt after this long.
    pub connect_timeout: Duration,
    /// Send a `VFCS` (focused) packet after connecting, as KCOM did.
    pub send_focus: bool,
    /// Also deliver packets other than `PRNT` (`AINF`, `CVAR`, ...) as
    /// [`Event::Packet`]. Off by default: the game sends about 5,900 `CVAR`
    /// packets on every connect.
    pub raw_packets: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            addr: default_addr(),
            reconnect: true,
            retry_delay: Duration::from_millis(500),
            connect_timeout: Duration::from_secs(2),
            send_focus: false,
            raw_packets: false,
        }
    }
}

impl Options {
    pub fn new(addr: SocketAddr) -> Options {
        Options {
            addr,
            ..Options::default()
        }
    }
}

/// Something that happened on the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Connected (again).
    Connected,
    /// One line of console output, without its line ending. `buffered` is
    /// true for output the game saved from before we connected (between
    /// [`BUFFERED_START`] and [`BUFFERED_END`], both included), so it is not
    /// mistaken for something that just happened.
    Line { text: String, buffered: bool },
    /// A packet that is not `PRNT` (only with [`Options::raw_packets`]).
    Packet(Packet),
    /// The connection dropped or could not be made.
    Disconnected { reason: String },
}

/// Why a command could not be sent.
#[derive(Debug)]
pub enum SendError {
    NotConnected,
    Encode(EncodeError),
    Io(io::Error),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::NotConnected => write!(f, "not connected to the game's console"),
            SendError::Encode(e) => write!(f, "{e}"),
            SendError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SendError {}

struct Shared {
    stream: Mutex<Option<TcpStream>>,
    stop: AtomicBool,
    /// True while the thread may be inside `TcpStream::connect_timeout`,
    /// which can't be woken: closing then leaves the thread to finish on its
    /// own instead of waiting for it (HM-221).
    connecting: AtomicBool,
}

/// A running VConsole connection. Dropping it closes the connection.
pub struct Client {
    shared: Arc<Shared>,
    events: Receiver<Event>,
    thread: Option<JoinHandle<()>>,
}

impl Client {
    /// Starts connecting in the background and returns at once. Watch for
    /// [`Event::Connected`], or use [`Client::wait_connected`].
    pub fn connect(opts: Options) -> Client {
        let shared = Arc::new(Shared {
            stream: Mutex::new(None),
            stop: AtomicBool::new(false),
            connecting: AtomicBool::new(false),
        });
        let (tx, rx) = mpsc::channel();
        let worker = shared.clone();
        let thread = thread::Builder::new()
            .name("vconsole".into())
            .spawn(move || run(opts, worker, tx))
            .expect("spawn vconsole thread");
        Client {
            shared,
            events: rx,
            thread: Some(thread),
        }
    }

    /// Whether a connection is open right now.
    pub fn is_connected(&self) -> bool {
        self.shared.stream.lock().unwrap().is_some()
    }

    /// Sends one console command (or several joined with `;`).
    pub fn send_command(&self, text: &str) -> Result<(), SendError> {
        let packet = Packet::command(text).map_err(SendError::Encode)?;
        self.send_packet(&packet)
    }

    /// Sends any packet.
    pub fn send_packet(&self, packet: &Packet) -> Result<(), SendError> {
        let bytes = packet.encode().map_err(SendError::Encode)?;
        let mut guard = self.shared.stream.lock().unwrap();
        let stream = guard.as_mut().ok_or(SendError::NotConnected)?;
        stream.write_all(&bytes).map_err(SendError::Io)
    }

    /// The next event, waiting up to `timeout`.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<Event> {
        self.events.recv_timeout(timeout).ok()
    }

    /// The next event if there is one already.
    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Waits until connected. Events received while waiting are dropped.
    pub fn wait_connected(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        loop {
            if self.is_connected() {
                return true;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            match self
                .events
                .recv_timeout(left.min(Duration::from_millis(50)))
            {
                Ok(Event::Connected) => return true,
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    /// Waits for a new (not buffered) console line that `matches` accepts and
    /// returns it. Other events received while waiting are dropped.
    pub fn wait_for_line(
        &self,
        timeout: Duration,
        mut matches: impl FnMut(&str) -> bool,
    ) -> Option<String> {
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            match self.events.recv_timeout(left) {
                Ok(Event::Line {
                    text,
                    buffered: false,
                }) if matches(&text) => return Some(text),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }

    /// Closes the connection and stops the background thread. Returns at
    /// once if the thread is in a connect attempt: that can't be cut short
    /// (on Windows a connect to a port nothing listens on takes about 2 s),
    /// so the thread is left to see the stop flag when it ends and exit on
    /// its own. Otherwise it waits for the thread, which takes at most about
    /// 100 ms.
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(s) = self.shared.stream.lock().unwrap().take() {
            let _ = s.shutdown(Shutdown::Both);
        }
        if let Some(t) = self.thread.take() {
            // `run` sets `connecting` before it checks `stop`, and we set
            // `stop` before we read `connecting`, so either the thread sees
            // the stop and never connects, or we see it connecting and don't
            // wait.
            if !self.shared.connecting.load(Ordering::SeqCst) {
                let _ = t.join();
            }
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.shutdown();
    }
}

const POLL: Duration = Duration::from_millis(100);

fn run(opts: Options, shared: Arc<Shared>, tx: Sender<Event>) {
    loop {
        shared.connecting.store(true, Ordering::SeqCst);
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        let connected = TcpStream::connect_timeout(&opts.addr, opts.connect_timeout);
        shared.connecting.store(false, Ordering::SeqCst);
        let reason = match connected {
            Ok(stream) => serve(&opts, &shared, &tx, stream),
            Err(e) => format!("could not connect to {}: {e}", opts.addr),
        };
        *shared.stream.lock().unwrap() = None;
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        if tx.send(Event::Disconnected { reason }).is_err() || !opts.reconnect {
            break;
        }
        let until = Instant::now() + opts.retry_delay;
        while Instant::now() < until && !shared.stop.load(Ordering::SeqCst) {
            thread::sleep(POLL.min(opts.retry_delay));
        }
    }
}

/// Reads one connection until it ends; returns why it ended.
fn serve(opts: &Options, shared: &Shared, tx: &Sender<Event>, mut stream: TcpStream) -> String {
    let _ = stream.set_nodelay(true);
    if let Err(e) = stream.set_read_timeout(Some(POLL)) {
        return format!("socket setup failed: {e}");
    }
    let writer = match stream.try_clone() {
        Ok(w) => w,
        Err(e) => return format!("socket setup failed: {e}"),
    };
    {
        let mut guard = shared.stream.lock().unwrap();
        if shared.stop.load(Ordering::SeqCst) {
            return "closed".into();
        }
        *guard = Some(writer);
        if opts.send_focus {
            if let Some(w) = guard.as_mut() {
                let _ = w.write_all(&Packet::focus(true).encode().unwrap());
            }
        }
    }
    if tx.send(Event::Connected).is_err() {
        return "nobody is listening".into();
    }

    let mut decoder = Decoder::new();
    let mut buffered = false;
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return "closed".into();
        }
        let n = match stream.read(&mut chunk) {
            Ok(0) => return "the game closed the connection".into(),
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return format!("read failed: {e}"),
        };
        decoder.push(&chunk[..n]);
        loop {
            let packet = match decoder.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => break,
                Err(e) => return format!("bad data from the game: {e}"),
            };
            if packet.kind == Kind::PRNT {
                let print = packet.as_print().expect("PRNT");
                for line in print.lines() {
                    if line.contains(BUFFERED_START) {
                        buffered = true;
                    }
                    let ev = Event::Line {
                        text: line.to_string(),
                        buffered,
                    };
                    if line.contains(BUFFERED_END) {
                        buffered = false;
                    }
                    if tx.send(ev).is_err() {
                        return "nobody is listening".into();
                    }
                }
            } else if opts.raw_packets && tx.send(Event::Packet(packet)).is_err() {
                return "nobody is listening".into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// HM-221: closing while the thread is in a long connect attempt must not
    /// wait for it. On Windows a connect to a port nothing listens on takes
    /// about 2 s; elsewhere it is refused at once, and the test still checks
    /// that close is quick.
    #[test]
    fn close_does_not_wait_for_a_connect_attempt() {
        let addr = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let client = Client::connect(Options {
            retry_delay: Duration::from_millis(10),
            connect_timeout: Duration::from_secs(5),
            ..Options::new(addr)
        });
        thread::sleep(Duration::from_millis(100));
        let start = Instant::now();
        client.close();
        let took = start.elapsed();
        assert!(took < Duration::from_millis(500), "close took {took:?}");
    }
}
