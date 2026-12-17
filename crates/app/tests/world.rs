//! The shared world end to end on fake games (HM-29): a host app and a
//! client app, each on a fake game console that plays the addon's world
//! part, over the local transport with a bad network (HM-39).
//!
//! The client's fake addon is "leaky": unlike the real one, it reports a
//! removal even when the removal was the host's state replayed into it. So
//! these tests show that the app's own guard (rule 5: report only what
//! differs from the host's state) stops echoes by itself.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use fake_console::FakeConsole;
use hlamp_app::{App, Config, WorldStats};
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::props::{self, Trail};
use hlamp_net::{Conditions, Transport};

const MAP: &str = "a2_quarantine_entrance";
const WAIT: Duration = Duration::from_secs(20);
const REMOVED: u16 = 1;

#[derive(Clone, Debug, PartialEq)]
struct Ent {
    class: String,
    name: String,
    pos: [f32; 3],
    alive: bool,
    hp: i32,
    moved_to: Option<String>,
}

#[derive(Default)]
struct FakeWorld {
    map: Option<String>,
    running: bool,
    host: bool,
    ready: bool,
    /// n (walk order) -> entity.
    ents: BTreeMap<u32, Ent>,
    /// id -> n.
    ids: BTreeMap<u32, u32>,
    /// What the host last gave, by id: (flags, hp).
    known: BTreeMap<u32, (u16, Option<i32>)>,
    pose_seq: u32,
    /// Our player's resin count (HM-43).
    resin: u32,
    /// HM-119: what this game's addon answers to a look pass
    /// (`hlamp_wobs`), `WOBS` lines without the prefix; none: no answer.
    obs: Vec<String>,
    /// HM-119: whether this game can make a lost entity again
    /// (`hlamp_wrevive` answers `WREVIVED ok=1` or `ok=0`).
    revive_fails: bool,
    /// HM-375: like the real game, at most this many commands run in one
    /// frame and the rest are dropped ("Command buffer full"). A frame ends
    /// when the game answers a ping or 100 ms after it began.
    frame_limit: Option<usize>,
    frame: (usize, Option<Instant>),
    dropped: usize,
    /// HM-375: entities the app made here (`hlamp_wspawn`): id -> class.
    spawned: BTreeMap<u32, String>,
}

impl FakeWorld {
    fn n_of(&self, id: u32) -> Option<u32> {
        self.ids.get(&id).copied()
    }
}

struct FakeGame {
    fake: FakeConsole,
    state: Arc<Mutex<FakeWorld>>,
}

fn line(s: &str) -> String {
    format!("HLAMP 3 {s}")
}

impl FakeGame {
    /// A game at the main menu whose maps hold `ents` (walk order = key).
    fn start(ents: BTreeMap<u32, Ent>) -> FakeGame {
        let state = Arc::new(Mutex::new(FakeWorld::default()));
        let st = state.clone();
        let fake = FakeConsole::builder()
            .buffered(["Player has joined the game"])
            .respond(move |cmd| {
                let mut s = st.lock().unwrap();
                let words: Vec<&str> = cmd.split_whitespace().collect();
                let arg = |i: usize| words.get(i).copied().unwrap_or("");
                if let Some(limit) = s.frame_limit {
                    let now = Instant::now();
                    let (n, began) = s.frame;
                    let fresh = began.map_or(true, |b| now.duration_since(b).as_millis() >= 100);
                    let n = if fresh { 0 } else { n };
                    if n >= limit {
                        s.dropped += 1;
                        return Some(vec!["WARNING: Command buffer full... ignoring!".into()]);
                    }
                    s.frame = if arg(0) == "hlamp_ping" {
                        (0, None)
                    } else {
                        (n + 1, if fresh { Some(now) } else { began })
                    };
                }
                match arg(0) {
                    "hlamp_wspawn" => {
                        s.spawned.insert(arg(1).parse().ok()?, arg(2).to_string());
                        Some(vec![])
                    }
                    "addon_enable" => Some(vec![format!("Addon '{}' enabled", arg(1))]),
                    "addon_play" => {
                        s.map = Some(arg(1).to_string());
                        s.running = false;
                        s.ents = ents.clone();
                        s.ids.clear();
                        s.known.clear();
                        s.ready = false;
                        Some(vec!["Player has joined the game".to_string()])
                    }
                    "ent_create" if cmd.contains("hlamp_main") => {
                        let map = s.map.clone()?;
                        s.running = true;
                        Some(vec![line(&format!("HELLO version=0.7.0 map={map}"))])
                    }
                    "hlamp_ping" if s.running => {
                        let map = s.map.clone().unwrap_or_default();
                        Some(vec![line(&format!("PONG id={} map={map}", arg(1)))])
                    }
                    "hlamp_wlist" if s.running => {
                        s.host = arg(1) == "host";
                        s.ids.clear();
                        let mut out = Vec::new();
                        let list: Vec<(u32, Ent)> =
                            s.ents.iter().map(|(n, e)| (*n, e.clone())).collect();
                        for (n, e) in &list {
                            let id = if s.host { n.to_string() } else { "-".into() };
                            // HM-73: the host's physics props carry their
                            // exact place and angles, as the addon's do.
                            // HM-79: prop 2 hangs on constraints at load.
                            let at = if s.host && e.class.starts_with("prop_physics") {
                                format!(
                                    " at={:.2},{:.2},{:.2},0.00,0.00,0.00{}",
                                    e.pos[0],
                                    e.pos[1],
                                    e.pos[2],
                                    if *n == 2 { " tied=1" } else { "" }
                                )
                            } else {
                                String::new()
                            };
                            out.push(line(&format!(
                                "WENT n={n} id={id} i={} class={} name={} pos={:.2},{:.2},{:.2}{at}",
                                n + 100,
                                e.class,
                                if e.name.is_empty() { "-" } else { &e.name },
                                e.pos[0],
                                e.pos[1],
                                e.pos[2]
                            )));
                            if s.host {
                                s.ids.insert(*n, *n);
                            }
                        }
                        let map = s.map.clone().unwrap_or_default();
                        out.push(line(&format!(
                            "WLIST count={} map={map} role={}",
                            list.len(),
                            arg(1)
                        )));
                        if s.host {
                            s.ready = true;
                            out.push(line(&format!("WREADY ids={} role=host", list.len())));
                        }
                        Some(out)
                    }
                    "hlamp_wids" => {
                        for pair in arg(1).split(',') {
                            if let Some((n, id)) = pair.split_once('_') {
                                s.ids.insert(id.parse().ok()?, n.parse().ok()?);
                            }
                        }
                        Some(vec![])
                    }
                    "hlamp_wready" => {
                        s.ready = true;
                        Some(vec![line(&format!(
                            "WREADY ids={} role=client",
                            s.ids.len()
                        ))])
                    }
                    "hlamp_wset" => {
                        let id: u32 = arg(1).parse().ok()?;
                        let flags: u16 = arg(2).parse().ok()?;
                        let hp: Option<i32> = arg(3).parse().ok();
                        s.known.insert(id, (flags, hp));
                        let n = s.n_of(id)?;
                        let e = s.ents.get_mut(&n)?;
                        let mut out = vec![];
                        if flags & REMOVED != 0 && e.alive {
                            e.alive = false;
                            // Leaky: reports the replayed removal anyway.
                            out.push(line(&format!("WGONE id={id}")));
                        }
                        if let Some(hp) = hp {
                            e.hp = hp;
                        }
                        Some(out)
                    }
                    "hlamp_wmove" => {
                        let id: u32 = arg(1).parse().ok()?;
                        let n = s.n_of(id)?;
                        let at = words[2..].join(" ");
                        s.ents.get_mut(&n)?.moved_to = Some(at);
                        Some(vec![])
                    }
                    "hlamp_wdo" => {
                        let id: u32 = arg(1).parse().ok()?;
                        let n = s.n_of(id)?;
                        let e = s.ents.get_mut(&n)?;
                        match arg(2) {
                            "remove" if e.alive => {
                                e.alive = false;
                                Some(vec![line(&format!("WGONE id={id}"))])
                            }
                            "damage" => {
                                e.hp -= arg(3).parse::<i32>().ok()?;
                                Some(vec![line(&format!("WHP id={id} hp={}", e.hp))])
                            }
                            _ => Some(vec![]),
                        }
                    }
                    // HM-119: a game that shows what it shows, whatever it
                    // is told (a repair changes nothing here).
                    "hlamp_wobs" if !s.obs.is_empty() => {
                        let mut out: Vec<String> = s.obs.iter().map(|o| line(o)).collect();
                        out.push(line("WOBSEND"));
                        Some(out)
                    }
                    "hlamp_wrevive" => {
                        let ok = if s.revive_fails { 0 } else { 1 };
                        Some(vec![line(&format!("WREVIVED id={} ok={ok}", arg(1)))])
                    }
                    "hlamp_resin_add" => {
                        let n: u32 = arg(1).parse().ok()?;
                        s.resin += n;
                        Some(vec![line(&format!("RESINADD n={n} now={}", s.resin))])
                    }
                    "hlamp_add" | "hlamp_remove" | "hlamp_pose" | "hlamp_wnpc" | "hlamp_whurt"
                    | "hlamp_wact" => {
                        Some(vec![])
                    }
                    _ => None,
                }
            })
            .start()
            .unwrap();
        FakeGame { fake, state }
    }

