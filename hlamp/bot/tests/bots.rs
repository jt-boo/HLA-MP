//! Bots in a session over the local transport, and the one-game check run
//! against a fake game console that plays the addon (avatars drawn exactly
//! where they are sent, no smoothing).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use fake_console::FakeConsole;
use hlamp_app::{App, Config, ADDON_VERSION};
use hlamp_bot::pattern::{center_for, distance};
use hlamp_bot::scenario::{self, best_match, Options};
use hlamp_bot::{connect_local, Pattern};
use hlamp_check::protocol;
use hlamp_net::local::LocalHost;
use hlamp_net::{Host, HostEvent, Pose, Transform};

const WAIT: Duration = Duration::from_secs(10);

fn host_pose(seq: u32) -> Pose {
    Pose {
        seq,
        head: Transform {
            pos: [10.0, 20.0, 64.0],
            ang: [0.0, 90.0, 0.0],
        },
        left: None,
        right: None,
    }
}

#[test]
fn bots_join_play_their_patterns_and_hear_everyone() {
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut host = Host::new(transport, "host", ADDON_VERSION, "a1_intro_world");
    let mut bots = connect_local(addr, 3, "bot", None).unwrap();
    let mut got: BTreeMap<u8, Pose> = BTreeMap::new();
    let mut seq = 0;
    let end = Instant::now() + WAIT;
    let mut last_host_pose = Instant::now();
    loop {
        assert!(
            Instant::now() < end,
            "timed out; host got poses from {:?}",
            got.keys()
        );
        for ev in host.pump(Duration::from_millis(1)) {
            if let HostEvent::Pose { slot, pose } = ev {
                got.insert(slot, pose);
            }
        }
        if last_host_pose.elapsed() >= Duration::from_millis(33) {
            seq += 1;
            host.set_pose(host_pose(seq));
            last_host_pose = Instant::now();
        }
        let now = Instant::now();
        for b in &mut bots {
            b.step(Duration::ZERO, now);
        }
        let everyone_heard = bots
            .iter()
            .all(|b| b.seen().len() == 3 && b.seen().values().all(|s| s.poses > 5));
        if got.len() == 3 && everyone_heard {
            break;
        }
    }

    for b in &bots {
        let slot = b.slot().unwrap();
        // Slots 1 to 3, patterns by slot, standing in front of the host.
        assert!((1..=3).contains(&slot));
        assert_eq!(b.pattern(), Some(Pattern::for_slot(slot)));
        assert_eq!(b.anchor(), Some([10.0, 20.0, 64.0]));
        assert_eq!(b.center(), Some(center_for([10.0, 20.0, 64.0], slot)));
        // What the host got is the bot's pattern at some recent moment.
        let pose = got[&slot];
        let now = Instant::now();
        let (d, _) = best_match(b, &pose, now - Duration::from_secs(1), now);
        // Within what 5 ms steps of the search can miss.
        assert!(d < 0.5, "slot {slot}'s pose is {d} from its pattern");
        assert!(pose.left.is_some() && pose.right.is_some());
        // The host player's pose reached it.
        assert_eq!(b.host_pose().unwrap().head, host_pose(0).head);
    }
}

#[test]
fn a_frozen_bot_keeps_its_pose_and_moves_on_from_it() {
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut host = Host::new(transport, "host", ADDON_VERSION, "m");
    let mut bots = connect_local(addr, 1, "bot", Some(Pattern::Circle)).unwrap();
    bots[0].set_anchor([0.0, 0.0, 0.0]);
    let end = Instant::now() + WAIT;
    while !bots[0].is_playing() {
        assert!(Instant::now() < end);
        host.pump(Duration::from_millis(1));
        bots[0].step(Duration::ZERO, Instant::now());
    }
    let t = Instant::now();
    bots[0].freeze(t);
    let held = bots[0].pose_at(t).unwrap();
    let later = t + Duration::from_millis(700);
    assert_eq!(distance(&bots[0].pose_at(later).unwrap(), &held), 0.0);
    bots[0].unfreeze(later);
    // Picks up where it stopped, then moves on.
    assert!(distance(&bots[0].pose_at(later).unwrap(), &held) < 1e-3);
    assert!(
        distance(
            &bots[0].pose_at(later + Duration::from_millis(500)).unwrap(),
            &held
        ) > 5.0
    );
}

