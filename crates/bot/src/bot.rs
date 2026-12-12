//! One fake player in a session: joins, plays a [`Pattern`] with its head
//! and hands 30 times a second, and keeps the poses it receives.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use hlamp_app::ADDON_VERSION;
use hlamp_net::{Client, ClientEvent, Pose, Transport};

use crate::pattern::{center_for, Pattern};

/// How often a bot sends its pose (the rate the addon reports a real
/// player's, HM-12).
pub const SEND_INTERVAL: Duration = Duration::from_micros(1_000_000 / 30);

/// How long a bot waits for the host player's pose to stand in front of
/// before it plays its pattern around the world origin instead.
pub const ANCHOR_WAIT: Duration = Duration::from_secs(5);

/// What a bot has received from one other player.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub name: String,
    /// Poses received.
    pub poses: u64,
    pub last: Option<Pose>,
}

/// One fake player.
pub struct Bot<T: Transport> {
    name: String,
    client: Client<T>,
    /// The chosen pattern; `None` picks one by slot once welcomed.
    chosen: Option<Pattern>,
    anchor: Option<[f32; 3]>,
    welcomed_at: Option<Instant>,
    /// When the pattern's clock read 0 (moves on while frozen).
    start: Option<Instant>,
    /// Frozen at this many seconds into the pattern.
    frozen: Option<f32>,
    next_send: Instant,
    sent: u64,
    last_sent: Option<Pose>,
    seen: BTreeMap<u8, Seen>,
    ended: Option<String>,
}