    fn ready(&self) -> bool {
        self.state.lock().unwrap().ready
    }

    /// The entity this game has for `id`.
    fn ent(&self, id: u32) -> Option<Ent> {
        let s = self.state.lock().unwrap();
        s.n_of(id).and_then(|n| s.ents.get(&n).cloned())
    }

    /// The game itself changes an entity and the addon reports it.
    fn change(&self, id: u32, f: impl FnOnce(&mut Ent) -> String) {
        let out = {
            let mut s = self.state.lock().unwrap();
            let n = s.n_of(id).expect("listed");
            f(s.ents.get_mut(&n).unwrap())
        };
        self.fake.print(&line(&out)).unwrap();
    }

    /// The client's player stands at x (y 10, head 64 up): its addon prints
    /// a few POSE lines, so the host knows where it is for the reach check
    /// (poses go unreliable, and the network may lose some).
    fn stand_at(&self, x: f32) {
        for _ in 0..10 {
            let seq = {
                let mut s = self.state.lock().unwrap();
                s.pose_seq += 1;
                s.pose_seq
            };
            self.fake
                .print(&line(&format!(
                    "POSE seq={seq} vr=0 head={x:.2},10.00,64.00,0.00,0.00,0.00 left=none right=none"
                )))
                .unwrap();
            thread::sleep(Duration::from_millis(30));
        }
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
}

/// The client's player (game `b`) stands at x, and the host's app knows it
/// (HM-99: it drew the player there in the host's game `a`), so a request
/// the host checks for reach next doesn't race the pose on a busy machine.
fn stand(b: &FakeGame, a: &FakeGame, x: f32) {
    b.stand_at(x);
    let at = format!(" {x:.2} 10.00 64.00 ");
    wait_until("the host knows where the client's player stands", || {
        a.count(|c| c.starts_with("hlamp_pose ") && c.contains(&at)) > 0
    });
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
    stats: Arc<Mutex<WorldStats>>,
    log: Arc<Mutex<Vec<String>>>,
    /// HM-76: the trail of prop [`TRAIL_ID`] in this app.
    trail: Arc<Mutex<Option<Trail>>>,
}

/// The prop whose trail [`Running`] keeps (HM-76).
const TRAIL_ID: u32 = 7;

impl Running {
    fn spawn<T: Transport + Send + 'static>(
        make: impl FnOnce(Box<dyn FnMut(&str) + Send>) -> App<T> + Send + 'static,
    ) -> Running {
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(Mutex::new(WorldStats::default()));
        let log = Arc::new(Mutex::new(Vec::new()));
        let trail = Arc::new(Mutex::new(None));
        let (s, st, l, tr) = (stop.clone(), stats.clone(), log.clone(), trail.clone());
        let thread = thread::spawn(move || {
            let sink = Box::new(move |line: &str| l.lock().unwrap().push(line.to_string()));
            let mut app = make(sink);
            while !s.load(Ordering::SeqCst) {
                app.step(Duration::from_millis(2));
                *st.lock().unwrap() = app.world_stats().clone();
                *tr.lock().unwrap() = app.prop_trail(TRAIL_ID).cloned();
            }
            app.shutdown();
            "stopped".to_string()
        });
        Running {
            stop,
            thread: Some(thread),
            stats,
            log,
            trail,
        }
    }

    fn trail(&self) -> Option<Trail> {
        self.trail.lock().unwrap().clone()
    }

