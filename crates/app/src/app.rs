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
//! - follows level changes, checkpoints and respawns ([`crate::levels`],
//!   HM-34): the host's game leads level changes and clients' games follow
//!   with the same change; the host's autosaves are checkpoints every player
//!   is moved to; a player whose health reaches 1 (`buddha 1` in every game)
//!   comes back at the checkpoint or next to another player, and no game
//!   loads a save.
//!
//! **Console drops.** The VConsole client reconnects by itself. On every
//! (re)connect the app asks `hlamp_ping`: a `PONG` means the addon survived,
//! so the avatars are brought back in line (every slot not in the session is
//! removed, every one in it added again); no answer means the game is fresh,
//! so the map is loaded again and the avatars added once the addon says
//! `HELLO`. When the addon goes quiet while it should be printing poses, the
//! app asks again; when that goes unanswered on a link that never dropped,
//! the game is paused (the SteamVR dashboard runs no commands), so nothing is
//! loaded and the app waits for its next line (HM-351).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use hlamp_check::addon::NAME as ADDON_NAME;
use hlamp_check::check::{start_command, JOINED};
use hlamp_check::protocol::{self, LocalPose, MAX_SLOT, PROTOCOL};
use hlamp_check::world::Report;
use hlamp_net::resin::{self, Ledger, Mode as ResinMode};
use hlamp_net::{
    Action, Client, ClientEvent, Host, HostEvent, Pose, QTransform, Resin, Transform, Transport,
    World,
};

use crate::levels;
use crate::world::{packets, WorldLink, WorldStats};
use vconsole::Event;

/// The addon version this app goes with (`HLAMP_VERSION` in the addon; a
/// test keeps them equal). The session host refuses players whose version
/// differs.
pub const ADDON_VERSION: &str = "0.9.0";

/// Lines the game prints when it drops commands (`docs/research/hla-modding.md`,
/// "Console throughput"). They are reported, never hidden.
const DROPPED: [&str; 2] = ["Command buffer full", "Command too long"];

/// HM-375: the most commands, and characters, sent to the game before it
/// says it ran them. A client's game made ready wrote about 750 host states
/// at once; the game's command buffer dropped half of them ("Command buffer
/// full"), a spawn the host made just before the join among them, and
/// nothing ever sent that spawn again. Bigger sends go out a chunk at a
/// time, each followed by `hlamp_ping burst<n>`, and the next chunk only
/// once its `PONG` is back, so one game frame never holds more than this.
const BURST_COMMANDS: usize = 200;
const BURST_CHARS: usize = 10_000;
/// How long a chunk waits for its `PONG` before the next goes anyway (a game
/// that stopped answering is handled by the probe, HM-351).
const BURST_WAIT: Duration = Duration::from_secs(2);

/// HM-375: how many of `cmds`, from the first, make one chunk: at most
/// [`BURST_COMMANDS`] commands and [`BURST_CHARS`] characters, never none.
fn burst_len(cmds: &[String]) -> usize {
    let mut chars = 0;
    for (i, c) in cmds.iter().enumerate() {
        chars += c.len() + 1;
        if i > 0 && (i >= BURST_COMMANDS || chars > BURST_CHARS) {
            return i;
        }
    }
    cmds.len()
}

/// HM-350: asked while the game's console is linked but no map load was seen
/// (its `has joined the game` line was before the link, or out of the
/// replayed buffer). Its answer names the loaded map, the menu's `startup`
/// included: `loaded spawngroup(  1)  : SV:  [1: startup | main lump | mapload]`.
/// HM-374: notice panel lines kept while the addon isn't running.
const NOTICES_KEPT: usize = 3;
const MENU_ASK: &str = "status";
const MENU_ASK_EVERY: Duration = Duration::from_secs(3);

/// The map a `status` answer line says is loaded, if it is that line.
pub fn parse_mapload(line: &str) -> Option<&str> {
    if !line.contains("loaded spawngroup") || !line.contains("| mapload]") {
        return None;
    }
    let inside = line.rsplit_once('[')?.1;
    let map = inside.split_once(':')?.1.split('|').next()?.trim();
    (!map.is_empty()).then_some(map)
}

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
    /// The game's folder, for reading a map's own entities (HM-55: what
    /// its scripted sequences play). Without it enemies' scripted
    /// animations aren't shared, and the resin our player was given is
    /// remembered only while the app runs (HM-43).
    pub game_dir: Option<PathBuf>,
    /// Host only: how resin is shared (HM-43): every player gets all the
    /// resin anyone finds (the default), or whoever stores it keeps it.
    pub resin: ResinMode,
    /// HM-46: how long a level change waits for players still loading
    /// before the others go on (`--hold-limit`).
    pub hold_limit: Duration,
    /// Client, for checks: how much later than the host's level change our
    /// game starts following it (a slow loader). Zero in play.
    pub follow_delay: Duration,
    /// HM-46: the file through which games on one PC take turns changing
    /// level ([`levels::ChangeLock`]). Without it, the one next to the
    /// game's saves when [`Config::game_dir`] is known; with neither, our
    /// game changes level as soon as it hears of the host's.
    pub change_lock: Option<PathBuf>,
    /// Client, for checks (HM-224): how long after a write our game's look
    /// isn't compared. [`crate::world::REPAIR_GRACE_MS`] in play.
    pub repair_grace: Duration,
    /// Host, for checks (HM-224): how often the digest of the host's world
    /// goes out. [`hlamp_net::digest::DIGEST_EVERY`] in play.
    pub digest_every: Duration,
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
            game_dir: None,
            resin: ResinMode::Everyone,
            hold_limit: levels::HOLD_LIMIT,
            follow_delay: Duration::ZERO,
            change_lock: None,
            repair_grace: Duration::from_secs_f64(crate::world::REPAIR_GRACE_MS / 1000.0),
            digest_every: hlamp_net::digest::DIGEST_EVERY,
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
    /// HM-350: when to ask the game (`MENU_ASK`) whether it has a map loaded.
    menu_ask_at: Option<Instant>,
    /// HM-350: the probe running checks on an addon that went quiet, and
    /// (HM-351) the map it was running in.
    stale_probe: Option<String>,
    /// HM-351: since when our game hasn't answered a probe on a console link
    /// that never dropped (a game paused by the SteamVR dashboard runs no
    /// commands). It is still the same game with the addon in its map, so
    /// nothing is loaded; the first line it prints again carries on.
    unanswered: Option<Instant>,
    /// HM-350: our player's newest POSE line (or when the addon started).
    last_pose: Instant,
    retry_at: Option<Instant>,
    /// Last tagged line from the running addon.
    last_line: Instant,
    probes: u32,
    /// Other players drawn in the game, by slot.
    avatars: BTreeMap<u8, String>,
    latest: BTreeMap<u8, Pose>,
    /// Slots whose newest pose isn't written to the game yet.
    dirty: BTreeSet<u8>,
    /// HM-357: the fingers and held weapon last written to each slot's
    /// avatar (`hlamp_gear`), so they go out only when they change. Emptied
    /// whenever the avatars are made again.
    gear_sent: BTreeMap<u8, protocol::Gear>,
    /// When the next pose write is due. Writes keep a steady beat: each is
    /// due one `pose_interval` after the previous one was due, not after it
    /// happened, so a loop that wakes late doesn't slow the rate down.
    next_flush: Instant,
    warned: BTreeSet<String>,
    last_drop_report: Option<Instant>,
    ended: Option<String>,
    /// HM-375: commands waiting for the game to run the chunk before them
    /// (see [`BURST_COMMANDS`]), in order.
    backlog: VecDeque<String>,
    /// The chunk the game hasn't confirmed yet: its ping number and when it
    /// went.
    backlog_wait: Option<(u32, Instant)>,
    bursts: u32,
    log: Box<dyn FnMut(&str) + Send>,
    stats: ConsoleStats,
    tap: Option<ConsoleTap>,
    world: WorldLink,
    /// Our own player's newest pose (HM-34: where we stand).
    own: Option<Pose>,
    /// Where the game said our player stood as its level change began.
    trans_at: Option<Transform>,
    /// Host: the game autosaved before the addon was back; ask it then.
    pending_cp: bool,
    /// Host: checkpoints reached since the app started.
    checkpoints: u32,
    /// Client: the map generation our player was last placed in on arrival.
    placed_gen: Option<u32>,
    /// Client: the host's level change our game follows (map, landmark,
    /// where the host stood), and when: a few seconds after the host's game
    /// has loaded the new map.
    follow: Option<(String, String, Transform)>,
    /// HM-90: the host's game went by map logic's `map` command (a made-up
    /// landmark): ours follows with the same command.
    follow_by_map: bool,
    follow_at: Option<Instant>,
    /// Host: when to turn the game's save after a level change back on.
    autosave_back: Option<Instant>,
    /// The scripted sequences that pose enemies in the map last read, as
    /// commands for our addon (HM-55).
    seqs: Option<(String, Vec<String>)>,
    /// HM-46: games on this PC take turns changing level; when to let the
    /// next one go (a second after ours arrived).
    change_lock: Option<levels::ChangeLock>,
    lock_release_at: Option<Instant>,
    /// HM-136: our game's load is a level change (the host's own, or ours
    /// following it): should it fail, loading from scratch loses what the
    /// level change carries, so that is an ERROR line.
    level_load: bool,
    /// Host: a level change waits for the new map's list, then holds.
    hold_due: bool,
    /// Host: the hold after a level change while players load.
    hold: Option<levels::LevelHold>,
    /// Host: the clients whose games take part (they said `Loaded`).
    with_game: BTreeSet<u8>,
    /// Host: who has loaded which map generation (gen, slots).
    loaded: (u32, BTreeSet<u8>),
    /// Our game is held still (`levels::FREEZE`) since then.
    frozen_at: Option<Instant>,
    /// Client: the map generation our level change left; our game is held
    /// in the new map until the host lets everyone go in a newer one.
    level_from: Option<u32>,
    /// Client: the newest generation the host let everyone go in.
    go_gen: Option<u32>,
    /// Who the host's level change waits for, by slot.
    hold_waiting: Vec<u8>,
    /// HM-374: notice panel lines waiting for the addon to run, oldest
    /// first (at most [`NOTICES_KEPT`]).
    notices: Vec<String>,
    /// The game speed to go back to after a hold (`host_timescale`).
    play_scale: f32,
    /// When our game was last held, and last let go (for checks).
    held_at: Option<Instant>,
    released_at: Option<Instant>,
    /// HM-43: how much of the campaign's resin our player has been given
    /// (saved in our game's own save folder), once the campaign is known.
    ledger: Option<Ledger>,
    /// Resin our player found before the campaign was known here.
    own_resin: u32,
    /// Resin our addon was told to give our player and hasn't confirmed.
    resin_giving: Option<u32>,
    /// The resin items our player found, by (map generation, id): a repeat
    /// of the same find is never counted again.
    resin_items: BTreeSet<(u32, u32)>,
}

