//! The one-game bot check: the `hlamp` app hosts a session for one running
//! game, bots join it in stages (1 bot, then 9: 2 players, then 10, by
//! default), and the addon's dump must show every avatar following its bot.
//!
//! The game takes one console client at a time and the app is it, so the
//! check reads the game through the app ([`App::tap_console`]) and sends
//! `hlamp_dump` through it ([`App::command`]).
//!
//! For each stage, with every bot moving:
//! 1. every bot gets a slot, the app draws an avatar for it, and every bot
//!    receives the host player's pose (the same head as the game's `POSE`
//!    line);
//! 2. [`FOLLOW_DUMPS`] times, a second apart, the dump must show each
//!    avatar's head and hands within [`FOLLOW_TOLERANCE`] of where its bot's
//!    pattern was at one moment in the last [`FOLLOW_WINDOW`] (the avatar
//!    trails its bot a little: network, the 30-a-second writes, smoothing);
//! 3. the app's console writes over that time are counted (commands and
//!    packets a second) and the game must not drop any;
//! 4. every bot freezes; after [`check::SETTLE`] each avatar must be exactly
//!    at its bot's last pose (the HM-15 tolerances), then they move on;
//! 5. every bot must have received poses from every other player.
//!
//! At the end the bots leave and the dump must be empty.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hlamp_app::{App, GameState};
use hlamp_check::check::{self, Failure, AVATAR_FAIL_ON};
use hlamp_check::protocol::{self, Avatar, LocalPose};
use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::{Conditions, Pose};

use crate::bot::Bot;
use crate::pattern::distance;

/// How far (game units) a moving avatar's parts may be from its bot's
/// pattern at the best-matching recent moment.
pub const FOLLOW_TOLERANCE: f32 = 4.0;

/// How far back the matching moment may be, before the dump was sent.
pub const FOLLOW_WINDOW: Duration = Duration::from_millis(1000);

/// Dumps per stage while the bots move, a second apart.
pub const FOLLOW_DUMPS: usize = 3;

/// How close (game units) the host player's head that bots receive must be
/// to the game's `POSE` line.
pub const HOST_POSE_TOLERANCE: f32 = 0.1;

/// How the check runs.
#[derive(Clone, Debug)]
pub struct Options {
    /// The map the app loads with the addon.
    pub map: String,
    /// Bots in the session at each stage, growing: `[1, 9]` checks 2
    /// players, then 10.
    pub stages: Vec<usize>,
    /// Until the app has the addon running in the map (game start included).
    pub load: Duration,
    /// For each answer: bots joining, a dump.
    pub reply: Duration,
    /// How long to wait after the addon starts before the first bots join.
    /// 0 by default: the addon itself holds avatars added in its first
    /// second until its models have loaded (HM-22), as a real client adds
    /// every avatar right after the addon starts.
    pub join_after: Duration,
    /// Network conditions for the bots' end of each connection (the app's
    /// end is set where its transport is made): `--net bad`.
    pub net: Conditions,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            map: "a1_intro_world".into(),
            stages: vec![1, 9],
            load: Duration::from_secs(300),
            reply: Duration::from_secs(15),
            join_after: Duration::ZERO,
            net: Conditions::none(),
        }
    }
}

/// What one stage saw.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// Players in the session (the host and its bots).
    pub players: usize,
    /// The largest distance of a moving avatar from its bot's pattern.
    pub worst_follow: f32,
    /// The largest distance of a frozen avatar from its bot's last pose.
    pub worst_still: f32,
    /// The largest distance of the host head bots received from the game's.
    pub host_pose_error: f32,
    /// The app's console writes while every bot moved.
    pub commands_per_sec: f32,
    pub packets_per_sec: f32,
    /// Lines from the game saying it dropped commands (fails the stage).
    pub dropped: u64,
    /// Fewest poses any bot received from any other player.
    pub fewest_received: u64,
}

impl Stage {
    pub fn describe(&self) -> String {
        format!(
            "{} players: avatars followed within {:.2} units, still within {:.2}; \
             host pose reached every bot (within {:.2}); {:.0} commands/s in {:.0} packets/s, \
             {} dropped; every bot got at least {} poses from each other player",
            self.players,
            self.worst_follow,
            self.worst_still,
            self.host_pose_error,
            self.commands_per_sec,
            self.packets_per_sec,
            self.dropped,
            self.fewest_received
        )
    }
}

fn fail(step: &'static str, reason: impl Into<String>) -> Failure {
    Failure {
        step,
        reason: reason.into(),
    }
}