    fn stats(&self) -> WorldStats {
        self.stats.lock().unwrap().clone()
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

/// The host's map: 40 entities. The client's copy of the same map: walked
/// in another order, each a little off (things settle differently), and
/// one extra entity only it has (a random variant).
fn maps() -> (BTreeMap<u32, Ent>, BTreeMap<u32, Ent>) {
    let ent = |k: u32, dx: f32| Ent {
        class: if k % 4 == 0 {
            "prop_door_rotating"
        } else if k == 35 {
            "func_physical_button"
        } else if k == 37 {
            "trigger_multiple"
        } else if k == 38 {
            "npc_zombie"
        } else {
            "prop_physics"
        }
        .into(),
        name: if k % 3 == 0 {
            format!("door_{}", k % 5)
        } else {
            String::new()
        },
        pos: [k as f32 * 40.0 + dx, 10.0, 0.0],
        alive: true,
        hp: 100,
        moved_to: None,
    };
    let host: BTreeMap<u32, Ent> = (1..=40).map(|k| (k, ent(k, 0.0))).collect();
    let mut client: BTreeMap<u32, Ent> = (1..=40).map(|k| (41 - k, ent(k, 1.5))).collect();
    client.insert(
        41,
        Ent {
            class: "baseanimating".into(),
            name: "Console2".into(),
            ..ent(41, 0.0)
        },
    );
    (host, client)
}

fn start_pair(net: Conditions) -> (FakeGame, FakeGame, Running, Running) {
    start_pair_with(net, maps(), None)
}

fn start_pair_with(
    net: Conditions,
    maps: (BTreeMap<u32, Ent>, BTreeMap<u32, Ent>),
    game_dir: Option<std::path::PathBuf>,
) -> (FakeGame, FakeGame, Running, Running) {
    start_pair_tuned(net, maps, game_dir, |_| {})
}

/// [`start_pair_with`], with both apps' configs changed by `tune` first.
fn start_pair_tuned(
    net: Conditions,
    (hm, cm): (BTreeMap<u32, Ent>, BTreeMap<u32, Ent>),
    game_dir: Option<std::path::PathBuf>,
    tune: fn(&mut Config),
) -> (FakeGame, FakeGame, Running, Running) {
    let a = FakeGame::start(hm);
    let b = FakeGame::start(cm);
    let transport = LocalHost::bind_with("127.0.0.1:0", net.for_end(0)).unwrap();
    let addr = transport.local_addr();
    let mut cfg = config(&a, "alice");
    cfg.map = Some(MAP.into());
    cfg.game_dir = game_dir.clone();
    tune(&mut cfg);
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    let ct = LocalClient::connect_with(addr, net.for_end(1)).unwrap();
    let mut ccfg = config(&b, "bob");
    ccfg.game_dir = game_dir;
    tune(&mut ccfg);
    let client = Running::spawn(move |log| App::join(ct, ccfg, log));
    wait_until("both worlds ready", || {
        a.ready() && b.ready() && client.stats().ready
    });
    (a, b, host, client)
}

#[test]
fn the_client_matches_the_host_s_entities() {
    let (a, b, host, client) = start_pair(Conditions::none());
    let m = client.stats().matched.expect("matched");
    assert_eq!((m.matched, m.client_left, m.host_left), (40, 1, 0));
    assert!(m.samples.iter().any(|s| s.contains("Console2")));
    // Every id names the same entity in both games.
    for id in 1..=40 {
        let (ea, eb) = (a.ent(id).unwrap(), b.ent(id).unwrap());
        assert_eq!((ea.class, ea.name), (eb.class, eb.name), "id {id}");
        assert!((ea.pos[0] - eb.pos[0]).abs() < 2.0, "id {id}");
    }
    wait_until("the host logs the summary", || {
        host.logged("slot 1 matched 40 entities; 1 of theirs and 0 of ours left over")
    });
}

/// HM-73: a physics prop nobody moved rests where the host's game had it at
/// load. Each client copy (1.5 units off here, as one settled otherwise) is
/// set to the host's exact place when the client's game is ready; the host's
/// own game is told nothing; and a claim by the host's player later doesn't
/// take its prop back to that place. HM-79: a prop held by constraints at
/// load gets a tied first rest.
#[test]
fn props_nobody_moved_rest_where_the_host_s_are() {
    let (a, b, host, client) = start_pair(Conditions::none());
    let props: Vec<u32> = (1..=40)
        .filter(|k| k % 4 != 0 && ![35, 37, 38].contains(k))
        .collect();
    // HM-99: the host's stats are copied out after its step, a moment
    // after both games are ready.
    wait_until("the host's first rests", || {
        host.stats().first_rests >= props.len()
    });
    assert_eq!(host.stats().first_rests, props.len());
    for id in &props {
        // HM-79: a prop held by constraints at load has a tied first rest.
        let tied = if *id == 2 { " tied" } else { "" };
        let want = format!("hlamp_wown {id} host {} 10 0 0 0 0{tied}", id * 40);
        wait_until(&format!("prop {id} set at the host's place"), || {
            b.count(|c| c == want) == 1
        });
        // One command a prop: a set would change nothing (and a map's
        // worth of them overran the game's console).
        let set = format!("hlamp_wset {id} ");
        assert_eq!(b.count(|c| c.starts_with(&set)), 0, "prop {id}");
    }
    assert_eq!(
        a.count(|c| c.starts_with("hlamp_wown ")),
        0,
        "the host's game already has them there"
    );
    assert!(host.logged(&format!(
        "{} physics props rest where they are",
        props.len()
    )));
    // The host's player takes prop 5: its game already simulates it, so
    // it is told nothing (no rest that would put it back).
    a.fake.print(&line("WCLAIM id=5")).unwrap();
    wait_until("the host's claim", || host.stats().claims == 1);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(a.count(|c| c.starts_with("hlamp_wown ")), 0);
    // The client's copy now follows the host's player.
    wait_until("the client's copy follows", || {
        b.count(|c| c == "hlamp_wown 5 player") == 1
    });
    assert!(client.stats().ready);
}

/// The m3 core in one run, over a bad network: what happens in the host's
/// game reaches the client's once, a client's change goes through the host,
/// nothing echoes back, and both end the same.
#[test]
fn host_changes_reach_the_client_and_nothing_comes_back() {
    let (a, b, host, client) = start_pair(Conditions::bad(29));
    stand(&b, &a, 300.0);

    // An entity removed in the host's game is removed in the client's.
    a.change(3, |e| {
        e.alive = false;
        "WGONE id=3".into()
    });
    a.change(5, |e| {
        e.hp = 40;
        "WHP id=5 hp=40".into()
    });
    // A moving prop is sampled every beat; samples go unreliably, so on
    // this lossy network a few may never arrive. Like a game, keep sampling
    // it until the client has it, rather than sending a fixed three (HM-371).
    let mut next_sample = Instant::now();
    wait_until("the client follows", || {
        if Instant::now() >= next_sample {
            a.change(7, |_| {
                "WMOVE list=7:100.00,20.00,30.00,0.00,90.00,0.00".into()
            });
            next_sample = Instant::now() + Duration::from_millis(40);
        }
        let e3 = b.ent(3).unwrap();
        let e5 = b.ent(5).unwrap();
        let e7 = b.ent(7).unwrap();
        !e3.alive
            && e5.hp == 40
            && e7.moved_to.as_deref() == Some("100.00 20.00 30.00 0.00 90.00 0.00 0 0 0")
    });

    // A player breaks something in the client's game: it becomes a request,
    // the host's game does it, and the result comes back.
    b.change(10, |_| "WGONE id=10 by=player".into());
    wait_until("the host's game removed it", || !a.ent(10).unwrap().alive);
    wait_until("the client has the host's result", || {
        b.count(|c| c == "hlamp_wset 10 1 - 0 400 10 0 0 0 0") == 1
    });
    // A hit in the client's game: damage goes to the host as a request.
    b.change(5, |e| {
        e.hp = 25;
        "WHP id=5 hp=25 by=player".into()
    });
    wait_until("the host applied the damage", || a.ent(5).unwrap().hp == 25);

    // Let anything still on its way arrive.
    thread::sleep(Duration::from_millis(800));

    // Nothing came back: the host's game was asked to do something only for
    // the client's own two changes, once each.
    let asked: Vec<String> = a
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("hlamp_wdo"))
        .collect();
    assert_eq!(asked, vec!["hlamp_wdo 10 remove", "hlamp_wdo 5 damage 15"]);
    let c = client.stats();
    assert_eq!(c.requests, 2, "{c:?}");
    // HM-59: counted per entity too, so a check can count only its own.
    assert_eq!(
        (c.asked_for(10), c.asked_for(5), c.asked_for(3)),
        (1, 1, 0),
        "{c:?}"
    );
    // The leaky addon reported the replayed removals of 3 and 10, and the
    // health it was given: the app stopped every one.
    assert!(c.echoes >= 2, "{c:?}");
    assert_eq!(host.stats().applied, 2);

    // Both games end the same.
    for id in 1..=40 {
        let (ea, eb) = (a.ent(id).unwrap(), b.ent(id).unwrap());
        assert_eq!((ea.alive, ea.hp), (eb.alive, eb.hp), "id {id}");
    }
    // Each removal was written into the client's game exactly once.
    assert_eq!(b.count(|c| c == "hlamp_wset 3 1 - 0 120 10 0 0 0 0"), 1);
    assert_eq!(b.count(|c| c == "hlamp_wset 10 1 - 0 400 10 0 0 0 0"), 1);
}

/// HM-76: a prop moving in the host's game is played back in the client's
/// from the host's samples: every place the client wrote is the host's
/// place at that playback time (the host's trail of sent samples), which is
/// what the chapter run compares a moving prop with.
#[test]
fn a_moving_prop_is_the_host_s_place_at_the_client_s_playback_time() {
    // A clean network: a lost or late sample makes the client carry the
    // prop on past its newest one (its last turn kept), a real gap that
    // the chapter run looks at again rather than a fault of the playback.
    let (a, b, host, client) = start_pair(Conditions::none());
    stand(&b, &a, 300.0);
    // HM-100: about a second of motion, so one late sample on a busy
    // machine is a small share of the places compared.
    for k in 0..24 {
        let x = 100 + 4 * k;
        a.change(TRAIL_ID, |_| {
            format!(
                "WMOVE list={TRAIL_ID}:{x}.00,20.00,30.00,0.00,{}.00,0.00",
                5 * k
            )
        });
        thread::sleep(Duration::from_millis(40));
    }
    wait_until("the client played it to the end", || {
        b.ent(TRAIL_ID).unwrap().moved_to.as_deref()
            == Some("192.00 20.00 30.00 0.00 115.00 0.00 0 0 0")
    });
    let (sent, shown) = (host.trail().unwrap(), client.trail().unwrap());
    let newest = sent.places().last().unwrap().0;
    // Up to the host's newest sample: after it the client carries the prop
    // on for a moment, then holds it there. HM-100: every place, the ones
    // the playback marks off the samples' path too (carried on past a late
    // sample, or easing back after one: a busy machine starves the host's
    // app or this test's fake game), each held to its own limit, and most
    // of them on the path (props::check_shown).
    let c = props::check_shown(&sent, &shown, newest).unwrap_or_else(|e| panic!("{e}"));
    eprintln!(
        "moving prop: {} places compared, {} on the path ({:.0}%)",
        c.compared,
        c.on_path,
        c.share() * 100.0
    );
    assert!(c.compared >= 3, "only {} places compared", c.compared);
}

/// HM-41: only what the client's own player did becomes a request, and the
/// host checks it. Map logic, AI or physics in the client's game (`by=world`)
/// is local drift: the host's game doesn't change, and the client's is put
/// back. A request the host refuses (too far) puts the client's game back
/// too.
#[test]
fn only_the_client_s_player_drives_the_host() {
    let (a, b, host, client) = start_pair(Conditions::bad(41));
    stand(&b, &a, 300.0);
    // The host shares a health first, so the client has something to keep.
    a.change(6, |e| {
        e.hp = 80;
        "WHP id=6 hp=80".into()
    });
    wait_until("the client has the health", || b.ent(6).unwrap().hp == 80);

    // Something in the client's game (not its player) hurts entity 6, fires
    // a door's output and removes entity 9.
    b.change(6, |e| {
        e.hp = 50;
        "WHP id=6 hp=50 by=world".into()
    });
    b.change(8, |_| "WEVENT id=8 out=OnOpen by=world".into());
    b.change(9, |e| {
        e.alive = false;
        "WGONE id=9".into()
    });
    // A player's request for a door's removal never leaves the client: no
    // player removes a door.
    b.change(4, |_| "WGONE id=4 by=player".into());
    wait_until("the client puts them back", || {
        b.count(|c| c == "hlamp_wset 6 0 80 0 240 10 0 0 0 0 force") == 1
            && b.count(|c| c == "hlamp_wset 8 0 - 0 - force") == 1
            && client.stats().drift == 4
    });
    // A removal can't be put back (the desync repair, HM-40, will). (Prop
    // 9's first rest was written at ready, HM-73; nothing is forced.)
    assert_eq!(
        b.count(
            |c| (c.starts_with("hlamp_wset 4 ") || c.starts_with("hlamp_wset 9 "))
                && c.ends_with(" force")
        ),
        0
    );
    let c = client.stats();
    assert_eq!((c.requests, c.drift), (0, 4), "{c:?}");
    assert!(client.logged("local drift #1: entity 6 (prop_physics) health 80 -> 50"));
    assert!(client.logged("entity 9 (prop_physics) gone, not caused by this player"));
    assert!(client.logged("can't be put back here"));
    assert!(client.logged("a prop_door_rotating is never removed by a player"));

    // The client's player presses a button too far away (entity 30 is at
    // x = 1200, the player at 300): the host refuses and sends its state.
    b.change(30, |_| "WEVENT id=30 out=OnPressed by=player".into());
    wait_until("the host refuses", || host.stats().refused == 1);
    assert!(host.logged("refused slot 1's request Event(\"OnPressed\") on entity 30"));
    assert!(host.logged("(reach 256)"));
    wait_until("the client is put back", || {
        b.count(|c| c == "hlamp_wset 30 0 - 0 1200 10 0 0 0 0 force") == 1
    });
    // The player opens the door next to them (entity 8, x = 320): applied.
    b.change(8, |_| "WEVENT id=8 out=OnOpen by=player".into());
    wait_until("the host's game opens it", || {
        a.count(|c| c == "hlamp_wdo 8 fire OnOpen 1") == 1
    });

    thread::sleep(Duration::from_millis(800));
    // The host's game was asked to do exactly one thing, and nothing the
    // client's game did by itself changed it.
    let asked: Vec<String> = a
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("hlamp_wdo"))
        .collect();
    assert_eq!(asked, vec!["hlamp_wdo 8 fire OnOpen 1"]);
    assert_eq!(a.ent(6).unwrap().hp, 80);
    assert!(a.ent(9).unwrap().alive);
    assert!(a.ent(4).unwrap().alive);
    let h = host.stats();
    assert_eq!((h.applied, h.refused), (1, 1), "{h:?}");
    assert_eq!(client.stats().requests, 2);
}