impl<T: Transport> App<T> {
    /// Hosts a session on `transport`. Log lines go to `log`.
    pub fn host(transport: T, cfg: Config, log: Box<dyn FnMut(&str) + Send>) -> App<T> {
        let mut host = Host::new(
            transport,
            &cfg.name,
            ADDON_VERSION,
            cfg.map.as_deref().unwrap_or(""),
        );
        host.set_digest_every(cfg.digest_every);
        App::new(Session::Host(host), cfg, log)
    }

    /// Joins the session at the other end of `transport`.
    pub fn join(transport: T, cfg: Config, log: Box<dyn FnMut(&str) + Send>) -> App<T> {
        let client = Client::new(transport, &cfg.name, ADDON_VERSION);
        App::new(Session::Client(client), cfg, log)
    }

    fn new(session: Session<T>, cfg: Config, log: Box<dyn FnMut(&str) + Send>) -> App<T> {
        let now = Instant::now();
        let mut world = WorldLink::new(matches!(session, Session::Host(_)));
        world.set_repair_grace(cfg.repair_grace);
        let game = vconsole::Client::connect(cfg.console.clone());
        let change_lock = cfg
            .change_lock
            .clone()
            .or_else(|| cfg.game_dir.as_deref().map(levels::change_lock_path))
            .map(levels::ChangeLock::new);
        let mut app = App {
            cfg,
            game,
            session,
            state: GameState::Offline,
            step: LoadStep::Enable,
            until: now,
            menu_seen: false,
            menu_ask_at: None,
            stale_probe: None,
            unanswered: None,
            last_pose: now,
            retry_at: None,
            last_line: now,
            probes: 0,
            avatars: BTreeMap::new(),
            latest: BTreeMap::new(),
            dirty: BTreeSet::new(),
            gear_sent: BTreeMap::new(),
            next_flush: now,
            warned: BTreeSet::new(),
            last_drop_report: None,
            ended: None,
            backlog: VecDeque::new(),
            backlog_wait: None,
            bursts: 0,
            log,
            stats: ConsoleStats::default(),
            tap: None,
            world,
            own: None,
            trans_at: None,
            pending_cp: false,
            checkpoints: 0,
            placed_gen: None,
            follow: None,
            follow_by_map: false,
            follow_at: None,
            autosave_back: None,
            seqs: None,
            change_lock,
            lock_release_at: None,
            level_load: false,
            hold_due: false,
            hold: None,
            with_game: BTreeSet::new(),
            loaded: (0, BTreeSet::new()),
            frozen_at: None,
            level_from: None,
            go_gen: None,
            hold_waiting: Vec::new(),
            notices: Vec::new(),
            play_scale: 1.0,
            held_at: None,
            released_at: None,
            ledger: None,
            own_resin: 0,
            resin_giving: None,
            resin_items: BTreeSet::new(),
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

    /// HM-76: a prop's last seconds of places in our game (on the host the
    /// samples sent, on a client the places played back), by the host's
    /// clock; and a client's playback time now.
    pub fn prop_trail(&self, id: u32) -> Option<&hlamp_net::props::Trail> {
        self.world.trail(id)
    }

    pub fn playback_now(&self) -> Option<f64> {
        self.world.playback_now()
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
        // HM-46: a check that runs the game faster (`host_timescale`, HM-54)
        // gets that speed back after a level change's hold, not 1.
        for part in cmd.split(';') {
            let mut w = part.split_whitespace();
            if w.next() == Some("host_timescale") {
                if let Some(v) = w.next().and_then(|v| v.parse::<f32>().ok()) {
                    if v > 0.0 {
                        self.play_scale = v;
                    }
                }
            }
        }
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
        // HM-46: never leave a game held still.
        if self.frozen_at.take().is_some() {
            self.send(&levels::unfreeze_command(self.play_scale));
        }
        if let Some(l) = self.change_lock.as_mut() {
            l.release();
        }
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
                // A new link may be a new game, still starting: what it has
                // loaded is seen again (its JOINED line, or MENU_ASK).
                self.menu_seen = false;
                self.menu_ask_at = None;
                self.unanswered = None;
                self.clear_backlog();
                self.start_probe(now);
            }
            Event::Disconnected { reason } => {
                self.unanswered = None;
                self.clear_backlog();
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
                (GameState::Running(map), _) => {
                    if let Session::Host(_) = self.session {
                        // The host's game loaded a map by itself (a save,
                        // a reload): start the addon again in whatever it
                        // loaded, and follow that (HM-34).
                        let map = map.clone();
                        self.say("the game loaded a map, so the addon stopped; starting it again");
                        self.state = GameState::Loading(map);
                        self.send(&start_command());
                        self.step = LoadStep::Start;
                        self.until = now + self.cfg.hello_timeout;
                    } else {
                        self.say("the game loaded a map, so the addon stopped");
                        self.state = GameState::Idle;
                    }
                }
                _ => {}
            }
            return;
        }
        if !buffered && !self.menu_seen {
            if let Some(map) = parse_mapload(text) {
                // HM-350: the game answered MENU_ASK with a loaded map.
                self.say(&format!("the game has {map} loaded"));
                self.menu_seen = true;
                return;
            }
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
        if let Some(at) = levels::parse_transitioning(text) {
            self.trans_at = Some(at);
            return;
        }
        if let Some((map, landmark)) = levels::parse_changelevel(text) {
            self.level_change(map, landmark, now);
            return;
        }
        if let Some(map) =
            levels::parse_console_changelevel(text).or_else(|| levels::parse_map_loading(text))
        {
            let map = map.to_string();
            self.game_loads_map(map, now);
            return;
        }
        if levels::is_autosave(text) {
            self.autosave();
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
        if let GameState::Running(map) = &self.state {
            self.last_line = now;
            if self.unanswered.is_some() {
                // HM-351: the game runs again (the dashboard closed). Bring
                // the avatars back in line, as after an answered probe.
                let map = map.clone();
                self.running(map, true, now);
            }
        }
        match t.tag.as_str() {
            "HELLO" => {
                // HM-375: what was queued for the map before is not sent.
                self.clear_backlog();
                let map = t.get("map").unwrap_or("").to_string();
                let version = t.get("version").unwrap_or("").to_string();
                if version != ADDON_VERSION {
                    self.warn_once(format!(
                        "the game has addon {version} but this app goes with {ADDON_VERSION}"
                    ));
                }
                self.say(&format!("the addon started in {map}"));
                // The host follows its own game (a level change, a save it
                // loaded): that map is the one everyone plays now.
                if matches!(self.session, Session::Host(_))
                    && !matches!(map.as_str(), "" | "unknown" | "startup")
                {
                    self.cfg.map = Some(map.clone());
                }
                self.running(map, false, now);
            }
            "PONG" => {
                // HM-375: the game ran a chunk of the backlog: the next goes.
                if let Some(n) = t.get("id").and_then(|id| id.strip_prefix("burst")) {
                    if self.backlog_wait.is_some_and(|(w, _)| n == w.to_string()) {
                        self.backlog_wait = None;
                        self.drain_backlog(now);
                    }
                }
                if self.state == GameState::Probing {
                    let map = t.get("map").unwrap_or("").to_string();
                    self.say(&format!("the addon is running in {map}"));
                    if self.stale_probe.take().is_some() {
                        // HM-350: it answers but said nothing for a while:
                        // the game is paused (a VR game's loading screen
                        // after a console `map`, a menu), and a paused game
                        // falls out of step with the session.
                        self.say("the game seems paused; unpausing it");
                        self.send("unpause");
                    }
                    self.running(map, true, now);
                }
            }
            "POSE" => {
                if matches!(self.state, GameState::Running(_)) {
                    match LocalPose::from_tagged(&t) {
                        Ok(lp) => {
                            self.last_pose = now;
                            self.own = Some(lp.pose);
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
                self.arrive();
                self.give_resin();
                // HM-46: the host's level change holds until every game
                // has loaded; ours just has.
                match &mut self.session {
                    Session::Host(_) => {
                        if self.hold_due {
                            self.hold_due = false;
                            self.start_hold(now);
                        }
                    }
                    Session::Client(c) => {
                        if c.slot().is_some() {
                            c.send_loaded();
                        }
                    }
                }
            }
            "SPOT" => self.spot(&t),
            "WRESIN" => self.resin_found(&t),
            "RESINADD" => self.resin_given(&t),
            "DOWN" => self.respawn(),
            "RESPAWN" => {
                let hp = t.get("hp").unwrap_or("-").to_string();
                let at = t.get("at").unwrap_or("-").to_string();
                // HM-353: a barnacle that held it let go.
                let freed = if t.get("letgo") == Some("1") {
                    "; the barnacle holding it let go"
                } else {
                    ""
                };
                // HM-354: nobody could stand where it was sent.
                let safe = match t.get("place") {
                    Some("safe") => "; nobody could stand there, so at its last safe place",
                    Some("none") => "; nobody could stand there, and it had no safe place yet",
                    _ => "",
                };
                self.say(&format!(
                    "our player is back with {hp} health at {at}{freed}{safe}"
                ));
            }
            "TP" => {
                let why = t.get("why").unwrap_or("-").to_string();
                let at = t.get("at").unwrap_or("-").to_string();
                if t.get("ok") == Some("1") {
                    self.say(&format!("moved our player ({why}) to {at}"));
                } else {
                    self.say(&format!("could not move our player ({why})"));
                }
            }
            "FOLLOW" => {
                let how = t.get("how").unwrap_or("-").to_string();
                let name = t.get("name").unwrap_or("-").to_string();
                self.say(&format!("our game follows the level change ({how} {name})"));
            }
            "WAITLEVEL" => {
                let name = t.get("name").unwrap_or("-").to_string();
                self.say(&format!(
                    "our player is at the level change {name}: it waits there for the host's player, who leads level changes"
                ));
            }
            "WSTRIP" => {
                let n = t.get("count").unwrap_or("0").to_string();
                let r = t.get("random").unwrap_or("0").to_string();
                let g = t.get("guarded").unwrap_or("0").to_string();
                self.say(&format!(
                    "this game leaves shared logic to the host ({n} triggers, saves, makers and random pickers off; {r} random pickers; {g} props hurt only by our player)"
                ));
            }
            "WUNTIE" => {
                // HM-63, HM-72: the host's prop came loose from its constraints.
                let id = t.get("id").unwrap_or("-").to_string();
                let n = t.get("ties").unwrap_or("0").to_string();
                self.say(&format!(
                    "entity {id} came loose in the host's game: its {n} constraints broken here too, running their wiring"
                ));
            }
            "WTIES" => {
                // HM-72: constraints whose break runs map logic.
                let held = t.get("held").unwrap_or("0").to_string();
                let missing = t.get("missing").unwrap_or("0").to_string();
                self.say(&format!(
                    "{held} constraints that run map logic when they break are held here until the host's break ({missing} not found)"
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
                // HM-44: props held by a constraint (nailed boards) are left
                // to each game's own physics while it holds.
                let tied = match t.get("tied") {
                    Some(k) if k != "0" => format!("; {k} held by constraints, left to this game"),
                    _ => String::new(),
                };
                self.say(&format!(
                    "{n} physics props shared: whoever holds one moves it ({ev} game events watched{tied})"
                ));
            }
            "WOBS" => {
                if let Err(e) = self.world.obs_line(&t) {
                    self.warn_once(format!("unreadable WOBS line: {e}"));
                }
            }
            "WUNKNOWN" => {
                let (cmd, say) = self.world.unknown(&t);
                if let Some(line) = say {
                    self.say(&line);
                }
                if let Some(cmd) = cmd {
                    self.send(&cmd);
                }
            }
            "WOBSEND" => {
                let Session::Client(c) = &mut self.session else {
                    return;
                };
                let found = self.world.obs_done(c.world());
                if let Some((buckets, ids)) = found.reply {
                    c.send_digest_reply(buckets, ids);
                }
                for line in found.say {
                    self.say(&line);
                }
            }
            "WLOST" => {
                if let Some(line) = self.world.lost_at_list(&t) {
                    self.say(&line);
                }
            }
            "WREVIVED" if t.get("ok") == Some("0") => {
                // HM-119: stuck, once per map, with an ERROR line; the
                // chapter run and `pair --world` count it as a difference.
                match t.get("id").and_then(|i| i.parse::<u32>().ok()) {
                    Some(id) => {
                        let Session::Client(c) = &self.session else {
                            return;
                        };
                        if let Some(line) = self.world.revive_failed(c.world(), id, t.get("why")) {
                            self.say(&line);
                        }
                    }
                    None => self.warn_once(format!(
                        "desync: could not make entity {} again in our game",
                        t.get("id").unwrap_or("?")
                    )),
                }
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
    /// HM-375: more than one chunk ([`BURST_COMMANDS`], [`BURST_CHARS`]), or
    /// anything while a chunk is still unconfirmed, waits its turn, in order.
    fn send_all(&mut self, cmds: &[String]) {
        if self.backlog.is_empty() && self.backlog_wait.is_none() && burst_len(cmds) == cmds.len() {
            for p in packets(cmds) {
                self.send(&p);
            }
            return;
        }
        self.backlog.extend(cmds.iter().cloned());
        self.drain_backlog(Instant::now());
    }

    /// HM-375: sends the next chunk of the backlog once the game has run
    /// the one before (its `PONG`), or after [`BURST_WAIT`].
    fn drain_backlog(&mut self, now: Instant) {
        if let Some((_, since)) = self.backlog_wait {
            if now.duration_since(since) < BURST_WAIT {
                return;
            }
            self.backlog_wait = None;
        }
        if self.backlog.is_empty() {
            return;
        }
        let n = burst_len(self.backlog.make_contiguous());
        let chunk: Vec<String> = self.backlog.drain(..n).collect();
        for p in packets(&chunk) {
            self.send(&p);
        }
        self.bursts += 1;
        let ping = format!("hlamp_ping burst{}", self.bursts);
        self.send(&ping);
        self.backlog_wait = Some((self.bursts, now));
    }

    /// A game link that dropped or a map that started again: nothing queued
    /// for the old one is sent.
    fn clear_backlog(&mut self) {
        self.backlog.clear();
        self.backlog_wait = None;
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
                        let firsts = self.world.host_first_rests(h);
                        let gen = h.world().gen();
                        said = Some(format!(
                            "listed {n} shared entities (map generation {gen}); {firsts} physics props rest where they are"
                        ));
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
        self.hold_client();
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
            Report::Move(_)
                | Report::Claim(_)
                | Report::Rest(..)
                | Report::Swing(..)
                | Report::Loose(_)
                | Report::Hold(..)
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
            (Report::Hit(id, dmg, by, shot), Session::Client(c)) => {
                let out = self.world.client_hit(id, dmg, by, shot, c);
                if let Some(line) = out.say {
                    self.say(&line);
                }
            }
            // HM-339: our player's own grenade exploded; the host makes its
            // blast.
            (Report::Blast(id, at), Session::Client(c)) => {
                let out = self.world.client_blast(id, at, c);
                if let Some(line) = out.say {
                    self.say(&line);
                }
            }
            (Report::Script(id, s), Session::Host(h)) => {
                if let Some(line) = self.world.host_script(h, id, s) {
                    self.say(&line);
                }
            }
            (
                Report::Cue {
                    id,
                    input,
                    param,
                    delay_ms,
                    kind,
                },
                Session::Host(h),
            ) => {
                if let Some(line) = self.world.host_cue(h, id, &input, &param, delay_ms, kind) {
                    self.say(&line);
                }
            }
            // HM-110: an output of the host's trigger aimed at !activator,
            // for the client's player it fired for: that player's game alone.
            (
                Report::Act {
                    slot,
                    input,
                    param,
                    delay_ms,
                },
                Session::Host(h),
            ) => {
                if slot == 0 || !h.act(slot, &input, &param, delay_ms) {
                    self.warn_once(format!(
                        "a trigger's {input} for slot {slot}, which has no game to tell"
                    ));
                }
            }
            (
                Report::Npc(_)
                | Report::Act { .. }
                | Report::Attack { .. }
                | Report::Hit(..)
                | Report::Blast(..)
                | Report::Script(..)
                | Report::Cue { .. },
                _,
            ) => {}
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
        self.stale_probe = None;
        self.state = GameState::Probing;
        self.until = now + self.cfg.probe_timeout;
        let probe = format!("hlamp_ping app{}", self.probes);
        self.send(&probe);
    }

    /// The addon runs in `map`. `resync`: it was running before we looked, so
    /// it may draw slots the session no longer has.
    fn running(&mut self, map: String, resync: bool, now: Instant) {
        self.state = GameState::Running(map.clone());
        if let Some(t) = self.unanswered.take() {
            let secs = now.duration_since(t).as_secs();
            self.say(&format!(
                "our game answers again after {secs}s; carrying on in {map}"
            ));
        }
        self.level_load = false;
        self.menu_seen = true;
        self.last_line = now;
        self.last_pose = now;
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
        // HM-374: notices that came while the addon wasn't running.
        for line in std::mem::take(&mut self.notices) {
            self.notice(&line);
        }
        // Everyone's newest pose goes to the fresh avatars at the next write.
        self.dirty = self.latest.keys().copied().collect();
        self.gear_sent.clear();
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
        // HM-55: before the world starts, what the map's scripted sequences
        // play: the host's addon reports its enemies' scripted animations,
        // a client's takes out its own copies of those sequences.
        for cmd in self.script_seq_commands(&map) {
            self.send(&cmd);
        }
        if list {
            let cmd = self.world.start(&map);
            self.send(&cmd);
        }
        // HM-34: nobody dies (a death would load a save in that game), and
        // the game saves in a folder of its own.
        self.send(levels::NO_DEATH);
        if let Some(slot) = self.slot() {
            self.send(&levels::save_folder_command(slot));
        }
        match self.session {
            Session::Client(_) => self.send(levels::NO_ARRIVAL_SAVE),
            Session::Host(_) => {
                if self.pending_cp {
                    // Just arrived from a level change: the save comes back
                    // once everyone has loaded (HM-46), or after the time
                    // limit should the hold never start.
                    self.autosave_back =
                        Some(now + self.cfg.hold_limit + levels::ARRIVAL_SAVE_BACK);
                } else {
                    self.send(levels::ARRIVAL_SAVE);
                }
            }
        }
        if self.pending_cp && matches!(self.session, Session::Host(_)) {
            self.pending_cp = false;
            self.send("hlamp_spot cp");
        }
        // HM-46: arrived; the next game on this PC may change level soon.
        if !resync && self.change_lock.as_ref().is_some_and(|l| l.is_held()) {
            self.lock_release_at = Some(now + levels::FOLLOW_AFTER);
        }
        // A fresh addon in a game we had held: the load let it go.
        if !resync && self.frozen_at.is_some() {
            self.frozen_at = None;
        }
        // HM-43: a give our addon never confirmed died with its script.
        self.resin_giving = None;
        self.give_resin();
    }

    /// The map's scripted sequences that pose enemies, read from the map's
    /// `.vpk` (HM-55), as `hlamp_wss` commands. None without the game's
    /// folder or when the map can't be read (said once).
    fn script_seq_commands(&mut self, map: &str) -> Vec<String> {
        let Some(dir) = self.cfg.game_dir.clone() else {
            return Vec::new();
        };
        if let Some((m, cmds)) = &self.seqs {
            if m == map {
                return cmds.clone();
            }
        }
        let vpk = hlamp_check::maps::map_vpk(&dir, map);
        let cmds: Vec<String> = match hlamp_check::maps::vpk_entities(&vpk) {
            Ok(ents) => hlamp_check::maps::script_seqs(&ents)
                .iter()
                .filter(|s| hlamp_net::enemies::is_enemy(&s.target_class))
                .filter_map(hlamp_check::world::ss_command)
                .collect(),
            Err(e) => {
                self.warn_once(format!(
                    "can't read {map}'s scripted sequences, so enemies' scripted animations aren't shared: {e}"
                ));
                Vec::new()
            }
        };
        self.say(&format!(
            "{} scripted sequences pose enemies in {map}",
            cmds.len()
        ));
        self.seqs = Some((map.to_string(), cmds.clone()));
        cmds
    }

    // ---- resin: everyone gets all of it (HM-43) ----

    /// The campaign's resin as this app knows it (the host's own, or the
    /// host's as last received).
    fn campaign_resin(&self) -> Option<Resin> {
        self.world().resin()
    }

    /// Where our game keeps the ledger: its own save folder
    /// (`save/hlamp_<slot>`, HM-34). None without the game's folder or a
    /// slot.
    fn ledger_path(&self) -> Option<PathBuf> {
        let dir = self.cfg.game_dir.as_ref()?;
        let slot = self.slot()?;
        Some(
            dir.join("game")
                .join("hlvr")
                .join("save")
                .join(format!("hlamp_{slot}"))
                .join(resin::LEDGER_FILE),
        )
    }

    /// The ledger for campaign `r`, read from our save folder when it is
    /// that campaign's (a restart or a rejoin), else a new one. Resin our
    /// player found before the campaign was known counts as given.
    fn ledger_for(&mut self, r: &Resin) -> &mut Ledger {
        if self.ledger.map_or(true, |l| l.campaign != r.campaign) {
            let saved = self
                .ledger_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| Ledger::from_text(&t))
                .filter(|l| l.campaign == r.campaign);
            if let Some(l) = saved {
                let line = format!(
                    "our game was given {} of this campaign's resin before (from its save folder)",
                    l.credited
                );
                self.say(&line);
            }
            let mut l = saved.unwrap_or_else(|| Ledger::new(r.campaign));
            l.add(std::mem::take(&mut self.own_resin));
            self.ledger = Some(l);
        }
        self.ledger.as_mut().expect("set above")
    }

    fn save_ledger(&mut self) {
        let (Some(l), Some(path)) = (self.ledger, self.ledger_path()) else {
            return;
        };
        let res = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, l.to_text()));
        if let Err(e) = res {
            self.warn_once(format!(
                "can't save how much resin our player was given ({}): {e}",
                path.display()
            ));
        }
    }

    /// Our player gets what they haven't had of the resin found so far,
    /// once our addon runs in a map (it confirms with `RESINADD`).
    fn give_resin(&mut self) {
        if self.resin_giving.is_some() || !matches!(self.state, GameState::Running(_)) {
            return;
        }
        let Some(r) = self.campaign_resin() else {
            return;
        };
        let due = self.ledger_for(&r).due(&r);
        if due == 0 {
            return;
        }
        self.resin_giving = Some(due);
        self.send(&format!("hlamp_resin_add {due}"));
        self.say(&format!(
            "giving our player {due} resin others found ({} found in all)",
            r.total
        ));
    }

    /// `RESINADD n=<n>`: our addon gave our player that much.
    fn resin_given(&mut self, t: &protocol::Tagged) {
        let n: u32 = t.get("n").and_then(|v| v.parse().ok()).unwrap_or(0);
        self.resin_giving = None;
        if let Some(l) = self.ledger.as_mut() {
            l.add(n);
        }
        self.save_ledger();
        let now = t.get("now").unwrap_or("-").to_string();
        self.say(&format!("our player was given {n} resin (has {now})"));
        self.give_resin();
    }

    /// `WRESIN id=<id> n=<n>`: our player stored that resin item in their
    /// backpack and their game counted `n`. It is theirs already; the
    /// host counts it once for everyone.
    fn resin_found(&mut self, t: &protocol::Tagged) {
        let (Some(id), Some(n)) = (
            t.get("id").and_then(|v| v.parse::<u32>().ok()),
            t.get("n").and_then(|v| v.parse::<u32>().ok()),
        ) else {
            self.warn_once(format!("unreadable WRESIN line: {:?}", t.fields));
            return;
        };
        if !self.resin_items.insert((self.world().gen(), id)) {
            self.say(&format!(
                "our player's find of resin item {id} was counted already"
            ));
            return;
        }
        match self.campaign_resin() {
            Some(r) => self.ledger_for(&r).add(n),
            None => self.own_resin += n,
        }
        self.save_ledger();
        match &mut self.session {
            Session::Host(h) => {
                if self.cfg.resin == ResinMode::First {
                    self.say(&format!(
                        "our player found {n} resin (item {id}) and keeps it (resin: first)"
                    ));
                    return;
                }
                let line = match h.count_resin(id, n) {
                    Ok(r) => format!(
                        "our player found {n} resin (item {id}): {} found by everyone so far",
                        r.total
                    ),
                    Err(why) => {
                        format!("our player found {n} resin (item {id}), not counted: {why}")
                    }
                };
                self.say(&line);
                self.give_resin();
            }
            Session::Client(c) => {
                c.request(id, Action::Resin(n.min(u16::MAX as u32) as u16));
                self.say(&format!(
                    "our player found {n} resin (item {id}); the host counts it for everyone"
                ));
            }
        }
    }

    /// Host: a client's player found resin (HM-43). Counted once per item,
    /// and only with resin: everyone; the client's game keeps it either way.
    fn host_resin(&mut self, slot: u8, id: u32, n: u16, at: Option<[f32; 3]>) {
        let Session::Host(h) = &mut self.session else {
            return;
        };
        if self.cfg.resin == ResinMode::First {
            self.say(&format!(
                "slot {slot} found {n} resin (item {id}) and keeps it (resin: first)"
            ));
            return;
        }
        let res = crate::world::check_resin(h.world(), id, n, at)
            .and_then(|()| h.count_resin(id, n as u32));
        let line = match res {
            Ok(r) => format!(
                "slot {slot} found {n} resin (item {id}): {} found by everyone so far",
                r.total
            ),
            Err(why) => format!("slot {slot}'s {n} resin (item {id}) not counted: {why}"),
        };
        self.say(&line);
        self.give_resin();
    }

    // ---- level changes, checkpoints and respawn (HM-34) ----

    /// HM-363: the host's game started loading another map by itself, not
    /// through a level change trigger: a console `map` or `changelevel`
    /// (typed, or sent through the command port). That map is the session's
    /// map from now on, so the app never loads the one it was launched with
    /// (`--map`) over it, and every client loads it once the addon starts
    /// there. A client's game loads maps only when its app says so.
    fn game_loads_map(&mut self, map: String, now: Instant) {
        if !matches!(self.session, Session::Host(_)) {
            return;
        }
        // Our own loads (and a level change already under way) are not it.
        let GameState::Running(here) = &self.state else {
            return;
        };
        // The main menu, or the same map again (a reload): as before.
        if map == "startup" || *here == map {
            return;
        }
        self.say(&format!(
            "our game loads {map} by itself (a console map or changelevel): the session moves there, and everyone follows"
        ));
        self.cfg.map = Some(map.clone());
        self.trans_at = None;
        self.world.host_moved();
        self.level_load = false;
        self.state = GameState::Loading(map);
        self.step = LoadStep::Play;
        self.until = now + self.cfg.map_timeout;
    }

    /// Our game began a level change (`Changelevel <map> <landmark>`).
    fn level_change(&mut self, map: String, landmark: String, now: Instant) {
        let Session::Host(h) = &mut self.session else {
            // A client's game changes level only when it follows the
            // host's (its own triggers are off): already loading.
            return;
        };
        if !matches!(self.state, GameState::Running(_)) {
            return;
        }
        let at = self
            .trans_at
            .take()
            .or_else(|| self.own.map(|p| levels::feet_of_head(&p.head)))
            .unwrap_or(Transform {
                pos: [0.0; 3],
                ang: [0.0; 3],
            });
        // HM-46: another game on this PC waits for ours to arrive first.
        let lock_taken = self.change_lock.as_mut().map_or(true, |l| l.try_take());
        h.level_change(&map, &landmark, QTransform::from_transform(&at));
        self.cfg.map = Some(map.clone());
        // Once the new map is listed, the game is held until everyone has
        // loaded it.
        self.hold_due = true;
        self.hold = None;
        self.hold_waiting.clear();
        if !lock_taken {
            self.say("another game on this PC is changing level too; ours goes on anyway");
        }
        // Arriving is a checkpoint; the game's own save after the level
        // change is off until then (`levels::NO_ARRIVAL_SAVE`).
        self.pending_cp = true;
        self.send(levels::NO_ARRIVAL_SAVE);
        self.say(&format!(
            "the game changes level to {map} ({landmark}); everyone follows"
        ));
        self.world.host_moved();
        self.state = GameState::Loading(map);
        self.step = LoadStep::Play;
        self.until = now + self.cfg.map_timeout;
        self.level_load = true;
    }

    /// Host (HM-46): our game has loaded and listed the map it changed level
    /// to. It is held still until every other player's game has loaded it
    /// too, or the time limit passes; with nobody to wait for, everyone
    /// goes at once.
    fn start_hold(&mut self, now: Instant) {
        let Session::Host(h) = &mut self.session else {
            return;
        };
        let gen = h.world().gen();
        let map = h.map().to_string();
        let here: BTreeSet<u8> = h.players().iter().map(|p| p.0).collect();
        let expected: Vec<u8> = self
            .with_game
            .iter()
            .copied()
            .filter(|s| here.contains(s))
            .collect();
        let loaded = if self.loaded.0 == gen {
            self.loaded.1.clone()
        } else {
            BTreeSet::new()
        };
        match levels::LevelHold::start(now, self.cfg.hold_limit, expected.clone(), &loaded) {
            None => {
                h.level_wait(&[]);
                self.autosave_back = Some(now + levels::ARRIVAL_SAVE_BACK);
                if !expected.is_empty() {
                    self.say(&format!(
                        "everyone had loaded {map} before our game: nobody waits"
                    ));
                }
            }
            Some(hold) => {
                let waiting = hold.waiting();
                h.level_wait(&waiting);
                self.hold = Some(hold);
                self.hold_waiting = waiting.clone();
                self.freeze(now);
                let names = self.names_of(&waiting);
                self.say(&format!(
                    "our game is held still until everyone has loaded {map}: waiting for {names} (at most {}s)",
                    self.cfg.hold_limit.as_secs()
                ));
                let plain = self.plain_names(&waiting);
                self.notice(&format!("Waiting for {plain} to load"));
            }
        }
    }

    /// Host: someone loaded or left during the hold.
    fn hold_changed(&mut self) {
        let Some(hold) = &self.hold else {
            return;
        };
        let waiting = hold.waiting();
        if waiting.is_empty() {
            self.end_hold(Instant::now());
            return;
        }
        if waiting != self.hold_waiting {
            if let Session::Host(h) = &mut self.session {
                h.level_wait(&waiting);
            }
            let names = self.names_of(&waiting);
            self.say(&format!("still waiting for {names} to load the map"));
            let plain = self.plain_names(&waiting);
            self.notice(&format!("Still waiting for {plain}"));
            self.hold_waiting = waiting;
        }
    }

    /// Host: everyone has loaded, or the time limit passed: everyone goes.
    fn end_hold(&mut self, now: Instant) {
        let Some(hold) = self.hold.take() else {
            return;
        };
        let late = hold.done(now).unwrap_or_else(|| hold.waiting());
        let secs = hold.held_for(now).as_secs_f32();
        self.hold_waiting.clear();
        if let Session::Host(h) = &mut self.session {
            h.level_wait(&[]);
        }
        self.autosave_back = Some(now + levels::ARRIVAL_SAVE_BACK);
        let line = if late.is_empty() {
            self.notice("Everyone has loaded");
            format!("everyone has loaded the map after {secs:.1}s: our game goes on")
        } else {
            let plain = self.plain_names(&late);
            self.notice(&format!("Going on without {plain}"));
            let names = self.names_of(&late);
            format!(
                "gave up waiting for {names} after {secs:.0}s: our game goes on, and they join as late joiners do once their games have loaded"
            )
        };
        self.unfreeze(&line);
    }

    /// Client (HM-46): our game has listed the map its level change led
    /// to. Until the host lets everyone go, it is held still.
    fn hold_client(&mut self) {
        if !matches!(self.session, Session::Client(_)) || self.frozen_at.is_some() {
            return;
        }
        let Some(from) = self.level_from else {
            return;
        };
        if self.go_gen.is_some_and(|g| g > from) {
            self.level_from = None;
            return;
        }
        self.freeze(Instant::now());
        let who = if self.hold_waiting.is_empty() {
            "the others".to_string()
        } else {
            self.names_of(&self.hold_waiting.clone())
        };
        self.say(&format!(
            "our game is held still until everyone has loaded the map (waiting for {who})"
        ));
        let plain = self.plain_names(&self.hold_waiting.clone());
        self.notice(&format!("Waiting for {plain} to load"));
    }

    fn freeze(&mut self, now: Instant) {
        if self.frozen_at.is_none() {
            self.frozen_at = Some(now);
            self.held_at = Some(now);
            self.send(levels::FREEZE);
        }
    }

    fn unfreeze(&mut self, line: &str) {
        if self.frozen_at.take().is_some() {
            self.send(&levels::unfreeze_command(self.play_scale));
            self.last_line = Instant::now();
            self.released_at = Some(self.last_line);
        }
        self.say(line);
    }

    /// Players by slot, as names for the log and the window.
    fn names_of(&self, slots: &[u8]) -> String {
        let rows = self.players();
        let names: Vec<String> = slots
            .iter()
            .map(|s| match rows.iter().find(|r| r.slot == *s) {
                Some(r) if r.me && matches!(self.session, Session::Client(_)) => {
                    format!("{} (slot {s}, us)", r.name)
                }
                Some(r) => format!("{} (slot {s})", r.name),
                None => format!("slot {s}"),
            })
            .collect();
        if names.is_empty() {
            "nobody".to_string()
        } else {
            names.join(", ")
        }
    }

    /// HM-374: players by slot as plain names for the notice panel, without
    /// our own; "the others" when nobody else is named.
    fn plain_names(&self, slots: &[u8]) -> String {
        let me = self.slot();
        let names: Vec<String> = slots
            .iter()
            .filter(|s| Some(**s) != me)
            .map(|s| {
                self.avatars
                    .get(s)
                    .cloned()
                    .unwrap_or_else(|| format!("player {s}"))
            })
            .collect();
        if names.is_empty() {
            "the others".to_string()
        } else {
            names.join(", ")
        }
    }

    /// HM-374: shows a line on the game's notice panel, or keeps it until
    /// the addon runs (the newest [`NOTICES_KEPT`]).
    fn notice(&mut self, text: &str) {
        let Some(cmd) = protocol::notice_command(text) else {
            return;
        };
        if matches!(self.state, GameState::Running(_)) {
            self.send(&cmd);
        } else {
            self.notices.push(text.to_string());
            if self.notices.len() > NOTICES_KEPT {
                self.notices.remove(0);
            }
        }
    }

    /// HM-374: "<name> left", before the slot's avatar (and name) goes.
    fn notice_left(&mut self, slot: u8) {
        let name = self
            .avatars
            .get(&slot)
            .cloned()
            .unwrap_or_else(|| format!("Player {slot}"));
        self.notice(&format!("{name} left"));
    }

    /// HM-46: while a level change holds the games, what the window shows:
    /// who is still loading.
    pub fn hold_note(&self) -> Option<String> {
        let held = self.hold.is_some() || self.frozen_at.is_some();
        if !held {
            return None;
        }
        let who = if self.hold_waiting.is_empty() {
            "the others".to_string()
        } else {
            self.names_of(&self.hold_waiting)
        };
        Some(format!(
            "held still after the level change until everyone has loaded; still loading: {who}"
        ))
    }

    /// Whether our game is held still after a level change (HM-46).
    pub fn is_held(&self) -> bool {
        self.frozen_at.is_some()
    }

    /// When our game was last held still after a level change, and when it
    /// was last let go (HM-46, for checks).
    pub fn last_hold(&self) -> (Option<Instant>, Option<Instant>) {
        (self.held_at, self.released_at)
    }

    /// Our game made an autosave: on the host, a checkpoint.
    fn autosave(&mut self) {
        if !matches!(self.session, Session::Host(_)) {
            return;
        }
        if matches!(self.state, GameState::Running(_)) {
            self.send("hlamp_spot cp");
        } else {
            // The save after a level change comes before the addon is back.
            self.pending_cp = true;
        }
    }

    /// The addon said where our player stands (`SPOT`).
    fn spot(&mut self, t: &protocol::Tagged) {
        let Session::Host(h) = &mut self.session else {
            return;
        };
        if t.get("why") != Some("cp") || t.get("map") != Some(h.map()) {
            return;
        }
        let Some(at) = t
            .get("at")
            .and_then(|a| protocol::parse_transform(a).ok().flatten())
        else {
            return;
        };
        self.checkpoints += 1;
        let name = format!("{} autosave {}", h.map(), self.checkpoints);
        h.set_checkpoint(&name, QTransform::from_transform(&at));
        self.say(&format!(
            "checkpoint: {name} at {:.0} {:.0} {:.0}; every other player is moved there",
            at.pos[0], at.pos[1], at.pos[2]
        ));
    }

    /// Client: our game is in the host's map generation with the world up.
    fn in_host_map(&self) -> bool {
        match &self.session {
            Session::Client(c) => {
                self.world.is_ready()
                    && matches!(&self.state, GameState::Running(m) if m == c.world().map())
            }
            Session::Host(_) => matches!(self.state, GameState::Running(_)),
        }
    }

    /// Client: our world is up in a new map generation. Our player goes to
    /// the host's checkpoint, or next to the host's player, once per
    /// generation, so nobody arrives far from the others.
    fn arrive(&mut self) {
        let Session::Client(c) = &self.session else {
            return;
        };
        let gen = c.world().gen();
        if self.placed_gen == Some(gen) {
            return;
        }
        let place = match c.world().checkpoint() {
            Some(cp) => Some((cp.at.to_transform(), "cp")),
            None => self
                .latest
                .get(&0)
                .map(|p| (levels::feet_of_head(&p.head), "arrive"))
                // HM-354: not next to a host that is out of the map.
                .filter(|(at, _)| levels::in_map(at)),
        };
        if let Some((at, why)) = place {
            self.placed_gen = Some(gen);
            self.send(&levels::tp_command(&at, why));
        }
    }

    /// Our player is down (health 1 under `buddha`): back to full health at
    /// the checkpoint, or next to another player. No game loads anything.
    fn respawn(&mut self) {
        let cp = match &self.session {
            Session::Host(h) => h.world().checkpoint().cloned(),
            Session::Client(c) if self.in_host_map() => c.world().checkpoint().cloned(),
            Session::Client(_) => None,
        };
        // HM-354: never next to a player who is out of the map; the addon
        // also checks the floor and falls back to our last safe place.
        let (at, said) = levels::respawn_place(
            cp.as_ref()
                .map(|cp| (cp.at.to_transform(), cp.name.as_str())),
            self.latest.iter().map(|(s, p)| (*s, &p.head)),
        );
        self.say(&format!(
            "our player went down: back with full health {said}; no game reloads"
        ));
        self.send(&levels::respawn_command(at.as_ref()));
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
        self.level_load = false;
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
            let line = if self.level_load {
                // HM-136: the next try loads the map from scratch, which
                // loses what a level change carries (health, ammo,
                // inventory, the place to arrive at).
                format!(
                    "ERROR level change: could not change level to {map}: {why}; loading it from scratch in {}s instead, which loses what the level change carries",
                    self.cfg.retry.as_secs()
                )
            } else {
                format!(
                    "could not load {map}: {why}; trying again in {}s",
                    self.cfg.retry.as_secs()
                )
            };
            self.say(&line);
        }
        self.level_load = false;
        self.state = GameState::Idle;
        self.retry_at = Some(now + self.cfg.retry);
        if let Some(l) = self.change_lock.as_mut() {
            l.release();
        }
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
                self.notice(&format!("{name} joined"));
                self.add_avatar(slot, name);
            }
            HostEvent::Left { slot } => {
                self.say(&format!("slot {slot} left"));
                self.notice_left(slot);
                self.with_game.remove(&slot);
                if self.hold.as_mut().is_some_and(|h| h.left(slot)) {
                    self.say(&format!(
                        "slot {slot} left while loading: the level change no longer waits for it"
                    ));
                    self.hold_changed();
                }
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
                    if let Action::Resin(n) = action {
                        self.host_resin(slot, id, n, at);
                        return;
                    }
                    if matches!(
                        action,
                        Action::Claim(_) | Action::Rest(..) | Action::Hold(..) | Action::Loose(_)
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
                            // state again, and its game is put back (a
                            // blast of its game's own grenade has none).
                            if id != hlamp_net::world::NO_ENTITY {
                                h.restate(slot, id);
                            }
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
            HostEvent::Desync { slot, buckets, ids } => {
                let Session::Host(h) = &mut self.session else {
                    return;
                };
                if let Some(n) = h.repair_to(slot, &buckets, &ids) {
                    self.world.host_repaired(n);
                    let named = if ids.is_empty() {
                        String::new()
                    } else {
                        let shown: Vec<String> =
                            ids.iter().take(8).map(|id| id.to_string()).collect();
                        format!(
                            "; its game shows {} entities otherwise ({}{})",
                            ids.len(),
                            shown.join(", "),
                            if ids.len() > 8 { ", ..." } else { "" }
                        )
                    };
                    self.say(&format!(
                        "slot {slot}'s world differs from ours in {} bucket(s){named}: sent it {n} states again",
                        buckets.len()
                    ));
                }
            }
            HostEvent::Loaded { slot } => {
                let Session::Host(h) = &self.session else {
                    return;
                };
                let gen = h.world().gen();
                if self.with_game.insert(slot) {
                    let name = self.names_of(&[slot]);
                    self.say(&format!(
                        "{name}'s game has loaded the map: level changes wait for it"
                    ));
                }
                if self.loaded.0 != gen {
                    self.loaded = (gen, BTreeSet::new());
                }
                self.loaded.1.insert(slot);
                if self.hold.as_mut().is_some_and(|h| h.loaded(slot)) {
                    let name = self.names_of(&[slot]);
                    self.say(&format!("{name} has loaded the map"));
                    self.hold_changed();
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
                self.notice(&format!("{name} is here"));
                self.add_avatar(slot, name);
            }
            ClientEvent::Left { slot } => {
                self.say(&format!("slot {slot} left"));
                self.notice_left(slot);
                self.remove_avatar(slot);
            }
            ClientEvent::Pose { slot, pose } => self.got_pose(slot, pose),
            ClientEvent::Map(map) => {
                self.say(&format!("the host moved to {map}"));
                self.retry_at = None;
                self.world.host_moved();
                // The host went somewhere else than the level change we
                // were to follow (it loaded a save): load that instead.
                if self.follow.as_ref().is_some_and(|(to, _, _)| *to != map) {
                    self.follow = None;
                    self.follow_at = None;
                }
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
                // HM-55: what an enemy's puppet plays now, for the log.
                for cmd in cmds.iter().filter(|c| c.starts_with("hlamp_wscript ")) {
                    let line = format!("enemy's scripted animation: {cmd}");
                    self.say(&line);
                }
                self.send_all(&cmds);
            }
            ClientEvent::Restate { id, state } => {
                let Session::Client(c) = &self.session else {
                    return;
                };
                if self.world.is_repairing(id) {
                    // The host's answer to our desync repair (HM-40).
                    let (cmds, say) = self.world.repair(c.world(), id, &state);
                    if !say.is_empty() {
                        self.say(&say);
                    }
                    self.send_all(&cmds);
                    return;
                }
                let cmds = self.world.restated(c.world(), id, &state);
                self.send_all(&cmds);
            }
            ClientEvent::Digest(buckets) => {
                let Session::Client(c) = &self.session else {
                    return;
                };
                if !matches!(self.state, GameState::Running(_)) || !self.in_host_map() {
                    return;
                }
                if let Some(cmd) = self.world.host_digest(c.world(), &buckets) {
                    self.send(&cmd);
                }
            }
            ClientEvent::Motion { tick, list } => {
                if let Session::Client(c) = &self.session {
                    self.world.motion(c.world(), tick, &list);
                }
            }
            ClientEvent::Resin(r) => {
                self.say(&format!(
                    "resin found by everyone so far: {} (the host's count {})",
                    r.total, r.ver
                ));
                self.give_resin();
            }
            ClientEvent::Hurt { id, amount } => {
                if let Some(cmd) = self.world.hurt(id, amount) {
                    self.send(&cmd);
                }
            }
            ClientEvent::Act {
                input,
                param,
                delay_ms,
            } => match hlamp_check::world::act_command(&input, &param, delay_ms) {
                Some(cmd) => self.send(&cmd),
                None => self.warn_once(format!("the host's trigger sent {input:?}, not applied")),
            },
            ClientEvent::Checkpoint(cp) => {
                if self.in_host_map() {
                    self.say(&format!(
                        "the host reached checkpoint {}: our player goes there",
                        cp.name
                    ));
                    if let Session::Client(c) = &self.session {
                        self.placed_gen = Some(c.world().gen());
                    }
                    self.send(&levels::tp_command(&cp.at.to_transform(), "cp"));
                } else {
                    self.say(&format!(
                        "the host reached checkpoint {}; our player goes there once our game has the map",
                        cp.name
                    ));
                }
            }
            ClientEvent::LevelChange {
                map,
                landmark,
                at,
                from: old,
                gen,
            } => {
                if !matches!(self.session, Session::Client(_)) {
                    return;
                }
                // HM-136: the map and generation the host's game leaves, as
                // they were when the message came, not the world's now: the
                // new map's `Map` can come in the same pump and move the world
                // on, which made our game load the map from scratch.
                self.retry_at = None;
                // HM-46: our game is held in the new map until the host
                // lets everyone go.
                self.level_from = Some(gen);
                if matches!(&self.state, GameState::Running(m) if *m == old) {
                    // Our game follows at once, unless another game on this
                    // PC is changing level: they share the files a level
                    // change goes through (HM-34 runs), so it waits its turn.
                    // HM-90: map logic's `map` command (a made-up landmark):
                    // our game runs the same command, as the host's did.
                    self.follow_by_map = levels::is_map_command_landmark(&old, &map, &landmark);
                    if self.follow_by_map {
                        self.say(&format!(
                            "the host's map logic loads {map} (a `map` command): ours runs the same command, keeping our health, ammo and inventory"
                        ));
                    } else {
                        self.say(&format!(
                            "the host's game changes level to {map}: ours follows from where the host's player was, keeping our health, ammo and inventory"
                        ));
                    }
                    self.follow = Some((map, landmark, at.to_transform()));
                    self.follow_at = Some(Instant::now() + self.cfg.follow_delay);
                } else {
                    self.say(&format!(
                        "the host's game changes level to {map}; ours loads it"
                    ));
                }
            }
            ClientEvent::LevelWait { gen, waiting } => {
                if waiting.is_empty() {
                    self.go_gen = Some(self.go_gen.map_or(gen, |g| g.max(gen)));
                    self.hold_waiting.clear();
                    if self.level_from.is_some_and(|from| gen > from) {
                        self.level_from = None;
                        if self.frozen_at.is_some() {
                            self.notice("Everyone has loaded");
                            self.unfreeze("everyone has loaded the map: our game goes on");
                        }
                    }
                } else if waiting != self.hold_waiting {
                    let names = self.names_of(&waiting);
                    self.say(&format!(
                        "the level change waits for {names} to load the map"
                    ));
                    self.hold_waiting = waiting;
                }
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
        // A fresh avatar has empty hands: its gear goes out with its next pose.
        self.gear_sent.remove(&slot);
        if matches!(self.state, GameState::Running(_)) {
            self.send(&cmd);
        }
    }

    fn remove_avatar(&mut self, slot: u8) {
        let had = self.avatars.remove(&slot).is_some();
        self.latest.remove(&slot);
        self.dirty.remove(&slot);
        self.gear_sent.remove(&slot);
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
        self.drain_backlog(now);
        match self.state.clone() {
            GameState::Offline => {}
            GameState::Idle => {
                // HM-350: a map to load, but no sign yet that the game has
                // finished starting (its menu loaded): ask it.
                if !self.menu_seen
                    && self.wanted_map().is_some()
                    && self.menu_ask_at.map_or(true, |t| now >= t)
                {
                    self.menu_ask_at = Some(now + MENU_ASK_EVERY);
                    self.send(MENU_ASK);
                }
            }
            GameState::Probing => {
                if now >= self.until {
                    if let Some(map) = self.stale_probe.take() {
                        // HM-351: no answer, but the console link never
                        // dropped, so this is the same game with the addon
                        // still in its map, only running no commands (paused
                        // by the SteamVR dashboard). Loading the map again
                        // would throw the players' place away: wait for it.
                        // A game that closed or crashed drops the link, and
                        // the probe on the new link decides as before.
                        self.say(
                            "our game doesn't answer but is still there (paused, perhaps by \
                             the SteamVR dashboard); waiting for it",
                        );
                        self.unanswered = Some(now);
                        self.state = GameState::Running(map);
                        self.last_line = now;
                        self.last_pose = now;
                    } else {
                        self.state = GameState::Idle;
                    }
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
            // HM-351: a game that doesn't answer is waited for: its first
            // line carries on.
            GameState::Running(_) if self.unanswered.is_some() => {}
            GameState::Running(map) => {
                // A held game says nothing (its script waits too).
                if self.frozen_at.is_none() && now.duration_since(self.last_line) >= self.cfg.stale
                {
                    let secs = self.cfg.stale.as_secs();
                    self.say(&format!(
                        "no word from the addon for {secs}s; checking on it"
                    ));
                    self.start_probe(now);
                    self.stale_probe = Some(map);
                } else if self.frozen_at.is_none()
                    && now.duration_since(self.last_pose) >= self.cfg.stale
                {
                    // HM-350: the addon answers commands but its player's
                    // poses stopped: the game is paused (a VR game's loading
                    // screen after a console `map`, a pause menu), and a
                    // paused game falls out of step with the session.
                    self.last_pose = now;
                    self.say("no pose from our game for a while, so it seems paused; unpausing it");
                    self.send("unpause");
                }
            }
        }

        if self.hold.is_none() && self.autosave_back.is_some_and(|t| now >= t) {
            self.autosave_back = None;
            self.send(levels::ARRIVAL_SAVE);
        }
        // HM-46: the level change's hold, and its time limit.
        if self.hold.as_ref().is_some_and(|h| h.done(now).is_some()) {
            self.end_hold(now);
        }
        if let Some(t) = self.frozen_at {
            if matches!(self.session, Session::Client(_))
                && now.duration_since(t) >= self.cfg.hold_limit + levels::HOLD_SPARE
            {
                self.level_from = None;
                self.notice("No word from the host: going on");
                self.unfreeze("no word from the host about the level change: our game goes on");
            }
        }
        if self.lock_release_at.is_some_and(|t| now >= t) {
            self.lock_release_at = None;
            if let Some(l) = self.change_lock.as_mut() {
                l.release();
            }
        }
        if let (Some(at), GameState::Running(_)) = (self.follow_at, &self.state) {
            // Our turn: no other game on this PC is changing level.
            let turn = now >= at && self.change_lock.as_mut().map_or(true, |l| l.try_take());
            if turn {
                self.follow_at = None;
                if let Some((map, landmark, at)) = self.follow.take() {
                    self.world.host_moved();
                    let cmd = if std::mem::take(&mut self.follow_by_map) {
                        levels::map_command(&map)
                    } else {
                        levels::follow_command(&at, &map, &landmark)
                    };
                    self.send(&cmd);
                    self.state = GameState::Loading(map);
                    self.step = LoadStep::Play;
                    self.until = now + self.cfg.map_timeout;
                    self.level_load = true;
                }
            }
        }
        if matches!(self.state, GameState::Idle | GameState::Running(_)) {
            match self.wanted_map() {
                Some(want) => {
                    let here = matches!(&self.state, GameState::Running(m) if *m == want);
                    let may = self.retry_at.map_or(true, |t| now >= t);
                    // A level change our game will follow is not loaded over.
                    if !here && self.menu_seen && may && self.follow.is_none() {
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

        // HM-40: a look taken again before the next digest.
        if matches!(self.session, Session::Client(_)) && self.in_host_map() {
            if let Some(cmd) = self.world.recheck() {
                self.send(&cmd);
            }
        }
        // HM-351: a game that runs no commands gets no poses to pile up; the
        // newest ones go out when it answers again.
        if matches!(self.state, GameState::Running(_))
            && self.unanswered.is_none()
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
        // HM-357: fingers and the held weapon, only for slots where they
        // changed since the last write. A fresh avatar has none (open hands,
        // no weapon), so a desktop player's poses never need one.
        for (slot, pose) in &poses {
            let gear = protocol::gear_of(pose);
            let had = self.gear_sent.get(slot).copied().unwrap_or_default();
            if *slot <= MAX_SLOT && had != gear {
                self.gear_sent.insert(*slot, gear);
                cmds.push(protocol::gear_command(*slot, pose));
            }
        }
        // Other games' props go in the same beat (HM-31), and ours go out.
        let (moves, send) = self.world.prop_beat();
        cmds.extend(moves);
        if !send.is_empty() {
            match &mut self.session {
                Session::Host(h) => {
                    let tick = h.send_motion(&send);
                    self.world.sent(tick, &send);
                }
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

    /// HM-375: a chunk holds at most `BURST_COMMANDS` commands and
    /// `BURST_CHARS` characters, and never none, even for one long command.
    #[test]
    fn chunks_stay_under_a_frame_s_worth() {
        let short: Vec<String> = (0..450).map(|i| format!("c{i}")).collect();
        assert_eq!(burst_len(&short), BURST_COMMANDS);
        assert_eq!(burst_len(&short[..10]), 10);
        let long: Vec<String> = (0..300).map(|_| "x".repeat(99)).collect();
        assert_eq!(burst_len(&long), BURST_CHARS / 100);
        let huge = vec!["y".repeat(BURST_CHARS * 2), "z".into()];
        assert_eq!(burst_len(&huge), 1);
        assert_eq!(burst_len(&[]), 0);
    }

    /// The app and the addon must agree on the addon version, or the host
    /// would turn players away for the wrong reason.
    #[test]
    fn addon_version_matches_lua() {
        let lua = hlamp_check::addon_lua();
        let want = format!("HLAMP_VERSION = \"{ADDON_VERSION}\"");
        assert!(lua.contains(&want), "the addon's Lua should say `{want}`");
    }
}
