//! Session messages and their binary form.
//!
//! Every message is one transport packet: a tag byte, then its fields.
//! Numbers are little-endian; strings are a length byte then UTF-8 (at most
//! 255 bytes). A pose is 91 bytes at most (61 without fingers and a held
//! weapon). See `net/README.md` for the table.
//!
//! Protocol 3 adds the world messages ([`crate::world`]): the host's
//! load-time entity list, entity states, motion batches, a client's
//! requests and match summary, and checkpoints. Every one carries the map
//! generation (`gen`).

use std::fmt;

use crate::world::{
    Action, Checkpoint, EntState, Hold, Listed, MatchReport, Moving, QTransform, Resin, Shot, Spawn,
};

/// Session protocol version. A host refuses a hello carrying any other one.
/// Bump it whenever the encoding of any message changes.
pub const PROTOCOL: u16 = 20;

/// Slots 0..MAX_PLAYERS. Slot 0 is always the host's own player.
pub const MAX_PLAYERS: usize = 16;

/// Longest player name kept, in bytes (cut at a character boundary).
pub const MAX_NAME: usize = 32;

const T_HELLO: u8 = 1;
const T_WELCOME: u8 = 2;
const T_REFUSED: u8 = 3;
const T_JOINED: u8 = 4;
const T_LEFT: u8 = 5;
const T_POSE: u8 = 6;
const T_MAP: u8 = 7;
const T_BYE: u8 = 8;
const T_PING: u8 = 9;
const T_PONG: u8 = 10;
const T_PINGS: u8 = 11;
const T_WLIST: u8 = 12;
const T_WSTATE: u8 = 13;
const T_WMOTION: u8 = 14;
const T_WREQUEST: u8 = 15;
const T_WMATCH: u8 = 16;
const T_WCHECKPOINT: u8 = 17;
const T_WRESTATE: u8 = 18;
const T_WOWNMOTION: u8 = 19;
const T_WHURT: u8 = 20;
const T_LEVEL: u8 = 21;
const T_WDIGEST: u8 = 22;
const T_WDIGESTREPLY: u8 = 23;
const T_RESIN: u8 = 24;
const T_LOADED: u8 = 25;
const T_LEVELWAIT: u8 = 26;
const T_WACT: u8 = 27;

/// Most entities in one motion message, so it stays one unreliable packet
/// under Steam's 1,200-byte limit (32 bytes each: id, epoch, transform,
/// velocity, animation).
pub const MAX_MOTION: usize = 32;

/// Most entities in one part of the load-time list (each at most about 150
/// bytes, so a part stays well under the transports' limits).
pub const LIST_PART: usize = 200;

/// Most entities one digest reply names (HM-40): 4 bytes each, so a reply
/// stays well under the transports' limits.
pub const MAX_REPAIR_IDS: usize = 200;

/// A position (game units) and angles (degrees: pitch, yaw, roll).
///
/// Angles travel as 16 bits each (about 0.0055 degrees a step) and come back
/// in (-180, 180].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transform {
    pub pos: [f32; 3],
    pub ang: [f32; 3],
}

/// Which hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

/// How far one hand's fingers are closed (HM-357): thumb, index, middle,
/// ring and pinky, each 0 (open) to 255 (closed).
pub type Fingers = [u8; 5];

/// What a weapon in a player's hand is (HM-357), as [`Held::kind`].
pub mod held {
    /// The pistol (`hlvr_weapon_energygun`).
    pub const PISTOL: u8 = 1;
    /// The shotgun (`hlvr_weapon_shotgun`).
    pub const SHOTGUN: u8 = 2;
    /// The SMG (`hlvr_weapon_rapidfire`).
    pub const SMG: u8 = 3;
    /// The multitool (`hlvr_multitool`).
    pub const MULTITOOL: u8 = 4;
}

/// The weapon in a player's hand (HM-357): what it is, which hand holds it
/// and where it sits relative to that hand (the hand's own axes), so it
/// moves with the hand as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// A [`held`] code. Codes this build doesn't know travel unchanged; the
    /// addon draws nothing for them.
    pub kind: u8,
    pub hand: Hand,
    pub at: Transform,
}

/// One player's head and hands at one moment. Hands are `None` without VR.
/// `seq` grows with every pose a player sends, so an older pose arriving late
/// is ignored.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub seq: u32,
    pub head: Transform,
    pub left: Option<Transform>,
    pub right: Option<Transform>,
    /// Each hand's fingers (HM-357), `None` when the game reported none.
    pub left_fingers: Option<Fingers>,
    pub right_fingers: Option<Fingers>,
    /// The weapon in a hand (HM-357), `None` for empty hands.
    pub held: Option<Held>,
}

impl Pose {
    pub fn hand(&self, hand: Hand) -> Option<Transform> {
        match hand {
            Hand::Left => self.left,
            Hand::Right => self.right,
        }
    }
}