/// HM-30: doors, buttons and triggers. The host's door goes to the client as
/// state (opening, then open where it stopped); the client's player pushing
/// a door and touching a trigger become requests the host's game does; and
/// a button pressed in both games at once is one press: the host keeps its
/// own, refuses the client's (made against the older state), and the
/// client gets the count to replay.
#[test]
fn doors_buttons_and_triggers() {
    let (a, b, host, client) = start_pair(Conditions::bad(30));
    stand(&b, &a, 300.0);

    // The host's door 8 (x = 320) opens: moving, then settled. HM-360:
    // which way it turns goes with it (as the state's count).
    a.change(8, |_| {
        "WDOOR id=8 flags=130 at=none by=player side=2".into()
    });
    wait_until("the client is told it opens, and which way", || {
        b.count(|c| c == "hlamp_wset 8 130 - 2 -") == 1
    });
    a.change(8, |_| {
        "WDOOR id=8 flags=2 at=320.00,10.00,0.00,0.00,-20.00,0.00 by=world".into()
    });
    wait_until("the client is told where it stopped", || {
        b.count(|c| c == "hlamp_wset 8 2 - 0 320 10 0 0 -20 0") == 1
    });
    // The client's game agrees (its addon reports the same): an echo.
    b.change(8, |_| {
        "WDOOR id=8 flags=2 at=320.00,10.00,0.00,0.00,-20.00,0.00 by=player".into()
    });

    // The client's player pushes door 12 (x = 480) open: a request, the
    // way it turned there (HM-360).
    b.change(12, |_| {
        "WDOOR id=12 flags=130 at=none by=player side=1".into()
    });
    wait_until("the host's game opens it that way", || {
        a.count(|c| c == "hlamp_wdo 12 fire OnOpenCcw 1") == 1
    });

    // The client's player walks into trigger 37: a touch request.
    stand(&b, &a, 1480.0);
    b.change(37, |_| "WEVENT id=37 out=OnStartTouch by=player".into());
    wait_until("the host's game is asked to fire it", || {
        a.count(|c| c == "hlamp_wdo 37 fire OnStartTouch 1") == 1
    });

    // Both players press button 35 at the same moment.
    stand(&b, &a, 1400.0);
    a.change(35, |_| "WEVENT id=35 out=OnIn by=player".into());
    b.change(35, |_| "WEVENT id=35 out=OnIn by=player".into());
    wait_until("the host refuses the second press", || {
        host.stats().refused == 1
    });
    assert!(host.logged("done once"), "the refusal says why");
    wait_until("the client has the one press", || {
        b.count(|c| c.starts_with("hlamp_wset 35 0 - 1 -")) >= 1
    });

    thread::sleep(Duration::from_millis(800));
    let asked: Vec<String> = a
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("hlamp_wdo"))
        .collect();
    assert_eq!(
        asked,
        vec![
            "hlamp_wdo 12 fire OnOpenCcw 1",
            "hlamp_wdo 37 fire OnStartTouch 1"
        ]
    );
    // Never a press count of 2 anywhere.
    assert_eq!(b.count(|c| c.starts_with("hlamp_wset 35 0 - 2")), 0);
    let c = client.stats();
    assert_eq!(c.requests, 3, "{c:?}");
    assert!(c.echoes >= 1, "{c:?}");
    let h = host.stats();
    assert_eq!((h.applied, h.refused), (2, 1), "{h:?}");
}

