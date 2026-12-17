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
//!
//! HM-46: after a level change the host's game is held still until every
//! player's game has loaded the new map (or a time limit), and games on one
//! PC take turns changing level (a lock file both apps are given).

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
    /// HM-363: a map the console loaded has no addon mounted: the next
    /// script start fails.
    no_script: bool,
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
                    "ent_create" if cmd.contains("hlamp_main") && s.no_script => {
                        s.no_script = false;
                        Some(vec!["Script not found (scripts/vscripts/hlamp_main)".into()])
                    }
                    "ent_create" if cmd.contains("hlamp_main") => {
                        let map = s.map.clone()?;
                        s.running = true;
                        Some(vec![format!("HLAMP 3 HELLO version=0.9.0 map={map}")])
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
                    "hlamp_mapcmd" if s.running => {
                        // HM-90: our point_clientcommand sends `map`: the
                        // game changes level with the landmark it makes up.
                        let from = s.map.clone().unwrap_or_default();
                        let map = arg(1);
                        s.map = Some(map.clone());
                        s.running = false;
                        Some(vec![
                            format!("HLAMP 3 FOLLOW how=map name={map}"),
                            format!("Changelevel {map} {from}_to_{map}"),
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
        // A failed test shows what each app said, to see why.
        if thread::panicking() {
            for line in self.log.lock().unwrap().iter() {
                eprintln!("app: {line}");
            }
        }
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A lock file of its own for a test whose two games are "on one PC".
fn lock_path(test: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("hlamp-levels-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("hlamp_levelchange.lock")
}

/// A host app and a client app, both games in `START` with the world
/// shared. `host_cfg` and `client_cfg` change their configs.
fn pair(
    host_cfg: impl FnOnce(&mut Config),
    client_cfg: impl FnOnce(&mut Config),
) -> (FakeGame, FakeGame, Running, Running) {
    let a = FakeGame::start();
    let b = FakeGame::start();
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut cfg = config(&a, "alice");
    cfg.map = Some(START.into());
    host_cfg(&mut cfg);
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    let mut cfg = config(&b, "bob");
    client_cfg(&mut cfg);
    let client =
        Running::spawn(move |log| App::join(LocalClient::connect(addr).unwrap(), cfg, log));

    wait_until("both games in the map with the world shared", || {
        a.map().as_deref() == Some(START)
            && b.map().as_deref() == Some(START)
            && client.logged("the world is shared")
    });
    // HM-136: the host knows the client's game takes part, so a level change
    // waits for it (on a busy machine its `Loaded` can come after the test
    // has moved on).
    wait_until("the host heard the client's game loaded", || {
        host.logged("bob (slot 1)'s game has loaded the map")
    });
    (a, b, host, client)
}

/// The host's game finishes loading the next map (its level change was
/// started by the test).
fn host_arrives(a: &FakeGame) {
    {
        let mut s = a.state.lock().unwrap();
        s.map = Some(NEXT.into());
        s.running = false;
    }
    a.print("Changelevel (a2_pistol)");
    a.print("Player has joined the game");
}

fn host_changes_level(a: &FakeGame) {
    a.print("Transitioning -- setpos -3413.000000 3196.000000 25.500000;setang 0.000000 0.000000 0.000000");
    a.print("Changelevel a2_pistol @tunnels_intro_landmark");
}

const FREEZE: &str = "host_timescale 0";
const UNFREEZE: &str = "host_timescale 1";

#[test]
fn the_host_leads_level_changes_checkpoints_and_respawns() {
    // Both games on one PC: they share the lock.
    let lock = lock_path("lead");
    let l2 = lock.clone();
    let (a, b, host, client) = pair(
        move |c| c.change_lock = Some(lock),
        move |c| c.change_lock = Some(l2),
    );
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
    // The client's game waits for the host's to load (they are on one PC
    // and share the files a level change goes through): no follow and no
    // load yet.
    thread::sleep(Duration::from_millis(300));
    assert_eq!(b.count(|c| c.starts_with("hlamp_follow")), 0);
    assert_eq!(b.count(|c| c == format!("addon_play {NEXT}")), 0);
    host_arrives(&a);
    a.print("ExecuteSave( autosave ) took 30.8 msec");
    // HM-46: the host's game, loaded and listed, is held still until the
    // client's has loaded too.
    wait_until("the host's game held", || a.count(|c| c == FREEZE) == 1);
    assert!(host.logged("waiting for bob (slot 1)"));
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
    // Everyone loaded: the host's game goes on; the client's was never
    // held, since it was the last in.
    wait_until("the host's game let go", || a.count(|c| c == UNFREEZE) == 1);
    assert!(host.logged("everyone has loaded the map"));
    // The game's own save comes back only after the hold.
    let cmds = a.commands();
    let freeze = cmds.iter().position(|c| c == FREEZE).unwrap();
    let unfreeze = cmds.iter().position(|c| c == UNFREEZE).unwrap();
    let off = cmds.iter().rposition(|c| c == "sv_autosave 0").unwrap();
    assert!(off < freeze, "the save is off before the hold");
    assert!(
        !cmds[freeze..unfreeze].iter().any(|c| c == "sv_autosave 1"),
        "the save came back during the hold"
    );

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

#[test]
fn games_on_two_pcs_change_level_together_and_go_at_once() {
    // No lock: the games are on different PCs.
    let (a, b, host, client) = pair(|_| {}, |_| {});
    host_changes_level(&a);
    // The client's game follows at once, while the host's still loads.
    wait_until("the client follows at once", || {
        b.count(|c| c.starts_with("hlamp_follow")) == 1
    });
    // The client's game loaded first: it is held until the host lets go.
    wait_until("the client's game held", || b.count(|c| c == FREEZE) == 1);
    assert!(client.logged("held still until everyone has loaded"));
    host_arrives(&a);
    wait_until("both games let go", || {
        a.count(|c| c == UNFREEZE) >= 1 && b.count(|c| c == UNFREEZE) == 1
    });
    assert!(client.logged("everyone has loaded the map: our game goes on"));
    assert_eq!(a.map().as_deref(), Some(NEXT));
    assert_eq!(b.map().as_deref(), Some(NEXT));
    // The host's game never held longer than it took the client to report.
    assert!(a.count(|c| c == FREEZE) <= 1);
    drop((host, client));
}

#[test]
fn a_map_the_hosts_map_logic_loads_is_followed_with_the_same_command() {
    // HM-90: map logic's `map` command (a1_intro_world's end) makes the
    // host's game change level with a landmark it makes up. The client's
    // game sends the same command the same way, not `hlamp_follow` (its
    // console refuses that landmark) nor a fresh load (no addon).
    let (a, b, host, client) = pair(|_| {}, |_| {});
    a.print(&format!("Changelevel {NEXT} {START}_to_{NEXT}"));
    wait_until("the client sends the same map command", || {
        b.count(|c| c == format!("hlamp_mapcmd {NEXT}")) == 1
    });
    assert!(client.logged("the host's map logic loads a2_pistol"));
    host_arrives(&a);
    wait_until("both games let go", || {
        a.count(|c| c == UNFREEZE) >= 1 && b.count(|c| c == UNFREEZE) == 1
    });
    assert_eq!(a.map().as_deref(), Some(NEXT));
    assert_eq!(b.map().as_deref(), Some(NEXT));
    assert_eq!(b.count(|c| c.starts_with("hlamp_follow")), 0);
    assert_eq!(b.count(|c| c == format!("addon_play {NEXT}")), 0);
    drop((host, client));
}

/// HM-363: the host's game loads `NEXT` by itself, from its console, with
/// the lines the real game printed in the 2026-12-16 session; the client
/// follows, and the host's app never loads its `--map` (`START`) over it.
fn host_console_moves_the_session(lines: &[&str]) {
    let (a, b, host, client) = pair(|c| c.hello_timeout = Duration::from_millis(300), |_| {});
    {
        // The game drops the addon's script with the old map, and the map
        // the console loaded has no addon to start (the session's
        // `Script not found (scripts/vscripts/hlamp_main)`).
        let mut s = a.state.lock().unwrap();
        s.map = Some(NEXT.into());
        s.running = false;
        s.no_script = true;
    }
    for line in lines {
        a.print(line);
    }
    a.print("Player has joined the game");
    wait_until("both games in the new map", || {
        a.map().as_deref() == Some(NEXT) && b.map().as_deref() == Some(NEXT)
    });
    assert!(host.logged("our game loads a2_pistol by itself"));
    // Time for a load over it to show (the retry is 300 ms here).
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(a.map().as_deref(), Some(NEXT));
    assert_eq!(b.map().as_deref(), Some(NEXT));
    // The host's app loads the new map with the addon, never its --map.
    assert_eq!(a.count(|c| c == format!("addon_play {START}")), 1);
    assert_eq!(a.count(|c| c == format!("addon_play {NEXT}")), 1);
    assert_eq!(b.count(|c| c == format!("addon_play {NEXT}")), 1);
    assert_eq!(b.count(|c| c.starts_with("hlamp_follow")), 0);
    assert_eq!(a.count(|c| c.starts_with("addon_play to")), 0);
    drop((host, client));
}

#[test]
fn a_console_map_on_the_host_moves_the_session() {
    host_console_moves_the_session(&[
        "CHostStateMgr::QueueNewRequest( Loading (a2_pistol), 5 )",
        "SwitchToLoop levelload requested:  id [5] addons [hlamp]",
    ]);
}

#[test]
fn a_console_changelevel_on_the_host_moves_the_session() {
    host_console_moves_the_session(&[
        "Changelevel to a2_pistol",
        "changelevel \"a2_pistol\"",
        "CHostStateMgr::QueueNewRequest( Transition Return (a2_pistol [returning to :a2_pistol]), 4 )",
    ]);
}

#[test]
fn a_player_who_never_loads_is_left_after_the_time_limit() {
    let (a, b, host, client) = pair(
        |c| c.hold_limit = Duration::from_millis(800),
        // A very slow loader: its game starts following much later.
        |c| c.follow_delay = Duration::from_secs(60),
    );
    host_changes_level(&a);
    host_arrives(&a);
    wait_until("the host's game held", || a.count(|c| c == FREEZE) == 1);
    wait_until("the host gave up waiting", || {
        a.count(|c| c == UNFREEZE) == 1
    });
    assert!(host.logged("gave up waiting for bob (slot 1)"));
    assert!(host.logged("they join as late joiners do"));
    // HM-374: the host's notice panel said who it waited for, then went on.
    assert_eq!(
        a.count(|c| c == "hlamp_notice \"Waiting for bob to load\""),
        1
    );
    assert_eq!(a.count(|c| c == "hlamp_notice \"Going on without bob\""), 1);
    assert_eq!(b.count(|c| c.starts_with("hlamp_follow")), 0);
    drop(client);
}

#[test]
fn a_player_leaving_while_loading_no_longer_counts() {
    let (a, _b, host, client) = pair(|_| {}, |c| c.follow_delay = Duration::from_secs(60));
    host_changes_level(&a);
    host_arrives(&a);
    wait_until("the host's game held", || a.count(|c| c == FREEZE) == 1);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(a.count(|c| c == UNFREEZE), 0, "still waiting for bob");
    drop(client);
    wait_until("the host goes on without bob", || {
        a.count(|c| c == UNFREEZE) == 1
    });
    assert!(host.logged("left while loading"));
}

#[test]
fn a_level_change_that_never_arrives_is_an_error_line() {
    // HM-136: when the host's level change never finishes, the app loads the
    // map from scratch, which loses what the level change carries: an
    // ERROR line says so.
    let (a, _b, host, client) = pair(|c| c.map_timeout = Duration::from_millis(300), |_| {});
    host_changes_level(&a);
    wait_until("the error line", || {
        host.logged("ERROR level change: could not change level to a2_pistol")
    });
    wait_until("the map loaded from scratch", || {
        a.count(|c| c == format!("addon_play {NEXT}")) == 1
    });
    drop(client);
}