/// A session message.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// Client to host, first message: versions and the player's name.
    Hello {
        protocol: u16,
        addon: String,
        name: String,
    },
    /// Host to a client it accepted: its slot, the host's map and everyone
    /// already in the session (slot, name), the host included.
    Welcome {
        slot: u8,
        map: String,
        /// The host's map generation (see [`crate::world`]).
        gen: u32,
        players: Vec<(u8, String)>,
    },
    /// Host to a client it won't take, just before closing: a reason a
    /// person can read.
    Refused { reason: String },
    /// Host to everyone else: a player came in.
    Joined { slot: u8, name: String },
    /// Host to everyone else: a player went. Their slot is free only after
    /// this has been sent to every remaining player.
    Left { slot: u8 },
    /// A player's head and hands. Client to host: `slot` is ignored (the host
    /// uses the sender's own slot). Host to clients: whose pose it is.
    Pose { slot: u8, pose: Pose },
    /// Host to everyone: the host's game is on this map now, as map
    /// generation `gen` (bumped on every load, level change or reload).
    Map { gen: u32, name: String },
    /// Client to host: leaving on purpose.
    Bye,
    /// Host to a client, about once a second: answer with `Pong` and the
    /// same `id`, so the host can time the round trip.
    Ping { id: u32 },
    /// Client to host: the answer to `Ping`.
    Pong { id: u32 },
    /// Host to everyone: each player's round trip to the host in
    /// milliseconds (slot, ms), the host's own slot 0 included as 0.
    Pings { list: Vec<(u8, u16)> },
    /// Host to everyone (reliable): part `part` of `parts` of the host's
    /// load-time entity list for `gen`.
    WorldList {
        gen: u32,
        part: u16,
        parts: u16,
        ents: Vec<Listed>,
    },
    /// Host to everyone (reliable): an entity's whole state, version `ver`.
    WorldState {
        gen: u32,
        id: u32,
        ver: u32,
        state: EntState,
    },
    /// Host to everyone (unreliable, newest wins): where moving entities
    /// are at host tick `tick`.
    /// `tick` is the host's clock in milliseconds (HM-31), so a client
    /// can play the samples back at the pace they were taken.
    Motion {
        gen: u32,
        tick: u32,
        list: Vec<Moving>,
    },
    /// Client to host (unreliable, newest `seq` wins): where the props this
    /// client's game simulates are (HM-31). The host takes a sample only
    /// from the prop's owner and under its current epoch, and passes it on
    /// to everyone else as motion.
    OwnerMotion {
        gen: u32,
        seq: u32,
        list: Vec<Moving>,
    },
    /// Client to host (reliable): please do this to an entity. `ver` is the
    /// version of the host's state the client had for it when its player
    /// acted (0: none), so the host can tell a press made against a state
    /// it has since changed (HM-30: two players pressing at once).
    Request {
        gen: u32,
        id: u32,
        ver: u32,
        action: Action,
    },
    /// Client to host (reliable): how matching the host's list went.
    Match { gen: u32, report: MatchReport },
    /// Host to everyone (reliable): the newest checkpoint.
    Checkpoint { gen: u32, cp: Checkpoint },
    /// Host to one client (reliable): the host refused that client's request
    /// for this entity (HM-41), so here is the entity's state again, to be
    /// put back in the client's game even when its version is not newer.
    Restate {
        gen: u32,
        id: u32,
        ver: u32,
        state: EntState,
    },
    /// Host to one client (reliable): the host's enemy `id` hit that
    /// client's player for `amount` (HM-32). Each player's game owns its
    /// player's health, so the client's game applies it.
    Hurt { gen: u32, id: u32, amount: i32 },
    /// Host to one client (reliable, HM-110): the host's game fired a
    /// trigger for that client's player, and one of its outputs is aimed at
    /// !activator (an elevator's SetAnchorParent, a room's SetDamageFilter):
    /// the client's game applies `input` with `param` (percent-encoded, `-`
    /// for none) to its own player after `delay_ms`.
    Act {
        gen: u32,
        input: String,
        param: String,
        delay_ms: u32,
    },
    /// Host to everyone (reliable, HM-34): the host's game is changing level
    /// from map generation `gen` to `map` at `landmark`, its player's feet at
    /// `at` (where the game says it was when the change began). `Map` with
    /// the new generation follows once the host's game has loaded; then a
    /// client whose game is in the old map follows with the same level
    /// change from the same place, so its player keeps health, ammo and
    /// inventory.
    LevelChange {
        gen: u32,
        map: String,
        landmark: String,
        at: QTransform,
    },
    /// Host to everyone (reliable, so it comes after every state it
    /// covers, HM-40): the digest of the host's world for `gen`, one hash
    /// per bucket ([`crate::digest`]).
    Digest { gen: u32, buckets: Vec<u64> },
    /// Client to host (reliable, HM-40): the buckets where the client's
    /// digest differs from the host's, and the entities its game shows
    /// otherwise than the host's state. The host sends that client every
    /// state in those buckets again, and each named entity as a restate.
    DigestReply {
        gen: u32,
        buckets: Vec<u8>,
        ids: Vec<u32>,
    },
    /// Host to everyone (reliable, HM-43): the resin every player has found
    /// this campaign, versioned. Not tied to a map generation: it carries
    /// across level changes and goes to a late joiner with the snapshot.
    Resin(Resin),
    /// Client to host (reliable, HM-46): our game has the host's map
    /// generation `gen` loaded, its list matched and the host's states
    /// written. After a level change the host holds its game until every
    /// player's game has said this.
    Loaded { gen: u32 },
    /// Host to everyone (reliable, HM-46): after its level change to map
    /// generation `gen`, the host's game is held until the players in
    /// `waiting` (slots) have loaded; an empty list lets everyone go. Games
    /// that loaded first are held until then too.
    LevelWait { gen: u32, waiting: Vec<u8> },
}

