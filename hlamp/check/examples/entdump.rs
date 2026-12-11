//! `entdump`: a research tool (HM-26, `docs/research/chapter.md`). Starts
//! the game quietly (as `hlamp-check` does), runs a small script of steps
//! against it over VConsole and saves what the addon's `hlamp_entdump`
//! prints, so entity lists from different runs can be compared by
//! `tools/entcompare.py`.
//!
//! ```text
//! cargo run -p hlamp-check --example entdump -- --script FILE --out DIR --tag NAME [--copies 2] [--quiet]
//! ```
//!
//! The script has one step per line (`#` starts a comment):
//! - `map NAME`: `addon_play NAME`, wait until the player has joined;
//! - `start`: start the addon's script, wait for its HELLO;
//! - `dump LABEL`: `hlamp_entdump`, saved to `<out>/<tag>-<copy>-<label>.ent`;
//! - `wait SECONDS`;
//! - `cmd TEXT`: send a console command;
//! - `expect SECONDS TEXT`: note whether a console line containing TEXT comes
//!   within SECONDS (never fails the run);
//! - `ping`: note whether the addon answers `hlamp_ping` within 5 seconds.
//!
//! With `--copies 2` the script runs on the first copy, then a second copy
//! starts while the first is still running (its instance lock closed) and
//! runs the same script. Every console line is saved to
//! `<out>/<tag>-<copy>.log`. The output can show Steam names and paths:
//! keep it out of the repo (the board's `.board/tmp/`).

use std::fs::{self, File};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use hlamp_check::check::{start_command, JOINED};
use hlamp_check::view::{self, Copy, View};
use hlamp_check::{addon, game, protocol, repo_addon_dir};
use vconsole::{Client, Event, Options};

struct Run<'a> {
    client: &'a Client,
    log: File,
    out: &'a Path,
    prefix: String,
    started: Instant,
    game: &'a mut game::Game,
}

