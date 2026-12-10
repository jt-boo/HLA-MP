//! The bridge between the local game's console and the session.
//!
//! One [`App`] owns a VConsole connection to the local game and either a
//! session [`Host`] or a session [`Client`]. Each [`App::step`]:
//!
//! - reads the game's console: the addon's `POSE` lines go to the session,
//!   `HELLO` and `PONG` say the addon is running (and in which map), and the
//!   game's own lines drive loading a map;
//! - pumps the session: players joining and leaving add and remove avatar
//!   slots in the game (`hlamp_add`, `hlamp_remove`), and their poses are kept
//!   until the next write;
//! - writes the newest pose of every player that moved to the game, all in
//!   one console packet, on a steady beat of [`Config::pose_interval`] (30 a
//!   second by default, the rate HM-12 measured as safe; each write is due
//!   one interval after the last one was due, so a late wake-up doesn't
//!   lower the rate);
//! - loads the wanted map with the addon when the game isn't in it: the
//!   host's `--map`, or on a client the host's map;
//! - shares the world ([`crate::world`]): after each map load the addon
//!   lists the shared entities; on the host that list starts a new map
//!   generation and the addon's reports become the world's state, on a
//!   client the list is matched to the host's, the host's states are
//!   written into the game, and reports that aren't echoes become requests
//!   only when the client's own player caused them (HM-41; anything else is
//!   local drift, put back to the host's state). The host checks each
//!   request before its game does it, and a refused one sends the client the
//!   host's state again.
//!
//! **Console drops.** The VConsole client reconnects by itself. On every
//! (re)connect the app asks `hlamp_ping`: a `PONG` means the addon survived,
//! so the avatars are brought back in line (every slot not in the session is
//! removed, every one in it added again); no answer means the game is fresh,
//! so the map is loaded again and the avatars added once the addon says
//! `HELLO`. When the addon goes quiet while it should be printing poses, the
//! app asks again.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use hlamp_check::addon::NAME as ADDON_NAME;
use hlamp_check::check::{start_command, JOINED};
use hlamp_check::protocol::{self, LocalPose, MAX_SLOT, PROTOCOL};
use hlamp_check::world::Report;
use hlamp_net::{Action, Client, ClientEvent, Host, HostEvent, Pose, Transport, World};

use crate::world::{packets, WorldLink, WorldStats};
use vconsole::Event;

/// The addon version this app goes with (`HLAMP_VERSION` in the addon; a
/// test keeps them equal). The session host refuses players whose version
/// differs.
pub const ADDON_VERSION: &str = "0.8.0";

/// Lines the game prints when it drops commands (`docs/research/hla-modding.md`,
/// "Console throughput"). They are reported, never hidden.
const DROPPED: [&str; 2] = ["Command buffer full", "Command too long"];

/// How the app runs.
#[derive(Clone, Debug)]
pub struct Config {
    /// The game's VConsole (reconnects by itself).
    pub console: vconsole::Options,
    /// This player's name in the session.
    pub name: String,
    /// Host only: the map to load with the addon. Without it the host uses
    /// whatever map the addon reports.
    pub map: Option<String>,
    /// Shortest time between two pose writes to the game.
    pub pose_interval: Duration,
    /// How long to wait for `PONG` after connecting before deciding the addon
    /// isn't running.
    pub probe_timeout: Duration,
    /// With the addon running, ask again after this long without a line.
    pub stale: Duration,
    /// Waits while loading a map: for `addon_enable`'s answer (then going on
    /// anyway), for the map to load, and for the addon's `HELLO`.
    pub enable_timeout: Duration,
    pub map_timeout: Duration,
    pub hello_timeout: Duration,
    /// After a failed map load, wait this long before trying again.
    pub retry: Duration,
}

impl Config {
    pub fn new(console: SocketAddr, name: &str) -> Config {
        Config {
            console: vconsole::Options::new(console),
            name: name.to_string(),
            map: None,
            pose_interval: Duration::from_micros(1_000_000 / 30),
            probe_timeout: Duration::from_secs(3),
            stale: Duration::from_secs(5),
            enable_timeout: Duration::from_secs(10),
            map_timeout: Duration::from_secs(180),
            hello_timeout: Duration::from_secs(15),
            retry: Duration::from_secs(10),
        }
    }
}

