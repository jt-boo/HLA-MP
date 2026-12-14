//! The check's steps against the fake console, playing the game's part the
//! way a real run did (see `docs/research/testing-without-vr.md`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fake_console::{Builder, FakeConsole};
use hlamp_check::check::{self, Timeouts};
use hlamp_check::protocol::PROTOCOL;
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
    /// Avatars stay where they were added instead of following poses.
    avatars_stuck: bool,
    /// Removing a slot answers but leaves the avatar.
    remove_does_nothing: bool,
    /// The game says a model is not loaded when an avatar is added.
    model_not_loaded: bool,
    /// The local pose line has hands although VR is off.
    hands_without_vr: bool,
    /// Avatars jump to a new pose at once instead of gliding.
    no_smoothing: bool,
}

/// An avatar in the fake addon: its name and the pose numbers it was sent
/// (head, then each hand or nothing).
#[derive(Clone, Default)]
struct FakeAvatar {
    name: String,
    head: Option<String>,
    left: Option<String>,
    right: Option<String>,
    /// The newest pose and when it came: the fake "glides" by showing it
    /// only 20 ms later.
    target: Option<(Instant, String, Option<String>, Option<String>)>,
}

impl FakeAvatar {
    fn settle(&mut self, now: Instant, smoothing: bool) {
        if let Some((at, head, left, right)) = self.target.clone() {
            if !smoothing || now.duration_since(at) >= Duration::from_millis(20) {
                self.head = Some(head);
                self.left = left;
                self.right = right;
                self.target = None;
            }
        }
    }
}

/// Reads one `hlamp_pose` command's slot groups as the addon does.
fn fake_poses(args: &[&str]) -> Vec<(u8, String, Option<String>, Option<String>)> {
    let mut out = Vec::new();
    let mut i = 0;
    let six = |i: usize| args[i..i + 6].join(",");
    while i < args.len() {
        let slot = args[i].parse().unwrap();
        let head = six(i + 1);
        i += 7;
        let mut hands = Vec::new();
        for _ in 0..2 {
            if args[i] == "-" {
                hands.push(None);
                i += 1;
            } else {
                hands.push(Some(six(i)));
                i += 6;
            }
        }
        out.push((slot, head, hands[0].clone(), hands[1].clone()));
    }
    out
}

/// A fake console that answers like the game with the addon installed.
fn fake_game(faults: Faults) -> Builder {
    let map = Arc::new(Mutex::new(String::from("startup")));
    let slots: Arc<Mutex<BTreeMap<u8, FakeAvatar>>> = Arc::default();
    FakeConsole::builder()
        .startup_packets(50)
        .buffered(["Source2Init OK", "Player <name> has joined the game"])
        .respond(move |cmd| {
            let mut words = cmd.split_whitespace();
            let name = words.next().unwrap_or("");
            let proto = if faults.wrong_protocol {
                PROTOCOL + 1
            } else {
                PROTOCOL
            };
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
                        format!("HLAMP {proto} PONG id=someone_else map=x"),
                        format!("HLAMP {proto} PONG id={id} map={m}"),
                    ]
                }
                "hlamp_rate" => {
                    let hands = if faults.hands_without_vr {
                        "1,2,3,0,0,0"
                    } else {
                        "none"
                    };
                    vec![
                        format!("HLAMP {proto} RATE rate=30"),
                        format!(
                            "HLAMP {proto} POSE seq=1 vr=0 head=100.00,-50.00,64.00,0.00,90.00,0.00 left={hands} right=none"
                        ),
                    ]
                }
                "hlamp_add" => {
                    let slot: u8 = words.next()?.parse().ok()?;
                    let name = words.next().unwrap_or("_").to_string();
                    slots.lock().unwrap().insert(
                        slot,
                        FakeAvatar {
                            name: name.clone(),
                            ..FakeAvatar::default()
                        },
                    );
                    let mut out = Vec::new();
                    if faults.model_not_loaded {
                        out.push("Model models/hands/alyx_glove_left.vmdl requested is not loaded".into());
                    }
                    out.push(format!("HLAMP {proto} SLOT slot={slot} state=added name={name}"));
                    out
                }
                "hlamp_remove" => {
                    let slot: u8 = words.next()?.parse().ok()?;
                    if !faults.remove_does_nothing {
                        slots.lock().unwrap().remove(&slot);
                    }
                    vec![format!("HLAMP {proto} SLOT slot={slot} state=removed")]
                }
                "hlamp_pose" => {
                    let args: Vec<&str> = words.collect();
                    let mut slots = slots.lock().unwrap();
                    for (slot, head, left, right) in fake_poses(&args) {
                        if let Some(av) = slots.get_mut(&slot) {
                            if faults.avatars_stuck && av.head.is_some() {
                                continue;
                            }
                            let now = Instant::now();
                            av.settle(now, !faults.no_smoothing);
                            av.target = Some((now, head, left, right));
                            if av.head.is_none() || faults.no_smoothing {
                                av.settle(now, false);
                            }
                        }
                    }
                    vec![]
                }
                "hlamp_dump" => {
                    let mut slots = slots.lock().unwrap();
                    for av in slots.values_mut() {
                        av.settle(Instant::now(), !faults.no_smoothing);
                    }
                    let none = || "none".to_string();
                    let mut out: Vec<String> = slots
                        .iter()
                        .map(|(slot, av)| {
                            format!(
                                "HLAMP {proto} AVATAR slot={slot} name={} ok=1 head={} left={} right={}",
                                av.name,
                                av.head.clone().unwrap_or_else(none),
                                av.left.clone().unwrap_or_else(none),
                                av.right.clone().unwrap_or_else(none)
                            )
                        })
                        .collect();
                    out.push(format!("HLAMP {proto} DUMP count={}", slots.len()));
                    out
                }
                _ => return None,
            };
            Some(reply)
        })
}