/// A game at the main menu whose addon draws avatars exactly where they are
/// sent and prints the local player's pose 30 times a second.
struct FakeGame {
    fake: Arc<FakeConsole>,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct GameState {
    map: Option<String>,
    running: bool,
    avatars: BTreeMap<u8, (String, Option<Pose>)>,
}

fn read_transform(w: &[&str], i: &mut usize) -> Option<Option<Transform>> {
    if w.get(*i) == Some(&"-") {
        *i += 1;
        return Some(None);
    }
    let v: Vec<f32> = w
        .get(*i..*i + 6)?
        .iter()
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    *i += 6;
    Some(Some(Transform {
        pos: [v[0], v[1], v[2]],
        ang: [v[3], v[4], v[5]],
    }))
}

impl FakeGame {
    fn start() -> FakeGame {
        let state = Arc::new(Mutex::new(GameState::default()));
        let st = state.clone();
        let fake = FakeConsole::builder()
            .buffered(["Player has joined the game"])
            .respond(move |cmd| {
                let mut s = st.lock().unwrap();
                let w: Vec<&str> = cmd.split_whitespace().collect();
                let arg = |i: usize| w.get(i).copied().unwrap_or("");
                match arg(0) {
                    "addon_enable" => Some(vec![format!("Addon '{}' enabled", arg(1))]),
                    "addon_play" => {
                        s.map = Some(arg(1).to_string());
                        s.running = false;
                        s.avatars.clear();
                        Some(vec!["Player has joined the game".to_string()])
                    }
                    "ent_create" if cmd.contains("hlamp_main") => {
                        let map = s.map.clone()?;
                        s.running = true;
                        Some(vec![format!("HLAMP 2 HELLO version={ADDON_VERSION} map={map}")])
                    }
                    "hlamp_ping" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        Some(vec![format!("HLAMP 2 PONG id={} map={map}", arg(1))])
                    }
                    "hlamp_add" if s.running => {
                        let slot: u8 = arg(1).parse().ok()?;
                        s.avatars.insert(slot, (arg(2).to_string(), None));
                        Some(vec![format!("HLAMP 2 SLOT slot={slot} state=added name={}", arg(2))])
                    }
                    "hlamp_remove" if s.running => {
                        let slot: u8 = arg(1).parse().ok()?;
                        let what = if s.avatars.remove(&slot).is_some() { "removed" } else { "missing" };
                        Some(vec![format!("HLAMP 2 SLOT slot={slot} state={what}")])
                    }
                    "hlamp_pose" if s.running => {
                        let mut i = 1;
                        while i < w.len() {
                            let slot: u8 = w[i].parse().ok()?;
                            i += 1;
                            let head = read_transform(&w, &mut i)??;
                            let left = read_transform(&w, &mut i)?;
                            let right = read_transform(&w, &mut i)?;
                            if let Some(a) = s.avatars.get_mut(&slot) {
                                a.1 = Some(Pose { seq: 0, head, left, right });
                            }
                        }
                        Some(vec![])
                    }
                    "hlamp_dump" if s.running => {
                        let mut out = Vec::new();
                        for (slot, (name, pose)) in &s.avatars {
                            let t = |x: Option<&Transform>| protocol::format_transform(x);
                            out.push(format!(
                                "HLAMP 2 AVATAR slot={slot} name={name} ok=1 head={} left={} right={}",
                                t(pose.as_ref().map(|p| &p.head)),
                                t(pose.as_ref().and_then(|p| p.left.as_ref())),
                                t(pose.as_ref().and_then(|p| p.right.as_ref())),
                            ));
                        }
                        out.push(format!("HLAMP 2 DUMP count={}", s.avatars.len()));
                        Some(out)
                    }
                    _ => None,
                }
            })
            .start()
            .unwrap();
        let fake = Arc::new(fake);
        let stop = Arc::new(AtomicBool::new(false));
        let (f, st, stop2) = (fake.clone(), state, stop.clone());
        thread::spawn(move || {
            let mut seq = 0;
            while !stop2.load(Ordering::SeqCst) {
                if st.lock().unwrap().running {
                    seq += 1;
                    let _ = f.print(&format!(
                        "HLAMP 2 POSE seq={seq} vr=0 head=10.00,20.00,64.00,0.00,90.00,0.00 left=none right=none"
                    ));
                }
                thread::sleep(Duration::from_millis(33));
            }
        });
        FakeGame { fake, stop }
    }
}

impl Drop for FakeGame {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[test]
fn the_check_passes_against_a_fake_game() {
    let game = FakeGame::start();
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let host = transport.local_addr();
    let mut cfg = Config::new(game.fake.addr(), "host");
    cfg.console.retry_delay = Duration::from_millis(50);
    cfg.probe_timeout = Duration::from_millis(400);
    cfg.map = Some("a1_intro_world".into());
    let mut app = App::host(transport, cfg, Box::new(|_| {}));
    let opts = Options {
        stages: vec![1, 3],
        load: WAIT,
        reply: Duration::from_secs(5),
        join_after: Duration::ZERO,
        ..Options::default()
    };
    let mut lines = Vec::new();
    let stages = scenario::run(
        &mut app,
        host,
        &opts,
        &mut |l| lines.push(l.to_string()),
        &mut || true,
    )
    .unwrap_or_else(|f| panic!("{f}\n{}", lines.join("\n")));
    assert_eq!(stages.len(), 2);
    assert_eq!(stages[0].players, 2);
    assert_eq!(stages[1].players, 4);
    for s in &stages {
        assert!(s.worst_follow < 0.5, "{}", s.describe());
        assert!(s.worst_still < 0.05, "{}", s.describe());
        assert_eq!(s.dropped, 0);
        // 30 pose writes a second (give or take), one hlamp_pose per 3 slots.
        assert!(
            s.packets_per_sec > 15.0 && s.packets_per_sec < 40.0,
            "{}",
            s.describe()
        );
        assert!(s.commands_per_sec >= s.packets_per_sec, "{}", s.describe());
        assert!(s.fewest_received > 0);
    }
    assert!(
        lines.iter().any(|l| l.contains("avatars are gone")),
        "{}",
        lines.join("\n")
    );
}

#[test]
fn the_check_fails_when_an_avatar_does_not_move() {
    let game = FakeGame::start();
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let host = transport.local_addr();
    let mut cfg = Config::new(game.fake.addr(), "host");
    cfg.console.retry_delay = Duration::from_millis(50);
    cfg.probe_timeout = Duration::from_millis(400);
    cfg.map = Some("a1_intro_world".into());
    // Writes poses so rarely that the avatars trail far behind.
    cfg.pose_interval = Duration::from_secs(5);
    let mut app = App::host(transport, cfg, Box::new(|_| {}));
    let opts = Options {
        stages: vec![1],
        load: WAIT,
        reply: Duration::from_secs(5),
        ..Options::default()
    };
    let f = scenario::run(&mut app, host, &opts, &mut |_| {}, &mut || true).unwrap_err();
    assert_eq!(f.step, "follow", "{f}");
}
