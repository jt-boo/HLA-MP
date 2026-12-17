//! The launcher: everything between "Host" or "Join" and playing.
//!
//! [`run`] does, in order:
//! 1. **Connect.** Steam: start the Steam API, wait for the relays, then make
//!    a friends-only lobby (host, showing its join code) or join one by code
//!    or by an invite that reaches the app. Local transport (checks only): a
//!    loopback socket.
//! 2. **The game.** Find its folder, install or update the addon, and start
//!    it (in VR, or with `--novr` quietly as the checks do) with the console
//!    link. A game that is already running is used as it is, unless this is a
//!    `--novr` launch and nothing answers on its console port: then a second
//!    copy is started beside it (HM-348).
//! 3. **Play.** The [`App`] bridges the game and the session: it waits for
//!    the console, loads the map with the addon (the host's map on a client)
//!    and draws everyone else.
//!
//! Throughout, [`Status`] says where things are (Steam, game, session, who is
//! connected with their ping) for the window, and every change is also a
//! line in the status log, so a check can follow a run without a screen.

use std::fs::File;
use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hlamp_check::addon;
use hlamp_check::game::{self, Launch};
use hlamp_check::view::View;
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::Transport;

use crate::app::{App, Config, GameState, PlayerRow};
use crate::setup::{self, AddonAction};

/// The map a host loads when none is given.
pub const DEFAULT_MAP: &str = "a1_intro_world";

/// Where the window's host can start: (map, what the list shows). The first
/// is [`DEFAULT_MAP`]; chapter 2 is the chapter m3 shares
/// (`docs/projects/P-1.md`), so its maps are all here, a later one for
/// picking up where a session ended.
pub const START_MAPS: &[(&str, &str)] = &[
    (
        "a1_intro_world",
        "Chapter 1, Entanglement: start (a1_intro_world)",
    ),
    (
        "a2_quarantine_entrance",
        "Chapter 2, The Quarantine Zone: start (a2_quarantine_entrance)",
    ),
    (
        "a2_pistol",
        "Chapter 2: second map, the tunnels (a2_pistol)",
    ),
    ("a2_hideout", "Chapter 2: third map (a2_hideout)"),
];

/// The map a host plays: the plan's, else [`DEFAULT_MAP`].
pub fn host_map(plan: &Plan) -> String {
    plan.map.clone().unwrap_or_else(|| DEFAULT_MAP.to_string())
}

/// The VConsole port the launcher starts the game with.
pub const DEFAULT_PORT: u16 = 29000;

/// How players connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Net {
    /// Steam relays and a friends-only lobby (the real thing).
    Steam,
    /// Loopback sockets on one PC (checks).
    Local,
}

/// Host or join, and how to find the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// Host. `listen` is used by the local transport only.
    Host { listen: SocketAddr },
    /// Join with a Steam lobby code.
    JoinCode(String),
    /// Join the first Steam invite the player accepts while the app runs.
    JoinInvite,
    /// Join a local-transport host.
    JoinAddr(SocketAddr),
}

/// Everything a launch needs.
#[derive(Clone, Debug)]
pub struct Plan {
    pub net: Net,
    pub role: Role,
    pub name: String,
    /// Host only: the map to play (default [`DEFAULT_MAP`]).
    pub map: Option<String>,
    /// Start the game in VR (false: `-novr`, for checks).
    pub vr: bool,
    /// How a `-novr` game is shown (quiet by default).
    pub view: View,
    pub game_dir: Option<PathBuf>,
    pub addon_src: Option<PathBuf>,
    pub port: u16,
    /// Take the addon out of the game again when done (checks).
    pub remove_addon: bool,
    /// Write every game console line here (checks, HM-188).
    pub console_log: Option<PathBuf>,
    /// Stop by itself after this long (checks).
    pub stop_after: Option<Duration>,
    /// Host only: how resin is shared (HM-43; default everyone).
    pub resin: hlamp_net::resin::Mode,
    /// Host only: how long a level change waits for players still loading
    /// (HM-46; default 90 s).
    pub hold_limit: Duration,
    /// Take console commands for the game on 127.0.0.1:this port (HM-346).
    pub command_port: Option<u16>,
}