/// HM-31, over a bad network: a prop the client's player takes is the
/// client's game's to move (the host's game follows it), and when it
/// settles both games set exactly its rest; two games taking the same prop
/// at once end with one owner.
#[test]
fn a_prop_the_client_takes_moves_from_its_game_and_rests_the_same_in_both() {
    let (a, b, host, client) = start_pair(Conditions::bad(31));
    stand(&b, &a, 280.0);
    let print = |g: &FakeGame, l: &str| g.fake.print(&line(l)).unwrap();

    print(&b, "WCLAIM id=7");
    wait_until("the claim is granted", || {
        a.count(|c| c == "hlamp_wown 7 player") == 1 && b.count(|c| c == "hlamp_wown 7 mine") == 1
    });
    // The client's game moves it; the host's game plays it back.
    for k in 0..5 {
        print(
            &b,
            &format!(
                "WMOVE list=7:{}.00,10.00,5.00,0.00,0.00,0.00,300,0,0,1",
                290 + 10 * k
            ),
        );
        thread::sleep(Duration::from_millis(33));
    }
    wait_until("the host's game follows the client's", || {
        a.count(|c| c.starts_with("hlamp_wmove 7 ")) > 0
    });
    print(&b, "WREST id=7 at=330.00,10.00,0.00,0.00,45.00,0.00");
    wait_until("both games set the rest", || {
        a.count(|c| c == "hlamp_wown 7 mine 330 10 0 0 45 0") == 1
            && b.count(|c| c == "hlamp_wown 7 host 330 10 0 0 45 0") == 1
    });
    let moves = a.count(|c| c.starts_with("hlamp_wmove 7 "));
    thread::sleep(Duration::from_millis(500));
    assert_eq!(
        a.count(|c| c.starts_with("hlamp_wmove 7 ")),
        moves,
        "nothing plays back after the rest"
    );
    assert_eq!(
        b.count(|c| c.starts_with("hlamp_wmove 7 ")),
        0,
        "the owner never follows"
    );

    // Both games take prop 9 at once: one owner, the other drops it.
    stand(&b, &a, 360.0);
    print(&b, "WCLAIM id=9");
    print(&a, "WCLAIM id=9");
    wait_until("one owner", || {
        let host_lost = a.count(|c| c == "hlamp_wown 9 player") > 0;
        let client_lost = b.count(|c| c == "hlamp_wown 9 player") > 0;
        host_lost != client_lost
    });
    thread::sleep(Duration::from_millis(500));
    let host_lost = a.count(|c| c == "hlamp_wown 9 player") > 0;
    let client_lost = b.count(|c| c == "hlamp_wown 9 player") > 0;
    assert!(host_lost != client_lost, "exactly one game lost it");
    assert_eq!(
        host.stats().lost_claims + client.stats().lost_claims,
        1,
        "host {:?}, client {:?}",
        host.stats(),
        client.stats()
    );
}

