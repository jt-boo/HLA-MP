//! `hlamp-steam-probe`: a one-off probe for HM-7 (see
//! `docs/research/steam-networking.md`, "Probe results").
//!
//! It answers one question: can a second process (ours) use Half-Life:
//! Alyx's Steam App ID, 546560, for Steam's relay network and lobbies? It
//! starts the Steam API as 546560 under the signed-in Steam account, waits for
//! the relay network status, creates a private lobby (nobody is invited, it
//! can't be found) and leaves it straight away. Nothing is bought or changed
//! on the account.
//!
//! Three ways to run it (one per run):
//! - no option: the game is closed; the probe runs alone;
//! - `--game`: the probe starts the game first (quietly, as `hlamp-check`
//!   does), waits for its main menu, runs the probe, then checks the game
//!   still answers over VConsole before and after the probe lets go of Steam;
//! - `--game-after`: the probe attaches to Steam first, then starts the game
//!   and checks it still reaches its main menu (the "game already running"
//!   question).
//!
//! Only 546560 is tried: other App IDs need the user's go-ahead. The Steam ID
//! is never printed, only whether there is one.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use hlamp_check::check::JOINED;
use hlamp_check::game::{self, Game, Launch};
use hlamp_check::view::{self, Copy, View};
use steamworks::networking_types::NetworkingAvailability;
use steamworks::{Client, LobbyType};
use vconsole::{Event, Options};

/// Half-Life: Alyx's App ID.
const HLA_APP_ID: u32 = 546560;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Alone,
    GameFirst,
    GameAfter,
}