impl Run<'_> {
    fn note(&mut self, text: &str) {
        let line = format!("[{:7.1}s] # {text}", self.started.elapsed().as_secs_f32());
        println!("entdump {}: {text}", self.prefix);
        let _ = writeln!(self.log, "{line}");
    }

    /// Reads console lines until `matches` accepts one or `timeout` passes.
    /// Every new line is logged; `each` sees each one.
    fn until(
        &mut self,
        timeout: Duration,
        mut each: impl FnMut(&str),
        mut matches: impl FnMut(&str) -> bool,
    ) -> Option<String> {
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            match self
                .client
                .recv_timeout(left.min(Duration::from_millis(250)))
            {
                Some(Event::Line { text, buffered }) => {
                    if !buffered {
                        let _ = writeln!(
                            self.log,
                            "[{:7.1}s] {}",
                            self.started.elapsed().as_secs_f32(),
                            text.trim_end()
                        );
                        each(&text);
                        if matches(&text) {
                            return Some(text);
                        }
                    }
                }
                Some(Event::Connected) => {
                    let _ = writeln!(self.log, "# console connected");
                }
                Some(_) => {}
                None => {
                    if !self.game.alive() {
                        return None;
                    }
                }
            }
        }
    }

    fn step(&mut self, line: &str) -> Result<(), String> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        match word {
            "map" => {
                self.send(&format!("addon_play {rest}"))?;
                let t = Instant::now();
                self.until(Duration::from_secs(240), |_| {}, |l| l.contains(JOINED))
                    .ok_or(format!("map {rest} did not load"))?;
                self.note(&format!(
                    "map {rest} loaded in {:.1}s",
                    t.elapsed().as_secs_f32()
                ));
            }
            "start" => {
                self.send(&start_command())?;
                self.until(
                    Duration::from_secs(20),
                    |_| {},
                    |l| protocol::parse(l).is_some_and(|m| m.tag == "HELLO"),
                )
                .ok_or("the addon did not say hello")?;
                self.note("addon started");
            }
            "dump" => {
                let path = self.out.join(format!("{}-{rest}.ent", self.prefix));
                let mut ents = Vec::new();
                self.send("hlamp_entdump")?;
                let done = self
                    .until(
                        Duration::from_secs(60),
                        |l| {
                            if protocol::parse(l).is_some_and(|m| m.tag == "ENT") {
                                ents.push(l.trim_end().to_string());
                            }
                        },
                        |l| protocol::parse(l).is_some_and(|m| m.tag == "ENTDONE"),
                    )
                    .ok_or("no ENTDONE from hlamp_entdump")?;
                let mut text = ents.join("\n");
                text.push('\n');
                text.push_str(done.trim_end());
                text.push('\n');
                fs::write(&path, text)
                    .map_err(|e| format!("could not write {}: {e}", path.display()))?;
                self.note(&format!(
                    "dump {rest}: {} ENT lines; {}",
                    ents.len(),
                    done.trim()
                ));
            }
            "wait" => {
                let secs: f32 = rest.parse().map_err(|_| format!("bad wait: {rest}"))?;
                self.until(Duration::from_secs_f32(secs), |_| {}, |_| false);
            }
            "cmd" => {
                self.send(rest)?;
                self.note(&format!("sent `{rest}`"));
            }
            "expect" => {
                let (secs, text) = rest.split_once(' ').ok_or("expect SECONDS TEXT")?;
                let secs: f32 = secs.parse().map_err(|_| format!("bad expect: {rest}"))?;
                let t = Instant::now();
                let seen = self.until(Duration::from_secs_f32(secs), |_| {}, |l| l.contains(text));
                match seen {
                    Some(l) => self.note(&format!(
                        "expect `{text}`: seen after {:.1}s: {}",
                        t.elapsed().as_secs_f32(),
                        l.trim()
                    )),
                    None => self.note(&format!("expect `{text}`: NOT seen within {secs}s")),
                }
            }
            "ping" => {
                self.send("hlamp_ping 4242")?;
                let seen = self.until(
                    Duration::from_secs(5),
                    |_| {},
                    |l| protocol::parse(l).is_some_and(|m| m.tag == "PONG"),
                );
                match seen {
                    Some(l) => self.note(&format!("ping: answered: {}", l.trim())),
                    None => self.note("ping: NO answer within 5s"),
                }
            }
            _ => return Err(format!("unknown step: {line}")),
        }
        Ok(())
    }

    fn send(&mut self, cmd: &str) -> Result<(), String> {
        // After a level change the console link may need a moment to come back.
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            match self.client.send_command(cmd) {
                Ok(()) => return Ok(()),
                Err(e) if Instant::now() >= end => {
                    return Err(format!("could not send `{cmd}`: {e}"))
                }
                Err(_) => {
                    self.client.wait_connected(Duration::from_millis(500));
                }
            }
        }
    }
}

struct Args {
    game_dir: PathBuf,
    script: Vec<String>,
    out: PathBuf,
    tag: String,
    copies: usize,
    port: u16,
    /// Quiet whatever `hlamp-check mode` says (HM-43).
    quiet: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut game_dir = std::env::var_os("HLAMP_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(game::DEFAULT_GAME_DIR));
    let (mut script, mut out, mut tag, mut copies, mut port) = (None, None, None, 1, 29100u16);
    let mut quiet = false;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut v = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game-dir" => game_dir = PathBuf::from(v()?),
            "--script" => script = Some(v()?),
            "--out" => out = Some(PathBuf::from(v()?)),
            "--tag" => tag = Some(v()?),
            "--copies" => copies = v()?.parse().map_err(|_| "--copies takes 1 or 2")?,
            "--port" => port = v()?.parse().map_err(|_| "--port takes a number")?,
            "--quiet" => quiet = true,
            _ => return Err(format!("unknown option {a}")),
        }
    }
    let script = script.ok_or("--script is needed")?;
    let text = fs::read_to_string(&script).map_err(|e| format!("{script}: {e}"))?;
    let script = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if !(1..=2).contains(&copies) {
        return Err("--copies takes 1 or 2".into());
    }
    Ok(Args {
        game_dir,
        script,
        out: out.ok_or("--out is needed")?,
        tag: tag.ok_or("--tag is needed")?,
        copies,
        port,
        quiet,
    })
}