/// What the app has written to the game's console, and what the game
/// dropped, since the app started (or since [`App::reset_stats`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsoleStats {
    /// Console packets sent (one per write; a pose update is one packet).
    pub packets: u64,
    /// Commands in them (a packet carries several, joined with `;`).
    pub commands: u64,
    /// Lines from the game saying it dropped commands ("Command buffer
    /// full", "Command too long").
    pub dropped: u64,
}

/// Called with every console line the game prints while the app runs (not
/// the buffered ones from before it connected).
pub type ConsoleTap = Box<dyn FnMut(&str) + Send>;

/// What the app knows about the local game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameState {
    /// The console isn't connected (the game isn't running yet, or dropped).
    Offline,
    /// Connected; asked the addon whether it is running.
    Probing,
    /// Connected; the addon isn't running (main menu, or another map).
    Idle,
    /// Loading this map with the addon.
    Loading(String),
    /// The addon runs in this map.
    Running(String),
}

/// One player in the session, as the launcher lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRow {
    pub slot: u8,
    pub name: String,
    /// This app's own player.
    pub me: bool,
    /// Round trip to the host in milliseconds, once measured (the host's
    /// own is 0).
    pub ping_ms: Option<u16>,
}

/// The session side: host or client.
// One per app, for its whole life: the size difference doesn't matter.
#[allow(clippy::large_enum_variant)]
pub enum Session<T: Transport> {
    Host(Host<T>),
    Client(Client<T>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadStep {
    Enable,
    Play,
    Start,
}

/// One player's app: the local game and the session, bridged.
pub struct App<T: Transport> {
    cfg: Config,
    game: vconsole::Client,
    session: Session<T>,
    state: GameState,
    step: LoadStep,
    /// Deadline of the current probe or load step.
    until: Instant,
    /// The game has loaded a map (the main menu counts) since connecting.
    menu_seen: bool,
    retry_at: Option<Instant>,
    /// Last tagged line from the running addon.
    last_line: Instant,
    probes: u32,
    /// Other players drawn in the game, by slot.
    avatars: BTreeMap<u8, String>,
    latest: BTreeMap<u8, Pose>,
    /// Slots whose newest pose isn't written to the game yet.
    dirty: BTreeSet<u8>,
    /// When the next pose write is due. Writes keep a steady beat: each is
    /// due one `pose_interval` after the previous one was due, not after it
    /// happened, so a loop that wakes late doesn't slow the rate down.
    next_flush: Instant,
    warned: BTreeSet<String>,
    last_drop_report: Option<Instant>,
    ended: Option<String>,
    log: Box<dyn FnMut(&str) + Send>,
    stats: ConsoleStats,
    tap: Option<ConsoleTap>,
    world: WorldLink,
}

impl<T: Transport> App<T> {
    /// Hosts a session on `transport`. Log lines go to `log`.
    pub fn host(transport: T, cfg: Config, log: Box<dyn FnMut(&str) + Send>) -> App<T> {
        let host = Host::new(
            transport,
            &cfg.name,
            ADDON_VERSION,
            cfg.map.as_deref().unwrap_or(""),
        );
        App::new(Session::Host(host), cfg, log)
    }

    /// Joins the session at the other end of `transport`.
    pub fn join(transport: T, cfg: Config, log: Box<dyn FnMut(&str) + Send>) -> App<T> {
        let client = Client::new(transport, &cfg.name, ADDON_VERSION);
        App::new(Session::Client(client), cfg, log)
    }

    fn new(session: Session<T>, cfg: Config, log: Box<dyn FnMut(&str) + Send>) -> App<T> {
        let now = Instant::now();
        let world = WorldLink::new(matches!(session, Session::Host(_)));
        let game = vconsole::Client::connect(cfg.console.clone());
        let mut app = App {
            cfg,
            game,
            session,
            state: GameState::Offline,
            step: LoadStep::Enable,
            until: now,
            menu_seen: false,
            retry_at: None,
            last_line: now,
            probes: 0,
            avatars: BTreeMap::new(),
            latest: BTreeMap::new(),
            dirty: BTreeSet::new(),
            next_flush: now,
            warned: BTreeSet::new(),
            last_drop_report: None,
            ended: None,
            log,
            stats: ConsoleStats::default(),
            tap: None,
            world,
        };
        let addr = app.cfg.console.addr;
        app.say(&format!("waiting for the game's console at {addr}"));
        app
    }

    /// What the app knows about the local game.
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// What the world link has done (lists, matching, reports, requests,
    /// echoes stopped).
    pub fn world_stats(&self) -> &WorldStats {
        self.world.stats()
    }

    /// The shared world: the host's own, or on a client the host's as last
    /// received.
    pub fn world(&self) -> &World {
        match &self.session {
            Session::Host(h) => h.world(),
            Session::Client(c) => c.world(),
        }
    }

    /// Other players drawn in the game (or to be drawn once the addon runs).
    pub fn avatars(&self) -> &BTreeMap<u8, String> {
        &self.avatars
    }

    /// Our slot in the session (the host is always 0).
    pub fn slot(&self) -> Option<u8> {
        match &self.session {
            Session::Host(_) => Some(0),
            Session::Client(c) => c.slot(),
        }
    }

    /// Everyone in the session, this player included once it has a slot,
    /// by slot, with their pings.
    pub fn players(&self) -> Vec<PlayerRow> {
        match &self.session {
            Session::Host(h) => {
                let pings = h.pings();
                h.players()
                    .into_iter()
                    .map(|(slot, name, _)| PlayerRow {
                        slot,
                        name: name.to_string(),
                        me: slot == 0,
                        ping_ms: pings.get(&slot).copied(),
                    })
                    .collect()
            }
            Session::Client(c) => {
                let mut rows: Vec<PlayerRow> = c
                    .players()
                    .iter()
                    .map(|(slot, p)| PlayerRow {
                        slot: *slot,
                        name: p.name.clone(),
                        me: false,
                        ping_ms: c.pings().get(slot).copied(),
                    })
                    .collect();
                if let Some(me) = c.slot() {
                    rows.push(PlayerRow {
                        slot: me,
                        name: self.cfg.name.clone(),
                        me: true,
                        ping_ms: c.pings().get(&me).copied(),
                    });
                    rows.sort_by_key(|r| r.slot);
                }
                rows
            }
        }
    }

    /// Whether we are in the session: always for the host; for a client,
    /// once the host welcomed it.
    pub fn in_session(&self) -> bool {
        match &self.session {
            Session::Host(_) => true,
            Session::Client(c) => c.is_connected() && c.slot().is_some(),
        }
    }

    /// Why the session ended (refused, or the host is gone), once it has.
    pub fn ended(&self) -> Option<&str> {
        self.ended.as_deref()
    }

    /// The map the game should be in, if known.
    pub fn wanted_map(&self) -> Option<String> {
        match &self.session {
            Session::Host(_) => self.cfg.map.clone(),
            Session::Client(c) => c.map().filter(|m| !m.is_empty()).map(str::to_string),
        }
    }

    /// What the app wrote to the game's console and what the game dropped.
    pub fn stats(&self) -> ConsoleStats {
        self.stats
    }

    /// Starts counting [`App::stats`] from zero.
    pub fn reset_stats(&mut self) {
        self.stats = ConsoleStats::default();
    }

    /// Sees every console line the game prints from now on (checks use it
    /// to read the addon's answers, since the game takes one console client
    /// at a time and the app is it).
    pub fn tap_console(&mut self, tap: ConsoleTap) {
        self.tap = Some(tap);
    }

    /// Sends a command (or several joined with `;`) to the game's console,
    /// as one packet. Dropped while the console isn't connected.
    pub fn command(&mut self, cmd: &str) {
        self.send(cmd);
    }

    /// Runs until `stop` is set or the session ends, and says why it stopped.
    pub fn run(&mut self, stop: &AtomicBool) -> String {
        loop {
            if stop.load(Ordering::SeqCst) {
                self.shutdown();
                return "stopped".to_string();
            }
            if let Some(why) = self.ended.take() {
                self.shutdown();
                return why;
            }
            self.step(Duration::from_millis(5));
        }
    }

    /// One round: the game's console, the session (waiting up to `wait` for
    /// it), then timers and the pose write.
    pub fn step(&mut self, wait: Duration) {
        self.drain_game();
        self.pump_session(wait);
        self.drain_game();
        self.tick(Instant::now());
    }

    /// Leaves cleanly: takes the avatars out of the game and, on a client,
    /// says bye to the host.
    pub fn shutdown(&mut self) {
        if matches!(self.state, GameState::Running(_)) && !self.avatars.is_empty() {
            let cmds: Vec<String> = self
                .avatars
                .keys()
                .map(|s| protocol::remove_command(*s))
                .collect();
            self.send(&cmds.join(";"));
        }
        if let Session::Client(c) = &mut self.session {
            c.leave();
        }
    }

    fn say(&mut self, line: &str) {
        (self.log)(line);
    }

    fn warn_once(&mut self, line: String) {
        if self.warned.insert(line.clone()) {
            self.say(&line);
        }
    }

    fn send(&mut self, cmd: &str) {
        match self.game.send_command(cmd) {
            Ok(()) => {
                self.stats.packets += 1;
                self.stats.commands +=
                    cmd.split(';').filter(|c| !c.trim().is_empty()).count() as u64;
            }
            Err(vconsole::SendError::NotConnected) => {}
            Err(e) => self.say(&format!("could not send to the game: {e}")),
        }
    }

    // ---- the game's console ----

    fn drain_game(&mut self) {
        while let Some(ev) = self.game.try_recv() {
            self.on_game(ev, Instant::now());
        }
    }

    fn on_game(&mut self, ev: Event, now: Instant) {
        match ev {
            Event::Connected => {
                self.say("connected to the game's console");
                self.menu_seen = false;
                self.start_probe(now);
            }
            Event::Disconnected { reason } => {
                if self.state != GameState::Offline {
                    self.say(&format!("lost the game's console ({reason}); reconnecting"));
                    self.state = GameState::Offline;
                }
            }
            Event::Line { text, buffered } => self.on_line(&text, buffered, now),
            Event::Packet(_) => {}
        }
    }

    fn on_line(&mut self, text: &str, buffered: bool, now: Instant) {
        if !buffered {
            if let Some(tap) = self.tap.as_mut() {
                tap(text);
            }
        }
        if text.contains(JOINED) {
            // A map finished loading (the main menu is a map too).
            self.menu_seen = true;
            if buffered {
                return;
            }
            match (&self.state, self.step) {
                (GameState::Loading(_), LoadStep::Play) => {
                    self.send(&start_command());
                    self.step = LoadStep::Start;
                    self.until = now + self.cfg.hello_timeout;
                }
                (GameState::Running(_), _) => {
                    self.say("the game loaded a map, so the addon stopped");
                    self.state = GameState::Idle;
                }
                _ => {}
            }
            return;
        }
        if matches!(self.state, GameState::Loading(_))
            && self.step == LoadStep::Enable
            && text.contains(&format!("Addon '{ADDON_NAME}' enabled"))
        {
            self.play(now);
            return;
        }
        if DROPPED.iter().any(|d| text.contains(d)) {
            if !buffered {
                self.stats.dropped += 1;
            }
            let quiet = self
                .last_drop_report
                .is_some_and(|t| now.duration_since(t) < Duration::from_secs(5));
            if !quiet {
                self.last_drop_report = Some(now);
                self.say(&format!("the game dropped commands: {}", text.trim()));
            }
            return;
        }
        if buffered {
            return;
        }
        let Some(t) = protocol::parse(text) else {
            return;
        };
        if t.protocol != PROTOCOL {
            self.warn_once(format!(
                "the addon speaks protocol {} but this app speaks {PROTOCOL}: update both",
                t.protocol
            ));
            return;
        }
        if matches!(self.state, GameState::Running(_)) {
            self.last_line = now;
        }
        match t.tag.as_str() {
            "HELLO" => {
                let map = t.get("map").unwrap_or("").to_string();
                let version = t.get("version").unwrap_or("").to_string();
                if version != ADDON_VERSION {
                    self.warn_once(format!(
                        "the game has addon {version} but this app goes with {ADDON_VERSION}"
                    ));
                }
                self.say(&format!("the addon started in {map}"));
                self.running(map, false, now);
            }
            "PONG" => {
                if self.state == GameState::Probing {
                    let map = t.get("map").unwrap_or("").to_string();
                    self.say(&format!("the addon is running in {map}"));
                    self.running(map, true, now);
                }
            }
            "POSE" => {
                if matches!(self.state, GameState::Running(_)) {
                    match LocalPose::from_tagged(&t) {
                        Ok(lp) => {
                            self.world.set_hands(&lp.pose);
                            self.send_own_pose(lp.pose)
                        }
                        Err(e) => self.warn_once(format!("unreadable POSE line: {e}")),
                    }
                }
            }
            "WENT" => {
                if let Err(e) = self.world.went(&t) {
                    self.warn_once(format!("unreadable WENT line: {e}"));
                }
            }
            "WLIST" => self.world_listed(&t),
            "WREADY" => {
                let cmds = match &self.session {
                    Session::Host(_) => self.world.ready::<T>(None),
                    Session::Client(c) => self.world.ready(Some(c)),
                };
                let s = self.world.stats().clone();
                self.say(&format!(
                    "the world is shared: {} entities listed, {} host states written",
                    s.listed,
                    cmds.len()
                ));
                self.send_all(&cmds);
            }
            "WSTRIP" => {
                let n = t.get("count").unwrap_or("0").to_string();
                self.say(&format!(
                    "this game leaves shared logic to the host ({n} triggers, saves and makers off)"
                ));
            }
            "WCAUSE" => {
                let n = t.get("hooked").unwrap_or("0").to_string();
                let ev = t.get("events").unwrap_or("0").to_string();
                self.say(&format!(
                    "this game tells its player's doings from the rest: {n} entities with health watched for hits, {ev} game events (pickups, throws, breaks)"
                ));
            }
            "WPROPS" => {
                let n = t.get("count").unwrap_or("0").to_string();
                let ev = t.get("events").unwrap_or("0").to_string();
                self.say(&format!(
                    "{n} physics props shared: whoever holds one moves it ({ev} game events watched)"
                ));
            }
            "WSPAWNED" if t.get("ok") == Some("0") => {
                let id = t.get("id").unwrap_or("?").to_string();
                self.warn_once(format!("could not make the host's entity {id} here"));
            }
            _ => match Report::from_tagged(&t) {
                Ok(Some(r)) => self.world_report(r),
                Ok(None) => {}
                Err(e) => self.warn_once(format!("unreadable world line: {e}")),
            },
        }
    }

    /// Sends commands to the game, at most [`crate::world::COMMANDS_PER_PACKET`]
    /// to a packet.
    fn send_all(&mut self, cmds: &[String]) {
        for p in packets(cmds) {
            self.send(&p);
        }
    }

    /// Our addon finished listing the shared entities.
    fn world_listed(&mut self, t: &protocol::Tagged) {
        let mut said = None;
        match &mut self.session {
            Session::Host(h) => {
                if let Some(list) = self.world.list_done(t) {
                    let n = list.len();
                    if t.get("map") == Some(h.map()) {
                        h.set_list(list);
                        let gen = h.world().gen();
                        said = Some(format!("listed {n} shared entities (map generation {gen})"));
                    }
                }
            }
            Session::Client(_) => {
                self.world.list_done(t);
                said = Some(format!(
                    "listed {} shared entities",
                    self.world.stats().listed
                ));
            }
        }
        if let Some(line) = said {
            self.say(&line);
        }
        self.try_match();
    }

    /// Client: match our list to the host's once both are here.
    fn try_match(&mut self) {
        let Session::Client(c) = &mut self.session else {
            return;
        };
        let Some((cmds, report)) = self.world.try_match(c) else {
            return;
        };
        c.send_match(report.clone());
        self.say(&format!(
            "matched {} entities to the host's; {} of ours and {} of the host's left over, {} ties",
            report.matched, report.client_left, report.host_left, report.ties
        ));
        self.send_all(&cmds);
    }

    /// A report from our addon about a shared entity.
    fn world_report(&mut self, r: Report) {
        if !self.world.is_ready() {
            return;
        }
        let prop = matches!(
            r,
            Report::Move(_) | Report::Claim(_) | Report::Rest(..) | Report::Hold(..)
        );
        // Enemies (HM-32).
        match (r, &mut self.session) {
            (Report::Npc(list), Session::Host(h)) => {
                self.world.host_npcs(h.world(), list);
            }
            (Report::Attack { slot, id, dmg }, Session::Host(h)) => {
                if !self.world.host_attack(h, slot, id, dmg) {
                    self.warn_once(format!(
                        "enemy {id} hit slot {slot}, which has no game to tell"
                    ));
                }
            }
            (Report::Hit(id, dmg, by), Session::Client(c)) => {
                let out = self.world.client_hit(id, dmg, by, c);
                if let Some(line) = out.say {
                    self.say(&line);
                }
            }
            (Report::Npc(_) | Report::Attack { .. } | Report::Hit(..), _) => {}
            (r, _) => self.world_report_rest(r, prop),
        }
    }

    fn world_report_rest(&mut self, r: Report, prop: bool) {
        match &mut self.session {
            Session::Host(h) if prop => {
                let cmds = self.world.host_prop(r, h);
                self.send_all(&cmds);
            }
            Session::Client(c) if prop => {
                let cmds = self.world.client_prop(r, c);
                self.send_all(&cmds);
            }
            Session::Host(h) => {
                let snapshot = h.world().clone();
                let h = std::cell::RefCell::new(h);
                let cmds = self.world.host_report(
                    r,
                    |id| snapshot.state_of(id),
                    |id, s| h.borrow_mut().set_state(id, s),
                    |s, sp| h.borrow_mut().spawn(s, sp),
                );
                self.send_all(&cmds);
            }
            Session::Client(c) => {
                let out = self.world.client_report(r, c);
                if let Some(line) = out.say {
                    self.say(&line);
                }
                self.send_all(&out.cmds);
            }
        }
    }

    fn start_probe(&mut self, now: Instant) {
        self.probes += 1;
        self.state = GameState::Probing;
        self.until = now + self.cfg.probe_timeout;
        let probe = format!("hlamp_ping app{}", self.probes);
        self.send(&probe);
    }

    /// The addon runs in `map`. `resync`: it was running before we looked, so
    /// it may draw slots the session no longer has.
    fn running(&mut self, map: String, resync: bool, now: Instant) {
        self.state = GameState::Running(map.clone());
        self.menu_seen = true;
        self.last_line = now;
        self.retry_at = None;
        let mut cmds = Vec::new();
        if resync {
            for s in 0..=MAX_SLOT {
                if !self.avatars.contains_key(&s) {
                    cmds.push(protocol::remove_command(s));
                }
            }
        }
        for (s, name) in &self.avatars {
            cmds.push(protocol::add_command(*s, name));
        }
        if !cmds.is_empty() {
            self.send(&cmds.join(";"));
        }
        // Everyone's newest pose goes to the fresh avatars at the next write.
        self.dirty = self.latest.keys().copied().collect();
        let follow = self.cfg.map.as_deref().map_or(true, |w| w == map);
        let mut list = true;
        match &mut self.session {
            Session::Host(h) => {
                // A fresh addon means a map load (a new one or a reload): a
                // new map generation. A surviving addon keeps its world.
                if follow && (!resync || h.map() != map) {
                    h.new_map(&map);
                } else if !follow {
                    list = false;
                }
            }
            Session::Client(_) => {}
        }
        if resync && self.world.is_ready_in(&map) {
            list = false;
        }
        if list {
            let cmd = self.world.start(&map);
            self.send(&cmd);
        }
    }

    fn send_own_pose(&mut self, pose: Pose) {
        match &mut self.session {
            Session::Host(h) => h.set_pose(pose),
            Session::Client(c) => {
                if c.slot().is_some() {
                    c.send_pose(pose);
                }
            }
        }
    }

    fn load(&mut self, map: String, now: Instant) {
        self.say(&format!("loading {map} with the addon"));
        self.send(&format!("addon_enable {ADDON_NAME}"));
        self.state = GameState::Loading(map);
        self.step = LoadStep::Enable;
        self.until = now + self.cfg.enable_timeout;
    }

    fn play(&mut self, now: Instant) {
        if let GameState::Loading(map) = &self.state {
            let cmd = format!("addon_play {map}");
            self.send(&cmd);
            self.step = LoadStep::Play;
            self.until = now + self.cfg.map_timeout;
        }
    }

    fn load_failed(&mut self, why: &str, now: Instant) {
        if let GameState::Loading(map) = &self.state {
            let line = format!(
                "could not load {map}: {why}; trying again in {}s",
                self.cfg.retry.as_secs()
            );
            self.say(&line);
        }
        self.state = GameState::Idle;
        self.retry_at = Some(now + self.cfg.retry);
    }

    // ---- the session ----

    fn pump_session(&mut self, wait: Duration) {
        match &mut self.session {
            Session::Host(h) => {
                for ev in h.pump(wait) {
                    self.on_host(ev);
                }
            }
            Session::Client(c) => {
                for ev in c.pump(wait) {
                    self.on_client(ev);
                }
            }
        }
    }

    fn on_host(&mut self, ev: HostEvent) {
        match ev {
            HostEvent::Joined { slot, name } => {
                self.say(&format!("{name} joined (slot {slot})"));
                self.add_avatar(slot, name);
            }
            HostEvent::Left { slot } => {
                self.say(&format!("slot {slot} left"));
                self.remove_avatar(slot);
                if let Session::Host(h) = &mut self.session {
                    let cmds = self.world.host_orphans(h, slot);
                    self.send_all(&cmds);
                }
            }
            HostEvent::OwnerMotion { tick, list, .. } => {
                if let Session::Host(h) = &self.session {
                    self.world.motion(h.world(), tick, &list);
                }
            }
            HostEvent::Pose { slot, pose } => self.got_pose(slot, pose),
            HostEvent::Refused { reason, .. } => {
                self.say(&format!("turned a player away: {reason}"))
            }
            HostEvent::Request {
                slot,
                id,
                ver,
                action,
            } => {
                if self.world.is_ready() {
                    let Session::Host(h) = &mut self.session else {
                        return;
                    };
                    // Where the asking player's head is, for the reach check.
                    let at = h
                        .players()
                        .into_iter()
                        .find(|p| p.0 == slot)
                        .and_then(|p| p.2)
                        .map(|p| p.head.pos);
                    if matches!(
                        action,
                        Action::Claim(_) | Action::Rest(..) | Action::Hold(..)
                    ) {
                        match self.world.host_prop_request(h, slot, id, &action, at) {
                            Ok(cmds) => self.send_all(&cmds),
                            Err(why) => {
                                h.restate(slot, id);
                                self.say(&format!(
                                    "refused slot {slot}'s {action:?} on prop {id}: {why}; sent it the host's state"
                                ));
                            }
                        }
                        return;
                    }
                    match self
                        .world
                        .host_request(h.world(), id, ver, &action, at, slot)
                    {
                        Ok(cmd) => self.send(&cmd),
                        Err(why) => {
                            // Refused: the asking client gets the host's
                            // state again, and its game is put back.
                            h.restate(slot, id);
                            self.say(&format!(
                                "refused slot {slot}'s request {action:?} on entity {id}: {why}; sent it the host's state"
                            ));
                        }
                    }
                } else {
                    self.say(&format!(
                        "slot {slot} asked for {action:?} on entity {id} before the world was listed"
                    ));
                }
            }
            HostEvent::Match { slot, report } => {
                let mut line = format!(
                    "slot {slot} matched {} entities; {} of theirs and {} of ours left over, {} ties",
                    report.matched, report.client_left, report.host_left, report.ties
                );
                if !report.samples.is_empty() {
                    line.push_str(&format!(" ({})", report.samples.join(", ")));
                }
                self.say(&line);
            }
        }
    }

    fn on_client(&mut self, ev: ClientEvent) {
        match ev {
            ClientEvent::Welcomed { slot, map } => {
                let map = if map.is_empty() {
                    "none yet".to_string()
                } else {
                    map
                };
                self.say(&format!(
                    "joined the session as slot {slot}; the host's map: {map}"
                ));
                self.world.set_slot(slot);
                self.retry_at = None;
            }
            ClientEvent::Joined { slot, name } => {
                self.say(&format!("{name} is here (slot {slot})"));
                self.add_avatar(slot, name);
            }
            ClientEvent::Left { slot } => {
                self.say(&format!("slot {slot} left"));
                self.remove_avatar(slot);
            }
            ClientEvent::Pose { slot, pose } => self.got_pose(slot, pose),
            ClientEvent::Map(map) => {
                self.say(&format!("the host moved to {map}"));
                self.retry_at = None;
                self.world.host_moved();
                // The host reloaded the map we are in: list again for the
                // new generation (another map loads first and lists then).
                if self.state == GameState::Running(map.clone()) {
                    let cmd = self.world.start(&map);
                    self.send(&cmd);
                }
            }
            ClientEvent::WorldListed => self.try_match(),
            ClientEvent::State { id, ver, state } => {
                let Session::Client(c) = &self.session else {
                    return;
                };
                let cmds = self.world.state(c.world(), id, ver, &state);
                self.send_all(&cmds);
            }
            ClientEvent::Restate { id, state } => {
                let Session::Client(c) = &self.session else {
                    return;
                };
                let cmds = self.world.restated(c.world(), id, &state);
                self.send_all(&cmds);
            }
            ClientEvent::Motion { tick, list } => {
                if let Session::Client(c) = &self.session {
                    self.world.motion(c.world(), tick, &list);
                }
            }
            ClientEvent::Hurt { id, amount } => {
                if let Some(cmd) = self.world.hurt(id, amount) {
                    self.send(&cmd);
                }
            }
            ClientEvent::Checkpoint(cp) => {
                self.say(&format!("the host reached checkpoint {}", cp.name));
            }
            ClientEvent::Refused(reason) => {
                self.say(&format!("the host turned us away: {reason}"));
                self.ended = Some(format!("refused: {reason}"));
            }
            ClientEvent::Disconnected => {
                self.ended = Some("the connection to the host is gone".to_string());
            }
            ClientEvent::ProtocolError(e) => self.say(&format!("session error: {e}")),
        }
    }

    fn add_avatar(&mut self, slot: u8, name: String) {
        if slot > MAX_SLOT {
            self.say(&format!("slot {slot} is past what the addon draws"));
            return;
        }
        let cmd = protocol::add_command(slot, &name);
        self.avatars.insert(slot, name);
        if matches!(self.state, GameState::Running(_)) {
            self.send(&cmd);
        }
    }

    fn remove_avatar(&mut self, slot: u8) {
        let had = self.avatars.remove(&slot).is_some();
        self.latest.remove(&slot);
        self.dirty.remove(&slot);
        if had && matches!(self.state, GameState::Running(_)) {
            self.send(&protocol::remove_command(slot));
        }
    }

    fn got_pose(&mut self, slot: u8, pose: Pose) {
        if self.avatars.contains_key(&slot) {
            self.latest.insert(slot, pose);
            self.dirty.insert(slot);
        }
    }

    // ---- timers ----

    fn tick(&mut self, now: Instant) {
        match self.state.clone() {
            GameState::Offline | GameState::Idle => {}
            GameState::Probing => {
                if now >= self.until {
                    self.state = GameState::Idle;
                }
            }
            GameState::Loading(_) => {
                if now >= self.until {
                    match self.step {
                        LoadStep::Enable => {
                            self.say("no answer to addon_enable; loading the map anyway");
                            self.play(now);
                        }
                        LoadStep::Play => self.load_failed("the map did not finish loading", now),
                        LoadStep::Start => self.load_failed("the addon did not start", now),
                    }
                }
            }
            GameState::Running(_) => {
                if now.duration_since(self.last_line) >= self.cfg.stale {
                    let secs = self.cfg.stale.as_secs();
                    self.say(&format!(
                        "no word from the addon for {secs}s; checking on it"
                    ));
                    self.start_probe(now);
                }
            }
        }

        if matches!(self.state, GameState::Idle | GameState::Running(_)) {
            match self.wanted_map() {
                Some(want) => {
                    let here = matches!(&self.state, GameState::Running(m) if *m == want);
                    let may = self.retry_at.map_or(true, |t| now >= t);
                    if !here && self.menu_seen && may {
                        self.load(want, now);
                    }
                }
                None => {
                    if self.state == GameState::Idle {
                        if let Session::Host(_) = self.session {
                            self.warn_once(
                                "the addon isn't running in the game: start the host with --map, \
                                 or load a map with the addon yourself"
                                    .to_string(),
                            );
                        }
                    }
                }
            }
        }

        if matches!(self.state, GameState::Running(_))
            && (!self.dirty.is_empty() || self.world.has_props())
            && now >= self.next_flush
        {
            self.flush(now);
        }
    }

    /// Writes every moved player's newest pose to the game in one packet.
    fn flush(&mut self, now: Instant) {
        let poses: Vec<(u8, Pose)> = self
            .dirty
            .iter()
            .filter_map(|s| self.latest.get(s).map(|p| (*s, *p)))
            .collect();
        self.dirty.clear();
        // Keep the beat. After a long gap (nothing to write, or a stall of
        // more than one interval) start a new beat from now instead of
        // catching up with a burst of writes.
        self.next_flush += self.cfg.pose_interval;
        if self.next_flush <= now {
            self.next_flush = now + self.cfg.pose_interval;
        }
        let mut cmds = protocol::pose_commands(&poses);
        // Other games' props go in the same beat (HM-31), and ours go out.
        let (moves, send) = self.world.prop_beat();
        cmds.extend(moves);
        if !send.is_empty() {
            match &mut self.session {
                Session::Host(h) => h.send_motion(&send),
                Session::Client(c) => c.send_owner_motion(&send),
            }
        }
        if !cmds.is_empty() {
            self.send_all(&cmds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app and the addon must agree on the addon version, or the host
    /// would turn players away for the wrong reason.
    #[test]
    fn addon_version_matches_lua() {
        let lua = std::fs::read_to_string(
            hlamp_check::repo_addon_dir().join("scripts/vscripts/hlamp_main.lua"),
        )
        .unwrap();
        let want = format!("HLAMP_VERSION = \"{ADDON_VERSION}\"");
        assert!(lua.contains(&want), "hlamp_main.lua should say `{want}`");
    }
}