/// The app, its bots and the console lines the app passed on.
struct Rig<'a> {
    app: &'a mut App<LocalHost>,
    host: std::net::SocketAddr,
    bots: Vec<Bot<LocalClient>>,
    lines: Arc<Mutex<Vec<String>>>,
    progress: &'a mut dyn FnMut(&str),
    alive: &'a mut dyn FnMut() -> bool,
    next_name: usize,
    net: Conditions,
}

impl Rig<'_> {
    /// Runs the app and the bots for `time`. Fails on a Lua error, a model
    /// that isn't loaded, a bot that lost the host, or the game closing.
    fn run(&mut self, step: &'static str, time: Duration) -> Result<(), Failure> {
        let until = Instant::now() + time;
        loop {
            self.once(step)?;
            if Instant::now() >= until {
                return Ok(());
            }
        }
    }

    fn once(&mut self, step: &'static str) -> Result<(), Failure> {
        self.app.step(Duration::from_millis(1));
        let now = Instant::now();
        for b in &mut self.bots {
            for line in b.step(Duration::ZERO, now) {
                (self.progress)(&line);
            }
            if let Some(why) = b.ended() {
                return Err(fail(step, format!("{}: {why}", b.name())));
            }
        }
        if !(self.alive)() {
            return Err(fail(step, "the game closed"));
        }
        let lines = self.lines.lock().unwrap();
        if let Some(bad) = lines.iter().find(|l| {
            AVATAR_FAIL_ON
                .iter()
                .filter(|f| !f.starts_with("Command"))
                .any(|f| l.contains(f))
        }) {
            return Err(fail(step, format!("the game said: {}", bad.trim())));
        }
        Ok(())
    }

    /// Runs until `done` says so, or fails after `timeout` with `why`.
    fn until(
        &mut self,
        step: &'static str,
        timeout: Duration,
        why: &dyn Fn(&Rig) -> String,
        done: &dyn Fn(&Rig) -> bool,
    ) -> Result<(), Failure> {
        let until = Instant::now() + timeout;
        while !done(self) {
            if Instant::now() >= until {
                return Err(fail(step, why(self)));
            }
            self.once(step)?;
        }
        Ok(())
    }

    fn take_lines(&self) -> Vec<String> {
        std::mem::take(&mut *self.lines.lock().unwrap())
    }

    /// Sends `hlamp_dump` through the app and reads its answer. Returns the
    /// avatars, when it was sent and when the answer was read.
    fn dump(
        &mut self,
        step: &'static str,
        timeout: Duration,
    ) -> Result<(Vec<Avatar>, Instant, Instant), Failure> {
        self.take_lines();
        let sent = Instant::now();
        self.app.command("hlamp_dump");
        let until = sent + timeout;
        let mut avatars = Vec::new();
        loop {
            self.once(step)?;
            for line in self.take_lines() {
                let Some(t) = protocol::parse(&line) else {
                    continue;
                };
                if t.is("AVATAR") {
                    avatars.push(Avatar::from_tagged(&t).map_err(|e| fail(step, e))?);
                } else if t.is("DUMP") {
                    let count: usize = t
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
                    return Ok((avatars, sent, Instant::now()));
                }
            }
            if Instant::now() >= until {
                return Err(fail(step, "no answer to hlamp_dump"));
            }
        }
    }

    fn add_bots(&mut self, count: usize) -> Result<(), Failure> {
        for _ in 0..count {
            self.next_name += 1;
            let name = format!("bot_{}", self.next_name);
            let t = LocalClient::connect_with(self.host, self.net.for_end(self.next_name as u64))
                .map_err(|e| fail("bots join", format!("{name} can't reach the app: {e}")))?;
            self.bots.push(Bot::new(t, &name, None));
        }
        Ok(())
    }
}

fn as_pose(a: &Avatar) -> Option<Pose> {
    Some(Pose {
        seq: 0,
        head: a.head?,
        left: a.left,
        right: a.right,
        ..Default::default()
    })
}

