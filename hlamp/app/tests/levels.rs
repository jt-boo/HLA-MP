//! HM-34: level changes, checkpoints and respawn between a host app and a
//! client app, each on its own fake game console, over the local transport.
//!
//! The fake game answers what the app relies on, the way the real game and
//! addon do (measured in `docs/research/chapter.md`, "Level changes,
//! checkpoints and death (HM-34)"): loading a map, starting the script, an
//! empty world list, `hlamp_spot`, `hlamp_follow` (a level change: the
//! `Changelevel` line, then "has joined the game"), and it records every
//! command. Lines the game prints by itself (an autosave, the host's own
//! level change, `DOWN`) are printed by the test.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use fake_console::FakeConsole;
use hlamp_app::{App, Config};
use hlamp_net::local::{LocalClient, LocalHost};

const START: &str = "a2_quarantine_entrance";
const NEXT: &str = "a2_pistol";
const WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    map: Option<String>,
    running: bool,
    /// Where `hlamp_spot` says our player stands.
    spot: String,
}

struct FakeGame {
    fake: FakeConsole,
    state: Arc<Mutex<State>>,
}

impl FakeGame {
    fn start() -> FakeGame {
        let state = Arc::new(Mutex::new(State {
            spot: "10.00,20.00,30.00,0.00,90.00,0.00".into(),
            ..State::default()
        }));
        let st = state.clone();
        let fake = FakeConsole::builder()
            .buffered(["Player has joined the game"])
            .respond(move |cmd| {
                let mut s = st.lock().unwrap();
                let words: Vec<&str> = cmd.split_whitespace().collect();
                let arg = |i: usize| words.get(i).copied().unwrap_or("").to_string();
                match arg(0).as_str() {
                    "addon_enable" => Some(vec![format!("Addon '{}' enabled", arg(1))]),
                    "addon_play" => {
                        s.map = Some(arg(1));
                        s.running = false;
                        Some(vec!["Player has joined the game".to_string()])
                    }
                    "ent_create" if cmd.contains("hlamp_main") => {
                        let map = s.map.clone()?;
                        s.running = true;
                        Some(vec![format!("HLAMP 3 HELLO version=0.8.0 map={map}")])
                    }
                    "hlamp_ping" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        Some(vec![format!("HLAMP 3 PONG id={} map={map}", arg(1))])
                    }
                    "hlamp_wlist" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        let role = arg(1);
                        let mut out = vec![format!("HLAMP 3 WLIST count=0 map={map} role={role}")];
                        if role == "host" {
                            out.push("HLAMP 3 WREADY ids=0 role=host".into());
                        }
                        Some(out)
                    }
                    "hlamp_wready" if s.running => {
                        Some(vec!["HLAMP 3 WREADY ids=0 role=client".into()])
                    }
                    "hlamp_spot" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        Some(vec![format!(
                            "HLAMP 3 SPOT why={} map={map} at={}",
                            arg(1),
                            s.spot
                        )])
                    }
                    "hlamp_follow" if s.running => {
                        // Our trigger there takes ChangeLevel: the game
                        // changes level and the script is gone.
                        let map = arg(5);
                        s.map = Some(map.clone());
                        s.running = false;
                        Some(vec![
                            "HLAMP 3 FOLLOW how=trigger name=to_tunnels".into(),
                            format!("Changelevel {map} {}", arg(6)),
                            "Player has joined the game".into(),
                        ])
                    }
                    _ => None,
                }
            })
            .start()
            .unwrap();
        FakeGame { fake, state }
    }

    fn map(&self) -> Option<String> {
        let s = self.state.lock().unwrap();
        s.running.then(|| s.map.clone()).flatten()
    }

    fn commands(&self) -> Vec<String> {
        self.fake
            .commands()
            .iter()
            .flat_map(|c| c.split(';').map(|p| p.trim().to_string()))
            .collect()
    }

    fn count(&self, f: impl Fn(&str) -> bool) -> usize {
        self.commands().iter().filter(|c| f(c)).count()
    }

    fn print(&self, line: &str) {
        self.fake.print(line).unwrap();
    }
}

fn wait_until(what: &str, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while !ok() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn config(game: &FakeGame, name: &str) -> Config {
    let mut cfg = Config::new(game.fake.addr(), name);
    cfg.console.retry_delay = Duration::from_millis(50);
    cfg.probe_timeout = Duration::from_millis(400);
    cfg.retry = Duration::from_millis(300);
    cfg.stale = Duration::from_secs(60);
    cfg.pose_interval = Duration::from_millis(10);
    cfg
}

struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<String>>,
    log: Arc<Mutex<Vec<String>>>,
}

