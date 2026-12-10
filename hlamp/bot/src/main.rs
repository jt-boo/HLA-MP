//! `hlamp-bot join` (fake players join a session) and `hlamp-bot check` (the
//! one-game check with up to 10 players). See `hlamp/README.md`, "Bots".

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use hlamp_app::{cli::DEFAULT_LISTEN, App, Config};
use hlamp_bot::scenario::{self, Options};
use hlamp_bot::{connect_local, Pattern};
use hlamp_check::view::{self, Copy, Mode, View};
use hlamp_check::{addon, game, protocol};
use hlamp_net::local::LocalHost;

const USAGE: &str = "\
usage: hlamp-bot join [ADDR] [options]
       hlamp-bot check [options]

hlamp-bot join: fake players join the session at ADDR (default 127.0.0.1:27100,
where `hlamp host` listens) over the local transport. Each one moves its head
and hands in a scripted pattern in front of the host player, 30 times a
second, and every 5 seconds it says what it received from the others.
  --count N        how many bots (1 to 15, default 1)
  --pattern P      circle, wave or walk for all of them (default: by slot)
  --name PREFIX    names are PREFIX_1, PREFIX_2, ... (default bot)
  --at X,Y,Z       play in front of this point instead of the host player
  --seconds S      leave after S seconds (default: run until the host goes)

hlamp-bot check: starts the game quietly (no window, no sound, never the
keyboard focus), hosts a session for it with the hlamp app, adds bots in
stages (1 bot, then 9: 10 players in all), checks every avatar follows its
bot and every bot receives the host player's pose, prints the console command
rate, then PASS or FAIL. Exit code 0 on PASS, 1 on FAIL, 2 for a setup problem.
  --bots A,B,...   bots in the session at each stage, growing (default 1,9)
  --join-after S   seconds to wait after the addon starts before the first
                   bots join (default 2)
  --map NAME       the map to load (default: a1_intro_world)
  --game-dir DIR   the game folder (default: $HLAMP_GAME_DIR, or Steam's
                   default install folder)
  --addon DIR      the addon to test (default: addon/hlamp in this repo)
  --port N         VConsole port (default: 29000)
  --show           show the game's window (watch mode) for this run
  --attach         use a game that is already running with -vconsole
                   (on --port) instead of starting one; it is left running
  --keep-addon     leave the addon in the game's addon folder afterwards