/// Runs the check on `app` (hosting on `host`, its console on the game).
/// `progress` gets a line per step; `alive` says whether the game still runs.
pub fn run(
    app: &mut App<LocalHost>,
    host: std::net::SocketAddr,
    opts: &Options,
    progress: &mut dyn FnMut(&str),
    alive: &mut dyn FnMut() -> bool,
) -> Result<Vec<Stage>, Failure> {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let tap = lines.clone();
    app.tap_console(Box::new(move |l: &str| {
        tap.lock().unwrap().push(l.to_string())
    }));
    let mut rig = Rig {
        app,
        host,
        bots: Vec::new(),
        lines,
        progress,
        alive,
        next_name: 0,
        net: opts.net,
    };

    // The app loads the map with the addon.
    let map = opts.map.clone();
    rig.until(
        "load the map",
        opts.load,
        &|r| {
            format!(
                "the app did not get the addon running in the map (it is {:?})",
                r.app.state()
            )
        },
        &|r| *r.app.state() == GameState::Running(map.clone()),
    )?;
    (rig.progress)(&format!("the app has the addon running in {}", opts.map));
    rig.run("load the map", opts.join_after)?;

    let mut stages = Vec::new();
    for &want in &opts.stages {
        let count = want.saturating_sub(rig.bots.len());
        if count == 0 {
            return Err(fail(
                "bots join",
                format!("stage of {want} bots: the counts must grow"),
            ));
        }
        stages.push(stage(&mut rig, count, opts)?);
    }

    // Everyone leaves.
    for b in &mut rig.bots {
        b.leave();
    }
    let gone: Vec<Bot<LocalClient>> = std::mem::take(&mut rig.bots);
    rig.until(
        "bots leave",
        opts.reply,
        &|r| {
            format!(
                "the app still draws slots {:?}",
                r.app.avatars().keys().collect::<Vec<_>>()
            )
        },
        &|r| r.app.avatars().is_empty(),
    )?;
    rig.run("bots leave", Duration::from_millis(300))?;
    let (left, _, _) = rig.dump("bots leave", opts.reply)?;
    if !left.is_empty() {
        let slots: Vec<u8> = left.iter().map(|a| a.slot).collect();
        return Err(fail(
            "bots leave",
            format!("after the bots left the dump still has slots {slots:?}"),
        ));
    }
    (rig.progress)(&format!(
        "all {} bots left and their avatars are gone",
        gone.len()
    ));
    Ok(stages)
}