fn run(fake: &FakeConsole) -> (Result<check::Report, check::Failure>, Vec<String>) {
    run_with(fake, &quick())
}

/// `run` with its own timeouts, for a test that expects one step to time
/// out: it shortens only that step, so it doesn't sit out the full 5 s.
fn run_with(
    fake: &FakeConsole,
    timeouts: &Timeouts,
) -> (Result<check::Report, check::Failure>, Vec<String>) {
    let client = Client::connect(Options {
        retry_delay: Duration::from_millis(50),
        ..Options::new(fake.addr())
    });
    let mut steps = Vec::new();
    let r = check::run(
        &client,
        MAP,
        "4242",
        timeouts,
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
    // The Mounting line never comes, so the map step times out: keep it short.
    let f = run_with(
        &fake,
        &Timeouts {
            map: Duration::from_millis(300),
            ..quick()
        },
    )
    .0
    .unwrap_err();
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
    assert!(
        f.reason.contains(&format!("protocol {}", PROTOCOL + 1)),
        "{f}"
    );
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
    // Nothing listens on this port, and the "game" has exited. The port is
    // the local end of a live connection, so no other test running at the
    // same time can be given it and answer (HM-247).
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let held = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let _other_end = listener.accept().unwrap();
    let port = held.local_addr().unwrap();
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
    // It says the game exited, not that the console timed out (P-6-F-13).
    assert!(
        f.reason
            .contains("the game exited before its console answered"),
        "{f}"
    );
    assert!(!f.reason.contains("within"), "{f}");
    // check::run gives up after about 250 ms, and close doesn't wait for the
    // connect attempt still running (HM-221: it used to take 2 s).
    let took = start.elapsed();
    assert!(took < Duration::from_secs(1), "took {took:?}");
}

#[test]
fn a_menu_that_never_comes_times_out_at_main_menu() {
    let fake = FakeConsole::builder().start().unwrap();
    // The menu never comes, so the menu step times out: keep it short.
    let f = run_with(
        &fake,
        &Timeouts {
            menu: Duration::from_millis(300),
            ..quick()
        },
    )
    .0
    .unwrap_err();
    assert_eq!(f.step, "main menu");
    // The link never dropped, so the timeout says nothing about it.
    assert!(!f.reason.contains("console link"), "{f}");
}

#[test]
fn a_timeout_says_the_console_link_dropped() {
    // The game drops the connection while the check waits for the menu
    // (as a crashing game would with --attach, where nothing else tells the
    // check the game is gone). The timeout names the drop and its reason.
    let fake = FakeConsole::builder().start().unwrap();
    let f = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            fake.kick();
        });
        run_with(
            &fake,
            &Timeouts {
                menu: Duration::from_millis(1000),
                ..quick()
            },
        )
        .0
        .unwrap_err()
    });
    assert_eq!(f.step, "main menu");
    assert!(f.reason.starts_with("nothing came within"), "{f}");
    assert!(f.reason.contains("the console link dropped"), "{f}");
}

