//! Two (or three) app instances, each on its own fake game console, in one
//! session over the local transport.
//!
//! The fake game plays the parts the app relies on, the way the real game
//! and addon answer (`check/tests/fake_game.rs` has the fuller version):
//! `addon_enable`, `addon_play` (the map loads: "has joined the game"),
//! starting the script (`HELLO`), `hlamp_ping` (`PONG` only while the addon
//! runs) and the avatar commands.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use fake_console::FakeConsole;
use hlamp_app::{App, Config};
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::Transport;

const MAP: &str = "a1_intro_world";
const WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct GameState {
    map: Option<String>,
    running: bool,
    /// HM-351: paused by the SteamVR dashboard: it runs no commands.
    paused: bool,
    avatars: BTreeMap<u8, String>,
}

struct FakeGame {
    fake: FakeConsole,
    state: Arc<Mutex<GameState>>,
}

impl FakeGame {
    /// A game at the main menu, or with the addon already running in `map`.
    fn start(running_in: Option<&str>) -> FakeGame {
        FakeGame::start_with(running_in, &["Player has joined the game"])
    }

    /// As `start`, with `buffered` as the console's replayed output.
    fn start_with(running_in: Option<&str>, buffered: &[&str]) -> FakeGame {
        let state = Arc::new(Mutex::new(GameState {
            map: running_in.map(String::from),
            running: running_in.is_some(),
            ..GameState::default()
        }));
        let st = state.clone();
        let fake = FakeConsole::builder()
            .buffered(buffered.iter().map(|s| s.to_string()))
            .respond(move |cmd| {
                let mut s = st.lock().unwrap();
                let words: Vec<&str> = cmd.split_whitespace().collect();
                let arg = |i: usize| words.get(i).copied().unwrap_or("");
                if s.paused {
                    return None;
                }
                match arg(0) {
                    // As the game answers it (HM-350), the menu included.
                    "status" => Some(vec![
                        "----- Status -----".to_string(),
                        format!(
                            "loaded spawngroup(  1)  : SV:  [1: {} | main lump | mapload]",
                            s.map.as_deref().unwrap_or("startup")
                        ),
                        "#end".to_string(),
                    ]),
                    "addon_enable" => Some(vec![format!("Addon '{}' enabled", arg(1))]),
                    "addon_play" => {
                        s.map = Some(arg(1).to_string());
                        s.running = false;
                        s.avatars.clear();
                        Some(vec![
                            format!("Mounting addon '{}'", "hlamp"),
                            "Player has joined the game".to_string(),
                        ])
                    }
                    "ent_create" if cmd.contains("hlamp_main") => {
                        let map = s.map.clone()?;
                        s.running = true;
                        Some(vec![format!("HLAMP 3 HELLO version=0.7.0 map={map}")])
                    }
                    "hlamp_ping" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        Some(vec![format!("HLAMP 3 PONG id={} map={map}", arg(1))])
                    }
                    "hlamp_add" if s.running => {
                        let slot: u8 = arg(1).parse().ok()?;
                        s.avatars.insert(slot, arg(2).to_string());
                        Some(vec![format!(
                            "HLAMP 3 SLOT slot={slot} state=added name={}",
                            arg(2)
                        )])
                    }
                    "hlamp_remove" if s.running => {
                        let slot: u8 = arg(1).parse().ok()?;
                        let had = s.avatars.remove(&slot).is_some();
                        let what = if had { "removed" } else { "missing" };
                        Some(vec![format!("HLAMP 3 SLOT slot={slot} state={what}")])
                    }
                    "hlamp_pose" if s.running => Some(vec![]),
                    _ => None,
                }
            })
            .start()
            .unwrap();
        FakeGame { fake, state }
    }

    fn avatars(&self) -> BTreeMap<u8, String> {
        self.state.lock().unwrap().avatars.clone()
    }

    fn map(&self) -> Option<String> {
        let s = self.state.lock().unwrap();
        s.running.then(|| s.map.clone()).flatten()
    }

    /// Each command the app sent, split at `;` as the game runs them.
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

    /// The addon printing the local player's pose.
    fn print_pose(&self, seq: u32, x: f32) {
        let line = format!(
            "HLAMP 3 POSE seq={seq} vr=1 head={x:.2},2.00,64.00,0.00,90.00,0.00 \
             left={x:.2},-10.00,40.00,0.00,0.00,0.00 right=none"
        );
        let _ = self.fake.print(&line);
    }

    /// HM-351: the SteamVR dashboard pauses the game (it runs no commands)
    /// or closes again.
    fn set_paused(&self, on: bool) {
        self.state.lock().unwrap().paused = on;
    }

    /// The game closed and starts again: back at the main menu, no addon.
    fn restart(&self) {
        {
            let mut s = self.state.lock().unwrap();
            s.map = None;
            s.running = false;
            s.avatars.clear();
        }
        self.fake.kick();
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
    // The fake addon prints no poses of its own, so don't re-ask it.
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
    fn spawn<T: Transport + Send + 'static>(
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

    fn stop(&mut self) -> String {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.take().unwrap().join().unwrap()
    }

    fn logged(&self, part: &str) -> bool {
        self.log.lock().unwrap().iter().any(|l| l.contains(part))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.stop();
        }
    }
}