impl Plan {
    pub fn new(net: Net, role: Role) -> Plan {
        Plan {
            net,
            role,
            name: String::new(),
            map: None,
            vr: true,
            view: View::Quiet,
            game_dir: None,
            addon_src: None,
            port: DEFAULT_PORT,
            remove_addon: false,
            console_log: None,
            stop_after: None,
            resin: hlamp_net::resin::Mode::Everyone,
            hold_limit: crate::levels::HOLD_LIMIT,
            command_port: None,
        }
    }

    fn is_host(&self) -> bool {
        matches!(self.role, Role::Host { .. })
    }
}

/// What the window shows.
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub steam: String,
    pub game: String,
    pub session: String,
    /// The lobby's join code, while hosting over Steam.
    pub code: Option<String>,
    /// Whether the Steam invite dialog can be asked for.
    pub can_invite: bool,
    pub players: Vec<PlayerRow>,
    /// Every status line, oldest first.
    pub log: Vec<String>,
    /// Set once the launch is over, with why.
    pub finished: Option<String>,
}

/// What the window asks of a running launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Open Steam's invite dialog for the lobby.
    Invite,
    /// Leave the session and stop.
    Stop,
}

/// Where status goes: the shared [`Status`], and optionally standard output
/// and a log file. Cheap to clone.
#[derive(Clone)]
pub struct Reporter {
    status: Arc<Mutex<Status>>,
    sink: Arc<Mutex<Sink>>,
    start: Instant,
    wake: Arc<dyn Fn() + Send + Sync>,
}

struct Sink {
    echo: bool,
    file: Option<File>,
}

impl Reporter {
    pub fn new(status: Arc<Mutex<Status>>, echo: bool, file: Option<File>) -> Reporter {
        Reporter {
            status,
            sink: Arc::new(Mutex::new(Sink { echo, file })),
            start: Instant::now(),
            wake: Arc::new(|| {}),
        }
    }

    /// Calls `wake` after every change (the window repaints).
    pub fn on_change(mut self, wake: impl Fn() + Send + Sync + 'static) -> Reporter {
        self.wake = Arc::new(wake);
        self
    }

    pub fn status(&self) -> Arc<Mutex<Status>> {
        self.status.clone()
    }

    /// A status log line.
    pub fn line(&self, text: &str) {
        let stamped = format!("[{:8.2}] {text}", self.start.elapsed().as_secs_f32());
        {
            let mut sink = self.sink.lock().unwrap();
            if sink.echo {
                println!("{stamped}");
            }
            if let Some(f) = sink.file.as_mut() {
                let _ = writeln!(f, "{stamped}");
                let _ = f.flush();
            }
        }
        let mut st = self.status.lock().unwrap();
        st.log.push(stamped);
        if st.log.len() > 500 {
            st.log.drain(..100);
        }
        drop(st);
        (self.wake)();
    }

    fn set(&self, what: &str, field: fn(&mut Status) -> &mut String, value: String) {
        let changed = {
            let mut st = self.status.lock().unwrap();
            let f = field(&mut st);
            if *f != value {
                *f = value.clone();
                true
            } else {
                false
            }
        };
        if changed {
            self.line(&format!("{what}: {value}"));
        }
    }

    pub fn steam(&self, v: impl Into<String>) {
        self.set("steam", |s| &mut s.steam, v.into());
    }
    pub fn game(&self, v: impl Into<String>) {
        self.set("game", |s| &mut s.game, v.into());
    }
    pub fn session(&self, v: impl Into<String>) {
        self.set("session", |s| &mut s.session, v.into());
    }

    fn update(&self, f: impl FnOnce(&mut Status)) {
        f(&mut self.status.lock().unwrap());
        (self.wake)();
    }

