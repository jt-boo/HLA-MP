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
//!    which prints `HLAMP 3 HELLO version=... map=...`;
//! 4. `hlamp_ping <id>` must answer `HLAMP 3 PONG id=<id> map=<map>`.
//!
//! [`avatars`] then runs in the same game: the local player's `POSE` lines,
//! adding two avatars, moving them with `hlamp_pose`, reading where they are
//! with `hlamp_dump`, and removing one.

use std::fmt;
use std::time::{Duration, Instant};

use vconsole::{Client, Event};

use hlamp_net::{Pose, Transform};

use crate::addon::NAME;
use crate::protocol::{self, Avatar, LocalPose, Tagged};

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
    let mut wait = Waiter::new(client, alive, &[]);

    wait.connected(t.connect)?;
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
    /// Console output that fails the step it shows up in.
    fail_on: &'a [&'a str],
    /// Why the console link last ended or could not be made, so a step that
    /// times out can say so instead of only "nothing came" (P-6-F-13).
    dropped: Option<String>,
    /// The link came back after `dropped`.
    came_back: bool,
}

impl<'a> Waiter<'a> {
    fn new(
        client: &'a Client,
        alive: &'a mut dyn FnMut() -> bool,
        fail_on: &'a [&'a str],
    ) -> Waiter<'a> {
        Waiter {
            client,
            alive,
            fail_on,
            dropped: None,
            came_back: false,
        }
    }

    /// Keeps what a connection event says about the link.
    fn note(&mut self, event: &Event) {
        match event {
            Event::Disconnected { reason } => {
                self.dropped = Some(reason.clone());
                self.came_back = false;
            }
            Event::Connected if self.dropped.is_some() => self.came_back = true,
            _ => {}
        }
    }

    /// What to add to a failure about the link dropping, or "".
    fn link_note(&self) -> String {
        match &self.dropped {
            None => String::new(),
            Some(r) if self.came_back => {
                format!("; the console link dropped ({r}) and reconnected")
            }
            Some(r) => format!("; the console link dropped: {r}"),
        }
    }

    /// Waits until the game's console answers. Fails at once, saying so,
    /// when `alive` says the game has exited, rather than as a timeout.
    fn connected(&mut self, timeout: Duration) -> Result<(), Failure> {
        let start = Instant::now();
        let end = start + timeout;
        loop {
            if self.client.is_connected() {
                break;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let last = match &self.dropped {
                    Some(r) => format!(" (last attempt: {r})"),
                    None => String::new(),
                };
                return Err(fail(
                    "connect",
                    format!(
                        "the game's console did not answer within {}s{last}",
                        timeout.as_secs()
                    ),
                ));
            }
            match self
                .client
                .recv_timeout(left.min(Duration::from_millis(250)))
            {
                Some(Event::Connected) => break,
                Some(e) => self.note(&e),
                None => {}
            }
            if !(self.alive)() {
                return Err(fail(
                    "connect",
                    format!(
                        "the game exited before its console answered (after {:.1}s)",
                        start.elapsed().as_secs_f32()
                    ),
                ));
            }
        }
        // Failed attempts while the game was starting are not news.
        self.dropped = None;
        self.came_back = false;
        Ok(())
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
                    format!(
                        "nothing came within {}s{}",
                        timeout.as_secs_f32(),
                        self.link_note()
                    ),
                ));
            }
            match self
                .client
                .recv_timeout(left.min(Duration::from_millis(250)))
            {
                Some(Event::Line { text, buffered }) => {
                    if !buffered {
                        if let Some(bad) = self.fail_on.iter().find(|b| text.contains(*b)) {
                            return Err(fail(
                                step,
                                format!("the game printed `{bad}`: {}", text.trim()),
                            ));
                        }
                    }
                    if (buffered_ok || !buffered) && matches(&text) {
                        return Ok(text);
                    }
                }
                Some(e) => self.note(&e),
                None => {
                    if !(self.alive)() {
                        return Err(fail(step, format!("the game exited{}", self.link_note())));
                    }
                }
            }
        }
    }

    /// Lets `time` pass, failing if the game prints a `fail_on` line, an
    /// addon `ERROR` or `POSE_BAD`, or exits.
    fn quiet_for(&mut self, step: &'static str, time: Duration) -> Result<(), Failure> {
        match self.tagged(step, time, |_| false) {
            Err(f) if f.reason.starts_with("nothing came within") => Ok(()),
            Err(f) => Err(f),
            Ok(_) => Ok(()),
        }
    }

    /// Waits for a tagged line of our protocol that `matches` accepts. A
    /// tagged line of another protocol version, or the addon's `ERROR` or
    /// `POSE_BAD`, fails the step at once.
    fn tagged(
        &mut self,
        step: &'static str,
        timeout: Duration,
        mut matches: impl FnMut(&Tagged) -> bool,
    ) -> Result<Tagged, Failure> {
        let mut wrong_version = None;
        let mut addon_error = None;
        let mut found = None;
        let result = self.line(step, timeout, false, |l| {
            let Some(m) = protocol::parse(l) else {
                return false;
            };
            if m.protocol != protocol::PROTOCOL {
                wrong_version = Some(m.protocol);
                return true;
            }
            if m.tag == "ERROR" || m.tag == "POSE_BAD" {
                addon_error = Some(l.trim().to_string());
                return true;
            }
            if matches(&m) {
                found = Some(m);
                return true;
            }
            false
        });
        result?;
        if let Some(line) = addon_error {
            return Err(fail(step, format!("the addon reported a problem: {line}")));
        }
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

/// What a passing avatar check saw.
#[derive(Clone, Debug, PartialEq)]
pub struct AvatarReport {
    /// The first local POSE line read.
    pub local: LocalPose,
    /// Pose updates sent to the two avatars.
    pub updates: usize,
    /// The largest distance, in game units, between where an avatar part
    /// was asked to be and where the dump found it.
    pub worst_error: f32,
}

/// Console output that fails the avatar check: a model the map has not
/// loaded, a command the console dropped, or a Lua error.
pub const AVATAR_FAIL_ON: &[&str] = &[
    "is not loaded",
    "Command too long",
    "Command buffer full",
    "attempt to ",
];

/// How close a dumped avatar must be to its last pose once smoothing has
/// settled: game units for positions, degrees for angles.
pub const POS_TOLERANCE: f32 = 0.5;
pub const ANG_TOLERANCE: f32 = 1.0;

/// How long the avatars get to settle after the last update.
pub const SETTLE: Duration = Duration::from_millis(600);

/// Updates sent while moving the avatars, 30 a second as the app will.
pub const UPDATES: usize = 15;
const UPDATE_GAP: Duration = Duration::from_millis(33);

/// Where the check puts avatar `slot` at update `step` (of [`UPDATES`]):
/// in front of the local player, walking sideways and turning.
pub fn test_pose(origin: [f32; 3], slot: u8, step: usize, hands: bool) -> Pose {
    let s = step as f32;
    let off = slot as f32 * 40.0;
    let at = |dx: f32, dy: f32, dz: f32, yaw: f32| Transform {
        pos: [
            origin[0] + 60.0 + dx,
            origin[1] + off + dy + s * 2.0,
            origin[2] + dz,
        ],
        ang: [5.0, wrap(yaw + s * 6.0), 0.0],
    };
    Pose {
        seq: step as u32 + 1,
        head: at(0.0, 0.0, 0.0, 170.0),
        left: hands.then(|| at(5.0, -10.0, -20.0, 150.0)),
        right: hands.then(|| at(5.0, 10.0, -20.0, -170.0)),
        ..Default::default()
    }
}

fn wrap(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a <= -180.0 {
        a += 360.0;
    }
    a
}

/// How far a dumped part is from where it was sent: (distance, worst angle
/// difference). A part missing on one side only is `None`.
pub fn part_error(want: Option<&Transform>, got: Option<&Transform>) -> Option<(f32, f32)> {
    match (want, got) {
        (None, None) => Some((0.0, 0.0)),
        (Some(w), Some(g)) => {
            let d = (0..3)
                .map(|i| (w.pos[i] - g.pos[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            let a = (0..3)
                .map(|i| wrap(w.ang[i] - g.ang[i]).abs())
                .fold(0.0, f32::max);
            Some((d, a))
        }
        _ => None,
    }
}

/// Compares a dumped avatar with the pose it was sent. Returns the largest
/// distance, or why it is off.
pub fn compare(want: &Pose, got: &Avatar) -> Result<f32, String> {
    let mut worst = 0.0f32;
    for (part, w, g) in [
        ("head", Some(&want.head), got.head.as_ref()),
        ("left hand", want.left.as_ref(), got.left.as_ref()),
        ("right hand", want.right.as_ref(), got.right.as_ref()),
    ] {
        let Some((d, a)) = part_error(w, g) else {
            return Err(format!(
                "slot {} {part}: sent {}, dump says {}",
                got.slot,
                protocol::format_transform(w),
                protocol::format_transform(g)
            ));
        };
        if d > POS_TOLERANCE || a > ANG_TOLERANCE {
            return Err(format!(
                "slot {} {part} is {d:.2} units and {a:.2} degrees from its pose \
                 (sent {}, dump says {})",
                got.slot,
                protocol::format_transform(w),
                protocol::format_transform(g)
            ));
        }
        worst = worst.max(d);
    }
    Ok(worst)
}

/// The two avatars the check draws: slot 0 with hands, slot 2 without (a
/// player not in VR). A gap in the numbers, as after someone left.
pub const TEST_SLOTS: [(u8, &str, bool); 2] = [(0, "bot_a", true), (2, "bot_b", false)];

/// The avatar check, in a game where the addon is already running (after
/// [`run`]):
/// 1. a `POSE` line of the local player comes (without VR: `vr=0`, no hands);
/// 2. `hlamp_add` two slots, each answered with `SLOT ... state=added`;
/// 3. [`UPDATES`] pose updates for both, 30 a second, each one console
///    packet of `hlamp_pose` commands joined with `;`;
/// 4. after [`SETTLE`], `hlamp_dump` must show both avatars at their last
///    pose, within [`POS_TOLERANCE`] and [`ANG_TOLERANCE`];
/// 5. a [`GLIDE`]-unit step sent with a dump in the same packet must not
///    show the avatar there yet (it glides), and after [`SETTLE`] it is;
/// 6. `hlamp_remove` one slot; the next dump shows only the other.
pub fn avatars(
    client: &Client,
    t: &Timeouts,
    progress: &mut dyn FnMut(&str),
    alive: &mut dyn FnMut() -> bool,
) -> Result<AvatarReport, Failure> {
    let mut wait = Waiter::new(client, alive, AVATAR_FAIL_ON);

    // 1. The local player's pose.
    send(client, "local pose", "hlamp_rate 30")?;
    let pose_line = wait.tagged("local pose", t.reply, |m| m.tag == "POSE")?;
    let local = LocalPose::from_tagged(&pose_line).map_err(|e| fail("local pose", e))?;
    if local.vr {
        return Err(fail(
            "local pose",
            "the game says VR is on, but it was started without VR",
        ));
    }
    if local.pose.left.is_some() || local.pose.right.is_some() {
        return Err(fail("local pose", "hands were reported without VR"));
    }
    progress(&format!(
        "local pose line: head at {} (no VR, no hands)",
        protocol::format_transform(Some(&local.pose.head))
    ));

    // 2. Two avatars.
    for (slot, name, _) in TEST_SLOTS {
        send(client, "add avatars", &protocol::add_command(slot, name))?;
        let slot_text = slot.to_string();
        let m = wait.tagged("add avatars", t.reply, |m| {
            m.tag == "SLOT" && m.get("slot") == Some(slot_text.as_str())
        })?;
        if m.get("state") != Some("added") {
            return Err(fail(
                "add avatars",
                format!("slot {slot} came back {}", m.get("state").unwrap_or("?")),
            ));
        }
    }
    progress("added avatars in slots 0 and 2");

    // 3. Move them.
    let origin = local.pose.head.pos;
    let mut last = Vec::new();
    for step in 0..UPDATES {
        last = TEST_SLOTS
            .iter()
            .map(|&(slot, _, hands)| (slot, test_pose(origin, slot, step, hands)))
            .collect::<Vec<_>>();
        let packet = protocol::pose_commands(&last).join(";");
        send(client, "move avatars", &packet)?;
        std::thread::sleep(UPDATE_GAP);
    }
    // Let them settle; a problem printed meanwhile still fails the step.
    wait.quiet_for("move avatars", SETTLE)?;
    progress(&format!("sent {UPDATES} pose updates to both"));

    // 4. Where are they?
    let dumped = dump(&mut wait, client, "dump avatars", t.reply)?;
    let mut worst = 0.0f32;
    for (slot, want) in &last {
        let Some(got) = dumped.iter().find(|a| a.slot == *slot) else {
            return Err(fail(
                "dump avatars",
                format!("slot {slot} is missing from the dump"),
            ));
        };
        if !got.ok {
            return Err(fail(
                "dump avatars",
                format!("slot {slot} lost some of its props"),
            ));
        }
        worst = worst.max(compare(want, got).map_err(|e| fail("dump avatars", e))?);
    }
    if dumped.len() != TEST_SLOTS.len() {
        return Err(fail(
            "dump avatars",
            format!(
                "{} avatars dumped, expected {}",
                dumped.len(),
                TEST_SLOTS.len()
            ),
        ));
    }
    progress(&format!(
        "both avatars are where they were sent (within {worst:.2} units)"
    ));

    // 5. A jump within one frame: the avatar must glide, not jump. The pose
    //    and the dump go in one packet, so they run in the same frame.
    let (slot, _, _) = TEST_SLOTS[0];
    let from = last[0].1;
    let mut to = from;
    to.seq += 1;
    for part in [Some(&mut to.head), to.left.as_mut(), to.right.as_mut()]
        .into_iter()
        .flatten()
    {
        part.pos[0] += GLIDE;
    }
    let mut packet = protocol::pose_commands(&[(slot, to)]);
    packet.push("hlamp_dump".into());
    let mid = dump_sent(&mut wait, client, "smoothing", t.reply, &packet.join(";"))?;
    let head = mid
        .iter()
        .find(|a| a.slot == slot)
        .and_then(|a| a.head)
        .ok_or_else(|| fail("smoothing", format!("slot {slot} has no head in the dump")))?;
    let moved = head.pos[0] - from.head.pos[0];
    if moved > GLIDE - 1.0 {
        return Err(fail(
            "smoothing",
            format!("slot {slot} jumped {moved:.2} of {GLIDE} units at once; it should glide"),
        ));
    }
    wait.quiet_for("smoothing", SETTLE)?;
    let after = dump(&mut wait, client, "smoothing", t.reply)?;
    let got = after
        .iter()
        .find(|a| a.slot == slot)
        .ok_or_else(|| fail("smoothing", format!("slot {slot} is missing from the dump")))?;
    compare(&to, got).map_err(|e| fail("smoothing", e))?;
    progress(&format!(
        "a {GLIDE}-unit step glides: {moved:.2} units in the first frame, there after {} ms",
        SETTLE.as_millis()
    ));

    // 6. Remove one.
    let (gone, _, _) = TEST_SLOTS[1];
    send(client, "remove avatar", &protocol::remove_command(gone))?;
    let gone_text = gone.to_string();
    let m = wait.tagged("remove avatar", t.reply, |m| {
        m.tag == "SLOT" && m.get("slot") == Some(gone_text.as_str())
    })?;
    if m.get("state") != Some("removed") {
        return Err(fail(
            "remove avatar",
            format!("slot {gone} came back {}", m.get("state").unwrap_or("?")),
        ));
    }
    let left = dump(&mut wait, client, "remove avatar", t.reply)?;
    let slots: Vec<u8> = left.iter().map(|a| a.slot).collect();
    if slots != [TEST_SLOTS[0].0] {
        return Err(fail(
            "remove avatar",
            format!("after removing slot {gone} the dump has slots {slots:?}"),
        ));
    }
    progress(&format!(
        "removed slot {gone}; slot {} is still there",
        TEST_SLOTS[0].0
    ));

    Ok(AvatarReport {
        local,
        updates: UPDATES,
        worst_error: worst,
    })
}

/// How far the smoothing step moves an avatar, in game units (under the
/// addon's 256-unit snap distance).
pub const GLIDE: f32 = 100.0;

/// Sends `hlamp_dump` and reads the AVATAR lines up to its DUMP line.
fn dump(
    wait: &mut Waiter,
    client: &Client,
    step: &'static str,
    timeout: Duration,
) -> Result<Vec<Avatar>, Failure> {
    dump_sent(wait, client, step, timeout, "hlamp_dump")
}

/// Sends `packet` (which ends with `hlamp_dump`) and reads the dump.
fn dump_sent(
    wait: &mut Waiter,
    client: &Client,
    step: &'static str,
    timeout: Duration,
    packet: &str,
) -> Result<Vec<Avatar>, Failure> {
    send(client, step, packet)?;
    let mut avatars = Vec::new();
    let mut bad = None;
    let end = wait.tagged(step, timeout, |m| {
        if m.tag == "AVATAR" {
            match Avatar::from_tagged(m) {
                Ok(a) => avatars.push(a),
                Err(e) => bad = Some(e),
            }
        }
        m.tag == "DUMP"
    })?;
    if let Some(e) = bad {
        return Err(fail(step, e));
    }
    let count: usize = end
        .get("count")
        .and_then(|c| c.parse().ok())
        .unwrap_or(usize::MAX);
    if count != avatars.len() {
        return Err(fail(
            step,
            format!(
                "DUMP says {count} avatars but {} AVATAR lines came",
                avatars.len()
            ),
        ));
    }
    Ok(avatars)
}