/// Starts copy `index` and runs the script on it. Returns the game and its
/// console, still running.
fn run_copy(args: &Args, index: usize, started: Instant) -> Result<(game::Game, Client), String> {
    let port = args.port + index as u16;
    let launch = game::Launch {
        port,
        view: View::for_screen(
            if args.quiet {
                view::Mode::Quiet
            } else {
                view::load()
            },
            Copy {
                index,
                count: args.copies,
            },
        ),
    };
    let mut g = game::Game::start(&args.game_dir, &launch)
        .map_err(|e| format!("could not start the game: {e}"))?;
    let client = Client::connect(Options::new(SocketAddr::from(([127, 0, 0, 1], port))));
    let prefix = format!("{}-{}", args.tag, index + 1);
    let log = File::create(args.out.join(format!("{prefix}.log"))).map_err(|e| e.to_string())?;
    let mut run = Run {
        client: &client,
        log,
        out: &args.out,
        prefix,
        started,
        game: &mut g,
    };
    run.note(&format!(
        "started copy {} ({}) on port {port}",
        index + 1,
        launch.view.describe()
    ));
    if !client.wait_connected(Duration::from_secs(120)) {
        return Err("the game's console did not answer".into());
    }
    // The startup map's line may be in the buffered replay.
    let end = Instant::now() + Duration::from_secs(180);
    loop {
        match client.recv_timeout(Duration::from_millis(250)) {
            Some(Event::Line { text, .. }) if text.contains(JOINED) => break,
            _ if Instant::now() >= end => return Err("no main menu".into()),
            _ => {}
        }
    }
    run.send(&format!("addon_enable {}", addon::NAME))?;
    run.until(Duration::from_secs(15), |_| {}, |l| l.contains("enabled"))
        .ok_or("addon_enable got no answer")?;
    run.note("main menu up, addon enabled");
    for line in &args.script {
        run.note(&format!("step: {line}"));
        run.step(line)?;
    }
    drop(run);
    Ok((g, client))
}

fn close(mut g: game::Game, client: Client) {
    let _ = client.send_command(&format!("addon_disable {}", addon::NAME));
    let _ = client.send_command("quit");
    g.wait_or_kill(Duration::from_secs(30));
    client.close();
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("entdump: {e}");
            return ExitCode::from(2);
        }
    };
    if game::already_running() {
        eprintln!("entdump: the game is already running; close it first");
        return ExitCode::from(2);
    }
    if let Err(e) = fs::create_dir_all(&args.out) {
        eprintln!("entdump: {e}");
        return ExitCode::from(2);
    }
    let installed = match addon::install(&repo_addon_dir(), &addon::addons_dir(&args.game_dir)) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("entdump: could not install the addon: {e}");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();
    let mut running = Vec::new();
    let mut result: Result<(), String> = Ok(());
    for index in 0..args.copies {
        if index > 0 {
            let pid = running
                .first()
                .and_then(|(g, _): &(game::Game, Client)| g.id())
                .unwrap_or(0);
            if let Err(e) = game::close_instance_lock(pid, Duration::from_secs(60)) {
                result = Err(e.to_string());
                break;
            }
        }
        match run_copy(&args, index, started) {
            Ok(r) => running.push(r),
            Err(e) => {
                result = Err(format!("copy {}: {e}", index + 1));
                break;
            }
        }
    }
    for (g, c) in running {
        close(g, c);
    }
    let _ = installed.remove();
    let _ = io::stdout().flush();
    match result {
        Ok(()) => {
            println!("entdump: done in {}s", started.elapsed().as_secs());
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("entdump: FAIL: {e}");
            ExitCode::from(1)
        }
    }
}
