//! The vconsole client against the fake console, over real TCP sockets.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use fake_console::FakeConsole;
use vconsole::{Client, Event, Kind, Options, Packet, SendError};

const T: Duration = Duration::from_secs(5);

fn quick(addr: std::net::SocketAddr) -> Options {
    Options {
        retry_delay: Duration::from_millis(50),
        ..Options::new(addr)
    }
}

/// Collects events until `done` says stop (or the time runs out).
fn events_until(client: &Client, mut done: impl FnMut(&Event) -> bool) -> Vec<Event> {
    let mut out = Vec::new();
    while let Some(ev) = client.recv_timeout(T) {
        let stop = done(&ev);
        out.push(ev);
        if stop {
            break;
        }
    }
    out
}

fn line(text: &str, buffered: bool) -> Event {
    Event::Line {
        text: text.to_string(),
        buffered,
    }
}

#[test]
fn round_trip_command_and_reply() {
    let fake = FakeConsole::builder()
        .reply("hlamp_ping 42", ["hlamp_pong 42", "second line"])
        .start()
        .unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));

    client.send_command("hlamp_ping 42").unwrap();

    assert_eq!(
        fake.wait_for_command(T, |c| c == "hlamp_ping 42")
            .as_deref(),
        Some("hlamp_ping 42")
    );
    let evs = events_until(&client, |e| *e == line("second line", false));
    assert!(evs.contains(&line("hlamp_pong 42", false)), "{evs:?}");
    assert!(evs.contains(&line("second line", false)), "{evs:?}");
    assert_eq!(fake.commands(), vec!["hlamp_ping 42".to_string()]);
}

#[test]
fn echo_unknown_and_joined_commands() {
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));

    client
        .send_command("echo one; bogus_cmd 1; echo two")
        .unwrap();
    let evs = events_until(&client, |e| *e == line("two", false));
    let lines: Vec<_> = evs
        .iter()
        .filter_map(|e| match e {
            Event::Line { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(lines, vec!["one", "Unknown command: bogus_cmd", "two"]);
    // Recorded as sent, not split.
    assert_eq!(
        fake.commands(),
        vec!["echo one; bogus_cmd 1; echo two".to_string()]
    );
}

#[test]
fn startup_burst_and_buffered_replay() {
    let fake = FakeConsole::builder()
        .startup_packets(5900)
        .buffered(["old line 1", "Player x has joined the game"])
        .on_connect(["fresh line"])
        .start()
        .unwrap();
    let client = Client::connect(quick(fake.addr()));
    let evs = events_until(&client, |e| *e == line("fresh line", false));
    let want = vec![
        Event::Connected,
        line(vconsole::BUFFERED_START, true),
        line("old line 1", true),
        line("Player x has joined the game", true),
        line(vconsole::BUFFERED_END, true),
        line("fresh line", false),
    ];
    assert_eq!(evs, want);

    // wait_for_line skips the buffered replay.
    let fake2 = FakeConsole::builder().buffered(["READY"]).start().unwrap();
    let client2 = Client::connect(quick(fake2.addr()));
    assert!(client2.wait_connected(T));
    assert!(fake2.wait_for_client(T));
    assert_eq!(
        client2.wait_for_line(Duration::from_millis(300), |l| l == "READY"),
        None
    );
    fake2.print("READY").unwrap();
    assert_eq!(
        client2.wait_for_line(T, |l| l == "READY").as_deref(),
        Some("READY")
    );
}

#[test]
fn raw_packets_are_delivered_when_asked() {
    let fake = FakeConsole::builder()
        .startup_packets(100)
        .on_connect(["done"])
        .start()
        .unwrap();
    let client = Client::connect(Options {
        raw_packets: true,
        ..quick(fake.addr())
    });
    let evs = events_until(&client, |e| *e == line("done", false));
    let kinds: Vec<Kind> = evs
        .iter()
        .filter_map(|e| match e {
            Event::Packet(p) => Some(p.kind),
            _ => None,
        })
        .collect();
    assert_eq!(kinds.len(), 103);
    assert_eq!(&kinds[..3], &[Kind::AINF, Kind::ADON, Kind::CHAN]);
    assert!(kinds[3..].iter().all(|k| *k == Kind::CVAR));
}

#[test]
fn long_lines_and_short_reads() {
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));

    // Over 256 bytes: the size that broke KCOM's reader.
    assert!(fake.wait_for_client(T));
    let long = format!("HAND {}", "1.234567 ".repeat(60));
    let long = long.trim_end().to_string();
    let mut bytes = Packet::print(&format!("{long}\n"))
        .unwrap()
        .encode()
        .unwrap();
    bytes.extend(Packet::print("after\n").unwrap().encode().unwrap());
    fake.send_in_pieces(&bytes, 7).unwrap();

    let evs = events_until(&client, |e| *e == line("after", false));
    assert_eq!(evs, vec![line(&long, false), line("after", false)]);

    // A long command goes the other way intact too.
    let cmd = format!("echo {}", "z".repeat(2000));
    client.send_command(&cmd).unwrap();
    assert_eq!(
        fake.wait_for_command(T, |c| c.len() == cmd.len())
            .as_deref(),
        Some(cmd.as_str())
    );
}