    /// Sets the player list; logs it when someone came or went, or a ping
    /// was first measured.
    fn players(&self, rows: Vec<PlayerRow>) {
        let changed = {
            let mut st = self.status.lock().unwrap();
            // Who is there, and whose ping is known: a first ping is news.
            let who = |r: &[PlayerRow]| -> Vec<(u8, String, bool)> {
                r.iter()
                    .map(|p| (p.slot, p.name.clone(), p.ping_ms.is_some()))
                    .collect()
            };
            let changed = who(&st.players) != who(&rows);
            st.players = rows.clone();
            changed
        };
        (self.wake)();
        if changed {
            self.line(&format!("players: {}", describe_players(&rows)));
        }
    }
}

/// The player list as one line: `slot name (ping)`.
pub fn describe_players(rows: &[PlayerRow]) -> String {
    if rows.is_empty() {
        return "none yet".into();
    }
    rows.iter()
        .map(|p| {
            let ping = p
                .ping_ms
                .map(|ms| format!("{ms} ms"))
                .unwrap_or("ping ?".into());
            let me = if p.me { ", you" } else { "" };
            format!("{} {} ({ping}{me})", p.slot, p.name)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn describe_game(state: &GameState) -> String {
    match state {
        GameState::Offline => "waiting for the game's console".into(),
        GameState::Probing => "connected to the game's console".into(),
        GameState::Idle => "in the menu (no map with the addon)".into(),
        GameState::Loading(m) => format!("loading {m} with the addon"),
        GameState::Running(m) => format!("playing {m}"),
    }
}

/// Runs one launch to the end: until `Cmd::Stop`, the session ends, the game
/// closes, or `plan.stop_after`. Returns why it ended (also in
/// `Status::finished`).
pub fn run(plan: Plan, report: Reporter, cmds: Receiver<Cmd>) -> String {
    let why = match launch(&plan, &report, &cmds) {
        Ok(why) => why,
        Err(e) => format!("failed: {e}"),
    };
    report.line(&format!("finished: {why}"));
    report.update(|s| {
        s.finished = Some(why.clone());
        s.can_invite = false;
    });
    why
}

/// What the play loop asks of the network side.
trait Extra {
    fn invite(&mut self, report: &Reporter);
}

struct NoExtra;
impl Extra for NoExtra {
    fn invite(&mut self, report: &Reporter) {
        report.line("invites need Steam");
    }
}

fn launch(plan: &Plan, report: &Reporter, cmds: &Receiver<Cmd>) -> Result<String, String> {
    let deadline = plan.stop_after.map(|d| Instant::now() + d);
    if plan.is_host() {
        report.line(&format!("host: starting at {}", host_map(plan)));
        report.line(&format!("host: resin: {}", plan.resin.name()));
    }
    match plan.net {
        Net::Local => {
            report.steam("not used (local transport, for checks)");
            match &plan.role {
                Role::Host { listen } => {
                    let t = LocalHost::bind(*listen)
                        .map_err(|e| format!("could not listen on {listen}: {e}"))?;
                    report.session(format!("hosting on {} (local transport)", t.local_addr()));
                    play(t, plan, report, cmds, deadline, &mut NoExtra)
                }
                Role::JoinAddr(addr) => {
                    let t = LocalClient::connect(addr)
                        .map_err(|e| format!("could not reach the host at {addr}: {e}"))?;
                    report.session(format!("connecting to {addr} (local transport)"));
                    play(t, plan, report, cmds, deadline, &mut NoExtra)
                }
                Role::JoinCode(_) | Role::JoinInvite => {
                    Err("join codes and invites need Steam (--transport steam)".into())
                }
            }
        }
        Net::Steam => steam_launch(plan, report, cmds, deadline),
    }
}

#[cfg(not(feature = "steam"))]
fn steam_launch(
    _plan: &Plan,
    report: &Reporter,
    _cmds: &Receiver<Cmd>,
    _deadline: Option<Instant>,
) -> Result<String, String> {
    report.steam("not in this build");
    Err("this hlamp was built without Steam (build it with --features steam)".into())
}

#[cfg(feature = "steam")]
fn steam_launch(
    plan: &Plan,
    report: &Reporter,
    cmds: &Receiver<Cmd>,
    deadline: Option<Instant>,
) -> Result<String, String> {
    use hlamp_steam::steam::Steam;

    struct SteamExtra<'a> {
        steam: &'a Steam,
        lobby: hlamp_steam::steam::Lobby,
    }
    impl Extra for SteamExtra<'_> {
        fn invite(&mut self, report: &Reporter) {
            self.steam.invite_dialog(self.lobby);
            report.line("asked Steam to open its invite dialog");
        }
    }
    impl SteamExtra<'_> {
        fn leave(&mut self) {
            self.steam.leave(self.lobby);
        }
    }

    let setting = std::env::var(hlamp_steam::lobby::APP_ID_VAR).ok();
    let app_id = hlamp_steam::lobby::app_id(setting.as_deref())?;
    report.steam(format!("starting (App ID {app_id})"));
    let mut steam = Steam::init(app_id)?;
    report.steam("waiting for the relay network");
    let took = steam.wait_relays(Duration::from_secs(30))?;
    report.steam(format!("relays ready ({:.1} s)", took.as_secs_f32()));
    let mut plan = plan.clone();
    if plan.name.trim().is_empty() {
        plan.name = steam.my_name();
    }
    match &plan.role {
        Role::Host { .. } => {
            report.session("making a friends-only lobby");
            let lobby = steam.host_lobby(Duration::from_secs(20))?;
            let code = lobby.code();
            report.update(|s| {
                s.code = Some(code.clone());
                s.can_invite = true;
            });
            report.steam(format!("lobby ready, join code {code}"));
            report.session("hosting: share the join code");
            let t = steam.host_transport(lobby);
            let mut extra = SteamExtra {
                steam: &steam,
                lobby,
            };
            let r = play(t, &plan, report, cmds, deadline, &mut extra);
            extra.leave();
            r
        }
        Role::JoinCode(_) | Role::JoinInvite => {
            let (lobby, info) = if let Role::JoinCode(code) = &plan.role {
                report.session(format!("joining lobby {code}"));
                steam.join_code(code, Duration::from_secs(20))?
            } else {
                report.session("waiting for a Steam invite (accept one in Steam)");
                let id = loop {
                    if let Ok(id) = steam.invites().try_recv() {
                        break id;
                    }
                    match cmds.try_recv() {
                        Ok(Cmd::Stop) | Err(TryRecvError::Disconnected) => {
                            return Ok("stopped".into())
                        }
                        _ => {}
                    }
                    if deadline.is_some_and(|d| Instant::now() >= d) {
                        return Ok("stopped: no invite came".into());
                    }
                    steam.pump(Duration::from_millis(100));
                };
                report.session("invite accepted, joining its lobby");
                steam.join_lobby(id, Duration::from_secs(20))?
            };
            report.steam("in the host's lobby");
            report.session("connecting to the host over the relays");
            let t = steam.client_transport(info.host, hlamp_steam::messages::CONNECT_TIMEOUT);
            let mut extra = SteamExtra {
                steam: &steam,
                lobby,
            };
            let r = play(t, &plan, report, cmds, deadline, &mut extra);
            extra.leave();
            r
        }
        Role::JoinAddr(_) => Err("joining an address needs --transport local".into()),
    }
}