/// Runs the ping check, then the avatar check, on one connection.
fn run_avatars(fake: &FakeConsole) -> (Result<check::AvatarReport, check::Failure>, Vec<String>) {
    let client = Client::connect(Options {
        retry_delay: Duration::from_millis(50),
        ..Options::new(fake.addr())
    });
    let mut steps = Vec::new();
    check::run(&client, MAP, "1", &quick(), &mut |_| {}, &mut || true).unwrap();
    let r = check::avatars(
        &client,
        &quick(),
        &mut |s| steps.push(s.to_string()),
        &mut || true,
    );
    client.close();
    (r, steps)
}

fn avatar_fault(faults: Faults) -> check::Failure {
    let fake = fake_game(faults).start().unwrap();
    run_avatars(&fake).0.unwrap_err()
}

#[test]
fn avatar_check_passes_against_a_working_addon() {
    let fake = fake_game(Faults::default()).start().unwrap();
    let (r, steps) = run_avatars(&fake);
    let report = r.unwrap();
    assert!(!report.local.vr);
    assert_eq!(report.local.pose.head.pos, [100.0, -50.0, 64.0]);
    assert_eq!(report.updates, check::UPDATES);
    assert!(report.worst_error <= 0.01, "{}", report.worst_error);
    assert_eq!(steps.len(), 6, "{steps:?}");

    let cmds = fake.commands();
    assert!(cmds.contains(&"hlamp_add 0 bot_a".to_string()), "{cmds:?}");
    assert!(cmds.contains(&"hlamp_add 2 bot_b".to_string()), "{cmds:?}");
    assert!(cmds.contains(&"hlamp_remove 2".to_string()), "{cmds:?}");
    let pose_packets: Vec<&String> = cmds
        .iter()
        .filter(|c| c.starts_with("hlamp_pose"))
        .collect();
    // The updates, then the smoothing step's pose with its dump.
    assert_eq!(pose_packets.len(), check::UPDATES + 1);
    assert!(pose_packets[check::UPDATES].ends_with(";hlamp_dump"));
    assert_eq!(cmds.iter().filter(|c| *c == "hlamp_dump").count(), 3);
}

#[test]
fn avatar_check_fails_when_avatars_do_not_move() {
    let f = avatar_fault(Faults {
        avatars_stuck: true,
        ..Faults::default()
    });
    assert_eq!(f.step, "dump avatars");
    assert!(f.reason.contains("units"), "{f}");
}

#[test]
fn avatar_check_fails_when_avatars_jump() {
    let f = avatar_fault(Faults {
        no_smoothing: true,
        ..Faults::default()
    });
    assert_eq!(f.step, "smoothing");
    assert!(f.reason.contains("glide"), "{f}");
}

#[test]
fn avatar_check_fails_when_a_removed_avatar_stays() {
    let f = avatar_fault(Faults {
        remove_does_nothing: true,
        ..Faults::default()
    });
    assert_eq!(f.step, "remove avatar");
}

#[test]
fn avatar_check_fails_when_a_model_is_not_loaded() {
    let f = avatar_fault(Faults {
        model_not_loaded: true,
        ..Faults::default()
    });
    assert_eq!(f.step, "add avatars");
    assert!(f.reason.contains("is not loaded"), "{f}");
}

#[test]
fn avatar_check_fails_on_hands_without_vr() {
    let f = avatar_fault(Faults {
        hands_without_vr: true,
        ..Faults::default()
    });
    assert_eq!(f.step, "local pose");
}

#[test]
fn compare_allows_small_errors_only() {
    use hlamp_check::protocol::Avatar;
    let want = check::test_pose([0.0; 3], 0, 3, true);
    let mut got = Avatar {
        slot: 0,
        name: "a".into(),
        ok: true,
        head: Some(want.head),
        left: want.left,
        right: want.right,
    };
    assert_eq!(check::compare(&want, &got), Ok(0.0));
    got.head.as_mut().unwrap().pos[0] += 0.3;
    assert!(check::compare(&want, &got).is_ok());
    got.head.as_mut().unwrap().pos[0] += 1.0;
    assert!(check::compare(&want, &got).is_err());
    got.head = Some(want.head);
    // Angles compare across the wrap: 179.9 and -179.9 are 0.2 apart.
    let mut a = want;
    a.head.ang[1] = 179.9;
    got.head.as_mut().unwrap().ang[1] = -179.9;
    assert!(check::compare(&a, &got).is_ok());
    got.right = None;
    assert!(check::compare(&a, &got).unwrap_err().contains("right hand"));
}
