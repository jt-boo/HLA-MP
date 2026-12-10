//! `hlamp host` / `hlamp join`: see [`hlamp_app::cli::USAGE`].

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use hlamp_app::cli::{self, Role, TransportKind, USAGE};
use hlamp_app::{App, Config};
use hlamp_net::local::{LocalClient, LocalHost};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let args = match cli::parse(&argv) {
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