/// The game this launch started.
enum Started {
    /// `-novr` through the checks' start (quiet: hidden desktop). Ended when
    /// the launch ends.
    Check(game::Game),
    /// In VR, a normal process. Left running when the launch ends.
    Vr(Child),
}

impl Started {
    fn alive(&mut self) -> bool {
        match self {
            Started::Check(g) => g.alive(),
            Started::Vr(c) => matches!(c.try_wait(), Ok(None)),
        }
    }
}

/// Finds the game, puts the addon in and starts the game. Returns the game
/// folder, the started game (none if one was running already) and whether
/// the addon was put in by this launch.
/// What to do about the game before a launch (HM-348).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameChoice {
    /// No game is running: start one.
    Start,
    /// Use the running game: its console answers on our port.
    UseRunning,
    /// A VR launch, and a game that may be the player's own VR game is
    /// running without a console on our port: use it, and say plainly that
    /// the app waits for its console and what to do (HM-350).
    WaitForRunning,
    /// A game is running but not on our console port, and either this launch
    /// is without VR, or every running copy is a desktop (`-novr`) copy: let a
    /// second copy start and start it (a desktop test player beside a game
    /// someone plays in VR, or a VR player beside a desktop test player).
    StartSecondCopy,
}

/// `all_desktop`: every running copy was started with `-novr`.
pub fn choose_game(
    running: bool,
    console_answers: bool,
    vr: bool,
    all_desktop: bool,
) -> GameChoice {
    match (running, console_answers, vr) {
        (false, _, _) => GameChoice::Start,
        (true, true, _) => GameChoice::UseRunning,
        (true, false, false) => GameChoice::StartSecondCopy,
        (true, false, true) if all_desktop => GameChoice::StartSecondCopy,
        (true, false, true) => GameChoice::WaitForRunning,
    }
}