fn stage(rig: &mut Rig, count: usize, opts: &Options) -> Result<Stage, Failure> {
    let first = rig.bots.len();
    rig.add_bots(count)?;
    let total = rig.bots.len();
    let players = total + 1;
    (rig.progress)(&format!("{count} bot(s) joining: {players} players in all"));

    // 1. Slots, avatars, and the host player's pose at every bot.
    rig.until(
        "bots join",
        opts.reply,
        &|r| {
            let waiting: Vec<String> = r
                .bots
                .iter()
                .filter(|b| {
                    !b.is_playing()
                        || b.host_pose().is_none()
                        || !b.slot().is_some_and(|s| r.app.avatars().contains_key(&s))
                })
                .map(|b| b.name().to_string())
                .collect();
            format!("still waiting for {waiting:?} to get a slot, an avatar and the host's pose")
        },
        &|r| {
            r.bots.iter().all(|b| {
                b.is_playing()
                    && b.host_pose().is_some()
                    && b.slot().is_some_and(|s| r.app.avatars().contains_key(&s))
            })
        },
    )?;
    for b in &rig.bots[first..] {
        (rig.progress)(&format!(
            "{} has slot {} and plays {}",
            b.name(),
            b.slot().unwrap_or(0),
            b.pattern().map(|p| p.name()).unwrap_or("?")
        ));
    }

    // The game's own POSE line against what the bots got for slot 0.
    rig.take_lines();
    let mut local = None;
    let until = Instant::now() + opts.reply;
    while local.is_none() {
        rig.once("host pose")?;
        for line in rig.take_lines() {
            if let Some(t) = protocol::parse(&line).filter(|t| t.is("POSE")) {
                local = Some(LocalPose::from_tagged(&t).map_err(|e| fail("host pose", e))?);
            }
        }
        if Instant::now() >= until {
            return Err(fail("host pose", "the game printed no POSE line"));
        }
    }
    let local = local.expect("loop ends with a pose");
    rig.run("host pose", Duration::from_millis(200))?;
    let mut host_error = 0.0f32;
    for b in &rig.bots {
        let got = b.host_pose().expect("checked above");
        let d = distance(
            &Pose {
                left: None,
                right: None,
                ..got
            },
            &Pose {
                left: None,
                right: None,
                ..local.pose
            },
        );
        if d > HOST_POSE_TOLERANCE {
            return Err(fail(
                "host pose",
                format!(
                    "{} has the host's head at {} but the game says {}",
                    b.name(),
                    protocol::format_transform(Some(&got.head)),
                    protocol::format_transform(Some(&local.pose.head))
                ),
            ));
        }
        host_error = host_error.max(d);
    }
    (rig.progress)(&format!(
        "every bot has the host player's pose (head at {})",
        protocol::format_transform(Some(&local.pose.head))
    ));

    // 2 and 3. Moving avatars follow their bots; count the console writes.
    rig.run("follow", Duration::from_millis(500))?;
    rig.app.reset_stats();
    let measured = Instant::now();
    let mut worst_follow = 0.0f32;
    for _ in 0..FOLLOW_DUMPS {
        rig.run("follow", Duration::from_secs(1))?;
        let (avatars, sent, got) = rig.dump("follow", opts.reply)?;
        if avatars.len() != total {
            return Err(fail(
                "follow",
                format!("{} avatars dumped, expected {total}", avatars.len()),
            ));
        }
        for b in &rig.bots {
            let slot = b.slot().expect("joined");
            let a = avatars.iter().find(|a| a.slot == slot).ok_or_else(|| {
                fail(
                    "follow",
                    format!("slot {slot} ({}) is missing from the dump", b.name()),
                )
            })?;
            if !a.ok {
                return Err(fail(
                    "follow",
                    format!("slot {slot} lost some of its props"),
                ));
            }
            let pose =
                as_pose(a).ok_or_else(|| fail("follow", format!("slot {slot} has no pose yet")))?;
            let (best, _) = best_match(b, &pose, sent - FOLLOW_WINDOW, got);
            if best > FOLLOW_TOLERANCE {
                return Err(fail(
                    "follow",
                    format!(
                        "slot {slot} ({}, {}) is {best:.2} units from its bot's pattern at best \
                         (head drawn at {})",
                        b.name(),
                        b.pattern().map(|p| p.name()).unwrap_or("?"),
                        protocol::format_transform(a.head.as_ref())
                    ),
                ));
            }
            worst_follow = worst_follow.max(best);
        }
    }
    let secs = measured.elapsed().as_secs_f32();
    let stats = rig.app.stats();
    let commands_per_sec = stats.commands as f32 / secs;
    let packets_per_sec = stats.packets as f32 / secs;
    (rig.progress)(&format!(
        "{total} avatars followed their bots in {FOLLOW_DUMPS} dumps (within {worst_follow:.2} units); \
         the app wrote {commands_per_sec:.0} commands/s in {packets_per_sec:.0} packets/s, {} dropped",
        stats.dropped
    ));
    if stats.dropped > 0 {
        return Err(fail(
            "follow",
            format!(
                "the game dropped commands {} time(s) with {players} players",
                stats.dropped
            ),
        ));
    }

    // 4. Frozen bots: the avatars settle on their last pose.
    let now = Instant::now();
    for b in &mut rig.bots {
        b.freeze(now);
    }
    rig.run("still", Duration::from_millis(300) + check::SETTLE)?;
    let (avatars, _, _) = rig.dump("still", opts.reply)?;
    let mut worst_still = 0.0f32;
    for b in &rig.bots {
        let slot = b.slot().expect("joined");
        let want = b.last_sent().expect("playing");
        let a = avatars
            .iter()
            .find(|a| a.slot == slot)
            .ok_or_else(|| fail("still", format!("slot {slot} is missing from the dump")))?;
        worst_still = worst_still.max(check::compare(&want, a).map_err(|e| fail("still", e))?);
    }
    let now = Instant::now();
    for b in &mut rig.bots {
        b.unfreeze(now);
    }
    (rig.progress)(&format!(
        "with the bots standing still every avatar is at its bot's pose (within {worst_still:.2} units)"
    ));

    // 5. Every bot heard from every other player.
    let mut fewest = u64::MAX;
    let slots: Vec<u8> = rig.bots.iter().filter_map(|b| b.slot()).collect();
    for b in &rig.bots {
        let me = b.slot().expect("joined");
        for s in std::iter::once(0)
            .chain(slots.iter().copied())
            .filter(|s| *s != me)
        {
            let n = b.seen().get(&s).map_or(0, |x| x.poses);
            if n == 0 {
                return Err(fail(
                    "poses between players",
                    format!("{} has no pose from slot {s}", b.name()),
                ));
            }
            fewest = fewest.min(n);
        }
    }

    let st = Stage {
        players,
        worst_follow,
        worst_still,
        host_pose_error: host_error,
        commands_per_sec,
        packets_per_sec,
        dropped: stats.dropped,
        fewest_received: if fewest == u64::MAX { 0 } else { fewest },
    };
    (rig.progress)(&format!("stage passed: {}", st.describe()));
    Ok(st)
}

/// The closest the drawn `pose` comes to `bot`'s pattern between `from` and
/// `to` (every 5 ms): (distance, moment).
pub fn best_match<T: hlamp_net::Transport>(
    bot: &Bot<T>,
    pose: &Pose,
    from: Instant,
    to: Instant,
) -> (f32, Instant) {
    let mut best = (f32::INFINITY, from);
    let mut at = from;
    while at <= to {
        if let Some(p) = bot.pose_at(at) {
            let d = distance(&p, pose);
            if d < best.0 {
                best = (d, at);
            }
        }
        at += Duration::from_millis(5);
    }
    best
}