fn host(game: &FakeGame, name: &str, map: Option<&str>) -> (Running, std::net::SocketAddr) {
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut cfg = config(game, name);
    cfg.map = map.map(String::from);
    (
        Running::spawn(move |log| App::host(transport, cfg, log)),
        addr,
    )
}

fn join(game: &FakeGame, name: &str, addr: std::net::SocketAddr) -> Running {
    let transport = LocalClient::connect(addr).unwrap();
    let cfg = config(game, name);
    Running::spawn(move |log| App::join(transport, cfg, log))
}

fn names(list: &[(u8, &str)]) -> BTreeMap<u8, String> {
    list.iter().map(|(s, n)| (*s, n.to_string())).collect()
}

#[test]
fn a_pose_on_one_console_becomes_a_pose_command_on_the_other() {
    let a = FakeGame::start(None);
    let b = FakeGame::start(None);
    let (_host, addr) = host(&a, "alice", Some(MAP));
    let _client = join(&b, "bob", addr);

    // Both games load the host's map with the addon, and each draws the other.
    wait_until("both games in the map", || {
        a.map().as_deref() == Some(MAP) && b.map().as_deref() == Some(MAP)
    });
    wait_until("avatars", || {
        a.avatars() == names(&[(1, "bob")]) && b.avatars() == names(&[(0, "alice")])
    });
    assert_eq!(a.count(|c| c == "addon_enable hlamp"), 1);
    assert_eq!(a.count(|c| c == format!("addon_play {MAP}")), 1);

    // The host's head and left hand, printed on A, reach B as slot 0.
    a.print_pose(1, 100.0);
    wait_until("host pose on B", || {
        b.count(|c| {
            c == "hlamp_pose 0 100.00 2.00 64.00 0.00 90.00 0.00 \
                  100.00 -10.00 40.00 0.00 0.00 0.00 -"
        }) == 1
    });
    // The client's, printed on B, reach A as slot 1.
    b.print_pose(1, -5.5);
    wait_until("client pose on A", || {
        a.count(|c| c.starts_with("hlamp_pose 1 -5.50 2.00 64.00")) == 1
    });
    // Our own pose is never drawn in our own game.
    assert_eq!(a.count(|c| c.starts_with("hlamp_pose 0 ")), 0);
    assert_eq!(b.count(|c| c.starts_with("hlamp_pose 1 ")), 0);

    // Several poses between two writes: only the newest is written.
    for i in 2..=40 {
        a.print_pose(i, i as f32);
    }
    wait_until("newest pose", || {
        b.count(|c| c.starts_with("hlamp_pose 0 40.00 ")) == 1
    });
    let writes = b.count(|c| c.starts_with("hlamp_pose 0 "));
    assert!(writes <= 40, "{writes} pose writes for 40 poses");
}

