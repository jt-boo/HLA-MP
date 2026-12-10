//! The check's steps against the fake console, playing the game's part the
//! way a real run did (see `docs/research/testing-without-vr.md`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use fake_console::{Builder, FakeConsole};
use hlamp_check::check::{self, Timeouts};
use vconsole::{Client, Options};

const MAP: &str = "a1_intro_world";

fn quick() -> Timeouts {
    Timeouts {
        connect: Duration::from_secs(5),
        menu: Duration::from_secs(5),
        map: Duration::from_secs(5),
        reply: Duration::from_millis(1500),
    }
}

/// What the fake game gets wrong, if anything.
#[derive(Clone, Copy, Default)]
struct Faults {
    addon_missing: bool,
    no_pong: bool,
    wrong_protocol: bool,
    pong_wrong_map: bool,
}

/// A fake console that answers like the game with the addon installed.
fn fake_game(faults: Faults) -> Builder {
    let map = Arc::new(Mutex::new(String::from("startup")));
    FakeConsole::builder()
        .startup_packets(50)
        .buffered(["Source2Init OK", "Player <name> has joined the game"])
        .respond(move |cmd| {
            let mut words = cmd.split_whitespace();
            let name = words.next().unwrap_or("");
            let proto = if faults.wrong_protocol { 2 } else { 1 };
            let reply = match name {
                "addon_enable" => vec![format!("Addon '{}' enabled", words.next()?)],
                "addon_play" => {
                    let m = words.next()?.to_string();
                    *map.lock().unwrap() = m.clone();
                    let mut out = vec![
                        "SwitchToLoop levelload requested:  id [3] addons [hlamp]".to_string()
                    ];
                    if !faults.addon_missing {
                        out.push("Mounting addon 'hlamp'".into());
                    }
                    out.push(format!("SV:  Spawn Server: {m}"));
                    out.push("Player <name> has joined the game".into());
                    out
                }
                "ent_create" if cmd.contains("vscripts hlamp_main") && !faults.addon_missing => {
                    vec![format!(
                        "HLAMP {proto} HELLO version=0.1.0 map={}",
                        map.lock().unwrap()
                    )]
                }
                "hlamp_ping" if !faults.no_pong => {
                    let id = words.next().unwrap_or("_");
                    let m = if faults.pong_wrong_map {
                        "other_map".to_string()
                    } else {
                        map.lock().unwrap().clone()
                    };
                    // Unrelated output first, as the real console has.
                    vec![
                        "HLAMP 1 PONG id=someone_else map=x".into(),
                        format!("HLAMP {proto} PONG id={id} map={m}"),
                    ]
                }
                _ => return None,
            };
            Some(reply)
        })
}

fn run(fake: &FakeConsole) -> (Result<check::Report, check::Failure>, Vec<String>) {
    let client = Client::connect(Options {
        retry_delay: Duration::from_millis(50),
        ..Options::new(fake.addr())
    });
    let mut steps = Vec::new();
    let r = check::run(
        &client,
        MAP,
        "4242",
        &quick(),
        &mut |s| steps.push(s.to_string()),
        &mut || true,
    );
    client.close();
    (r, steps)
}

#[test]
fn passes_against_a_game_with_the_addon() {
    let fake = fake_game(Faults::default()).start().unwrap();
    let (r, steps) = run(&fake);
    let report = r.unwrap();
    assert_eq!(report.addon_version, "0.1.0");
    assert_eq!(report.map, MAP);
    assert_eq!(report.ping_id, "4242");
    assert_eq!(steps.len(), 6, "{steps:?}");
    assert_eq!(
        fake.commands(),
        vec![
            "addon_enable hlamp".to_string(),
            format!("addon_play {MAP}"),
            check::start_command(),
            "hlamp_ping 4242".to_string(),
        ]
    );
}

#[test]
fn fails_at_load_map_when_the_addon_is_not_mounted() {
    let fake = fake_game(Faults {
        addon_missing: true,
        ..Faults::default()
    })
    .start()
    .unwrap();
    let f = run(&fake).0.unwrap_err();
    assert_eq!(f.step, "load map");
    assert!(f.reason.contains("not mounted"), "{f}");
}

#[test]
fn fails_at_ping_when_no_pong_comes() {
    let fake = fake_game(Faults {
        no_pong: true,
        ..Faults::default()
    })
    .start()
    .unwrap();
    let f = run(&fake).0.unwrap_err();
    assert_eq!(f.step, "ping");
}

#[test]
fn fails_on_another_protocol_version() {
    let fake = fake_game(Faults {
        wrong_protocol: true,
        ..Faults::default()
    })
    .start()
    .unwrap();
    let f = run(&fake).0.unwrap_err();
    assert_eq!(f.step, "start addon");
    assert!(f.reason.contains("protocol 2"), "{f}");
}

#[test]
fn fails_when_pong_names_another_map() {
    let fake = fake_game(Faults {
        pong_wrong_map: true,
        ..Faults::default()
    })
    .start()
    .unwrap();
    let f = run(&fake).0.unwrap_err();
    assert_eq!(f.step, "ping");
    assert!(f.reason.contains("other_map"), "{f}");
}

#[test]
fn fails_fast_when_the_game_is_gone() {
    // Nothing listens on this port, and the "game" has exited.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let client = Client::connect(Options {
        retry_delay: Duration::from_millis(50),
        ..Options::new(port)
    });
    let start = std::time::Instant::now();
    let f = check::run(
        &client,
        MAP,
        "1",
        &Timeouts {
            connect: Duration::from_secs(30),
            ..quick()
        },
        &mut |_| {},
        &mut || false,
    )
    .unwrap_err();
    client.close();
    assert_eq!(f.step, "connect");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_menu_that_never_comes_times_out_at_main_menu() {
    let fake = FakeConsole::builder().start().unwrap();
    let f = run(&fake).0.unwrap_err();
    assert_eq!(f.step, "main menu");
}
