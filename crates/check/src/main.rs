//! `hlamp-check`: starts the game without VR, loads the HLA-MP addon in a
//! map, pings it over VConsole, checks the local pose line and other players'
//! avatars, and prints PASS or FAIL. Exit code 0 on PASS,
//! 1 on FAIL, 2 for a usage or setup problem. See `docs/systems/check.md`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hlamp_check::view::{self, Copy, Mode, View};
use hlamp_check::{addon, check, game};
use vconsole::{Client, Options};

const USAGE: &str = "\
usage: hlamp-check [options]
       hlamp-check mode [watch | quiet]

Starts Half-Life: Alyx without VR, loads the HLA-MP addon in a map, pings it
over VConsole, then checks the player's pose line and other players' avatars
(add two, move them, read where they are, remove one), prints PASS or FAIL
and closes the game again. The game runs
quietly (no window, no sound) unless watch mode is on.

`hlamp-check mode watch` turns watch mode on for every later run, of this
tool and of hlamp-steam-probe: a normal game window, side by side with the
other copies, sound only from the first copy. `hlamp-check mode quiet` turns
it off again (the default). `hlamp-check mode` says which is on.

options:
  --game-dir DIR   the game folder (default: $HLAMP_GAME_DIR, or Steam's
                   default install folder)
  --addon DIR      the addon to test (default: addon/hlamp in this repo)
  --map NAME       the map to load (default: a1_intro_world)
  --port N         VConsole port (default: 29000)
  --show           watch this run, whatever the mode (also --watch)
  --quiet          keep this run hidden, whatever the mode
  --copy I/N       this is copy I of N copies of the game in one test (for
                   the window layout and sound; default 1/1)
  --attach         use a game that is already running with -vconsole
                   (on --port) instead of starting one; it is left running
  --keep-addon     leave the addon in the game's addon folder afterwards
  --ping-only      stop after the ping (skip the pose and avatar check)
  -h, --help       show this
";