/// HM-357: a VR player's fingers and held weapon ride on the pose and reach
/// the other game as one `hlamp_gear`, written again only when they change.
#[test]
fn fingers_and_the_held_weapon_reach_the_other_game_once_per_change() {
    let a = FakeGame::start(None);
    let b = FakeGame::start(None);
    let (_host, addr) = host(&a, "alice", Some(MAP));
    let _client = join(&b, "bob", addr);
    wait_until("avatars", || {
        a.avatars() == names(&[(1, "bob")]) && b.avatars() == names(&[(0, "alice")])
    });
    let gear_line = |seq: u32, x: f32, index: &str| {
        format!(
            "HLAMP 3 POSE seq={seq} vr=1 head={x:.2},2.00,64.00,0.00,90.00,0.00 \
             left=none right={x:.2},10.00,40.00,0.00,0.00,0.00 lfing=none \
             rfing=1.00,{index},1.00,1.00,1.00 held=1,r,3.00,-1.00,2.00,10.00,-40.00,15.00"
        )
    };
    // A fist holding the pistol, held still for several poses: one command.
    for seq in 1..=5 {
        let _ = a.fake.print(&gear_line(seq, seq as f32, "1.00"));
    }
    let want = "hlamp_gear 0 - 1.00 1.00 1.00 1.00 1.00 1 r 3.00 -1.00 2.00 10.00 -40.00 15.00";
    wait_until("gear on B", || b.count(|c| c == want) == 1);
    wait_until("the newest pose on B", || {
        b.count(|c| c.starts_with("hlamp_pose 0 5.00 ")) == 1
    });
    assert_eq!(b.count(|c| c.starts_with("hlamp_gear ")), 1);
    // The index finger opens (pointing): one more.
    let _ = a.fake.print(&gear_line(6, 6.0, "0.00"));
    wait_until("pointing on B", || {
        b.count(|c| c.starts_with("hlamp_gear 0 - 1.00 0.00 1.00 ")) == 1
    });
    // A player without VR never gets one.
    b.print_pose(1, -5.5);
    wait_until("client pose on A", || {
        a.count(|c| c.starts_with("hlamp_pose 1 -5.50 ")) == 1
    });
    assert_eq!(a.count(|c| c.starts_with("hlamp_gear ")), 0);
}

#[test]
fn join_and_leave_add_and_remove_slots() {
    let a = FakeGame::start(None);
    let b = FakeGame::start(None);
    let c = FakeGame::start(None);
    let d = FakeGame::start(None);
    let (_host, addr) = host(&a, "alice", Some(MAP));
    let _bob = join(&b, "bob", addr);
    wait_until("bob drawn on A", || a.avatars() == names(&[(1, "bob")]));
    let mut carol = join(&c, "carol", addr);

    wait_until("three players everywhere", || {
        a.avatars() == names(&[(1, "bob"), (2, "carol")])
            && b.avatars() == names(&[(0, "alice"), (2, "carol")])
            && c.avatars() == names(&[(0, "alice"), (1, "bob")])
    });

    // Carol leaves: her slot goes from the others' games, and her own app
    // takes its avatars out of her game on the way out.
    assert_eq!(carol.stop(), "stopped");
    wait_until("carol gone", || {
        a.avatars() == names(&[(1, "bob")]) && b.avatars() == names(&[(0, "alice")])
    });
    assert!(
        c.avatars().is_empty(),
        "carol's game still draws {:?}",
        c.avatars()
    );
    assert_eq!(a.count(|c| c == "hlamp_remove 2"), 1);
    // HM-374: each game's notice panel told its player.
    assert_eq!(a.count(|c| c == "hlamp_notice \"bob joined\""), 1);
    assert_eq!(a.count(|c| c == "hlamp_notice \"carol left\""), 1);
    assert_eq!(b.count(|c| c == "hlamp_notice \"alice is here\""), 1);
    assert_eq!(b.count(|c| c == "hlamp_notice \"carol left\""), 1);

    // Dave gets the freed slot.
    let _dave = join(&d, "dave", addr);
    wait_until("dave in slot 2", || {
        a.avatars() == names(&[(1, "bob"), (2, "dave")])
            && b.avatars() == names(&[(0, "alice"), (2, "dave")])
            && d.avatars() == names(&[(0, "alice"), (1, "bob")])
    });
}