/// Why bytes couldn't be read as a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Empty,
    UnknownTag(u8),
    Truncated,
    BadUtf8,
    TrailingBytes,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Empty => write!(f, "empty message"),
            DecodeError::UnknownTag(t) => write!(f, "unknown message tag {t}"),
            DecodeError::Truncated => write!(f, "message cut short"),
            DecodeError::BadUtf8 => write!(f, "text is not UTF-8"),
            DecodeError::TrailingBytes => write!(f, "extra bytes after the message"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Cuts a name to [`MAX_NAME`] bytes at a character boundary.
pub fn clip_name(name: &str) -> String {
    clip(name, MAX_NAME)
}

fn clip(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn angle_to_u16(deg: f32) -> u16 {
    let d = if deg.is_finite() {
        deg.rem_euclid(360.0)
    } else {
        0.0
    };
    ((d / 360.0 * 65536.0).round() as u32 % 65536) as u16
}

fn u16_to_angle(v: u16) -> f32 {
    let d = v as f32 * 360.0 / 65536.0;
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        let s = clip(s, 255);
        self.u8(s.len() as u8);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn transform(&mut self, t: &Transform) {
        for v in t.pos {
            self.f32(v);
        }
        for a in t.ang {
            self.u16(angle_to_u16(a));
        }
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn pos(&mut self, p: &[i32; 3]) {
        for v in p {
            self.i32(*v);
        }
    }
    fn qt(&mut self, t: &QTransform) {
        self.pos(&t.pos);
        for a in t.ang {
            self.0.extend_from_slice(&a.to_le_bytes());
        }
    }
    fn state(&mut self, s: &EntState) {
        self.u16(s.flags);
        self.u8(s.owner);
        let has = (s.health.is_some() as u8)
            | ((s.rest.is_some() as u8) << 1)
            | ((s.spawn.is_some() as u8) << 2)
            | (((s.count != 0) as u8) << 3)
            | (((s.epoch != 0) as u8) << 4)
            | ((s.hold.is_some() as u8) << 5)
            | ((s.look.is_some() as u8) << 6)
            | ((s.script.is_some() as u8) << 7);
        self.u8(has);
        if let Some(h) = s.health {
            self.i32(h);
        }
        if let Some(r) = &s.rest {
            self.qt(r);
        }
        if let Some(sp) = &s.spawn {
            self.str(&sp.class);
            self.str(&sp.name);
            self.str(&sp.model);
            self.qt(&sp.at);
            self.str(&sp.template);
        }
        if s.count != 0 {
            self.u32(s.count);
        }
        if s.epoch != 0 {
            self.u16(s.epoch);
        }
        if let Some(h) = &s.hold {
            self.hold(h);
        }
        if let Some(l) = &s.look {
            self.str(l);
        }
        if let Some(l) = &s.script {
            self.str(l);
        }
        // Protocol 16 (HM-51): a second byte of what follows.
        self.u8(s.cue.is_some() as u8);
        if let Some(c) = &s.cue {
            self.str(c);
        }
    }
    fn hold(&mut self, h: &Hold) {
        self.u8(h.hand);
        self.qt(&h.off);
    }
    fn moving(&mut self, list: &[Moving]) {
        let list = &list[..list.len().min(255)];
        self.u8(list.len() as u8);
        for m in list {
            self.u32(m.id);
            self.u16(m.epoch);
            self.qt(&m.at);
            for v in m.vel {
                self.u16(v as u16);
            }
            self.u16(m.anim);
        }
    }
}

struct R<'a>(&'a [u8]);

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError::Truncated);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn str(&mut self) -> Result<String, DecodeError> {
        let n = self.u8()? as usize;
        let b = self.take(n)?;
        String::from_utf8(b.to_vec()).map_err(|_| DecodeError::BadUtf8)
    }
    fn transform(&mut self) -> Result<Transform, DecodeError> {
        let pos = [self.f32()?, self.f32()?, self.f32()?];
        let ang = [
            u16_to_angle(self.u16()?),
            u16_to_angle(self.u16()?),
            u16_to_angle(self.u16()?),
        ];
        Ok(Transform { pos, ang })
    }
    fn i32(&mut self) -> Result<i32, DecodeError> {
        Ok(self.u32()? as i32)
    }
    fn pos(&mut self) -> Result<[i32; 3], DecodeError> {
        Ok([self.i32()?, self.i32()?, self.i32()?])
    }
    fn qt(&mut self) -> Result<QTransform, DecodeError> {
        let pos = self.pos()?;
        let ang = [self.u16()? as i16, self.u16()? as i16, self.u16()? as i16];
        Ok(QTransform { pos, ang })
    }
    fn state(&mut self) -> Result<EntState, DecodeError> {
        let flags = self.u16()?;
        let owner = self.u8()?;
        let has = self.u8()?;
        let health = if has & 1 != 0 {
            Some(self.i32()?)
        } else {
            None
        };
        let rest = if has & 2 != 0 { Some(self.qt()?) } else { None };
        let spawn = if has & 4 != 0 {
            Some(Spawn {
                class: self.str()?,
                name: self.str()?,
                model: self.str()?,
                at: self.qt()?,
                template: self.str()?,
            })
        } else {
            None
        };
        let count = if has & 8 != 0 { self.u32()? } else { 0 };
        let epoch = if has & 16 != 0 { self.u16()? } else { 0 };
        let hold = if has & 32 != 0 {
            Some(self.hold()?)
        } else {
            None
        };
        let look = if has & 64 != 0 {
            Some(self.str()?)
        } else {
            None
        };
        let script = if has & 128 != 0 {
            Some(self.str()?)
        } else {
            None
        };
        let more = self.u8()?;
        let cue = if more & 1 != 0 {
            Some(self.str()?)
        } else {
            None
        };
        Ok(EntState {
            flags,
            owner,
            health,
            rest,
            spawn,
            count,
            epoch,
            hold,
            look,
            script,
            cue,
        })
    }
    fn hold(&mut self) -> Result<Hold, DecodeError> {
        Ok(Hold {
            hand: self.u8()?,
            off: self.qt()?,
        })
    }
    fn moving(&mut self) -> Result<Vec<Moving>, DecodeError> {
        let n = self.u8()? as usize;
        let mut list = Vec::with_capacity(n);
        for _ in 0..n {
            list.push(Moving {
                id: self.u32()?,
                epoch: self.u16()?,
                at: self.qt()?,
                vel: [self.u16()? as i16, self.u16()? as i16, self.u16()? as i16],
                anim: self.u16()?,
            });
        }
        Ok(list)
    }
}

