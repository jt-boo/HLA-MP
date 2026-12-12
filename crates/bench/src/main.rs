//! `hlamp-bench`: starts the game quietly with the HLA-MP addon in a map,
//! runs the console measurements (see the library docs) and prints one row
//! per measurement, then closes the game. See `crates/README.md`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use hlamp_bench::{
    args_pose_command, joined_command, joined_pose_command, packed_pose_command, Bench, RateRow,
};
use hlamp_check::view::View;
use hlamp_check::{addon, check, game};
use vconsole::{Client, Options};

const USAGE: &str = "\
usage: hlamp-bench [options]

Starts Half-Life: Alyx quietly (no window, no sound, no focus), loads the
HLA-MP addon in a map, measures how much the game's console carries and
prints the numbers, then closes the game. Takes a few minutes.

options:
  --game-dir DIR   the game folder (default: $HLAMP_GAME_DIR, or Steam's
                   default install folder)
  --port N         VConsole port for the game (default 29000)
  --map MAP        the map to load (default a1_intro_world)
  --seconds N      how long each rate step sends (default 2)
  --only PART      run one part: rates, lines, poses, print or props
  --attach         use a game already running with -vconsole (left running)";

/// The parts `--only` can pick.
const PARTS: [&str; 5] = ["rates", "lines", "poses", "print", "props"];

