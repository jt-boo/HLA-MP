//! The ping check itself, run over a VConsole connection. It does not start
//! or stop the game (see [`crate::game`]), so it runs against the fake
//! console in tests exactly as against the real game.
//!
//! Steps, as found in `docs/research/testing-without-vr.md`:
//! 1. connect, and wait for the main menu (the startup map's
//!    `has joined the game` line);
//! 2. `addon_enable hlamp`, then `addon_play <map>`: the map loads with the
//!    addon mounted;
//! 3. `ent_create logic_script {... vscripts hlamp_main}` starts the addon,
//!    which prints `HLAMP 1 HELLO version=... map=...`;
//! 4. `hlamp_ping <id>` must answer `HLAMP 1 PONG id=<id> map=<map>`.

use std::fmt;
use std::time::{Duration, Instant};

use vconsole::{Client, Event};

use crate::addon::NAME;
use crate::protocol::{self, Tagged};

/// The game prints this once a map has loaded and the player is in it.
pub const JOINED: &str = "has joined the game";

/// How long each step may take.
#[derive(Clone, Debug)]
pub struct Timeouts {
    /// Until the game's console answers (the game starting up).
    pub connect: Duration,
    /// Until the main menu is up after connecting.
    pub menu: Duration,
    /// Until the map has loaded with the addon.
    pub map: Duration,
    /// For each answer from the addon or the console.
    pub reply: Duration,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts {
            connect: Duration::from_secs(120),
            menu: Duration::from_secs(120),
            map: Duration::from_secs(180),
            reply: Duration::from_secs(15),
        }
    }
}

/// What a passing check saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The addon version from the HELLO line.
    pub addon_version: String,
    pub map: String,
    pub ping_id: String,
    /// From sending `hlamp_ping` to reading the PONG.
    pub ping_time: Duration,
}

/// Which step failed, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub step: &'static str,
    pub reason: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.step, self.reason)
    }
}

impl std::error::Error for Failure {}

fn fail(step: &'static str, reason: impl Into<String>) -> Failure {
    Failure {
        step,
        reason: reason.into(),
    }
}

/// The command that starts the addon's script once a map is loaded.
pub fn start_command() -> String {
    "ent_create logic_script {targetname hlamp_main vscripts hlamp_main}".to_string()
}

/// Runs the check on a connection (connected or still connecting).
/// `progress` is called with a short line as each step passes. `alive` is
/// asked while waiting; when it says false (the game exited) the check
/// stops at once instead of waiting for the timeout.
pub fn run(
    client: &Client,
    map: &str,
    ping_id: &str,
    t: &Timeouts,
    progress: &mut dyn FnMut(&str),
    alive: &mut dyn FnMut() -> bool,
) -> Result<Report, Failure> {
    let mut wait = Waiter { client, alive };

    if !wait.connected(t.connect) {
        return Err(fail(
            "connect",
            format!(
                "the game's console did not answer within {}s",
                t.connect.as_secs()
            ),
        ));
    }
    progress("connected to the game's console");

    // The startup map's line may already be in the buffered replay if we
    // connected late, so buffered lines count here.
    wait.line("main menu", t.menu, true, |l| l.contains(JOINED))?;
    progress("main menu is up");

    send(client, "enable addon", &format!("addon_enable {NAME}"))?;
    let enabled = format!("Addon '{NAME}' enabled");
    wait.line("enable addon", t.reply, false, |l| l.contains(&enabled))?;
    progress("addon enabled");

    send(client, "load map", &format!("addon_play {map}"))?;
    let mounting = format!("Mounting addon '{NAME}'");
    wait.line("load map", t.map, false, |l| l.contains(&mounting))
        .map_err(|f| {
            fail(
                f.step,
                format!(
                    "{} (the addon was not mounted; is it in hlvr_addons?)",
                    f.reason
                ),
            )
        })?;
    wait.line("load map", t.map, false, |l| l.contains(JOINED))?;
    progress(&format!("map {map} loaded with the addon"));

    send(client, "start addon", &start_command())?;
    let hello = wait.tagged("start addon", t.reply, |m| m.tag == "HELLO")?;
    let addon_version = hello.get("version").unwrap_or("").to_string();
    let hello_map = hello.get("map").unwrap_or("");
    if hello_map != map {
        return Err(fail(
            "start addon",
            format!("HELLO says map {hello_map}, expected {map}"),
        ));
    }
    progress(&format!("addon {addon_version} said hello"));

    let sent = Instant::now();
    send(client, "ping", &format!("hlamp_ping {ping_id}"))?;
    let pong = wait.tagged("ping", t.reply, |m| {
        m.tag == "PONG" && m.get("id") == Some(ping_id)
    })?;
    let ping_time = sent.elapsed();
    let pong_map = pong.get("map").unwrap_or("");
    if pong_map != map {
        return Err(fail(
            "ping",
            format!("PONG says map {pong_map}, expected {map}"),
        ));
    }
    progress(&format!(
        "pong {ping_id} from {pong_map} in {} ms",
        ping_time.as_millis()
    ));

    Ok(Report {
        addon_version,
        map: map.to_string(),
        ping_id: ping_id.to_string(),
        ping_time,
    })
}

fn send(client: &Client, step: &'static str, command: &str) -> Result<(), Failure> {
    client
        .send_command(command)
        .map_err(|e| fail(step, format!("could not send `{command}`: {e}")))
}

struct Waiter<'a> {
    client: &'a Client,
    alive: &'a mut dyn FnMut() -> bool,
}

impl Waiter<'_> {
    fn connected(&mut self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while Instant::now() < end {
            if self.client.wait_connected(Duration::from_millis(250)) {
                return true;
            }
            if !(self.alive)() {
                return false;
            }
        }
        false
    }

    /// Waits for a console line that `matches` accepts.
    fn line(
        &mut self,
        step: &'static str,
        timeout: Duration,
        buffered_ok: bool,
        mut matches: impl FnMut(&str) -> bool,
    ) -> Result<String, Failure> {
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(fail(
                    step,
                    format!("nothing came within {}s", timeout.as_secs_f32()),
                ));
            }
            match self
                .client
                .recv_timeout(left.min(Duration::from_millis(250)))
            {
                Some(Event::Line { text, buffered }) => {
                    if (buffered_ok || !buffered) && matches(&text) {
                        return Ok(text);
                    }
                }
                Some(_) => {}
                None => {
                    if !(self.alive)() {
                        return Err(fail(step, "the game exited"));
                    }
                }
            }
        }
    }

    /// Waits for a tagged line of our protocol that `matches` accepts. A
    /// tagged line of another protocol version fails the step at once.
    fn tagged(
        &mut self,
        step: &'static str,
        timeout: Duration,
        mut matches: impl FnMut(&Tagged) -> bool,
    ) -> Result<Tagged, Failure> {
        let mut wrong_version = None;
        let mut found = None;
        let result = self.line(step, timeout, false, |l| {
            let Some(m) = protocol::parse(l) else {
                return false;
            };
            if m.protocol != protocol::PROTOCOL {
                wrong_version = Some(m.protocol);
                return true;
            }
            if matches(&m) {
                found = Some(m);
                return true;
            }
            false
        });
        result?;
        if let Some(v) = wrong_version {
            return Err(fail(
                step,
                format!(
                    "the addon speaks protocol {v}, this tool speaks {}; reinstall the addon from this repo",
                    protocol::PROTOCOL
                ),
            ));
        }
        Ok(found.expect("matched line was kept"))
    }
}