/// HM-377: a claim the host refuses (the client's player is out of reach:
/// it shot a board that then fell, and its game counted the fall as its
/// doing) leaves the client's copy following the host's, and the client's
/// game claiming again at once is not sent; once the player comes and takes
/// it, the claim goes out and is granted.
#[test]
fn a_refused_claim_follows_the_host_and_is_not_asked_again() {
    let (a, b, host, client) = start_pair(Conditions::none());
    let print = |g: &FakeGame, l: &str| g.fake.print(&line(l)).unwrap();
    // Prop 7 is at x 280: the client's player stands 2,720 units away.
    stand(&b, &a, 3000.0);
    print(&b, "WCLAIM id=7");
    wait_until("the host refuses the claim", || host.stats().refused == 1);
    wait_until("the client's game lets go of its copy for good", || {
        b.count(|c| c == "hlamp_wown 7 host 280 10 0 0 0 0 refused") == 1
    });
    // Its game claims again, as it did 30 times a second: not sent.
    for _ in 0..5 {
        print(&b, "WCLAIM id=7");
        thread::sleep(Duration::from_millis(30));
    }
    wait_until("each is let go again without asking", || {
        client.stats().quiet_claims == 5
    });
    assert_eq!(client.stats().claims, 1, "{:?}", client.stats());
    // The host's prop falls: the client's copy plays the host's samples.
    for k in 0..5 {
        print(
            &a,
            &format!(
                "WMOVE list=7:280.00,10.00,{}.00,0.00,0.00,0.00,0,0,-300,1",
                -10 * k
            ),
        );
        thread::sleep(Duration::from_millis(33));
    }
    wait_until("the client's game follows the host's", || {
        b.count(|c| c.starts_with("hlamp_wmove 7 ")) > 0
    });
    thread::sleep(Duration::from_millis(300));
    assert_eq!(
        host.stats().refused,
        1,
        "asked once only: {:?}",
        host.stats()
    );
    assert!(
        !b.commands().iter().any(|c| c == "hlamp_wown 7 mine"),
        "never the client's"
    );

    // After the quiet time the player comes and takes it: granted.
    thread::sleep(Duration::from_millis(1100));
    stand(&b, &a, 300.0);
    print(&b, "WCLAIM id=7");
    wait_until("the new claim is granted", || {
        a.count(|c| c == "hlamp_wown 7 player") == 1 && b.count(|c| c == "hlamp_wown 7 mine") == 1
    });
    assert_eq!(client.stats().claims, 2, "{:?}", client.stats());
}

/// HM-32, over a bad network: the host's enemy is played back in the
/// client's game with its animation; hits on the client's copy are damage
/// requests only when its player made them, each applied once by the host;
/// a hit by the host's enemy on the client's avatar reaches the client's
/// game only.
#[test]
fn enemies_follow_the_host_and_hits_go_both_ways() {
    let (a, b, host, client) = start_pair(Conditions::bad(32));
    stand(&b, &a, 1400.0);
    let print = |g: &FakeGame, l: &str| g.fake.print(&line(l)).unwrap();

    // The host's zombie (38) walks, then attacks.
    for k in 0..8 {
        let anim = if k < 6 { 1 } else { 3 };
        print(
            &a,
            &format!(
                "WNPC list=38:{}.00,10.00,0.00,0.00,90.00,0.00,{anim}",
                1520 + 5 * k
            ),
        );
        thread::sleep(Duration::from_millis(50));
    }
    wait_until(
        "the client's game plays the zombie back, walking then attacking",
        || {
            b.count(|c| c.starts_with("hlamp_wnpc 38 ") && c.ends_with(" 1")) > 0
                && b.count(|c| c == "hlamp_wnpc 38 1555.00 10.00 0.00 0.00 90.00 0.00 3") > 0
        },
    );
    assert_eq!(
        a.count(|c| c.starts_with("hlamp_wnpc")),
        0,
        "the host's game is never told"
    );

    // Five quick hits by the client's player: five requests, each applied
    // once in the host's game; a hit nobody made goes nowhere.
    for _ in 0..5 {
        print(&b, "WHIT id=38 dmg=10 by=player");
    }
    print(&b, "WHIT id=38 dmg=99 by=world");
    wait_until("the host applied five hits", || a.ent(38).unwrap().hp == 50);
    wait_until("the client has the host's health", || {
        b.ent(38).unwrap().hp == 50
    });
    thread::sleep(Duration::from_millis(500));
    assert_eq!(a.count(|c| c == "hlamp_wdo 38 damage 10"), 5);
    assert_eq!(a.count(|c| c.starts_with("hlamp_wdo 38 damage 99")), 0);
    let c = client.stats();
    assert_eq!(c.hits, 5, "{c:?}");

    // The host's zombie hits the client's avatar (slot 1): only the
    // client's game is told, once.
    print(&a, "WNPCHIT slot=1 id=38 dmg=7");
    wait_until("the client's game is hurt", || {
        b.count(|c| c == "hlamp_whurt 7 38") == 1
    });
    thread::sleep(Duration::from_millis(300));
    assert_eq!(b.count(|c| c.starts_with("hlamp_whurt")), 1);
    assert_eq!(a.count(|c| c.starts_with("hlamp_whurt")), 0);
    assert_eq!(host.stats().hurts, 1);
    assert_eq!(client.stats().hurts, 1);
}