impl<T: Transport> Bot<T> {
    /// A bot called `name` on `transport` (connected to the host). It plays
    /// `pattern`, or with `None` the one [`Pattern::for_slot`] gives.
    pub fn new(transport: T, name: &str, pattern: Option<Pattern>) -> Bot<T> {
        Bot {
            name: name.to_string(),
            client: Client::new(transport, name, ADDON_VERSION),
            chosen: pattern,
            anchor: None,
            welcomed_at: None,
            start: None,
            frozen: None,
            next_send: Instant::now(),
            sent: 0,
            last_sent: None,
            seen: BTreeMap::new(),
            ended: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn slot(&self) -> Option<u8> {
        self.client.slot()
    }

    /// The pattern it plays (known once it has a slot, or chosen).
    pub fn pattern(&self) -> Option<Pattern> {
        self.chosen.or_else(|| self.slot().map(Pattern::for_slot))
    }

    /// Plays the pattern in front of this point instead of the host
    /// player's head. Call before it starts moving.
    pub fn set_anchor(&mut self, at: [f32; 3]) {
        self.anchor = Some(at);
    }

    /// The point its place is worked out from.
    pub fn anchor(&self) -> Option<[f32; 3]> {
        self.anchor
    }

    /// The middle of its pattern, once it has a slot and an anchor.
    pub fn center(&self) -> Option<[f32; 3]> {
        Some(center_for(self.anchor?, self.slot()?))
    }

    /// Moving (or frozen) once it has a slot and an anchor.
    pub fn is_playing(&self) -> bool {
        self.start.is_some()
    }

    /// Why it stopped (refused, or the host went away).
    pub fn ended(&self) -> Option<&str> {
        self.ended.as_deref()
    }

    /// Poses sent so far.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    pub fn last_sent(&self) -> Option<Pose> {
        self.last_sent
    }

    /// What it has received, by the sender's slot.
    pub fn seen(&self) -> &BTreeMap<u8, Seen> {
        &self.seen
    }

    /// The newest pose of the host player (slot 0).
    pub fn host_pose(&self) -> Option<Pose> {
        self.seen.get(&0).and_then(|s| s.last)
    }

    /// Seconds into the pattern at `at`.
    pub fn clock(&self, at: Instant) -> Option<f32> {
        if let Some(t) = self.frozen {
            return Some(t);
        }
        let start = self.start?;
        Some(if at >= start {
            (at - start).as_secs_f32()
        } else {
            -(start - at).as_secs_f32()
        })
    }

    /// Where its pattern puts it at `at` (what it sends then).
    pub fn pose_at(&self, at: Instant) -> Option<Pose> {
        Some(self.pattern()?.pose(self.center()?, self.clock(at)?))
    }

    /// Stops moving: it keeps sending the pose it has now.
    pub fn freeze(&mut self, now: Instant) {
        if self.frozen.is_none() {
            self.frozen = self.clock(now);
        }
    }

    /// Moves on from where it froze.
    pub fn unfreeze(&mut self, now: Instant) {
        if let Some(t) = self.frozen.take() {
            self.start = Some(now - Duration::from_secs_f32(t.max(0.0)));
        }
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen.is_some()
    }

    /// Leaves the session.
    pub fn leave(&mut self) {
        self.client.leave();
        self.ended.get_or_insert_with(|| "left".to_string());
    }

    /// Reads the session (waiting up to `wait`) and sends its pose when one
    /// is due. Returns what happened, as lines for a log.
    pub fn step(&mut self, wait: Duration, now: Instant) -> Vec<String> {
        let mut log = Vec::new();
        if self.ended.is_some() {
            return log;
        }
        for ev in self.client.pump(wait) {
            match ev {
                ClientEvent::Welcomed { slot, .. } => {
                    self.welcomed_at = Some(now);
                    let pattern = self.chosen.unwrap_or(Pattern::for_slot(slot));
                    log.push(format!(
                        "{} joined as slot {slot}, playing {pattern}",
                        self.name
                    ));
                }
                ClientEvent::Joined { slot, name } => {
                    self.seen.insert(
                        slot,
                        Seen {
                            name,
                            poses: 0,
                            last: None,
                        },
                    );
                }
                ClientEvent::Left { slot } => {
                    self.seen.remove(&slot);
                }
                ClientEvent::Pose { slot, pose } => {
                    if let Some(s) = self.seen.get_mut(&slot) {
                        s.poses += 1;
                        s.last = Some(pose);
                    }
                    if slot == 0 && self.anchor.is_none() {
                        self.anchor = Some(pose.head.pos);
                    }
                }
                // Bots have no game: the world messages are not for them.
                ClientEvent::Map(_)
                | ClientEvent::WorldListed
                | ClientEvent::State { .. }
                | ClientEvent::Restate { .. }
                | ClientEvent::Digest(_)
                | ClientEvent::Motion { .. }
                | ClientEvent::Checkpoint(_)
                | ClientEvent::Hurt { .. }
                | ClientEvent::Act { .. }
                | ClientEvent::Resin(_)
                | ClientEvent::LevelChange { .. }
                | ClientEvent::LevelWait { .. } => {}
                ClientEvent::Refused(reason) => {
                    log.push(format!("{} was turned away: {reason}", self.name));
                    self.ended = Some(format!("refused: {reason}"));
                }
                ClientEvent::Disconnected => {
                    log.push(format!("{} lost the host", self.name));
                    self.ended = Some("the connection to the host is gone".to_string());
                }
                ClientEvent::ProtocolError(e) => {
                    log.push(format!("{}: session error: {e}", self.name))
                }
            }
        }
        if self.ended.is_some() || self.slot().is_none() {
            return log;
        }
        if self.anchor.is_none() {
            if self
                .welcomed_at
                .is_some_and(|w| now.duration_since(w) >= ANCHOR_WAIT)
            {
                log.push(format!(
                    "{}: no pose from the host player in {}s; playing around the world origin",
                    self.name,
                    ANCHOR_WAIT.as_secs()
                ));
                self.anchor = Some([0.0; 3]);
            } else {
                return log;
            }
        }
        if self.start.is_none() {
            self.start = Some(now);
            self.next_send = now;
        }
        if now >= self.next_send {
            if let Some(pose) = self.pose_at(now) {
                self.client.send_pose(pose);
                self.sent += 1;
                self.last_sent = Some(pose);
            }
            // Keep the beat without bunching up after a slow step.
            self.next_send += SEND_INTERVAL;
            if self.next_send < now {
                self.next_send = now + SEND_INTERVAL;
            }
        }
        log
    }
}