#[derive(Debug)]
struct Args {
    mode: Mode,
    /// `--show` / `--quiet` for this run; otherwise the remembered mode.
    view: Option<view::Mode>,
    copy: Copy,
    game_dir: PathBuf,
    port: u16,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut out = Args {
        mode: Mode::Alone,
        view: None,
        copy: Copy::default(),
        game_dir: std::env::var_os("HLAMP_GAME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR)),
        port: 29000,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if view::parse_option(a, &mut || it.next().cloned(), &mut out.view, &mut out.copy)? {
            continue;
        }
        match a.as_str() {
            "--game" => out.mode = Mode::GameFirst,
            "--game-after" => out.mode = Mode::GameAfter,
            "--game-dir" => {
                out.game_dir = it.next().ok_or("--game-dir needs a folder")?.into();
            }
            "--port" => {
                out.port = it
                    .next()
                    .and_then(|p| p.parse().ok())
                    .ok_or("--port needs a number")?;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(out)
}

fn say(text: impl AsRef<str>) {
    println!("probe: {}", text.as_ref());
}

/// Pumps Steam callbacks for `time`.
fn pump(client: &Client, time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        client.run_callbacks();
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// A game this probe started, with its console connection.
struct Running {
    game: Game,
    console: vconsole::Client,
}

impl Running {
    fn start(args: &Args) -> Result<Running, String> {
        if args.copy.index == 0 && game::already_running() {
            return Err("the game is already running; close it first".into());
        }
        let launch = Launch {
            port: args.port,
            view: View::for_screen(args.view.unwrap_or_else(view::load), args.copy),
        };
        let game = Game::start(&args.game_dir, &launch).map_err(|e| e.to_string())?;
        say(format!("started the game ({})", launch.view.describe()));
        let console =
            vconsole::Client::connect(Options::new(SocketAddr::from(([127, 0, 0, 1], args.port))));
        let mut running = Running { game, console };
        running.wait_menu(Duration::from_secs(150))?;
        Ok(running)
    }

    /// Waits for the startup map's "has joined the game" line, buffered or not.
    fn wait_menu(&mut self, timeout: Duration) -> Result<(), String> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if !self.game.alive() {
                return Err("the game exited before its main menu".into());
            }
            if let Some(Event::Line { text, .. }) =
                self.console.recv_timeout(Duration::from_millis(250))
            {
                if text.contains(JOINED) {
                    say(format!(
                        "game main menu is up ({}s after start)",
                        start.elapsed().as_secs()
                    ));
                    return Ok(());
                }
            }
        }
        Err(format!("no main menu within {}s", timeout.as_secs()))
    }

    /// Whether the game is alive and answers a console command.
    fn answers(&mut self, tag: &str) -> bool {
        if !self.game.alive() {
            say(format!("{tag}: the game process is gone"));
            return false;
        }
        while self.console.try_recv().is_some() {}
        let word = format!("hlamp_probe_{tag}");
        if self.console.send_command(&format!("echo {word}")).is_err() {
            say(format!("{tag}: could not send to the game's console"));
            return false;
        }
        let ok = self
            .console
            .wait_for_line(Duration::from_secs(10), |l| l.contains(&word))
            .is_some();
        say(format!(
            "{tag}: game process alive, console {}",
            if ok {
                "answers"
            } else {
                "did NOT answer within 10s"
            }
        ));
        ok
    }

    fn close(mut self) {
        let _ = self.console.send_command("quit");
        if self.game.wait_or_kill(Duration::from_secs(30)) {
            say("closed the game");
        } else {
            say("the game did not quit within 30s; ended its process");
        }
        self.console.close();
    }
}

/// The Steam part: init, relay status, lobby. Returns false if a step failed.
fn probe_steam(client: &Client) -> bool {
    let mut ok = true;
    let utils = client.utils();
    let apps = client.apps();
    say(format!("steam: running as App ID {}", utils.app_id().0));
    say(format!(
        "steam: owns the app: {}, build id {}",
        apps.is_subscribed(),
        apps.app_build_id()
    ));
    say(format!(
        "steam: signed-in user has a Steam ID: {} (not shown)",
        client.user().steam_id().raw() != 0
    ));

    // Relay network.
    let net = client.networking_utils();
    net.init_relay_network_access();
    let start = Instant::now();
    let mut last = String::new();
    let mut relay_ok = false;
    while start.elapsed() < Duration::from_secs(30) {
        client.run_callbacks();
        let s = net.detailed_relay_network_status();
        let line = format!(
            "relay: overall {:?}, network config {:?}, any relay {:?}, pinging {}, \"{}\"",
            s.availability(),
            s.network_config(),
            s.any_relay(),
            s.is_ping_measurement_in_progress(),
            s.debugging_message()
        );
        if line != last {
            say(format!("[{:>5} ms] {line}", start.elapsed().as_millis()));
            last = line;
        }
        match s.availability() {
            Ok(NetworkingAvailability::Current) => {
                relay_ok = true;
                break;
            }
            Err(_) => break,
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    say(format!(
        "relay: {} after {} ms",
        if relay_ok {
            "AVAILABLE"
        } else {
            "NOT available"
        },
        start.elapsed().as_millis()
    ));
    ok &= relay_ok;

    // Lobby: private (invite only, never listed), nobody invited.
    let mm = client.matchmaking();
    let (tx, rx) = mpsc::channel();
    mm.create_lobby(LobbyType::Private, 2, move |r| {
        let _ = tx.send(r);
    });
    let start = Instant::now();
    let mut result = None;
    while start.elapsed() < Duration::from_secs(20) {
        client.run_callbacks();
        if let Ok(r) = rx.try_recv() {
            result = Some(r);
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    match result {
        Some(Ok(lobby)) => {
            let data = mm.set_lobby_data(lobby, "hlamp", "probe");
            say(format!(
                "lobby: created a private lobby in {} ms; members {}, I own it: {}, set data: {}, read back: {:?}",
                start.elapsed().as_millis(),
                mm.lobby_member_count(lobby),
                mm.lobby_owner(lobby) == client.user().steam_id(),
                data,
                mm.lobby_data(lobby, "hlamp")
            ));
            mm.leave_lobby(lobby);
            pump(client, Duration::from_millis(500));
            say("lobby: left it");
        }
        Some(Err(e)) => {
            say(format!("lobby: create FAILED: {e:?}"));
            ok = false;
        }
        None => {
            say("lobby: no answer from Steam within 20s");
            ok = false;
        }
    }
    ok
}

fn init() -> Option<Client> {
    say(format!(
        "steam: starting the Steam API as App ID {HLA_APP_ID}"
    ));
    match Client::init_app(HLA_APP_ID) {
        Ok(c) => {
            say("steam: init OK");
            Some(c)
        }
        Err(e) => {
            say(format!("steam: init FAILED: {e} ({e:?})"));
            None
        }
    }
}

fn run(args: &Args) -> Result<bool, String> {
    say(format!("mode: {:?}", args.mode));
    match args.mode {
        Mode::Alone => {
            if game::already_running() {
                return Err("the game is running; close it for this case".into());
            }
            let Some(client) = init() else {
                return Ok(false);
            };
            let ok = probe_steam(&client);
            drop(client);
            say("steam: shut down");
            Ok(ok)
        }
        Mode::GameFirst => {
            let mut g = Running::start(args)?;
            let mut ok = g.answers("before");
            if let Some(client) = init() {
                ok &= g.answers("after_init");
                ok &= probe_steam(&client);
                ok &= g.answers("while_attached");
                drop(client);
                say("steam: shut down");
                std::thread::sleep(Duration::from_secs(2));
                ok &= g.answers("after_shutdown");
            } else {
                ok = false;
                g.answers("after_failed_init");
            }
            g.close();
            Ok(ok)
        }
        Mode::GameAfter => {
            if game::already_running() {
                return Err("the game is already running; close it first".into());
            }
            let Some(client) = init() else {
                return Ok(false);
            };
            let mut ok = probe_steam(&client);
            say("starting the game while the probe is attached to Steam");
            match Running::start(args) {
                Ok(mut g) => {
                    ok &= g.answers("game_started_second");
                    drop(client);
                    say("steam: shut down");
                    std::thread::sleep(Duration::from_secs(2));
                    ok &= g.answers("after_shutdown");
                    g.close();
                }
                Err(e) => {
                    say(format!("game did not start properly: {e}"));
                    ok = false;
                }
            }
            Ok(ok)
        }
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "hlamp-steam-probe [--game | --game-after] [--show | --quiet] [--copy I/N]\n\
             [--game-dir DIR] [--port N]\n\
             Starts the Steam API as Half-Life: Alyx (546560), reads the relay network\n\
             status, creates and leaves a private lobby. --game starts the game first,\n\
             --game-after starts it while the probe is attached. The game follows\n\
             the mode set with `hlamp-check mode watch|quiet` (quiet by default);\n\
             --show or --quiet overrides it for one run."
        );
        return;
    }
    let args = match parse_args(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp-steam-probe: {e}");
            std::process::exit(2);
        }
    };
    match run(&args) {
        Ok(true) => println!("PASS: App ID {HLA_APP_ID}: init, relay and lobby all worked"),
        Ok(false) => {
            println!("FAIL: App ID {HLA_APP_ID}: see the lines above");
            std::process::exit(1);
        }
        Err(e) => {
            println!("SETUP: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(a: &[&str]) -> Result<Args, String> {
        parse_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn modes() {
        assert_eq!(parse(&[]).unwrap().mode, Mode::Alone);
        assert_eq!(parse(&["--game"]).unwrap().mode, Mode::GameFirst);
        assert_eq!(parse(&["--game-after"]).unwrap().mode, Mode::GameAfter);
        let a = parse(&["--show", "--port", "29001", "--game-dir", "x"]).unwrap();
        assert_eq!(a.view, Some(view::Mode::Watch));
        assert_eq!(parse(&["--quiet"]).unwrap().view, Some(view::Mode::Quiet));
        assert_eq!(parse(&[]).unwrap().view, None);
        assert_eq!(
            parse(&["--copy", "2/2"]).unwrap().copy,
            Copy { index: 1, count: 2 }
        );
        assert_eq!(a.port, 29001);
        assert_eq!(a.game_dir, PathBuf::from("x"));
        assert!(parse(&["--port"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
    }
}