/// HM-110: the host's game fired a trigger for the client's player (slot 1)
/// with that player's stand-in as the activator; the trigger's outputs aimed
/// at !activator reach that player's game alone, and a Kill never does.
#[test]
fn a_trigger_s_output_aimed_at_the_activator_reaches_only_that_player_s_game() {
    let (a, b, _host, _client) = start_pair(Conditions::bad(33));
    let print = |g: &FakeGame, l: &str| g.fake.print(&line(l)).unwrap();
    print(&a, "WACT slot=1 in=Kill p=- d=0 ok=0");
    print(
        &a,
        "WACT slot=1 in=SetAnchorParent p=elev_base_ent d=0 ok=1",
    );
    print(
        &a,
        "WACT slot=1 in=SetDamageFilter p=damage_filter_grenade d=250 ok=1",
    );
    wait_until("the client's game gets both outputs", || {
        b.count(|c| c == "hlamp_wact SetAnchorParent elev_base_ent 0") == 1
            && b.count(|c| c == "hlamp_wact SetDamageFilter damage_filter_grenade 250") == 1
    });
    // A slot nobody has is told to nobody.
    print(&a, "WACT slot=5 in=SetHealth p=1 d=0 ok=1");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(b.count(|c| c.starts_with("hlamp_wact")), 2);
    assert_eq!(b.count(|c| c.contains("Kill")), 0);
    assert_eq!(a.count(|c| c.starts_with("hlamp_wact")), 0);
}

/// HM-43's maps: entities 10, 11 and 12 are resin in both games.
fn resin_maps() -> (BTreeMap<u32, Ent>, BTreeMap<u32, Ent>) {
    let (mut hm, mut cm) = maps();
    for k in [10, 11, 12] {
        let class = "item_hlvr_crafting_currency_small".to_string();
        hm.get_mut(&k).unwrap().class = class.clone();
        cm.get_mut(&(41 - k)).unwrap().class = class;
    }
    (hm, cm)
}