struct Args {
    game_dir: PathBuf,
    addon: PathBuf,
    map: String,
    port: u16,
    mode: Option<Mode>,
    copy: Copy,
    attach: bool,
    keep_addon: bool,
    ping_only: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        game_dir: std::env::var_os("HLAMP_GAME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR)),
        addon: hlamp_check::repo_addon_dir(),
        map: "a1_intro_world".into(),
        port: 29000,
        mode: None,
        copy: Copy::default(),
        attach: false,
        keep_addon: false,
        ping_only: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        if view::parse_option(&arg, &mut || it.next(), &mut a.mode, &mut a.copy)? {
            continue;
        }
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--game-dir" => a.game_dir = value("--game-dir")?.into(),
            "--addon" => a.addon = value("--addon")?.into(),
            "--map" => a.map = value("--map")?,
            "--port" => {
                a.port = value("--port")?
                    .parse()
                    .map_err(|_| "--port needs a number".to_string())?
            }
            "--attach" => a.attach = true,
            "--keep-addon" => a.keep_addon = true,
            "--ping-only" => a.ping_only = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if a.map.is_empty() || a.map.contains(char::is_whitespace) || a.map.contains(';') {
        return Err("--map takes one map name".into());
    }
    Ok(a)
}

fn say(text: &str) {
    println!("hlamp-check: {text}");
}

/// `hlamp-check mode [watch | quiet]`: shows or sets the remembered mode.
fn mode_command(value: Option<&str>) -> ExitCode {
    match value {
        None => {}
        Some(v) => match Mode::parse(v) {
            Some(m) => {
                if let Err(e) = view::save(m) {
                    eprintln!(
                        "hlamp-check: could not save the mode in {}: {e}",
                        view::settings_file().display()
                    );
                    return ExitCode::from(2);
                }
            }
            None => {
                eprintln!("hlamp-check: mode is watch or quiet, not {v}");
                return ExitCode::from(2);
            }
        },
    }
    match view::load() {
        Mode::Watch => say("watch mode is on: game tests show their windows side by side, sound from the first copy only"),
        Mode::Quiet => say("quiet mode is on: game tests run hidden, with no window and no sound"),
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("mode") {
        if argv.len() > 2 {
            eprintln!("hlamp-check: mode takes one word: watch or quiet");
            return ExitCode::from(2);
        }
        return mode_command(argv.get(1).map(String::as_str));
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp-check: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();

    // A later copy of a multi-copy test starts while the first one runs.
    if !args.attach && args.copy.index == 0 && game::already_running() {
        println!(
            "FAIL: setup: the game is already running. Close it first, or use --attach \
             if it was started with -vconsole."
        );
        return ExitCode::from(2);
    }

    // With several copies in one test they share the game's addon folder:
    // a copy that starts while another runs keeps the addon that one loaded.
    let several = args.copy.count > 1 && !args.attach;
    let addons_dir = addon::addons_dir(&args.game_dir);
    let installed = if several && game::already_running() {
        addon::install_shared(&args.addon, &addons_dir)
    } else {
        addon::install(&args.addon, &addons_dir)
    };
    let installed = match installed {
        Ok(i) => i,
        Err(e) => {
            println!("FAIL: setup: could not copy the addon into the game: {e}");
            return ExitCode::from(2);
        }
    };
    if installed.reused {
        say(&format!(
            "addon already in {} for the other copies; left as it is",
            installed.path.display()
        ));
    } else {
        say(&format!("addon copied to {}", installed.path.display()));
    }

    let mut game = None;
    if !args.attach {
        let launch = game::Launch {
            port: args.port,
            view: View::for_screen(args.mode.unwrap_or_else(view::load), args.copy),
        };
        match game::Game::start(&args.game_dir, &launch) {
            Ok(g) => {
                say(&format!(
                    "started the game ({}), process {}",
                    launch.view.describe(),
                    g.id().unwrap_or(0)
                ));
                game = Some(g);
            }
            Err(e) => {
                println!("FAIL: setup: could not start the game: {e}");
                let _ = installed.remove();
                return ExitCode::from(2);
            }
        }
    }

    let client = Client::connect(Options::new(SocketAddr::from(([127, 0, 0, 1], args.port))));
    let ping_id = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
        % 1_000_000)
        .to_string();

    let timeouts = check::Timeouts::default();
    let result = check::run(
        &client,
        &args.map,
        &ping_id,
        &timeouts,
        &mut |line| say(line),
        &mut || game.as_mut().map(|g| g.alive()).unwrap_or(true),
    );
    let avatars = match &result {
        Ok(_) if !args.ping_only => Some(check::avatars(
            &client,
            &timeouts,
            &mut |line| say(line),
            &mut || game.as_mut().map(|g| g.alive()).unwrap_or(true),
        )),
        _ => None,
    };

    // Close what we started, pass or fail.
    if let Some(mut g) = game.take() {
        let _ = client.send_command(&format!("addon_disable {}", addon::NAME));
        let _ = client.send_command("quit");
        if g.wait_or_kill(Duration::from_secs(30)) {
            say("closed the game");
        } else {
            say("the game did not quit within 30s; ended its process");
        }
    }
    client.close();

    if args.keep_addon {
        say(&format!("addon left in {}", installed.path.display()));
    } else if several && game::already_running() {
        // Another copy still runs on it: the last one to close removes it.
        say("addon left in the game folder for the copies still running");
    } else {
        match installed.remove() {
            Ok(()) => say("addon removed from the game folder"),
            Err(e) => say(&format!("could not remove the addon: {e}")),
        }
    }

    let total = started.elapsed().as_secs();
    match (result, avatars) {
        (Ok(_), Some(Err(f))) => {
            println!("FAIL: {f} ({total}s in all)");
            ExitCode::from(1)
        }
        (Ok(r), avatars) => {
            let extra = match avatars {
                Some(Ok(a)) => format!(
                    "; pose line seen, 2 avatars moved by {} updates and found within {:.2} units, one removed",
                    a.updates, a.worst_error
                ),
                _ => String::new(),
            };
            println!(
                "PASS: addon {} answered ping {} on {} in {} ms{extra} ({total}s in all)",
                r.addon_version,
                r.ping_id,
                r.map,
                r.ping_time.as_millis()
            );
            ExitCode::SUCCESS
        }
        (Err(f), _) => {
            println!("FAIL: {f} ({total}s in all)");
            ExitCode::from(1)
        }
    }
}