impl Running {
    fn spawn<T: hlamp_net::Transport + Send + 'static>(
        make: impl FnOnce(Box<dyn FnMut(&str) + Send>) -> App<T> + Send + 'static,
    ) -> Running {
        let stop = Arc::new(AtomicBool::new(false));
        let log = Arc::new(Mutex::new(Vec::new()));
        let (s, l) = (stop.clone(), log.clone());
        let thread = thread::spawn(move || {
            let sink = Box::new(move |line: &str| l.lock().unwrap().push(line.to_string()));
            make(sink).run(&s)
        });
        Running {
            stop,
            thread: Some(thread),
            log,
        }
    }

    fn logged(&self, part: &str) -> bool {
        self.log.lock().unwrap().iter().any(|l| l.contains(part))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[test]
fn the_host_leads_level_changes_checkpoints_and_respawns() {
    let a = FakeGame::start();
    let b = FakeGame::start();
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut cfg = config(&a, "alice");
    cfg.map = Some(START.into());
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    let cfg = config(&b, "bob");
    let client =
        Running::spawn(move |log| App::join(LocalClient::connect(addr).unwrap(), cfg, log));

    wait_until("both games in the map with the world shared", || {
        a.map().as_deref() == Some(START)
            && b.map().as_deref() == Some(START)
            && client.logged("the world is shared")
    });
    // Nobody dies: every game runs buddha.
    for g in [&a, &b] {
        wait_until("buddha", || g.count(|c| c == "buddha 1") >= 1);
        assert!(g.count(|c| c == "sv_cheats 1") >= 1);
    }

    // 1. The host's game autosaves: a checkpoint, and the client's player
    // goes there.
    a.print("ExecuteSave( autosave ) took 18.4 msec");
    wait_until("the client moved to the checkpoint", || {
        b.count(|c| c == "hlamp_tp 10.00 20.00 30.00 90.00 cp") == 1
    });
    assert_eq!(a.count(|c| c.starts_with("hlamp_tp")), 0);

    // 2. The host's player walks into the level change.
    {
        let mut s = a.state.lock().unwrap();
        s.spot = "835.00,413.75,336.00,0.00,0.00,0.00".into();
    }
    a.print("Transitioning -- setpos -3413.000000 3196.000000 25.500000;setang 0.000000 0.000000 0.000000");
    a.print("Changelevel a2_pistol @tunnels_intro_landmark");
    wait_until("the client heard of the level change", || {
        client.logged("the host's game changes level to a2_pistol")
    });
    // The client's game waits for the host's to load (they may share a
    // save folder): no follow and no load yet.
    thread::sleep(Duration::from_millis(300));
    assert_eq!(b.count(|c| c.starts_with("hlamp_follow")), 0);
    assert_eq!(b.count(|c| c == format!("addon_play {NEXT}")), 0);
    {
        let mut s = a.state.lock().unwrap();
        s.map = Some(NEXT.into());
        s.running = false;
    }
    a.print("Changelevel (a2_pistol)");
    a.print("Player has joined the game");
    a.print("ExecuteSave( autosave ) took 30.8 msec");
    wait_until("the client follows from the host's place", || {
        b.count(|c| {
            c == "hlamp_follow -3413.00 3196.00 25.50 0.00 a2_pistol @tunnels_intro_landmark"
        }) == 1
    });
    wait_until("both games in the next map", || {
        a.map().as_deref() == Some(NEXT) && b.map().as_deref() == Some(NEXT)
    });
    // Neither game loaded the map from scratch: the host's started its
    // addon again, the client's changed level the way the host's did.
    assert_eq!(a.count(|c| c == format!("addon_play {NEXT}")), 0);
    assert_eq!(b.count(|c| c == format!("addon_play {NEXT}")), 0);
    assert_eq!(a.count(|c| c == format!("addon_play {START}")), 1);
    // The save after arriving is the new map's checkpoint: the client's
    // player goes there once its world is up.
    wait_until("the client at the new map's checkpoint", || {
        b.count(|c| c == "hlamp_tp 835.00 413.75 336.00 0.00 cp") >= 1
    });
    assert!(host.logged("checkpoint: a2_pistol autosave 2"));

    // 3. The client's player is down: back with full health at the
    // checkpoint; nothing is loaded anywhere.
    let loads = (
        a.count(|c| c.starts_with("addon_play")),
        b.count(|c| c.starts_with("addon_play")),
    );
    b.print("HLAMP 3 DOWN hp=1 at=600.00,650.00,336.00,0.00,0.00,0.00");
    wait_until("the client respawned at the checkpoint", || {
        b.count(|c| c == "hlamp_respawn 835.00 413.75 336.00 0.00") == 1
    });
    assert!(client.logged("our player went down"));
    assert_eq!(
        (
            a.count(|c| c.starts_with("addon_play")),
            b.count(|c| c.starts_with("addon_play"))
        ),
        loads
    );
    assert_eq!(a.count(|c| c.starts_with("hlamp_respawn")), 0);

    // 4. The host's player is down: the same, in the host's game only.
    a.print("HLAMP 3 DOWN hp=1 at=0.00,0.00,0.00,0.00,0.00,0.00");
    wait_until("the host respawned at the checkpoint", || {
        a.count(|c| c == "hlamp_respawn 835.00 413.75 336.00 0.00") == 1
    });
    assert_eq!(b.count(|c| c.starts_with("hlamp_respawn")), 1);
}