/// HM-43: every player gets all the resin found, over a bad network. A
/// client's find is counted by the host once (asked twice, once), and the
/// host's player is given it; the host's player's find goes to the
/// client's. What a game was given is saved in its own save folder, so a
/// client that restarts and joins again isn't given it twice, and a player
/// joining later gets everything found so far.
#[test]
fn every_player_gets_all_the_resin_found() {
    let dir = std::env::temp_dir().join(format!("hlamp-hm43-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let net = Conditions::bad(43);
    let (hm, cm) = resin_maps();
    let a = FakeGame::start(hm.clone());
    let b = FakeGame::start(cm);
    let transport = LocalHost::bind_with("127.0.0.1:0", net.for_end(0)).unwrap();
    let addr = transport.local_addr();
    let mut cfg = config(&a, "alice");
    cfg.map = Some(MAP.into());
    cfg.game_dir = Some(dir.clone());
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    let join = |game: &FakeGame, end: u64, name: &str| {
        let ct = LocalClient::connect_with(addr, net.for_end(end)).unwrap();
        let mut ccfg = config(game, name);
        ccfg.game_dir = Some(dir.clone());
        Running::spawn(move |log| App::join(ct, ccfg, log))
    };
    let client = join(&b, 1, "bob");
    wait_until("both worlds ready", || {
        a.ready() && b.ready() && client.stats().ready
    });
    let resin = |g: &FakeGame| g.state.lock().unwrap().resin;
    let gives = |g: &FakeGame| g.count(|c| c.starts_with("hlamp_resin_add"));

    // The client's player stores item 10 (its game counts 1), and its game
    // says so twice: counted once.
    stand(&b, &a, 400.0);
    b.state.lock().unwrap().resin += 1;
    b.change(10, |e| {
        e.alive = false;
        "WGONE id=10 by=player".into()
    });
    b.fake.print(&line("WRESIN id=10 n=1")).unwrap();
    b.fake.print(&line("WRESIN id=10 n=1")).unwrap();
    wait_until("the host's player is given the client's find", || {
        resin(&a) == 1 && !a.ent(10).unwrap().alive
    });
    wait_until("the client's game counts it once", || {
        client.logged("our player's find of resin item 10 was counted already")
    });

    // The host's player stores item 11: the client's player is given it.
    a.state.lock().unwrap().resin += 1;
    a.change(11, |e| {
        e.alive = false;
        "WGONE id=11 by=player".into()
    });
    a.fake.print(&line("WRESIN id=11 n=1")).unwrap();
    wait_until("the client's player is given the host's find", || {
        resin(&b) == 2 && !b.ent(11).unwrap().alive
    });
    thread::sleep(Duration::from_millis(500));
    assert_eq!((resin(&a), resin(&b)), (2, 2), "both have all of it");
    assert_eq!(
        (gives(&a), gives(&b)),
        (1, 1),
        "each given only the other's find"
    );
    let saved = std::fs::read_to_string(
        dir.join("game/hlvr/save/hlamp_1")
            .join(hlamp_net::resin::LEDGER_FILE),
    )
    .unwrap();
    assert!(saved.contains("credited 2"), "{saved:?}");

    // The client's app restarts (its game keeps running) and joins again:
    // nothing is given twice.
    drop(client);
    wait_until("the host sees the client go", || host.logged("slot 1 left"));
    let again = join(&b, 2, "bob");
    wait_until("the client is back and read what it was given", || {
        again.logged("our game was given 2 of this campaign's resin before (from its save folder)")
    });
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(gives(&b), 1, "nothing given twice");
    assert_eq!(resin(&b), 2);

    // A player who joins now gets everything found so far.
    let mut cm2 = resin_maps().1;
    cm2.get_mut(&(41 - 10)).unwrap().alive = true;
    let c = FakeGame::start(cm2);
    let late = join(&c, 3, "carol");
    wait_until("the late joiner is given both finds", || resin(&c) == 2);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(gives(&c), 1);
    drop(late);
    drop(again);
    drop(host);
    let _ = std::fs::remove_dir_all(&dir);
}

/// HM-119: the client's game refuses the repair: door 4 stays open while
/// the host's is shut, and prop 5 is gone and can't be made again. Neither
/// is given up silently: each becomes stuck once, with one ERROR line
/// naming it (id, class, both values, what was tried), kept in
/// `stuck_log` for the chapter run and `pair --world` to fail on, and it
/// is still reported (looked at and asked for again) at the slower rate.
/// HM-224: with a short repair grace and digest interval (the stuck rules
/// themselves are unit tests in the app's world.rs), so it takes about a
/// second, not 19.
#[test]
fn a_repair_the_client_s_game_refuses_is_stuck_and_named() {
    let (_a, b, _host, client) = start_pair_tuned(Conditions::none(), maps(), None, |cfg| {
        cfg.repair_grace = Duration::from_millis(300);
        cfg.digest_every = Duration::from_millis(250);
    });
    {
        let mut s = b.state.lock().unwrap();
        s.obs = vec!["WOBS id=4 ok=1 door=1".into(), "WOBS id=5 ok=0".into()];
        s.revive_fails = true;
    }
    let end = Instant::now() + Duration::from_secs(90);
    loop {
        let st = client.stats();
        if st.stuck.contains_key(&4) && st.stuck.contains_key(&5) {
            break;
        }
        assert!(
            Instant::now() < end,
            "never stuck: {:?}\n{}",
            st.stuck,
            client.log.lock().unwrap().join("\n")
        );
        thread::sleep(Duration::from_millis(50));
    }
    let st = client.stats();
    assert_eq!(st.stuck_log.len(), 2, "{:?}", st.stuck_log);
    let door = &st.stuck[&4];
    assert!(
        door.starts_with("ERROR desync: entity 4 (prop_door_rotating"),
        "{door}"
    );
    assert!(door.contains("door host's shut, ours open"), "{door}");
    assert!(door.contains("still differs after 3 repairs"), "{door}");
    let prop = &st.stuck[&5];
    assert!(
        prop.starts_with("ERROR desync: entity 5 (prop_physics"),
        "{prop}"
    );
    assert!(prop.contains("could not make it again"), "{prop}");
    // Each ERROR line once, however long it stays stuck: a few more look
    // passes (each starts only once the one before has ended) add none.
    let passes = st.digests + 4;
    wait_until("four more look passes", || client.stats().digests >= passes);
    let log = client.log.lock().unwrap().clone();
    for id in [4, 5] {
        let head = format!("ERROR desync: entity {id} ");
        assert_eq!(
            log.iter().filter(|l| l.starts_with(&head)).count(),
            1,
            "{}",
            log.join("\n")
        );
    }
    assert_eq!(client.stats().stuck_log.len(), 2);
}

/// HM-375: a client that joins just after the host's map loaded gets every
/// entity the host's game made since its listing, even when the host's
/// states written as its game becomes ready are more than the game runs in
/// one frame. On a3_distillery Jeff (`npc_zombie_blind`) is made from his
/// template a second after the listing; a client joining a second later
/// had about 750 states written at once, the game dropped the rest of them
/// ("Command buffer full"), his spawn among them, and nothing sent it
/// again. The client's fake game here runs at most 250 commands a frame.
#[test]
fn a_spawn_made_before_a_client_joins_reaches_its_game() {
    let relays: BTreeMap<u32, Ent> = (1..=300)
        .map(|k| {
            (
                k,
                Ent {
                    class: "logic_relay".into(),
                    name: format!("relay_{k}"),
                    pos: [k as f32 * 40.0, 10.0, 0.0],
                    alive: true,
                    hp: 0,
                    moved_to: None,
                },
            )
        })
        .collect();
    let a = FakeGame::start(relays.clone());
    let b = FakeGame::start(relays);
    b.state.lock().unwrap().frame_limit = Some(250);
    let transport = LocalHost::bind("127.0.0.1:0").unwrap();
    let addr = transport.local_addr();
    let mut cfg = config(&a, "alice");
    cfg.map = Some(MAP.into());
    let host = Running::spawn(move |log| App::host(transport, cfg, log));
    wait_until("the host's world listed", || {
        a.ready() && host.stats().ready
    });
    // The host's map fires its relays, then a template makes an enemy.
    for k in 1..=300 {
        a.fake
            .print(&line(&format!("WGONE id={k} by=world")))
            .unwrap();
    }
    a.fake
        .print(&line(
            "WSPAWN n=1000001 i=999 class=npc_zombie_blind name=@blind_zombie \
             model=models/creatures/zombie_blind/zombie_blind.vmdl \
             at=26.22,87.34,258.01,0.00,7.21,0.00",
        ))
        .unwrap();
    wait_until("the host has them all", || {
        host.stats().changes >= 301 && a.count(|c| c.starts_with("hlamp_wid ")) >= 1
    });
    // Only now does the client join.
    let ct = LocalClient::connect(addr).unwrap();
    let ccfg = config(&b, "bob");
    let client = Running::spawn(move |log| App::join(ct, ccfg, log));
    wait_until("the client's world ready", || {
        b.ready() && client.stats().ready
    });
    wait_until("the spawn reaches the client's game", || {
        b.state
            .lock()
            .unwrap()
            .spawned
            .values()
            .any(|c| c == "npc_zombie_blind")
    });
    wait_until("every relay gone in the client's game", || {
        (1..=300).all(|id| b.ent(id).is_some_and(|e| !e.alive))
    });
    assert_eq!(
        b.state.lock().unwrap().dropped,
        0,
        "the client's game dropped commands"
    );
    assert!(!client.logged("the game dropped commands"));
}
