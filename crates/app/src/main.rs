//! `hlamp` (the launcher window), `hlamp launch`, `hlamp host` / `hlamp
//! join`: see [`hlamp_app::cli::USAGE`].

use std::fs::File;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use hlamp_app::cli::{self, Role, TransportKind, USAGE};
use hlamp_app::launcher::{self, Net, Plan, Reporter, Role as LaunchRole};
use hlamp_app::{App, Config};
use hlamp_net::local::{LocalClient, LocalHost};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match argv.first().map(String::as_str) {
        None => window_only(),
        Some("launch") => launch(&argv[1..]),
        Some(_) => core(&argv),
    }
}

/// `hlamp` alone: the window, nothing started.
fn window_only() -> ExitCode {
    #[cfg(all(feature = "gui", windows))]
    {
        hide_own_console();
        let template = Plan::new(
            Net::Steam,
            LaunchRole::Host {
                listen: cli::DEFAULT_LISTEN.parse().unwrap(),
            },
        );
        match hlamp_app::window::open(template, false, None, false) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("hlamp: {e}");
                ExitCode::FAILURE
            }
        }
    }
    #[cfg(not(all(feature = "gui", windows)))]
    {
        eprintln!("hlamp: this build has no window (feature gui)\n\n{USAGE}");
        ExitCode::from(2)
    }
}

/// Started by double-click, the program gets a console window of its own;
/// the launcher window is all a player needs, so that one is let go. Started
/// from a terminal (which shares its console), nothing changes.
#[cfg(all(feature = "gui", windows))]
fn hide_own_console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
            fn FreeConsole() -> i32;
        }
        let mut ids = [0u32; 4];
        // SAFETY: the buffer is valid for its length.
        let n = unsafe { GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) };
        if n == 1 {
            // SAFETY: no arguments; detaching only affects this process.
            unsafe { FreeConsole() };
        }
    }
}

/// `hlamp launch ...`: one launch, in the window or (`--no-window`) in the
/// terminal.
fn launch(argv: &[String]) -> ExitCode {
    let args = match cli::parse_launch(argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp launch: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if args.window {
        #[cfg(all(feature = "gui", windows))]
        return match hlamp_app::window::open(args.plan, true, args.status_log, true) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("hlamp: {e}");
                ExitCode::FAILURE
            }
        };
        #[cfg(not(all(feature = "gui", windows)))]
        {
            eprintln!("hlamp: this build has no window; add --no-window");
            return ExitCode::from(2);
        }
    }
    let file = match &args.status_log {
        Some(p) => match File::create(p) {
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("hlamp: could not write {}: {e}", p.display());
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };
    let report = Reporter::new(Arc::new(Mutex::new(Default::default())), true, file);
    let (tx, rx) = std::sync::mpsc::channel();
    // Ctrl+C ends the process; the channel stays open until then.
    let why = launcher::run(args.plan, report, rx);
    drop(tx);
    if why.starts_with("failed") {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `hlamp host` / `hlamp join`: the app core alone, the game already running.
fn core(argv: &[String]) -> ExitCode {
    let args = match cli::parse(argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    let start = Instant::now();
    let log = Box::new(move |line: &str| {
        let t = start.elapsed().as_secs_f32();
        println!("[{t:8.2}] {line}");
    });
    let mut cfg = Config::new(args.console, &args.name);
    // HM-55: the game's folder, for the map's scripted sequences.
    cfg.game_dir = hlamp_app::setup::find_game_dir(&hlamp_app::setup::steam_dir()).ok();
    let stop = AtomicBool::new(false);

    let TransportKind::Local = args.transport;
    let why = match args.role {
        Role::Host { listen, map } => {
            let transport = match LocalHost::bind(listen) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("hlamp: can't listen on {listen}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            println!("hosting on {} (local transport)", transport.local_addr());
            cfg.map = map;
            App::host(transport, cfg, log).run(&stop)
        }
        Role::Join { addr } => {
            let transport = match LocalClient::connect(addr) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("hlamp: can't reach the host at {addr}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            println!("connecting to the host at {addr} (local transport)");
            App::join(transport, cfg, log).run(&stop)
        }
    };
    println!("hlamp stopped: {why}");
    ExitCode::SUCCESS
}