#[test]
fn the_client_loads_the_hosts_map_and_follows_it() {
    // The host's addon already runs in a map the host didn't name.
    let a = FakeGame::start(Some("a2_quarantine_entrance"));
    let b = FakeGame::start(None);
    let (host, addr) = host(&a, "alice", None);
    wait_until("host found its addon", || {
        host.logged("the addon is running in a2_quarantine_entrance")
    });
    let _client = join(&b, "bob", addr);

    wait_until("client in the host's map", || {
        b.map().as_deref() == Some("a2_quarantine_entrance")
    });
    assert_eq!(a.count(|c| c.starts_with("addon_play")), 0);
    let loads: Vec<String> = b
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("addon_") || c.starts_with("ent_create"))
        .collect();
    assert_eq!(
        loads,
        vec![
            "addon_enable hlamp".to_string(),
            "addon_play a2_quarantine_entrance".to_string(),
            "ent_create logic_script {targetname hlamp_main vscripts hlamp_main}".to_string(),
        ]
    );

    // The host's player loads another map with the addon: the client follows.
    {
        let mut s = a.state.lock().unwrap();
        s.map = Some("a2_hideout".into());
        s.avatars.clear();
    }
    a.fake.print("Player has joined the game").unwrap();
    a.fake
        .print("HLAMP 3 HELLO version=0.7.0 map=a2_hideout")
        .unwrap();
    wait_until("client follows", || {
        b.map().as_deref() == Some("a2_hideout")
    });
    wait_until("bob drawn again in the new map", || {
        a.avatars() == names(&[(1, "bob")]) && b.avatars() == names(&[(0, "alice")])
    });
}

#[test]
fn a_console_drop_recovers() {
    let a = FakeGame::start(None);
    let b = FakeGame::start(None);
    let (_host, addr) = host(&a, "alice", Some(MAP));
    let _client = join(&b, "bob", addr);
    wait_until("avatars", || {
        a.avatars() == names(&[(1, "bob")]) && b.avatars() == names(&[(0, "alice")])
    });

    // Only the console link drops; the game and addon keep running. The app
    // reconnects, finds the addon with a ping, and doesn't reload the map.
    b.fake.kick();
    wait_until("reconnected", || b.fake.connections() >= 2);
    wait_until("avatars checked again", || {
        b.count(|c| c == "hlamp_add 0 alice") == 2
    });
    assert_eq!(b.count(|c| c.starts_with("addon_play")), 1);
    a.print_pose(1, 7.0);
    wait_until("poses flow again", || {
        b.count(|c| c.starts_with("hlamp_pose 0 7.00 ")) == 1
    });

    // The game itself restarts: back at the menu, no addon. The app loads the
    // host's map again and draws the host again.
    b.restart();
    wait_until("map loaded again", || {
        b.count(|c| c.starts_with("addon_play")) == 2 && b.map().as_deref() == Some(MAP)
    });
    wait_until("host drawn again", || b.avatars() == names(&[(0, "alice")]));
    a.print_pose(2, 8.0);
    wait_until("poses after the restart", || {
        b.count(|c| c.starts_with("hlamp_pose 0 8.00 ")) == 1
    });

    // The host's console drops too; the client keeps its place.
    a.restart();
    wait_until("host's map loaded again", || {
        a.count(|c| c.starts_with("addon_play")) == 2 && a.map().as_deref() == Some(MAP)
    });
    wait_until("client drawn again on A", || {
        a.avatars() == names(&[(1, "bob")])
    });
    b.print_pose(2, 9.0);
    wait_until("client poses after the host restart", || {
        a.count(|c| c.starts_with("hlamp_pose 1 9.00 ")) == 1
    });
}

