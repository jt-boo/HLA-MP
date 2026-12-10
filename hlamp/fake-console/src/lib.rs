//! A fake Half-Life: Alyx console for tests.
//!
//! [`FakeConsole`] is a TCP server on 127.0.0.1 (a free port) that speaks the
//! VConsole protocol the way the game does: on connect it can send the same
//! kinds of startup packets (`AINF`, `ADON`, `CHAN`, a burst of `CVAR`) and a
//! replay of saved output between the "Buffered Messages" lines. It records
//! every command a client sends, answers commands with scripted output lines,
//! and can print lines, send raw bytes or drop the client whenever a test asks.
//!
//! Like the game, it serves one client at a time; a second connection waits
//! and gets nothing until the first one leaves.
//!
//! ```
//! use fake_console::FakeConsole;
//! use std::time::Duration;
//!
//! let fake = FakeConsole::builder().reply("hlamp_ping", ["hlamp_pong"]).start().unwrap();
//! let client = vconsole::Client::connect(vconsole::Options::new(fake.addr()));
//! assert!(client.wait_connected(Duration::from_secs(5)));
//! client.send_command("hlamp_ping").unwrap();
//! let line = client.wait_for_line(Duration::from_secs(5), |l| l == "hlamp_pong");
//! assert_eq!(line.as_deref(), Some("hlamp_pong"));
//! assert_eq!(fake.commands(), vec!["hlamp_ping".to_string()]);
//! ```

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use vconsole::{Decoder, Kind, Packet, BUFFERED_END, BUFFERED_START};

type Responder = Box<dyn Fn(&str) -> Option<Vec<String>> + Send + Sync>;

/// Sets up a [`FakeConsole`].
#[derive(Default)]
pub struct Builder {
    startup: bool,
    cvars: usize,
    buffered: Vec<String>,
    on_connect: Vec<String>,
    responders: Vec<Responder>,
    no_echo: bool,
}

impl Builder {
    /// Send game-like startup packets on connect: `AINF`, `ADON`, `CHAN`,
    /// then `cvars` `CVAR` packets (the real game sends about 5,900).
    pub fn startup_packets(mut self, cvars: usize) -> Builder {
        self.startup = true;
        self.cvars = cvars;
        self
    }

    /// Lines replayed on connect between the "Buffered Messages" lines, as
    /// the game does with output from before the client connected.
    pub fn buffered<I, S>(mut self, lines: I) -> Builder
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.buffered = lines.into_iter().map(Into::into).collect();
        self
    }

    /// Lines printed to each client right after connecting (after any
    /// startup packets and buffered replay).
    pub fn on_connect<I, S>(mut self, lines: I) -> Builder
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.on_connect = lines.into_iter().map(Into::into).collect();
        self
    }

    /// Answer the command `command` (exact match, after trimming) with these
    /// output lines.
    pub fn reply<I, S>(self, command: &str, lines: I) -> Builder
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let command = command.trim().to_string();
        let lines: Vec<String> = lines.into_iter().map(Into::into).collect();
        self.respond(move |c| (c == command).then(|| lines.clone()))
    }

    /// Answer commands with a function: `Some(lines)` prints those lines,
    /// `None` passes the command to the next responder. Commands joined with
    /// `;` are split and answered one by one, as the game runs them.
    pub fn respond(
        mut self,
        f: impl Fn(&str) -> Option<Vec<String>> + Send + Sync + 'static,
    ) -> Builder {
        self.responders.push(Box::new(f));
        self
    }

    /// Turn off the built-in `echo <text>` (which prints `<text>`, like the
    /// game) and the `Unknown command: <name>` reply for anything else.
    pub fn no_default_replies(mut self) -> Builder {
        self.no_echo = true;
        self
    }

    /// Starts listening on 127.0.0.1 on a free port.
    pub fn start(self) -> io::Result<FakeConsole> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let state = Arc::new(State {
            script: self,
            commands: Mutex::new(Vec::new()),
            packets: Mutex::new(Vec::new()),
            changed: Condvar::new(),
            client: Mutex::new(None),
            connections: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
        });
        let worker = state.clone();
        let thread = thread::Builder::new()
            .name("fake-console".into())
            .spawn(move || accept_loop(listener, worker))?;
        Ok(FakeConsole {
            addr,
            state,
            thread: Some(thread),
        })
    }
}

struct State {
    script: Builder,
    commands: Mutex<Vec<String>>,
    packets: Mutex<Vec<Packet>>,
    changed: Condvar,
    client: Mutex<Option<TcpStream>>,
    connections: AtomicUsize,
    stop: AtomicBool,
}

/// A running fake console. Dropping it stops the server.
pub struct FakeConsole {
    addr: SocketAddr,
    state: Arc<State>,
    thread: Option<JoinHandle<()>>,
}

impl FakeConsole {
    /// A fake console with the default replies only.
    pub fn start() -> io::Result<FakeConsole> {
        Builder::default().start()
    }

    pub fn builder() -> Builder {
        Builder::default()
    }

    /// The address to connect to.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Every command received so far, as sent (before `;` splitting).
    pub fn commands(&self) -> Vec<String> {
        self.state.commands.lock().unwrap().clone()
    }

    /// Every packet received so far, of any kind.
    pub fn packets(&self) -> Vec<Packet> {
        self.state.packets.lock().unwrap().clone()
    }

    /// How many clients have connected so far.
    pub fn connections(&self) -> usize {
        self.state.connections.load(Ordering::SeqCst)
    }

    /// Whether a client is connected now.
    pub fn has_client(&self) -> bool {
        self.state.client.lock().unwrap().is_some()
    }