impl Message {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W(Vec::with_capacity(64));
        match self {
            Message::Hello {
                protocol,
                addon,
                name,
            } => {
                w.u8(T_HELLO);
                // The protocol comes first and stays there in every version,
                // so any host can read it and refuse with a clear reason.
                w.u16(*protocol);
                w.str(addon);
                w.str(name);
            }
            Message::Welcome {
                slot,
                map,
                gen,
                players,
            } => {
                w.u8(T_WELCOME);
                w.u8(*slot);
                w.str(map);
                w.u32(*gen);
                w.u8(players.len() as u8);
                for (s, n) in players {
                    w.u8(*s);
                    w.str(n);
                }
            }
            Message::Refused { reason } => {
                w.u8(T_REFUSED);
                w.str(reason);
            }
            Message::Joined { slot, name } => {
                w.u8(T_JOINED);
                w.u8(*slot);
                w.str(name);
            }
            Message::Left { slot } => {
                w.u8(T_LEFT);
                w.u8(*slot);
            }
            Message::Pose { slot, pose } => {
                w.u8(T_POSE);
                w.u8(*slot);
                w.u32(pose.seq);
                let flags = (pose.left.is_some() as u8)
                    | ((pose.right.is_some() as u8) << 1)
                    | ((pose.left_fingers.is_some() as u8) << 2)
                    | ((pose.right_fingers.is_some() as u8) << 3)
                    | ((pose.held.is_some() as u8) << 4);
                w.u8(flags);
                w.transform(&pose.head);
                if let Some(t) = &pose.left {
                    w.transform(t);
                }
                if let Some(t) = &pose.right {
                    w.transform(t);
                }
                for f in [&pose.left_fingers, &pose.right_fingers]
                    .into_iter()
                    .flatten()
                {
                    for v in f {
                        w.u8(*v);
                    }
                }
                if let Some(h) = &pose.held {
                    w.u8(h.kind);
                    w.u8(match h.hand {
                        Hand::Left => 0,
                        Hand::Right => 1,
                    });
                    w.transform(&h.at);
                }
            }
            Message::Map { gen, name } => {
                w.u8(T_MAP);
                w.u32(*gen);
                w.str(name);
            }
            Message::Bye => w.u8(T_BYE),
            Message::Ping { id } => {
                w.u8(T_PING);
                w.u32(*id);
            }
            Message::Pong { id } => {
                w.u8(T_PONG);
                w.u32(*id);
            }
            Message::Pings { list } => {
                w.u8(T_PINGS);
                let list = &list[..list.len().min(255)];
                w.u8(list.len() as u8);
                for (s, ms) in list {
                    w.u8(*s);
                    w.u16(*ms);
                }
            }
            Message::WorldList {
                gen,
                part,
                parts,
                ents,
            } => {
                w.u8(T_WLIST);
                w.u32(*gen);
                w.u16(*part);
                w.u16(*parts);
                let ents = &ents[..ents.len().min(u16::MAX as usize)];
                w.u16(ents.len() as u16);
                for e in ents {
                    w.u32(e.id);
                    w.str(&e.class);
                    w.str(&e.name);
                    w.pos(&e.pos);
                }
            }
            Message::WorldState {
                gen,
                id,
                ver,
                state,
            } => {
                w.u8(T_WSTATE);
                w.u32(*gen);
                w.u32(*id);
                w.u32(*ver);
                w.state(state);
            }
            Message::Motion { gen, tick, list } => {
                w.u8(T_WMOTION);
                w.u32(*gen);
                w.u32(*tick);
                w.moving(list);
            }
            Message::OwnerMotion { gen, seq, list } => {
                w.u8(T_WOWNMOTION);
                w.u32(*gen);
                w.u32(*seq);
                w.moving(list);
            }
            Message::Request {
                gen,
                id,
                ver,
                action,
            } => {
                w.u8(T_WREQUEST);
                w.u32(*gen);
                w.u32(*id);
                w.u32(*ver);
                match action {
                    Action::Remove => w.u8(0),
                    Action::Event(out) => {
                        w.u8(1);
                        w.str(out);
                    }
                    Action::Damage(n) => {
                        w.u8(2);
                        w.i32(*n);
                    }
                    Action::Shot(s) => {
                        w.u8(7);
                        w.i32(s.dmg);
                        w.u8(s.group);
                        for v in s.at.iter().chain(s.dir.iter()) {
                            w.u16(*v as u16);
                        }
                    }
                    Action::Progress(v) => {
                        w.u8(6);
                        w.u32(*v);
                    }
                    Action::Claim(e) => {
                        w.u8(3);
                        w.u16(*e);
                    }
                    Action::Rest(e, at) => {
                        w.u8(4);
                        w.u16(*e);
                        w.qt(at);
                    }
                    Action::Resin(n) => {
                        w.u8(8);
                        w.u16(*n);
                    }
                    Action::Swing(at) => {
                        w.u8(9);
                        w.qt(at);
                    }
                    Action::Loose(e) => {
                        w.u8(10);
                        w.u16(*e);
                    }
                    Action::Blast(at) => {
                        w.u8(11);
                        for v in at {
                            w.i32(*v);
                        }
                    }
                    Action::Hold(e, h) => {
                        w.u8(5);
                        w.u16(*e);
                        match h {
                            Some(h) => {
                                w.u8(1);
                                w.hold(h);
                            }
                            None => w.u8(0),
                        }
                    }
                }
            }
            Message::Match { gen, report } => {
                w.u8(T_WMATCH);
                w.u32(*gen);
                w.u32(report.matched);
                w.u32(report.client_left);
                w.u32(report.host_left);
                w.u32(report.ties);
                let samples = &report.samples[..report.samples.len().min(255)];
                w.u8(samples.len() as u8);
                for s in samples {
                    w.str(s);
                }
            }
            Message::LevelChange {
                gen,
                map,
                landmark,
                at,
            } => {
                w.u8(T_LEVEL);
                w.u32(*gen);
                w.str(map);
                w.str(landmark);
                w.qt(at);
            }
            Message::Checkpoint { gen, cp } => {
                w.u8(T_WCHECKPOINT);
                w.u32(*gen);
                w.u32(cp.ver);
                w.str(&cp.name);
                w.qt(&cp.at);
            }
            Message::Restate {
                gen,
                id,
                ver,
                state,
            } => {
                w.u8(T_WRESTATE);
                w.u32(*gen);
                w.u32(*id);
                w.u32(*ver);
                w.state(state);
            }
            Message::Hurt { gen, id, amount } => {
                w.u8(T_WHURT);
                w.u32(*gen);
                w.u32(*id);
                w.i32(*amount);
            }
            Message::Act {
                gen,
                input,
                param,
                delay_ms,
            } => {
                w.u8(T_WACT);
                w.u32(*gen);
                w.str(input);
                w.str(param);
                w.u32(*delay_ms);
            }
            Message::Digest { gen, buckets } => {
                w.u8(T_WDIGEST);
                w.u32(*gen);
                let b = &buckets[..buckets.len().min(255)];
                w.u8(b.len() as u8);
                for h in b {
                    w.0.extend_from_slice(&h.to_le_bytes());
                }
            }
            Message::DigestReply { gen, buckets, ids } => {
                w.u8(T_WDIGESTREPLY);
                w.u32(*gen);
                let b = &buckets[..buckets.len().min(255)];
                w.u8(b.len() as u8);
                for x in b {
                    w.u8(*x);
                }
                let ids = &ids[..ids.len().min(MAX_REPAIR_IDS)];
                w.u16(ids.len() as u16);
                for id in ids {
                    w.u32(*id);
                }
            }
            Message::Loaded { gen } => {
                w.u8(T_LOADED);
                w.u32(*gen);
            }
            Message::LevelWait { gen, waiting } => {
                w.u8(T_LEVELWAIT);
                w.u32(*gen);
                let waiting = &waiting[..waiting.len().min(255)];
                w.u8(waiting.len() as u8);
                for s in waiting {
                    w.u8(*s);
                }
            }
            Message::Resin(r) => {
                w.u8(T_RESIN);
                w.0.extend_from_slice(&r.campaign.to_le_bytes());
                w.u32(r.ver);
                w.u32(r.total);
            }
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<Message, DecodeError> {
        let mut r = R(bytes);
        let tag = r.u8().map_err(|_| DecodeError::Empty)?;
        let m = match tag {
            T_HELLO => Message::Hello {
                protocol: r.u16()?,
                addon: r.str()?,
                name: r.str()?,
            },
            T_WELCOME => {
                let slot = r.u8()?;
                let map = r.str()?;
                let gen = r.u32()?;
                let n = r.u8()? as usize;
                let mut players = Vec::with_capacity(n);
                for _ in 0..n {
                    players.push((r.u8()?, r.str()?));
                }
                Message::Welcome {
                    slot,
                    map,
                    gen,
                    players,
                }
            }
            T_REFUSED => Message::Refused { reason: r.str()? },
            T_JOINED => Message::Joined {
                slot: r.u8()?,
                name: r.str()?,
            },
            T_LEFT => Message::Left { slot: r.u8()? },
            T_POSE => {
                let slot = r.u8()?;
                let seq = r.u32()?;
                let flags = r.u8()?;
                let head = r.transform()?;
                let left = if flags & 1 != 0 {
                    Some(r.transform()?)
                } else {
                    None
                };
                let right = if flags & 2 != 0 {
                    Some(r.transform()?)
                } else {
                    None
                };
                let mut fingers = [None, None];
                for (i, f) in fingers.iter_mut().enumerate() {
                    if flags & (4 << i) != 0 {
                        let mut v = [0u8; 5];
                        for b in v.iter_mut() {
                            *b = r.u8()?;
                        }
                        *f = Some(v);
                    }
                }
                let held = if flags & 16 != 0 {
                    let kind = r.u8()?;
                    let hand = match r.u8()? {
                        0 => Hand::Left,
                        1 => Hand::Right,
                        h => return Err(DecodeError::UnknownTag(h)),
                    };
                    Some(Held {
                        kind,
                        hand,
                        at: r.transform()?,
                    })
                } else {
                    None
                };
                Message::Pose {
                    slot,
                    pose: Pose {
                        seq,
                        head,
                        left,
                        right,
                        left_fingers: fingers[0],
                        right_fingers: fingers[1],
                        held,
                    },
                }
            }
            T_MAP => Message::Map {
                gen: r.u32()?,
                name: r.str()?,
            },
            T_BYE => Message::Bye,
            T_PING => Message::Ping { id: r.u32()? },
            T_PONG => Message::Pong { id: r.u32()? },
            T_PINGS => {
                let n = r.u8()? as usize;
                let mut list = Vec::with_capacity(n);
                for _ in 0..n {
                    list.push((r.u8()?, r.u16()?));
                }
                Message::Pings { list }
            }
            T_WLIST => {
                let gen = r.u32()?;
                let part = r.u16()?;
                let parts = r.u16()?;
                let n = r.u16()? as usize;
                let mut ents = Vec::with_capacity(n.min(LIST_PART));
                for _ in 0..n {
                    ents.push(Listed {
                        id: r.u32()?,
                        class: r.str()?,
                        name: r.str()?,
                        pos: r.pos()?,
                    });
                }
                Message::WorldList {
                    gen,
                    part,
                    parts,
                    ents,
                }
            }
            T_WSTATE => Message::WorldState {
                gen: r.u32()?,
                id: r.u32()?,
                ver: r.u32()?,
                state: r.state()?,
            },
            T_WMOTION => Message::Motion {
                gen: r.u32()?,
                tick: r.u32()?,
                list: r.moving()?,
            },
            T_WOWNMOTION => Message::OwnerMotion {
                gen: r.u32()?,
                seq: r.u32()?,
                list: r.moving()?,
            },
            T_WREQUEST => {
                let gen = r.u32()?;
                let id = r.u32()?;
                let ver = r.u32()?;
                let action = match r.u8()? {
                    0 => Action::Remove,
                    1 => Action::Event(r.str()?),
                    2 => Action::Damage(r.i32()?),
                    3 => Action::Claim(r.u16()?),
                    4 => Action::Rest(r.u16()?, r.qt()?),
                    6 => Action::Progress(r.u32()?),
                    8 => Action::Resin(r.u16()?),
                    9 => Action::Swing(r.qt()?),
                    10 => Action::Loose(r.u16()?),
                    11 => Action::Blast([r.i32()?, r.i32()?, r.i32()?]),
                    7 => {
                        let dmg = r.i32()?;
                        let group = r.u8()?;
                        let mut v = [0i16; 6];
                        for x in v.iter_mut() {
                            *x = r.u16()? as i16;
                        }
                        Action::Shot(Shot {
                            dmg,
                            group,
                            at: [v[0], v[1], v[2]],
                            dir: [v[3], v[4], v[5]],
                        })
                    }
                    5 => {
                        let e = r.u16()?;
                        let h = match r.u8()? {
                            0 => None,
                            _ => Some(r.hold()?),
                        };
                        Action::Hold(e, h)
                    }
                    t => return Err(DecodeError::UnknownTag(t)),
                };
                Message::Request {
                    gen,
                    id,
                    ver,
                    action,
                }
            }
            T_WMATCH => {
                let gen = r.u32()?;
                let mut report = MatchReport {
                    matched: r.u32()?,
                    client_left: r.u32()?,
                    host_left: r.u32()?,
                    ties: r.u32()?,
                    samples: Vec::new(),
                };
                let n = r.u8()? as usize;
                for _ in 0..n {
                    report.samples.push(r.str()?);
                }
                Message::Match { gen, report }
            }
            T_WCHECKPOINT => Message::Checkpoint {
                gen: r.u32()?,
                cp: Checkpoint {
                    ver: r.u32()?,
                    name: r.str()?,
                    at: r.qt()?,
                },
            },
            T_WRESTATE => Message::Restate {
                gen: r.u32()?,
                id: r.u32()?,
                ver: r.u32()?,
                state: r.state()?,
            },
            T_RESIN => {
                let b = r.take(8)?;
                let mut a = [0u8; 8];
                a.copy_from_slice(b);
                Message::Resin(Resin {
                    campaign: u64::from_le_bytes(a),
                    ver: r.u32()?,
                    total: r.u32()?,
                })
            }
            T_WHURT => Message::Hurt {
                gen: r.u32()?,
                id: r.u32()?,
                amount: r.i32()?,
            },
            T_WACT => Message::Act {
                gen: r.u32()?,
                input: r.str()?,
                param: r.str()?,
                delay_ms: r.u32()?,
            },
            T_LOADED => Message::Loaded { gen: r.u32()? },
            T_LEVELWAIT => {
                let gen = r.u32()?;
                let n = r.u8()? as usize;
                let mut waiting = Vec::with_capacity(n);
                for _ in 0..n {
                    waiting.push(r.u8()?);
                }
                Message::LevelWait { gen, waiting }
            }
            T_LEVEL => Message::LevelChange {
                gen: r.u32()?,
                map: r.str()?,
                landmark: r.str()?,
                at: r.qt()?,
            },
            T_WDIGEST => {
                let gen = r.u32()?;
                let n = r.u8()? as usize;
                let mut buckets = Vec::with_capacity(n);
                for _ in 0..n {
                    let b = r.take(8)?;
                    let mut a = [0u8; 8];
                    a.copy_from_slice(b);
                    buckets.push(u64::from_le_bytes(a));
                }
                Message::Digest { gen, buckets }
            }
            T_WDIGESTREPLY => {
                let gen = r.u32()?;
                let n = r.u8()? as usize;
                let mut buckets = Vec::with_capacity(n);
                for _ in 0..n {
                    buckets.push(r.u8()?);
                }
                let n = r.u16()? as usize;
                let mut ids = Vec::with_capacity(n.min(MAX_REPAIR_IDS));
                for _ in 0..n {
                    ids.push(r.u32()?);
                }
                Message::DigestReply { gen, buckets, ids }
            }
            t => return Err(DecodeError::UnknownTag(t)),
        };
        if !r.0.is_empty() {
            return Err(DecodeError::TrailingBytes);
        }
        Ok(m)
    }
}

/// The protocol number of a hello, readable even when the rest of it is in
/// a format this version doesn't know.
pub fn hello_protocol(bytes: &[u8]) -> Option<u16> {
    if bytes.len() >= 3 && bytes[0] == T_HELLO {
        Some(u16::from_le_bytes([bytes[1], bytes[2]]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(x: f32) -> Transform {
        Transform {
            pos: [x, -x, 64.5],
            ang: [10.0, -170.0, 179.0],
        }
    }

    fn close(a: &Transform, b: &Transform) -> bool {
        a.pos == b.pos && a.ang.iter().zip(b.ang).all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn every_message_round_trips() {
        let msgs = vec![
            Message::Hello {
                protocol: PROTOCOL,
                addon: "0.1.0".into(),
                name: "Gordon".into(),
            },
            Message::Welcome {
                slot: 3,
                map: "a1_intro_world".into(),
                gen: 9,
                players: vec![(0, "host".into()), (1, "Alyx".into())],
            },
            Message::Refused {
                reason: "no".into(),
            },
            Message::Joined {
                slot: 15,
                name: "ünï".into(),
            },
            Message::Left { slot: 2 },
            Message::Map {
                gen: 4,
                name: "a2_quarantine_entrance".into(),
            },
            Message::Bye,
            Message::Ping { id: 0xdead_beef },
            Message::Pong { id: 7 },
            Message::Pings {
                list: vec![(0, 0), (3, 45), (15, 65535)],
            },
        ];
        for m in msgs.into_iter().chain(world_messages()) {
            assert_eq!(Message::decode(&m.encode()).unwrap(), m);
        }
    }

    fn qt(x: i32) -> QTransform {
        QTransform {
            pos: [x, -x, i32::MAX],
            ang: [18000, -17999, 0],
        }
    }

    fn world_messages() -> Vec<Message> {
        let full = EntState {
            flags: crate::world::flags::OPEN | crate::world::flags::LOCKED,
            owner: 3,
            health: Some(-12),
            rest: Some(qt(5)),
            spawn: Some(Spawn {
                class: "npc_headcrab".into(),
                name: "hc".into(),
                model: "models/creatures/headcrab_classic/headcrab_classic.vmdl".into(),
                at: qt(-40),
                template: "template_room_headcrab".into(),
            }),
            count: 7,
            epoch: 65535,
            hold: Some(Hold {
                hand: 1,
                off: qt(-3),
            }),
            look: Some("1790905671,6478392321118212,100,255,255,255,models/z/jacket.vmdl".into()),
            script: Some("act,1,123456,270,-737,1069,385,zombie_entry,zombie_play,-".into()),
            cue: Some("3,StartSound,-,98765,1500,once".into()),
        };
        let mv = |i: u32| Moving {
            id: i,
            epoch: i as u16,
            at: qt(i as i32),
            vel: [i as i16, -(i as i16), i16::MIN],
            anim: (i as u16).wrapping_mul(2049),
        };
        vec![
            Message::WorldList {
                gen: 2,
                part: 1,
                parts: 3,
                ents: vec![
                    Listed {
                        id: 1,
                        class: "prop_physics".into(),
                        name: String::new(),
                        pos: [1, -2, 3],
                    },
                    Listed {
                        id: 900,
                        class: "trigger_changelevel".into(),
                        name: "to_pistol".into(),
                        pos: [i32::MIN, 0, i32::MAX],
                    },
                ],
            },
            Message::WorldState {
                gen: 2,
                id: 77,
                ver: u32::MAX,
                state: EntState::default(),
            },
            Message::WorldState {
                gen: 2,
                id: 78,
                ver: 3,
                state: full,
            },
            Message::Motion {
                gen: 2,
                tick: 44,
                list: (0..MAX_MOTION as u32).map(mv).collect(),
            },
            Message::OwnerMotion {
                gen: 2,
                seq: u32::MAX,
                list: vec![mv(3), mv(70000)],
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 1,
                action: Action::Claim(65535),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 1,
                action: Action::Rest(4, qt(9)),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 1,
                action: Action::Swing(qt(3)),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 1,
                action: Action::Loose(7),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 1,
                action: Action::Hold(
                    4,
                    Some(Hold {
                        hand: 0,
                        off: qt(2),
                    }),
                ),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 1,
                action: Action::Hold(0, None),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 0,
                action: Action::Remove,
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 3,
                action: Action::Event("OnPressed".into()),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: u32::MAX,
                action: Action::Damage(25),
            },
            Message::Request {
                gen: 2,
                id: 5,
                ver: 4,
                action: Action::Shot(Shot {
                    dmg: 8,
                    group: 1,
                    at: [-12, 3, -400],
                    dir: [998, -40, -50],
                }),
            },
            Message::Request {
                gen: 3,
                id: 12,
                ver: 2,
                action: Action::Progress(500),
            },
            Message::Request {
                gen: 3,
                id: 40,
                ver: 0,
                action: Action::Resin(5),
            },
            Message::Request {
                gen: 3,
                id: crate::world::NO_ENTITY,
                ver: 0,
                action: Action::Blast([-32, 9600, i32::MIN]),
            },
            Message::Resin(Resin {
                campaign: 0xfedc_ba98_7654_3210,
                ver: 7,
                total: 23,
            }),
            Message::Match {
                gen: 2,
                report: MatchReport {
                    matched: 980,
                    client_left: 1,
                    host_left: 2,
                    ties: 72,
                    samples: vec!["client:baseanimating/Console2".into()],
                },
            },
            Message::LevelChange {
                gen: 3,
                map: "a2_pistol".into(),
                landmark: "@tunnels_intro_landmark".into(),
                at: qt(2),
            },
            Message::Checkpoint {
                gen: 2,
                cp: Checkpoint {
                    ver: 2,
                    name: "save_top_of_train".into(),
                    at: qt(1),
                },
            },
            Message::Restate {
                gen: 2,
                id: 9,
                ver: 0,
                state: EntState {
                    flags: 2,
                    health: Some(40),
                    ..EntState::default()
                },
            },
            Message::Hurt {
                gen: 2,
                id: 77,
                amount: -5,
            },
            Message::Act {
                gen: 2,
                input: "SetAnchorParent".into(),
                param: "elev_base_ent".into(),
                delay_ms: 250,
            },
            Message::Digest {
                gen: 2,
                buckets: (0..32u64)
                    .map(|i| i.wrapping_mul(0x9e37_79b9_7f4a_7c15))
                    .collect(),
            },
            Message::DigestReply {
                gen: 2,
                buckets: vec![0, 5, 31],
                ids: vec![5, 37, 1_000_031],
            },
            Message::Loaded { gen: 4 },
            Message::LevelWait {
                gen: 4,
                waiting: vec![1, 3],
            },
            Message::LevelWait {
                gen: 4,
                waiting: vec![],
            },
        ]
    }

    #[test]
    fn a_full_motion_message_fits_one_unreliable_packet() {
        let m = Message::Motion {
            gen: 1,
            tick: 1,
            list: (0..MAX_MOTION as u32)
                .map(|i| Moving {
                    id: i,
                    epoch: 9,
                    at: qt(1),
                    vel: [-300, 2, 1999],
                    anim: u16::MAX,
                })
                .collect(),
        };
        assert!(m.encode().len() <= 1100, "{} bytes", m.encode().len());
    }

    #[test]
    fn pose_is_compact_and_close() {
        let pose = Pose {
            seq: 77,
            head: t(1.5),
            left: Some(t(2.0)),
            right: Some(t(-3.25)),
            ..Default::default()
        };
        let bytes = Message::Pose { slot: 4, pose }.encode();
        assert_eq!(bytes.len(), 61);
        match Message::decode(&bytes).unwrap() {
            Message::Pose { slot, pose: p } => {
                assert_eq!(slot, 4);
                assert_eq!(p.seq, 77);
                assert!(close(&p.head, &pose.head));
                assert!(close(&p.left.unwrap(), &pose.left.unwrap()));
                assert!(close(&p.right.unwrap(), &pose.right.unwrap()));
            }
            other => panic!("{other:?}"),
        }
        let no_hands = Pose {
            seq: 1,
            head: t(0.0),
            left: None,
            right: None,
            ..Default::default()
        };
        let bytes = Message::Pose {
            slot: 0,
            pose: no_hands,
        }
        .encode();
        assert_eq!(bytes.len(), 25);
        match Message::decode(&bytes).unwrap() {
            Message::Pose { pose, .. } => assert!(pose.left.is_none() && pose.right.is_none()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn pose_carries_fingers_and_the_held_weapon() {
        let pose = Pose {
            seq: 9,
            head: t(1.0),
            left: Some(t(2.0)),
            right: Some(t(3.0)),
            left_fingers: Some([0, 255, 128, 255, 1]),
            right_fingers: Some([10, 20, 30, 40, 50]),
            held: Some(Held {
                kind: held::PISTOL,
                hand: Hand::Right,
                at: t(0.5),
            }),
        };
        let bytes = Message::Pose { slot: 2, pose }.encode();
        assert_eq!(bytes.len(), 91);
        match Message::decode(&bytes).unwrap() {
            Message::Pose { pose: p, .. } => {
                assert_eq!(p.left_fingers, pose.left_fingers);
                assert_eq!(p.right_fingers, pose.right_fingers);
                let h = p.held.unwrap();
                assert_eq!((h.kind, h.hand), (held::PISTOL, Hand::Right));
                assert!(close(&h.at, &t(0.5)));
            }
            other => panic!("{other:?}"),
        }
        // One hand's fingers only, a left-hand weapon of a code this build
        // doesn't know: both come back as sent.
        let one = Pose {
            seq: 1,
            head: t(0.0),
            right_fingers: Some([1, 2, 3, 4, 5]),
            held: Some(Held {
                kind: 200,
                hand: Hand::Left,
                at: t(1.0),
            }),
            ..Default::default()
        };
        let bytes = Message::Pose { slot: 0, pose: one }.encode();
        assert_eq!(bytes.len(), 25 + 5 + 20);
        match Message::decode(&bytes).unwrap() {
            Message::Pose { pose: p, .. } => {
                assert_eq!(
                    (p.left_fingers, p.right_fingers),
                    (None, Some([1, 2, 3, 4, 5]))
                );
                assert_eq!(p.held.map(|h| (h.kind, h.hand)), Some((200, Hand::Left)));
            }
            other => panic!("{other:?}"),
        }
        // A hand byte other than 0 or 1 is refused; so is a cut-off weapon.
        let mut bad = bytes.clone();
        let at = bad.len() - 19;
        bad[at] = 7;
        assert!(Message::decode(&bad).is_err());
        assert_eq!(
            Message::decode(&bytes[..bytes.len() - 1]),
            Err(DecodeError::Truncated)
        );
    }

    #[test]
    fn angles_wrap_into_minus_180_to_180() {
        for (inp, out) in [
            (0.0, 0.0),
            (90.0, 90.0),
            (270.0, -90.0),
            (-45.0, -45.0),
            (720.5, 0.5),
        ] {
            let got = u16_to_angle(angle_to_u16(inp));
            assert!((got - out).abs() < 0.01, "{inp} -> {got}, wanted {out}");
        }
        assert_eq!(angle_to_u16(f32::NAN), 0);
    }

    #[test]
    fn bad_bytes_are_refused() {
        assert_eq!(Message::decode(&[]), Err(DecodeError::Empty));
        assert_eq!(Message::decode(&[99]), Err(DecodeError::UnknownTag(99)));
        assert_eq!(Message::decode(&[T_LEFT]), Err(DecodeError::Truncated));
        assert_eq!(
            Message::decode(&[T_LEFT, 1, 2]),
            Err(DecodeError::TrailingBytes)
        );
        assert_eq!(
            Message::decode(&[T_REFUSED, 2, 0xff, 0xfe]),
            Err(DecodeError::BadUtf8)
        );
        let pose = Message::Pose {
            slot: 1,
            pose: Pose::default(),
        }
        .encode();
        assert_eq!(
            Message::decode(&pose[..pose.len() - 1]),
            Err(DecodeError::Truncated)
        );
        for m in world_messages() {
            let b = m.encode();
            assert_eq!(
                Message::decode(&b[..b.len() - 1]),
                Err(DecodeError::Truncated),
                "{m:?}"
            );
        }
        let bad_action = [T_WREQUEST, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 12];
        assert_eq!(
            Message::decode(&bad_action),
            Err(DecodeError::UnknownTag(12))
        );
    }

    #[test]
    fn hello_protocol_is_readable_from_any_version() {
        // A future hello whose other fields we can't read.
        let future = [T_HELLO, 7, 0, 0xff];
        assert_eq!(hello_protocol(&future), Some(7));
        assert_eq!(hello_protocol(&Message::Bye.encode()), None);
    }

    #[test]
    fn names_are_clipped_at_a_character_boundary() {
        let long = "é".repeat(40); // 80 bytes
        let c = clip_name(&long);
        assert!(c.len() <= MAX_NAME && c.chars().all(|ch| ch == 'é'));
        assert_eq!(clip_name("Alyx"), "Alyx");
    }
}
