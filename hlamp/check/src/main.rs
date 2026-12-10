//! `hlamp-check`: starts the game without VR, loads the HLA-MP addon in a
//! map, pings it over VConsole and prints PASS or FAIL. Exit code 0 on PASS,
//! 1 on FAIL, 2 for a usage or setup problem. See `hlamp/README.md`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hlamp_check::{addon, check, game};
use vconsole::{Client, Options};

const USAGE: &str = "\
usage: hlamp-check [options]

Starts Half-Life: Alyx without VR, quietly (no window, no sound), loads the
HLA-MP addon in a map, pings it over VConsole, prints PASS or FAIL and
closes the game again.

options:
  --game-dir DIR   the game folder (default: $HLAMP_GAME_DIR, or Steam's
                   default install folder)
  --addon DIR      the addon to test (default: addon/hlamp in this repo)
  --map NAME       the map to load (default: a1_intro_world)
  --port N         VConsole port (default: 29000)
  --show           open the game window and play sound (default: neither)
  --attach         use a game that is already running with -vconsole
                   (on --port) instead of starting one; it is left running
  --keep-addon     leave the addon in the game's addon folder afterwards
  -h, --help       show this
";

struct Args {
    game_dir: PathBuf,
    addon: PathBuf,
    map: String,
    port: u16,
    show: bool,
    attach: bool,
    keep_addon: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        game_dir: std::env::var_os("HLAMP_GAME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR)),
        addon: hlamp_check::repo_addon_dir(),
        map: "a1_intro_world".into(),
        port: 29000,
        show: false,
        attach: false,
        keep_addon: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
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
            "--show" => a.show = true,
            "--attach" => a.attach = true,
            "--keep-addon" => a.keep_addon = true,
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

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp-check: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();

    if !args.attach && game::already_running() {
        println!(
            "FAIL: setup: the game is already running. Close it first, or use --attach \
             if it was started with -vconsole."
        );
        return ExitCode::from(2);
    }

    let installed = match addon::install(&args.addon, &addon::addons_dir(&args.game_dir)) {
        Ok(i) => i,
        Err(e) => {
            println!("FAIL: setup: could not copy the addon into the game: {e}");
            return ExitCode::from(2);
        }
    };
    say(&format!("addon copied to {}", installed.path.display()));

    let mut game = None;
    if !args.attach {
        let launch = game::Launch {
            port: args.port,
            quiet: !args.show,
        };
        match game::Game::start(&args.game_dir, &launch) {
            Ok(g) => {
                say(&format!(
                    "started the game ({}), process {}",
                    if args.show {
                        "with window and sound"
                    } else {
                        "no window, no sound"
                    },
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

    let result = check::run(
        &client,
        &args.map,
        &ping_id,
        &check::Timeouts::default(),
        &mut |line| say(line),
        &mut || game.as_mut().map(|g| g.alive()).unwrap_or(true),
    );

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
    } else {
        match installed.remove() {
            Ok(()) => say("addon removed from the game folder"),
            Err(e) => say(&format!("could not remove the addon: {e}")),
        }
    }

    let total = started.elapsed().as_secs();
    match result {
        Ok(r) => {
            println!(
                "PASS: addon {} answered ping {} on {} in {} ms ({total}s in all)",
                r.addon_version,
                r.ping_id,
                r.map,
                r.ping_time.as_millis()
            );
            ExitCode::SUCCESS
        }
        Err(f) => {
            println!("FAIL: {f} ({total}s in all)");
            ExitCode::from(1)
        }
    }
}