/// Whether every running copy's command line was seen and is a desktop copy.
fn all_desktop_copies() -> bool {
    let lines = game::running_command_lines();
    let pids = game::running_pids();
    !lines.is_empty() && lines.len() >= pids.len() && lines.iter().all(|l| game::is_desktop_copy(l))
}

/// Whether something takes connections on the game's console port.
fn console_answers(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

fn prepare_game(plan: &Plan, report: &Reporter) -> Result<(PathBuf, Option<Started>), String> {
    let game_dir = match &plan.game_dir {
        Some(d) if setup::is_game_dir(d) => d.clone(),
        Some(d) => return Err(format!("the game is not in {}", d.display())),
        None => setup::find_game_dir(&setup::steam_dir())?,
    };
    report.game(format!("found in {}", game_dir.display()));

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let src = plan
        .addon_src
        .clone()
        .or_else(|| setup::addon_source(exe_dir.as_deref()))
        .ok_or("the addon was not found next to hlamp (addon/hlamp)")?;
    let running = game::already_running();
    let answers = running && console_answers(plan.port);
    let all_desktop = running && !answers && plan.vr && all_desktop_copies();
    let choice = choose_game(running, answers, plan.vr, all_desktop);
    let did = setup::ensure_addon(&src, &game_dir, running)
        .map_err(|e| format!("could not put the addon into the game: {e}"))?;
    report.game(did.describe());
    if did == AddonAction::LeftForRunningGame {
        report.line("warning: the running game has a different addon version");
    }

    match choice {
        GameChoice::UseRunning => {
            report.game(format!(
                "already running: using it (it needs the console link: -vconsole -vconport {})",
                plan.port
            ));
            return Ok((game_dir, None));
        }
        GameChoice::WaitForRunning => {
            let p = plan.port;
            report.game(format!(
                "a game is running in VR but its console doesn't answer on port {p}: \
                 using it and waiting for its console. If it was started from Steam, \
                 add -vconsole -vconport {p} to its launch options, or close it and \
                 launch again"
            ));
            return Ok((game_dir, None));
        }
        GameChoice::StartSecondCopy => {
            let what = if plan.vr {
                "only desktop copies are running"
            } else {
                "another copy is running"
            };
            report.game(format!(
                "{what}, not on console port {}: starting a second copy",
                plan.port
            ));
            for pid in game::running_pids() {
                if let Err(e) = game::close_instance_lock(pid, Duration::from_secs(5)) {
                    report.line(&format!("warning: could not let a second copy start: {e}"));
                }
            }
        }
        GameChoice::Start => {}
    }
    let args = setup::game_args(plan.port, plan.vr, plan.view);
    let started = if plan.vr {
        let exe = game::exe(&game_dir);
        let child = std::process::Command::new(&exe)
            .args(&args)
            .current_dir(exe.parent().unwrap_or(&game_dir))
            .spawn()
            .map_err(|e| format!("could not start the game: {e}"))?;
        report.game(format!("started in VR (process {})", child.id()));
        Started::Vr(child)
    } else {
        let launch = Launch {
            port: plan.port,
            view: plan.view,
        };
        let g = game::Game::start(&game_dir, &launch)
            .map_err(|e| format!("could not start the game: {e}"))?;
        report.game(format!(
            "started without VR ({}), process {}",
            plan.view.describe(),
            g.id().unwrap_or(0)
        ));
        Started::Check(g)
    };
    Ok((game_dir, Some(started)))
}

fn play<T: Transport>(
    transport: T,
    plan: &Plan,
    report: &Reporter,
    cmds: &Receiver<Cmd>,
    deadline: Option<Instant>,
    extra: &mut dyn Extra,
) -> Result<String, String> {
    // Opened before the game starts, so a bad path fails with nothing to
    // close. Console lines can show the Steam name and paths: checks keep
    // the file outside the repo.
    let console_log = match &plan.console_log {
        Some(p) => {
            Some(File::create(p).map_err(|e| format!("could not write {}: {e}", p.display()))?)
        }
        None => None,
    };
    let (game_dir, mut started) = prepare_game(plan, report)?;

    let console = SocketAddr::from(([127, 0, 0, 1], plan.port));
    let name = if plan.name.trim().is_empty() {
        "player".to_string()
    } else {
        plan.name.trim().to_string()
    };
    let mut cfg = Config::new(console, &name);
    cfg.game_dir = Some(game_dir.clone());
    if plan.is_host() {
        cfg.map = Some(host_map(plan));
        cfg.resin = plan.resin;
        cfg.hold_limit = plan.hold_limit;
    }
    let app_log = report.clone();
    let log = Box::new(move |l: &str| app_log.line(&format!("app: {l}")));
    let mut app = if plan.is_host() {
        App::host(transport, cfg, log)
    } else {
        App::join(transport, cfg, log)
    };
    // HM-346: lines from the command port go to the game, and the game's
    // console lines go back to the port's clients (and to the log).
    let port = match plan.command_port {
        Some(p) => {
            let port = crate::cmdport::CommandPort::open(p)
                .map_err(|e| format!("could not open the command port 127.0.0.1:{p}: {e}"))?;
            report.line(&format!("app: taking console commands on {}", port.addr()));
            Some(port)
        }
        None => None,
    };
    let mut echo = port.as_ref().map(|p| p.echo());
    if console_log.is_some() || echo.is_some() {
        let mut file = console_log;
        app.tap_console(Box::new(move |l: &str| {
            if let Some(f) = file.as_mut() {
                let _ = writeln!(f, "{}", l.trim_end());
            }
            if let Some(e) = echo.as_mut() {
                e(l);
            }
        }));
    }

    let mut next_status = Instant::now();
    let mut was_in = false;
    let why = loop {
        match cmds.try_recv() {
            Ok(Cmd::Stop) | Err(TryRecvError::Disconnected) => break "stopped".to_string(),
            Ok(Cmd::Invite) => extra.invite(report),
            Err(TryRecvError::Empty) => {}
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break "stopped: time is up".to_string();
        }
        if let Some(p) = &port {
            for line in p.take() {
                app.command(&line);
            }
        }
        app.step(Duration::from_millis(5));
        if let Some(why) = app.ended() {
            break why.to_string();
        }
        if Instant::now() >= next_status {
            next_status = Instant::now() + Duration::from_millis(250);
            // HM-46: while a level change holds the games, who is loading.
            report.game(match app.hold_note() {
                Some(note) => format!("{}; {note}", describe_game(app.state())),
                None => describe_game(app.state()),
            });
            let players = app.players();
            if plan.is_host() {
                let n = players.len();
                report.session(format!(
                    "hosting, {n} player{}",
                    if n == 1 { "" } else { "s" }
                ));
            } else if app.in_session() {
                was_in = true;
                report.session(format!("joined as player {}", app.slot().unwrap_or(0)));
            } else if !was_in {
                report.session("waiting for the host to let us in");
            }
            report.players(players);
            if let Some(g) = started.as_mut() {
                if !g.alive() {
                    break "the game closed".to_string();
                }
            }
        }
    };

    app.shutdown();
    if let Some(Started::Check(mut g)) = started.take() {
        // Checks close the game they started.
        app.command(&format!("addon_disable {}", addon::NAME));
        app.command("quit");
        // The app (and its console link) stays until the game is gone, so
        // the quit is sent.
        let quit = g.wait_or_kill(Duration::from_secs(30));
        drop(app);
        if quit {
            report.game("closed");
        } else {
            report.game("did not quit within 30 s; ended its process");
        }
    } else {
        drop(app);
    }
    if plan.remove_addon {
        let dest = addon::addons_dir(&game_dir).join(addon::NAME);
        match std::fs::remove_dir_all(&dest) {
            Ok(()) => report.game("addon removed"),
            Err(e) => report.line(&format!("could not remove the addon: {e}")),
        }
    }
    Ok(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_game_a_launch_uses() {
        use GameChoice::*;
        // Nothing running: start one, VR or not.
        assert_eq!(choose_game(false, false, true, false), Start);
        assert_eq!(choose_game(false, false, false, false), Start);
        // A game on our console port is used.
        assert_eq!(choose_game(true, true, true, false), UseRunning);
        assert_eq!(choose_game(true, true, false, false), UseRunning);
        assert_eq!(choose_game(true, true, true, true), UseRunning);
        // HM-348: a desktop test player beside someone's VR game gets its own.
        assert_eq!(choose_game(true, false, false, false), StartSecondCopy);
        // A VR player's game started without the link is still theirs to
        // use, and the launch says why it waits (HM-350).
        assert_eq!(choose_game(true, false, true, false), WaitForRunning);
        // HM-350: a VR launch beside only desktop copies gets its own.
        assert_eq!(choose_game(true, false, true, true), StartSecondCopy);
    }

    #[test]
    fn players_read_well() {
        let rows = vec![
            PlayerRow {
                slot: 0,
                name: "host".into(),
                me: true,
                ping_ms: Some(0),
            },
            PlayerRow {
                slot: 2,
                name: "bot_1".into(),
                me: false,
                ping_ms: None,
            },
        ];
        assert_eq!(
            describe_players(&rows),
            "0 host (0 ms, you), 2 bot_1 (ping ?)"
        );
        assert_eq!(describe_players(&[]), "none yet");
    }

    #[test]
    fn status_changes_are_logged_once() {
        let status = Arc::new(Mutex::new(Status::default()));
        let r = Reporter::new(status.clone(), false, None);
        r.game("a");
        r.game("a");
        r.game("b");
        let log = status.lock().unwrap().log.clone();
        assert_eq!(log.len(), 2);
        assert!(log[0].ends_with("game: a") && log[1].ends_with("game: b"));
    }

    #[test]
    fn local_launch_without_a_game_fails_clearly() {
        let mut plan = Plan::new(
            Net::Local,
            Role::Host {
                listen: "127.0.0.1:0".parse().unwrap(),
            },
        );
        let nowhere = std::env::temp_dir().join("hlamp-no-game-here");
        plan.game_dir = Some(nowhere.clone());
        let status = Arc::new(Mutex::new(Status::default()));
        let (_tx, rx) = std::sync::mpsc::channel();
        let why = run(plan, Reporter::new(status.clone(), false, None), rx);
        assert!(why.starts_with("failed: the game is not in"), "{why}");
        assert_eq!(
            status.lock().unwrap().finished.as_deref(),
            Some(why.as_str())
        );
    }

    #[test]
    fn codes_need_steam_on_the_local_transport() {
        let plan = Plan::new(Net::Local, Role::JoinCode("ABC-DEFG".into()));
        let (_tx, rx) = std::sync::mpsc::channel();
        let why = run(plan, Reporter::new(Default::default(), false, None), rx);
        assert!(why.contains("need Steam"), "{why}");
    }
}