    /// Waits for a received command that `matches` accepts.
    pub fn wait_for_command(
        &self,
        timeout: Duration,
        mut matches: impl FnMut(&str) -> bool,
    ) -> Option<String> {
        let end = Instant::now() + timeout;
        let mut guard = self.state.commands.lock().unwrap();
        loop {
            if let Some(c) = guard.iter().find(|c| matches(c)) {
                return Some(c.clone());
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            guard = self.state.changed.wait_timeout(guard, left).unwrap().0;
        }
    }

    /// Waits until at least `n` clients have connected in total.
    pub fn wait_for_connections(&self, n: usize, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while self.connections() < n {
            if Instant::now() >= end {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
        true
    }

    /// Waits until a client is connected and being served. A client's TCP
    /// connect can finish before the fake has taken it in, so wait for this
    /// before [`FakeConsole::print`] or [`FakeConsole::send_raw`].
    pub fn wait_for_client(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while !self.has_client() {
            if Instant::now() >= end {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
        true
    }

    /// Prints one output line to the connected client.
    pub fn print(&self, line: &str) -> io::Result<()> {
        let mut text = line.to_string();
        text.push('\n');
        let bytes = Packet::print(&text)
            .map_err(io::Error::other)?
            .encode()
            .map_err(io::Error::other)?;
        self.send_raw(&bytes)
    }

    /// Sends any packet to the connected client.
    pub fn send_packet(&self, packet: &Packet) -> io::Result<()> {
        self.send_raw(&packet.encode().map_err(io::Error::other)?)
    }

    /// Sends raw bytes to the connected client.
    pub fn send_raw(&self, bytes: &[u8]) -> io::Result<()> {
        send_to_client(&self.state, bytes)
    }

    /// Sends raw bytes in pieces of `size` bytes with a short pause between
    /// them, so the client sees short reads.
    pub fn send_in_pieces(&self, bytes: &[u8], size: usize) -> io::Result<()> {
        for piece in bytes.chunks(size.max(1)) {
            self.send_raw(piece)?;
            thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }

    /// Drops the connected client, as if the game had closed or crashed.
    pub fn kick(&self) {
        if let Some(s) = self.state.client.lock().unwrap().take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    /// Stops the server.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.state.stop.store(true, Ordering::SeqCst);
        self.kick();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for FakeConsole {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn send_to_client(state: &State, bytes: &[u8]) -> io::Result<()> {
    let mut guard = state.client.lock().unwrap();
    match guard.as_mut() {
        Some(s) => s.write_all(bytes),
        None => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "no client connected",
        )),
    }
}

fn accept_loop(listener: TcpListener, state: Arc<State>) {
    while !state.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                state.connections.fetch_add(1, Ordering::SeqCst);
                serve(stream, &state);
                *state.client.lock().unwrap() = None;
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn print_bytes(line: &str) -> Vec<u8> {
    let mut text = line.to_string();
    text.push('\n');
    Packet::print(&text)
        .and_then(|p| p.encode())
        .unwrap_or_default()
}

fn startup_bytes(script: &Builder) -> Vec<u8> {
    let mut out = Vec::new();
    if script.startup {
        let mut push = |kind: Kind, payload: Vec<u8>| {
            out.extend(Packet::new(kind, payload).encode().expect("startup packet"));
        };
        push(Kind::AINF, b"hlvr\0".to_vec());
        push(Kind::ADON, b"\0".to_vec());
        push(Kind::CHAN, vec![0x20; 6400]); // the game's channel list is about 6.4 KB
        for i in 0..script.cvars {
            push(Kind::CVAR, format!("fake_cvar_{i}\0").into_bytes());
        }
    }
    if !script.buffered.is_empty() {
        out.extend(print_bytes(BUFFERED_START));
        for line in &script.buffered {
            out.extend(print_bytes(line));
        }
        out.extend(print_bytes(BUFFERED_END));
    }
    for line in &script.on_connect {
        out.extend(print_bytes(line));
    }
    out
}

fn answer(script: &Builder, command: &str) -> Vec<String> {
    let command = command.trim();
    if command.is_empty() {
        return Vec::new();
    }
    for r in &script.responders {
        if let Some(lines) = r(command) {
            return lines;
        }
    }
    if script.no_echo {
        return Vec::new();
    }
    let (name, rest) = command
        .split_once(char::is_whitespace)
        .unwrap_or((command, ""));
    if name == "echo" {
        vec![rest.trim().to_string()]
    } else {
        vec![format!("Unknown command: {name}")]
    }
}

fn serve(mut stream: TcpStream, state: &State) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_nonblocking(false);
    if stream
        .set_read_timeout(Some(Duration::from_millis(50)))
        .is_err()
    {
        return;
    }
    let Ok(writer) = stream.try_clone() else {
        return;
    };
    *state.client.lock().unwrap() = Some(writer);
    if send_to_client(state, &startup_bytes(&state.script)).is_err() {
        return;
    }

    let mut decoder = Decoder::new();
    let mut chunk = vec![0u8; 64 * 1024];
    while !state.stop.load(Ordering::SeqCst) {
        let n = match stream.read(&mut chunk) {
            Ok(0) => return,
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
            Err(_) => return,
        };
        decoder.push(&chunk[..n]);
        loop {
            let packet = match decoder.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => break,
                Err(_) => return, // the game would drop a client that is out of step too
            };
            let command = packet.as_command();
            state.packets.lock().unwrap().push(packet);
            if let Some(command) = command {
                let mut out = Vec::new();
                for part in command.split(';') {
                    for line in answer(&state.script, part) {
                        out.extend(print_bytes(&line));
                    }
                }
                state.commands.lock().unwrap().push(command);
                state.changed.notify_all();
                if !out.is_empty() && send_to_client(state, &out).is_err() {
                    return;
                }
            }
        }
    }
}
