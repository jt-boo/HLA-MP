//! The launch's command port (HM-346): console lines from outside, for a
//! test that drives a running game.
//!
//! The game takes one console client at a time and the launcher is it
//! (docs/systems/console-link.md), so nothing else can reach a game while a
//! launch runs. With `--command-port N` the launcher listens on
//! 127.0.0.1:N (never another address): every line a client sends is sent
//! on to the game as a console command, and every line the game's console
//! prints is sent back to every connected client. Off unless asked for.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

/// The longest line taken: the game drops longer commands anyway.
pub const MAX_LINE: usize = 510;

pub struct CommandPort {
    addr: SocketAddr,
    rx: Receiver<String>,
    clients: Arc<Mutex<Vec<TcpStream>>>,
}

impl CommandPort {
    /// Listens on 127.0.0.1:`port` (0: any free port, for tests).
    pub fn open(port: u16) -> std::io::Result<CommandPort> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let addr = listener.local_addr()?;
        let (tx, rx) = channel();
        let clients: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
        let list = clients.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if let Ok(out) = stream.try_clone() {
                    list.lock().unwrap().push(out);
                }
                let tx = tx.clone();
                thread::spawn(move || read_lines(stream, tx));
            }
        });
        Ok(CommandPort { addr, rx, clients })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The command lines received since the last call, oldest first.
    pub fn take(&self) -> Vec<String> {
        self.rx.try_iter().collect()
    }

    /// A console tap that sends each game line to every client; a client
    /// that has gone is dropped.
    pub fn echo(&self) -> impl FnMut(&str) + Send + 'static {
        let clients = self.clients.clone();
        move |line: &str| {
            let mut list = clients.lock().unwrap();
            let text = format!("{}\n", line.trim_end());
            list.retain_mut(|c| c.write_all(text.as_bytes()).is_ok());
        }
    }
}

fn read_lines(stream: TcpStream, tx: Sender<String>) {
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        let line = line.trim();
        if line.is_empty() || line.len() > MAX_LINE {
            continue;
        }
        if tx.send(line.to_string()).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn lines_in_and_console_lines_out() {
        let port = CommandPort::open(0).unwrap();
        assert!(port.addr().ip().is_loopback());
        let mut c = TcpStream::connect(port.addr()).unwrap();
        c.write_all(b"getpos\n\n  setang 0 90 0  \n").unwrap();
        let start = Instant::now();
        let mut got = Vec::new();
        while got.len() < 2 && start.elapsed() < Duration::from_secs(5) {
            got.extend(port.take());
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got, ["getpos", "setang 0 90 0"]);

        let mut echo = port.echo();
        echo("setpos 1 2 3;setang 0 0 0\r\n");
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut back = String::new();
        BufReader::new(c).read_line(&mut back).unwrap();
        assert_eq!(back, "setpos 1 2 3;setang 0 0 0\n");
    }

    #[test]
    fn a_line_too_long_for_the_game_is_dropped() {
        let port = CommandPort::open(0).unwrap();
        let mut c = TcpStream::connect(port.addr()).unwrap();
        let long = "x".repeat(MAX_LINE + 1);
        c.write_all(format!("{long}\nok\n").as_bytes()).unwrap();
        let start = Instant::now();
        let mut got = Vec::new();
        while got.is_empty() && start.elapsed() < Duration::from_secs(5) {
            got.extend(port.take());
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got, ["ok"]);
    }
}