#[test]
fn a_quiet_addon_is_asked_again() {
    let a = FakeGame::start(None);
    let mut cfg = config(&a, "alice");
    cfg.map = Some(MAP.into());
    cfg.stale = Duration::from_millis(300);
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    wait_until("addon running", || a.map().as_deref() == Some(MAP));
    // No poses print, so the app keeps checking with pings; the addon answers
    // and the map is not loaded again.
    wait_until("asked again", || {
        a.count(|c| c.starts_with("hlamp_ping")) >= 3
    });
    assert!(host.logged("no word from the addon"));
    assert_eq!(a.count(|c| c.starts_with("addon_play")), 1);
    // HM-350: it answers but says nothing, so the game is paused (a VR
    // game's loading screen): the app unpauses it.
    assert!(a.count(|c| c == "unpause") >= 1);
    assert!(host.logged("the game seems paused; unpausing it"));
}

#[test]
fn a_game_that_stops_answering_is_waited_for_not_reloaded() {
    // HM-351: the SteamVR dashboard pauses the game so fully that it runs no
    // commands, so the probe goes unanswered. The console link never dropped,
    // so it is the same game with the addon in its map: nothing is loaded.
    let a = FakeGame::start(None);
    let mut cfg = config(&a, "alice");
    cfg.map = Some(MAP.into());
    cfg.stale = Duration::from_millis(300);
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    wait_until("addon running", || a.map().as_deref() == Some(MAP));
    a.set_paused(true);
    wait_until("waiting for the paused game", || {
        host.logged("our game doesn't answer but is still there")
    });
    // Well past several probe timeouts: still no load, and no more pings
    // piling up in the paused game.
    let pings = a.count(|c| c.starts_with("hlamp_ping"));
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(a.count(|c| c.starts_with("addon_play")), 1);
    assert_eq!(a.count(|c| c.starts_with("hlamp_ping")), pings);
    // The dashboard closes: the addon's next line carries on in the same map.
    a.set_paused(false);
    a.print_pose(1, 1.0);
    wait_until("carrying on", || {
        host.logged("our game answers again after")
    });
    assert_eq!(a.count(|c| c.starts_with("addon_play")), 1);
    // A game that really closed still gets the map again.
    a.restart();
    wait_until("map loaded again after a restart", || {
        a.count(|c| c.starts_with("addon_play")) == 2 && a.map().as_deref() == Some(MAP)
    });
}

#[test]
fn a_game_whose_poses_stop_is_unpaused() {
    // HM-350: a paused game's addon still answers commands (its lines keep
    // coming) but prints no poses.
    let a = FakeGame::start(None);
    let mut cfg = config(&a, "alice");
    cfg.map = Some(MAP.into());
    cfg.stale = Duration::from_millis(300);
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    wait_until("addon running", || a.map().as_deref() == Some(MAP));
    a.print_pose(1, 1.0);
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end && a.count(|c| c == "unpause") == 0 {
        let _ = a.fake.print("HLAMP 3 WOBSEND count=0 unknown=0");
        thread::sleep(Duration::from_millis(50));
    }
    assert!(a.count(|c| c == "unpause") >= 1);
    assert!(host.logged("no pose from our game for a while"));
    assert!(!host.logged("no word from the addon"));
}