struct Args {
    game_dir: PathBuf,
    port: u16,
    map: String,
    seconds: f64,
    attach: bool,
    only: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        game_dir: std::env::var_os("HLAMP_GAME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR)),
        port: 29000,
        map: "a1_intro_world".into(),
        seconds: 2.0,
        attach: false,
        only: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--game-dir" => a.game_dir = PathBuf::from(value("--game-dir")?),
            "--port" => a.port = value("--port")?.parse().map_err(|_| "bad --port")?,
            "--map" => a.map = value("--map")?,
            "--seconds" => a.seconds = value("--seconds")?.parse().map_err(|_| "bad --seconds")?,
            "--attach" => a.attach = true,
            "--only" => {
                let part = value("--only")?;
                if !PARTS.contains(&part.as_str()) {
                    return Err(format!("--only takes one of: {}", PARTS.join(", ")));
                }
                a.only = Some(part);
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(a)
}

fn say(text: &str) {
    println!("hlamp-bench: {text}");
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("hlamp-bench: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if !args.attach && game::already_running() {
        println!("FAIL: setup: the game is already running. Close it first, or use --attach.");
        return ExitCode::from(2);
    }
    let installed = match addon::install(
        &hlamp_check::repo_addon_dir(),
        &addon::addons_dir(&args.game_dir),
    ) {
        Ok(i) => i,
        Err(e) => {
            println!("FAIL: setup: could not copy the addon into the game: {e}");
            return ExitCode::from(2);
        }
    };
    let mut game = None;
    if !args.attach {
        let launch = game::Launch {
            port: args.port,
            view: View::Quiet,
        };
        match game::Game::start(&args.game_dir, &launch) {
            Ok(g) => {
                say("started the game quietly (no window, no sound)");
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
    let started = Instant::now();

    let result = check::run(
        &client,
        &args.map,
        "bench",
        &check::Timeouts::default(),
        &mut |line| say(line),
        &mut || game.as_mut().map(|g| g.alive()).unwrap_or(true),
    )
    .map_err(|f| f.to_string())
    .and_then(|_| measure(&client, &args));

    if let Some(mut g) = game.take() {
        let _ = client.send_command(&format!("addon_disable {}", addon::NAME));
        let _ = client.send_command("quit");
        if g.wait_or_kill(Duration::from_secs(30)) {
            say("closed the game");
        } else {
            say("the game did not quit within 30s; ended its process");
        }
        match installed.remove() {
            Ok(()) => say("addon removed from the game folder"),
            Err(e) => say(&format!("could not remove the addon: {e}")),
        }
    }
    client.close();

    match result {
        Ok(()) => {
            println!("DONE ({}s in all)", started.elapsed().as_secs());
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("FAIL: {e}");
            ExitCode::from(1)
        }
    }
}

fn measure(client: &Client, args: &Args) -> Result<(), String> {
    let mut b = Bench::new(client);
    b.ask(
        "ent_create logic_script {targetname hlamp_bench vscripts hlamp_bench}",
        Duration::from_secs(15),
        |m| m.tag == "BREADY",
    )
    .map(|m| {
        say(&format!(
            "bench script ready (Lua clock: {})",
            m.get("clock").unwrap_or("?")
        ))
    })
    .ok_or("the bench script did not start (hlamp_bench.lua)")?;

    let secs = args.seconds;
    let packets_for = |rate: Option<u32>| -> u64 {
        match rate {
            Some(r) => ((r as f64 * secs).round() as u64).max(1),
            None => 10_000,
        }
    };
    let print = |r: RateRow| println!("{}", r.line());
    let part = |p: &str| args.only.as_deref().map_or(true, |o| o == p);

    if part("rates") {
        println!("== one command per packet ==");
        for rate in [
            Some(50),
            Some(100),
            Some(200),
            Some(500),
            Some(1000),
            Some(2000),
            Some(5000),
            None,
        ] {
            print(
                b.rate_phase("single", rate, packets_for(rate), 1, &mut |s| {
                    format!("hlamp_b {s}")
                })?,
            );
        }

        println!("== bursts: n commands sent at once, one per packet ==");
        for n in [100u64, 250, 500, 1000, 1500, 2000, 2500, 3000, 4000] {
            print(b.rate_phase(&format!("burst{n}"), None, n, 1, &mut |s| {
                format!("hlamp_b {s}")
            })?);
        }

        println!("== several commands joined with ; in one packet (100 packets/s) ==");
        for k in [5usize, 10, 20, 50, 100] {
            print(b.rate_phase(
                &format!("joined{k}"),
                Some(100),
                packets_for(Some(100)),
                k,
                &mut |s| joined_command(s, k),
            )?);
        }
        println!("== joined, as fast as possible ==");
        for k in [10usize, 50] {
            print(
                b.rate_phase(&format!("joined{k}"), None, 2_000, k, &mut |s| {
                    joined_command(s, k)
                })?,
            );
        }
    }
    if part("lines") {
        println!("== longest line ==");
        let mut lens = vec![100usize, 200, 255, 256, 300, 480];
        lens.extend(488..=500);
        lens.extend([510, 512, 1000, 2000, 8000, 60000]);
        let mut shown = false;
        for n in lens {
            let total = hlamp_bench::len_command(n).len();
            b.take_other();
            match b.length(n)? {
                Some(got) => println!(
                    "len payload={n:<6} line={total:<6} arrived={got:<6} {}",
                    if got == n { "whole" } else { "CUT" }
                ),
                None => {
                    println!("len payload={n:<6} line={total:<6} arrived=none  NO ANSWER");
                    if !shown {
                        shown = true;
                        for l in b.take_other() {
                            println!("  game said: {}", l.chars().take(160).collect::<String>());
                        }
                    }
                }
            }
        }
        println!(
            "  (joined lines are not held to this: joined100 above is about 1,300 characters)"
        );

        println!("== most arguments ==");
        for n in [8usize, 16, 32, 48, 62, 63, 64, 65, 100, 200] {
            match b.arg_count(n)? {
                Some(got) => println!(
                    "args sent={n:<4} arrived={got:<4} {}",
                    if got == n { "all" } else { "CUT" }
                ),
                None => println!("args sent={n:<4} arrived=none NO ANSWER"),
            }
        }
    }
    if part("poses") {
        println!("== one pose command per packet ==");
        for players in [1usize, 2, 3, 4, 10] {
            let line = args_pose_command(0, players);
            print(b.rate_phase(
                &format!("args{players}p"),
                Some(90),
                packets_for(Some(90)),
                1,
                &mut |s| args_pose_command(s, players),
            )?);
            let packed = packed_pose_command(0, players);
            print(b.rate_phase(
                &format!("packed{players}p"),
                Some(90),
                packets_for(Some(90)),
                1,
                &mut |s| packed_pose_command(s, players),
            )?);
            println!(
                "  (line length: args {} chars, packed {} chars)",
                line.len(),
                packed.len()
            );
        }
        println!("== packed poses, rising rate ==");
        for players in [4usize, 10] {
            for rate in [
                Some(30),
                Some(60),
                Some(90),
                Some(180),
                Some(500),
                Some(1000),
                None,
            ] {
                let n = if rate.is_none() {
                    3_000
                } else {
                    packets_for(rate)
                };
                print(
                    b.rate_phase(&format!("packed{players}p"), rate, n, 1, &mut |s| {
                        packed_pose_command(s, players)
                    })?,
                );
            }
        }

        println!("== one packed command per player, joined with ; in one packet ==");
        for players in [4usize, 10] {
            let len = joined_pose_command(0, players).len();
            for rate in [Some(30), Some(60), Some(90), Some(180), None] {
                let n = if rate.is_none() {
                    1_000
                } else {
                    packets_for(rate)
                };
                print(b.rate_phase(
                    &format!("joinpose{players}p"),
                    rate,
                    n,
                    players,
                    &mut |s| joined_pose_command(s, players),
                )?);
            }
            println!("  (line length: {len} chars, {players} commands)");
        }
    }
    if part("print") {
        println!("== printing from a think function ==");
        for per in [1u32, 2, 5, 10, 20, 50, 100, 200] {
            println!("{}", b.print_phase(per, 90)?.line());
        }
    }
    if part("props") {
        println!("== moving props (SetAbsOrigin) ==");
        for (class, model) in [
            (
                "prop_dynamic",
                "models/props/choreo_office/headset_prop.vmdl",
            ),
            // A model this map has not loaded: the game removes the props.
            ("prop_physics", "models/props_junk/wood_crate001a.vmdl"),
            // Physics props the map already has.
            ("prop_physics", "map"),
        ] {
            if let Err(e) = move_props(&mut b, class, model) {
                println!("move {class:<12} FAILED: {e}");
            }
        }
    }
    Ok(())
}

/// Adds the game's latest own lines (often a script error) to a failure.
fn with_other(e: String, b: &mut Bench) -> String {
    let other = b.take_other();
    if other.is_empty() {
        return e;
    }
    format!("{e}; the game said:\n  {}", other.join("\n  "))
}

/// Spawns 30 props of `class` and times moving them.
fn move_props(b: &mut Bench, class: &str, model: &str) -> Result<(), String> {
    b.take_other();
    say(&format!("spawned: {}", b.spawn(class, 30, model)?));
    // What the game said about the new props (a prop it removes may say why).
    std::thread::sleep(Duration::from_millis(300));
    b.drain();
    let mut said: Vec<(String, usize)> = Vec::new();
    for l in b.take_other() {
        let l: String = l.chars().take(160).collect();
        match said.iter_mut().find(|(t, _)| *t == l) {
            Some((_, n)) => *n += 1,
            None => said.push((l, 1)),
        }
    }
    for (l, n) in said {
        let times = if n > 1 {
            format!(" (x{n})")
        } else {
            String::new()
        };
        println!("  game said{times}: {l}");
    }
    let (base, base_lua, _) = b.move_time(0, false, 7).map_err(|e| with_other(e, b))?;
    for (rounds, angles) in [(1u32, false), (1000, false), (1000, true)] {
        let (rt, lua, props) = b
            .move_time(rounds, angles, 7)
            .map_err(|e| with_other(e, b))?;
        if props == 0 {
            println!("move {class:<12} props=0: none left to move (the game removed them)");
            return Ok(());
        }
        let per_round = (rt - base).max(0.0) / rounds as f64;
        let lua_txt = match (lua, base_lua) {
            (Some(l), Some(bl)) => format!("{:.4}ms", (l - bl).max(0.0) / rounds as f64),
            _ => "no clock".into(),
        };
        println!(
            "move {class:<12} props={props} rounds={rounds:<4} angles={} round_trip={rt:.2}ms baseline={base:.2}ms per_round(30 props)={per_round:.4}ms lua_clock_per_round={lua_txt}",
            if angles { "yes" } else { "no " }
        );
    }
    Ok(())
}