";

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match argv.first().map(String::as_str) {
        Some("join") => join(&argv[1..]),
        Some("check") => check(&argv[1..]),
        Some("-h" | "--help") => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn usage_error(e: &str) -> ExitCode {
    eprintln!("hlamp-bot: {e}\n\n{USAGE}");
    ExitCode::from(2)
}

fn parse_point(text: &str) -> Option<[f32; 3]> {
    let v: Vec<f32> = text
        .split(',')
        .map(|x| x.trim().parse().ok())
        .collect::<Option<_>>()?;
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

fn join(argv: &[String]) -> ExitCode {
    let mut addr: SocketAddr = DEFAULT_LISTEN.parse().expect("valid default");
    let mut count = 1usize;
    let mut pattern = None;
    let mut prefix = "bot".to_string();
    let mut at = None;
    let mut seconds = None;
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        let r: Result<(), String> = (|| {
            match arg.as_str() {
                "--count" => {
                    count = value("--count")?
                        .parse()
                        .ok()
                        .filter(|n| (1..=protocol::MAX_SLOT as usize).contains(n))
                        .ok_or("--count takes 1 to 15")?
                }
                "--pattern" => {
                    let v = value("--pattern")?;
                    pattern = Some(Pattern::parse(&v).ok_or(format!("no pattern called {v}"))?)
                }
                "--name" => prefix = value("--name")?,
                "--at" => at = Some(parse_point(&value("--at")?).ok_or("--at takes X,Y,Z")?),
                "--seconds" => {
                    seconds = Some(
                        value("--seconds")?
                            .parse::<u64>()
                            .map_err(|_| "--seconds needs a number")?,
                    )
                }
                a if !a.starts_with('-') => {
                    addr = a.parse().map_err(|_| format!("{a} is not an address"))?
                }
                a => return Err(format!("unknown option {a}")),
            }
            Ok(())
        })();
        if let Err(e) = r {
            return usage_error(&e);
        }
    }

    let mut bots = match connect_local(addr, count, &prefix, pattern) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("hlamp-bot: can't reach the host at {addr}: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(p) = at {
        for b in &mut bots {
            b.set_anchor(p);
        }
    }
    println!("{count} bot(s) connecting to {addr} (local transport)");
    let start = Instant::now();
    let end = seconds.map(|s| start + Duration::from_secs(s));
    let mut next_report = start + Duration::from_secs(5);
    loop {
        let now = Instant::now();
        for b in &mut bots {
            for line in b.step(Duration::ZERO, now) {
                println!("[{:8.2}] {line}", start.elapsed().as_secs_f32());
            }
        }
        if bots.iter().all(|b| b.ended().is_some()) {
            println!("hlamp-bot: every bot has stopped");
            return ExitCode::FAILURE;
        }
        if now >= next_report {
            next_report += Duration::from_secs(5);
            for b in &bots {
                println!("[{:8.2}] {}", start.elapsed().as_secs_f32(), report(b));
            }
        }
        if end.is_some_and(|e| now >= e) {
            for b in &mut bots {
                b.leave();
            }
            println!("hlamp-bot: left after {}s", seconds.unwrap_or(0));
            return ExitCode::SUCCESS;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn report<T: hlamp_net::Transport>(b: &hlamp_bot::Bot<T>) -> String {
    let mut s = format!(
        "{} (slot {}, {}): sent {} poses; received",
        b.name(),
        b.slot().map_or("-".to_string(), |s| s.to_string()),
        b.pattern().map_or("-", |p| p.name()),
        b.sent()
    );
    if b.seen().is_empty() {
        s.push_str(" nothing yet");
    }
    for (slot, seen) in b.seen() {
        s.push_str(&format!(" {} from {} (slot {slot})", seen.poses, seen.name));
        if let Some(p) = seen.last {
            s.push_str(&format!(
                " head at {}",
                protocol::format_transform(Some(&p.head))
            ));
        }
        s.push(';');
    }
    s
}

fn say(text: &str) {
    println!("hlamp-bot: {text}");
}

fn check(argv: &[String]) -> ExitCode {
    let mut game_dir = std::env::var_os("HLAMP_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR));
    let mut addon_dir = hlamp_check::repo_addon_dir();
    let mut opts = Options::default();
    let mut port: u16 = 29000;
    let mut mode: Option<Mode> = None;
    let mut copy = Copy::default();
    let mut attach = false;
    let mut keep_addon = false;
    let mut it = argv.iter().cloned();
    while let Some(arg) = it.next() {
        let r: Result<(), String> = (|| {
            if view::parse_option(&arg, &mut || it.next(), &mut mode, &mut copy)? {
                return Ok(());
            }
            let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--bots" => {
                    let v = value("--bots")?;
                    let stages: Option<Vec<usize>> =
                        v.split(',').map(|x| x.trim().parse().ok()).collect();
                    let stages = stages
                        .filter(|s| !s.is_empty() && s[0] > 0 && s.windows(2).all(|w| w[0] < w[1]))
                        .ok_or("--bots takes growing counts such as 1,9")?;
                    if *stages.last().expect("not empty") > protocol::MAX_SLOT as usize {
                        return Err("at most 15 bots in all".into());
                    }
                    opts.stages = stages;
                }
                "--map" => opts.map = value("--map")?,
                "--join-after" => {
                    opts.join_after = Duration::from_secs_f32(
                        value("--join-after")?
                            .parse()
                            .map_err(|_| "--join-after needs seconds")?,
                    )
                }
                "--game-dir" => game_dir = value("--game-dir")?.into(),
                "--addon" => addon_dir = value("--addon")?.into(),
                "--port" => {
                    port = value("--port")?
                        .parse()
                        .map_err(|_| "--port needs a number")?
                }
                "--attach" => attach = true,
                "--keep-addon" => keep_addon = true,
                a => return Err(format!("unknown option {a}")),
            }
            Ok(())
        })();
        if let Err(e) = r {
            return usage_error(&e);
        }
    }
    if opts.map.is_empty() || opts.map.contains(char::is_whitespace) || opts.map.contains(';') {
        return usage_error("--map takes one map name");
    }
    let started = Instant::now();

    if !attach && game::already_running() {
        println!("FAIL: setup: the game is already running. Close it first, or use --attach if it was started with -vconsole.");
        return ExitCode::from(2);
    }
    let installed = match addon::install(&addon_dir, &addon::addons_dir(&game_dir)) {
        Ok(i) => i,
        Err(e) => {
            println!("FAIL: setup: could not copy the addon into the game: {e}");
            return ExitCode::from(2);
        }
    };
    say(&format!("addon copied to {}", installed.path.display()));

    let mut game = None;
    if !attach {
        // Quiet unless --show: the tester uses the PC while this runs.
        let launch = game::Launch {
            port,
            view: View::for_screen(mode.unwrap_or(Mode::Quiet), copy),
        };
        match game::Game::start(&game_dir, &launch) {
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

    let transport = match LocalHost::bind("127.0.0.1:0") {
        Ok(t) => t,
        Err(e) => {
            println!("FAIL: setup: could not open the session: {e}");
            return ExitCode::from(2);
        }
    };
    let host = transport.local_addr();
    let mut cfg = Config::new(SocketAddr::from(([127, 0, 0, 1], port)), "host");
    cfg.map = Some(opts.map.clone());
    let t0 = Instant::now();
    let mut app = App::host(
        transport,
        cfg,
        Box::new(move |line: &str| {
            println!(
                "hlamp-bot: [app {:6.1}s] {line}",
                t0.elapsed().as_secs_f32()
            )
        }),
    );
    say(&format!("the app hosts on {host}"));

    let result = scenario::run(&mut app, host, &opts, &mut |line| say(line), &mut || {
        game.as_mut().map(|g| g.alive()).unwrap_or(true)
    });

    // Close what we started, pass or fail.
    app.shutdown();
    if let Some(mut g) = game.take() {
        app.command(&format!("addon_disable {}", addon::NAME));
        app.command("quit");
        if g.wait_or_kill(Duration::from_secs(30)) {
            say("closed the game");
        } else {
            say("the game did not quit within 30s; ended its process");
        }
    }
    drop(app);
    if keep_addon {
        say(&format!("addon left in {}", installed.path.display()));
    } else {
        match installed.remove() {
            Ok(()) => say("addon removed from the game folder"),
            Err(e) => say(&format!("could not remove the addon: {e}")),
        }
    }

    let total = started.elapsed().as_secs();
    match result {
        Ok(stages) => {
            let parts: Vec<String> = stages.iter().map(|s| s.describe()).collect();
            println!("PASS: {} ({total}s in all)", parts.join(" | "));
            ExitCode::SUCCESS
        }
        Err(f) => {
            println!("FAIL: {f} ({total}s in all)");
            ExitCode::from(1)
        }
    }
}