#[test]
fn a_menu_game_whose_menu_line_was_missed_still_loads_the_hosts_map() {
    // HM-350: the client's game sits in its menu, but the console's replay
    // has no "has joined the game" line (it was before the link, or out of
    // the buffer), and the link drops and comes back once at the start.
    let a = FakeGame::start(None);
    let b = FakeGame::start_with(None, &["Some older line"]);
    let (_host, addr) = host(&a, "alice", Some(MAP));
    wait_until("host's map", || a.map().as_deref() == Some(MAP));
    let client = join(&b, "bob", addr);
    wait_until("client linked", || b.fake.connections() >= 1);
    b.fake.kick();
    wait_until("client relinked", || b.fake.connections() >= 2);

    // The app asks the game what it has loaded, sees the menu, and loads
    // the host's map with no hand commands.
    wait_until("client in the host's map", || {
        b.map().as_deref() == Some(MAP)
    });
    assert!(b.count(|c| c == "status") >= 1);
    assert!(client.logged("the game has startup loaded"));
    assert_eq!(b.count(|c| c.starts_with("addon_play")), 1);
    assert_eq!(
        a.count(|c| c == "status"),
        0,
        "the host's menu line was seen"
    );
}

#[test]
fn the_map_a_status_line_names() {
    use hlamp_app::app::parse_mapload;
    assert_eq!(
        parse_mapload("loaded spawngroup(  1)  : SV:  [1: startup | main lump | mapload]"),
        Some("startup")
    );
    assert_eq!(
        parse_mapload("loaded spawngroup(  1)  : SV:  [1: a1_intro_world | main lump | mapload]"),
        Some("a1_intro_world")
    );
    assert_eq!(parse_mapload("---------spawngroups----"), None);
    assert_eq!(parse_mapload("Map: \"startup\""), None);
}

#[test]
fn dropped_commands_are_reported() {
    let a = FakeGame::start(Some(MAP));
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let cfg = config(&a, "alice");
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    wait_until("connected", || host.logged("the addon is running"));
    a.fake
        .print("WARNING: Command buffer full... ignoring!")
        .unwrap();
    wait_until("reported", || host.logged("the game dropped commands"));
}

/// HM-23: with poses arriving faster than the write rate, the app writes
/// them to the game on a steady beat of 30 a second (the default
/// `pose_interval`), not slower because each wait is counted from the
/// moment the last write actually happened.
#[test]
fn poses_are_written_30_times_a_second() {
    let a = FakeGame::start(None);
    let b = FakeGame::start(None);
    let rate = Config::new(a.fake.addr(), "x").pose_interval;
    let (_host, addr) = host(&a, "alice", Some(MAP));
    let transport = LocalClient::connect(addr).unwrap();
    let mut cfg = config(&b, "bob");
    cfg.pose_interval = rate;
    let _client = Running::spawn(move |log| App::join(transport, cfg, log));
    wait_until("avatars", || {
        a.avatars() == names(&[(1, "bob")]) && b.avatars() == names(&[(0, "alice")])
    });

    // The host's addon prints its pose about 100 times a second.
    let poses = |b: &FakeGame| b.count(|c| c.starts_with("hlamp_pose 0 "));
    let mut seq = 0;
    let mut print_for = |how_long: Duration| {
        let end = Instant::now() + how_long;
        while Instant::now() < end {
            seq += 1;
            a.print_pose(seq, seq as f32);
            thread::sleep(Duration::from_millis(10));
        }
    };
    print_for(Duration::from_millis(500));
    let (start, before) = (Instant::now(), poses(&b));
    print_for(Duration::from_secs(3));
    let secs = start.elapsed().as_secs_f64();
    // Let the last write land before counting.
    thread::sleep(Duration::from_millis(100));
    let per_sec = (poses(&b) - before) as f64 / secs;
    let want = 1.0 / rate.as_secs_f64();
    assert!(
        per_sec >= want * 0.9 && per_sec <= want * 1.05,
        "{per_sec:.1} pose writes a second, want about {want:.0}"
    );
}