#[test]
fn reconnects_after_the_game_drops_it() {
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));
    assert!(fake.wait_for_client(T));

    fake.kick();
    let evs = events_until(&client, |e| *e == Event::Connected);
    assert!(
        matches!(evs.first(), Some(Event::Disconnected { .. })),
        "{evs:?}"
    );
    assert_eq!(evs.last(), Some(&Event::Connected));
    assert!(fake.wait_for_connections(2, T));

    client.send_command("echo back").unwrap();
    assert_eq!(
        client.wait_for_line(T, |l| l == "back").as_deref(),
        Some("back")
    );
}

#[test]
fn reconnects_after_bad_data() {
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));
    assert!(fake.wait_for_client(T));
    // A header whose length is smaller than a header: the stream is out of step.
    fake.send_raw(b"PRNT\x00\xD3\x00\x00\x00\x04\x00\x00junk")
        .unwrap();
    let evs = events_until(&client, |e| *e == Event::Connected);
    match evs.first() {
        Some(Event::Disconnected { reason }) => assert!(reason.contains("bad data"), "{reason}"),
        other => panic!("expected a disconnect, got {other:?}"),
    }
    assert!(fake.wait_for_connections(2, T));
}

/// A loopback address nothing listens on, held for as long as the returned
/// sockets live (HM-247). Binding port 0 and dropping the listener freed the
/// port, and another test (in this binary or another one run at the same
/// time) could be handed it and accept the connect. Here the port is the
/// local end of a live connection: no listener has it, and nothing else can
/// be given it while the connection stays open.
fn closed_port() -> (SocketAddr, (TcpStream, TcpStream, TcpListener)) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let held = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (other_end, _) = listener.accept().unwrap();
    (held.local_addr().unwrap(), (held, other_end, listener))
}

#[test]
fn waits_for_the_game_to_start() {
    // A port nothing listens on: the game hasn't started yet.
    let (port, _held) = closed_port();
    let client = Client::connect(Options {
        reconnect: false,
        ..quick(port)
    });
    match client.recv_timeout(T) {
        Some(Event::Disconnected { reason }) => assert!(reason.contains("could not connect")),
        other => panic!("expected a failed connect, got {other:?}"),
    }
    assert!(matches!(
        client.send_command("echo x"),
        Err(SendError::NotConnected)
    ));

    // With reconnect on, it gets in once the console is up.
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));
    assert!(client.is_connected());
}

#[test]
fn focus_packet_on_connect() {
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(Options {
        send_focus: true,
        ..quick(fake.addr())
    });
    assert!(client.wait_connected(T));
    client.send_command("echo sync").unwrap();
    assert!(client.wait_for_line(T, |l| l == "sync").is_some());
    let packets = fake.packets();
    assert_eq!(packets[0].kind, Kind::VFCS);
    assert_eq!(packets[0].payload, vec![1]);
}

#[test]
fn close_stops_cleanly() {
    let fake = FakeConsole::start().unwrap();
    let client = Client::connect(quick(fake.addr()));
    assert!(client.wait_connected(T));
    client.close();
    // The fake sees the client leave.
    let start = std::time::Instant::now();
    while fake.has_client() && start.elapsed() < T {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!fake.has_client());
    fake.stop();
}
