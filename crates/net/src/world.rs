//! The shared world: entity ids, their state, and the rules that keep every
//! game on the host's numbers (protocol 3, HM-29).
//!
//! The rules (`docs/systems/shared-world.md`, "How it works"):
//!
//! - **Two kinds of world message.** STATE ([`EntState`]: removed, open,
//!   locked, fired, solved, broken, health, owner, rest transform, spawn;
//!   map changes; checkpoints) goes reliable and in order. MOTION (moving
//!   props, later enemy poses) goes unreliable, newest wins.
//! - **State, not events.** A STATE message carries the entity's whole
//!   shared state and a version (`ver`) the host bumps on every change. A
//!   game takes it only when its `ver` is newer than the one it has, so a
//!   duplicate, a late copy or a repeat (a snapshot) changes nothing.
//! - **Map generations.** The host bumps `gen` on every map load, level
//!   change or reload; every world message carries it and anything from
//!   another `gen` is dropped, so ids of the old map never land on the new
//!   map's entities.
//! - **Fixed point.** Positions travel and are stored in 1/32 units, angles
//!   in hundredths of a degree ([`QTransform`]); the host keeps its own state
//!   quantised, so every game ends on exactly the same numbers.
//! - **One structure.** The host's [`World`] (id -> ver and state) is what
//!   the routing reads, the snapshot a late joiner gets ([`Snapshot`],
//!   HM-35) and later the desync digest (HM-40).

use std::collections::{BTreeMap, BTreeSet};

use crate::msg::Transform;

/// Positions are stored and sent as whole steps of 1/32 unit.
pub const POS_SCALE: f32 = 32.0;
/// Angles are stored and sent as whole hundredths of a degree.
pub const ANG_SCALE: f32 = 100.0;

/// No player owns the entity (the host's game simulates it).
pub const NO_OWNER: u8 = 255;

/// [`EntState::flags`] bits. The addon uses the same numbers (`WF_*` in
/// `hlamp_world.lua`; a test keeps them equal).
pub mod flags {
    /// Gone from the world (killed, picked up for good, broken apart).
    pub const REMOVED: u16 = 1;
    /// A door or similar is open.
    pub const OPEN: u16 = 2;
    /// A door or button is locked.
    pub const LOCKED: u16 = 4;
    /// One-shot logic has fired (a trigger_once, a relay that runs once).
    pub const FIRED: u16 = 8;
    /// A puzzle is solved (HM-33: a hack, the Combine console, a wheel
    /// turned all the way).
    pub const SOLVED: u16 = 16;
    /// A breakable is broken.
    pub const BROKEN: u16 = 32;
    /// A switch is on; a wire puzzle's path carries power (HM-33).
    pub const ON: u16 = 64;
    /// A door is on its way (HM-30): with [`OPEN`] opening, without it
    /// closing. A settled door has it clear and its `rest` set.
    pub const MOVING: u16 = 128;
    /// A physics prop still held by its constraints in the host's game
    /// (HM-74): its `rest` is where it swung to on them (a lid opened), so
    /// a client sets its own tied copy there instead of breaking it loose.
    pub const TIED: u16 = 256;
    /// A physics prop that was held by constraints and came loose (HM-79):
    /// the host's game saw its constraints break (or the owner's did, its
    /// player pulled it off). Only this unties a client's copy; a tied copy
    /// that is merely somewhere else is put back on its constraints. Once
    /// set it stays (a prop is never tied again).
    pub const LOOSE: u16 = 512;
}

/// A transform in fixed point: position in 1/32 units, angles (pitch, yaw,
/// roll) in hundredths of a degree within (-180, 180].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QTransform {
    pub pos: [i32; 3],
    pub ang: [i16; 3],
}

fn q_pos(v: f32) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    let s = (v as f64 * POS_SCALE as f64).round();
    s.clamp(i32::MIN as f64, i32::MAX as f64) as i32
}

/// A position in fixed point, as [`QTransform`] stores it.
pub fn quantise_pos(p: [f32; 3]) -> [i32; 3] {
    [q_pos(p[0]), q_pos(p[1]), q_pos(p[2])]
}

fn q_ang(deg: f32) -> i16 {
    if !deg.is_finite() {
        return 0;
    }
    let mut h = (deg as f64 * ANG_SCALE as f64).round() as i64 % 36000;
    if h <= -18000 {
        h += 36000;
    } else if h > 18000 {
        h -= 36000;
    }
    h as i16
}

impl QTransform {
    /// The nearest fixed-point transform. Quantising a transform that came
    /// from [`QTransform::to_transform`] gives the same one back.
    pub fn from_transform(t: &Transform) -> QTransform {
        QTransform {
            pos: quantise_pos(t.pos),
            ang: [q_ang(t.ang[0]), q_ang(t.ang[1]), q_ang(t.ang[2])],
        }
    }

    pub fn to_transform(&self) -> Transform {
        Transform {
            pos: [
                self.pos[0] as f32 / POS_SCALE,
                self.pos[1] as f32 / POS_SCALE,
                self.pos[2] as f32 / POS_SCALE,
            ],
            ang: [
                self.ang[0] as f32 / ANG_SCALE,
                self.ang[1] as f32 / ANG_SCALE,
                self.ang[2] as f32 / ANG_SCALE,
            ],
        }
    }
}

/// How the host made an entity that wasn't in the map at load (rule 6:
/// clients never hand out ids; they spawn what the host says).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spawn {
    pub class: String,
    pub name: String,
    pub model: String,
    pub at: QTransform,
    /// The template or maker that made it, or keyvalues, when known.
    pub template: String,
}

/// An entity's whole shared state. Every STATE message carries all of it,
/// never a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntState {
    /// [`flags`] bits.
    pub flags: u16,
    /// The slot whose game simulates it (holding or throwing a prop), or
    /// [`NO_OWNER`].
    pub owner: u8,
    /// Health, for entities that have it.
    pub health: Option<i32>,
    /// Where it came to rest, once it settled after moving.
    pub rest: Option<QTransform>,
    /// Set for entities the host's game made after the map loaded.
    pub spawn: Option<Spawn>,
    /// How many times the host's game pressed it (a button, HM-30). Each
    /// step is replayed once in every other game. For a wheel or handle
    /// (HM-33) how far it is turned, in thousandths. 0 for everything else.
    pub count: u32,
    /// A physics prop's ownership epoch (HM-31): bumped by the host each
    /// time ownership is granted or a rest is taken, so a claim or motion
    /// from an older epoch is ignored everywhere.
    pub epoch: u16,
    /// A prop the owner's player holds in a hand (HM-31): which hand of the
    /// owner's avatar it rides, and where in that hand.
    pub hold: Option<Hold>,
    /// How an enemy looks in the host's game (HM-52), as its addon reads
    /// it: the game picks each enemy's body parts, material group and
    /// attached clothing at random when it spawns, so every other game sets
    /// its copy to these. Opaque here; see [`crate::enemies::Look`].
    pub look: Option<String>,
    /// A scripted animation the host's enemy plays (HM-55): a map's
    /// `scripted_sequence` holding it in a pose or playing its action, so
    /// every other game's puppet plays the same named animations from the
    /// same moment. Opaque here; see [`crate::enemies::Script`].
    pub script: Option<String>,
    /// A story cue the host's game started on this entity (HM-51): a
    /// scene, sound, music, speech line, fade, moving part or teleport,
    /// with how many the host started, so each is played once in every
    /// other game. Opaque here; see [`crate::cues::Cue`].
    pub cue: Option<String>,
}

/// Where a held prop sits in its holder's hand: the hand (0 left, 1 right)
/// and the prop's transform relative to the hand (HM-31). Other games draw
/// it riding the holder's avatar hand instead of following a stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub hand: u8,
    pub off: QTransform,
}

/// One moving entity in a MOTION message (HM-31): where it is, the
/// ownership epoch the sender moves it under, and its velocity in whole
/// units a second as the simulating game measured it from its own
/// consecutive samples. `anim` is what an enemy is doing (HM-32: one of
/// [`crate::enemies::anim`], sent in every sample as state, so a lost one
/// never leaves a copy stuck in an attack); 0 for props.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moving {
    pub id: u32,
    pub epoch: u16,
    pub at: QTransform,
    pub vel: [i16; 3],
    pub anim: u16,
}

impl Default for EntState {
    fn default() -> EntState {
        EntState {
            flags: 0,
            owner: NO_OWNER,
            health: None,
            rest: None,
            spawn: None,
            count: 0,
            epoch: 0,
            hold: None,
            look: None,
            script: None,
            cue: None,
        }
    }
}

impl EntState {
    pub fn has(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }
}

/// One entry of the host's load-time list: what every game matches its
/// own entities against (HM-26's scheme). `pos` is where it stood when the
/// host's map loaded; the list is kept for the whole map generation, so a
/// late joiner matches against the load, not against where things moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: u32,
    pub class: String,
    pub name: String,
    pub pos: [i32; 3],
}

/// The host's checkpoint (an autosave reached), as a versioned state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub ver: u32,
    pub name: String,
    pub at: QTransform,
}

/// What a client asks the host to do to an entity. The client's own game
/// never runs shared logic (rule 4): only the host's result changes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The client's game lost it (broken, picked up): remove it everywhere.
    Remove,
    /// A player pressed, used or touched it: fire this output on the host.
    Event(String),
    /// A player hurt it by this much.
    Damage(i32),
    /// A player's shot hit this enemy (HM-53): where, and with what. The
    /// host scales it for the part hit and applies it to its own enemy.
    Shot(Shot),
    /// The player picked up, pulled or pushed a physics prop (HM-31): its
    /// game simulates it from now on, if the host grants it. Names the
    /// epoch the client had; the first claim for an epoch wins.
    Claim(u16),
    /// The owner's prop came to rest here (HM-31): ownership goes back to
    /// the host and every game sets exactly this transform.
    Rest(u16, QTransform),
    /// The owner's player holds the prop in a hand (`Some`) or let go of
    /// it (`None`) (HM-31).
    Hold(u16, Option<Hold>),
    /// The player turned a wheel or handle this far, in thousandths of its
    /// whole turn (HM-33): the host's game turns its own, and the result is
    /// the entity's `count`.
    Progress(u32),
    /// The player stored this resin item in their backpack, and their game
    /// counted this much (HM-43). The host adds it to the resin found once
    /// per item; the removal itself is a separate `Remove`.
    Resin(u16),
    /// The player swung a prop still held by its constraints (a hinged
    /// lid) and it settled here in their game (HM-74). Tied props are never
    /// claimed (HM-44): the host's game sets its own there, and that is the
    /// prop's new rest.
    Swing(QTransform),
    /// The owner's game saw its prop come loose from its constraints
    /// (HM-79: its player pulled it off), under this epoch: the prop is
    /// [`flags::LOOSE`] from now on.
    Loose(u16),
    /// HM-339 (P-8 m3): the player's own frag grenade exploded at this
    /// place (fixed point, as [`QTransform::pos`]) in their game. The host's
    /// game makes the blast there, once, hurting its enemies as its own
    /// grenade would. Addressed to the grenade's id when it is shared, or to
    /// [`NO_ENTITY`]: a grenade taken from a player's backpack is made by
    /// that player's game alone and has no id.
    Blast([i32; 3]),
}

/// HM-339: the id a request about no shared entity is addressed to (a
/// [`Action::Blast`] of a grenade only the player's game has).
pub const NO_ENTITY: u32 = u32::MAX;

/// The resin every player has found this campaign (HM-43), as the host
/// keeps it: total units stored in any player's backpack, versioned like
/// every other state. `campaign` is the host's session, so a game's record
/// of what it was already given ([`crate::resin::Ledger`]) is never held
/// against another host's total. Not part of a map generation: it carries
/// across level changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resin {
    pub campaign: u64,
    pub ver: u32,
    pub total: u32,
}

/// Where a player's shot hit an enemy, as the shooter's game saw it on
/// the puppet it draws (HM-53, [`crate::enemies::group`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    /// The weapon's damage, before any weak-point scaling.
    pub dmg: i32,
    /// The part hit, numbered as the game numbers its hitgroups
    /// ([`crate::enemies::group`]).
    pub group: u8,
    /// The hit point relative to that part, in the enemy's own axes
    /// (forward, left, up), in quarter units.
    pub at: [i16; 3],
    /// Which way the shot went, in world axes: a unit vector in
    /// thousandths.
    pub dir: [i16; 3],
}

/// A client's summary of matching its entities to the host's list, so a
/// mismatch is seen at load rather than later as a desync.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchReport {
    pub matched: u32,
    /// The client's entities the host's list doesn't have.
    pub client_left: u32,
    /// The host's entities no client entity matched.
    pub host_left: u32,
    /// Entities that had a second candidate in range (still matched).
    pub ties: u32,
    /// Up to [`MATCH_SAMPLES`] leftovers as `class/name`, for the host's log.
    pub samples: Vec<String>,
}

pub const MATCH_SAMPLES: usize = 8;

/// One entity's place in the world: its version and state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub ver: u32,
    pub state: EntState,
}

/// What happened to an incoming STATE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// Newer than what we had: taken.
    New,
    /// Same or older version: dropped (a duplicate or a late copy).
    Stale,
    /// From another map generation: dropped.
    WrongGen,
}

/// Whether `new` comes after `old`, allowing for wrap-around.
pub fn newer(new: u32, old: u32) -> bool {
    (new.wrapping_sub(old) as i32) > 0
}

/// The world as one game knows it: on the host the truth, on a client the
/// host's state as last received. One structure for routing, snapshots and
/// digests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    gen: u32,
    map: String,
    list: Vec<Listed>,
    /// Whether the load-time list for this `gen` is complete.
    listed: bool,
    ents: BTreeMap<u32, Entry>,
    next_id: u32,
    checkpoint: Option<Checkpoint>,
    /// Newest motion per entity: (host tick, sample).
    motion: BTreeMap<u32, (u32, Moving)>,
    /// The resin found this campaign (HM-43). Kept across generations.
    resin: Option<Resin>,
    /// Host: the resin items already counted, by [`World::resin_key`], so
    /// no item counts twice. Kept across generations.
    resin_counted: BTreeSet<String>,
}

impl World {
    pub fn new() -> World {
        World::default()
    }

    pub fn gen(&self) -> u32 {
        self.gen
    }

    pub fn map(&self) -> &str {
        &self.map
    }

    /// The load-time list of this map generation (empty until it is
    /// complete on a client).
    pub fn list(&self) -> &[Listed] {
        &self.list
    }

    pub fn is_listed(&self) -> bool {
        self.listed
    }

    /// Every entity with a state, by id.
    pub fn entries(&self) -> &BTreeMap<u32, Entry> {
        &self.ents
    }

    pub fn get(&self, id: u32) -> Option<&Entry> {
        self.ents.get(&id)
    }

    pub fn checkpoint(&self) -> Option<&Checkpoint> {
        self.checkpoint.as_ref()
    }

    /// Newest motion per entity: (tick, sample).
    pub fn motion(&self) -> &BTreeMap<u32, (u32, Moving)> {
        &self.motion
    }

    /// The resin found this campaign, once the host has one (HM-43).
    pub fn resin(&self) -> Option<Resin> {
        self.resin
    }

    /// What makes a resin item the same item however often its map is
    /// loaded (HM-43): for one listed at map load, its map, class and place
    /// then (a reload or a level change gives it another id but not
    /// another place); for one the host's game made later, the map
    /// generation and its id. `None` for an id this generation lacks.
    pub fn resin_key(&self, id: u32) -> Option<String> {
        if let Some(l) = self.list.iter().find(|l| l.id == id) {
            let p = l.pos;
            return Some(format!(
                "{}/{}/{},{},{}",
                self.map, l.class, p[0], p[1], p[2]
            ));
        }
        let sp = self.ents.get(&id)?.state.spawn.as_ref()?;
        Some(format!("{}/{}/g{}/{id}", self.map, sp.class, self.gen))
    }

    // ---- the host's resin (HM-43) ----

    /// Starts the host's resin count for campaign `campaign` at 0.
    pub fn start_resin(&mut self, campaign: u64) {
        self.resin = Some(Resin {
            campaign,
            ver: 1,
            total: 0,
        });
        self.resin_counted.clear();
    }

    /// Counts `amount` units of resin from item `id` once: returns the new
    /// resin state, or why it doesn't count (an item already counted, one
    /// this generation lacks, no count started).
    pub fn count_resin(&mut self, id: u32, amount: u32) -> Result<Resin, String> {
        let key = self
            .resin_key(id)
            .ok_or_else(|| format!("no entity {id} in this map generation"))?;
        let Some(r) = self.resin.as_mut() else {
            return Err("no resin count started".into());
        };
        if amount == 0 {
            return Err("no resin (0)".into());
        }
        if !self.resin_counted.insert(key) {
            return Err(format!("resin item {id} was already counted"));
        }
        r.ver = r.ver.wrapping_add(1);
        r.total = r.total.saturating_add(amount);
        Ok(*r)
    }

    /// A client's side: the host's resin, taken when it is newer or from
    /// another campaign (a new host).
    pub fn apply_resin(&mut self, r: Resin) -> Applied {
        match self.resin {
            Some(old) if old.campaign == r.campaign && !newer(r.ver, old.ver) => Applied::Stale,
            _ => {
                self.resin = Some(r);
                Applied::New
            }
        }
    }

    // ---- the host's side ----

    /// A new map generation (a map load, level change or reload): forgets
    /// every entity of the old one. Returns the new `gen`.
    pub fn new_gen(&mut self, map: &str) -> u32 {
        self.gen = self.gen.wrapping_add(1).max(1);
        self.enter(self.gen, map);
        self.gen
    }

    /// Sets the load-time list (host: its own entities, ids as given).
    pub fn set_list(&mut self, list: Vec<Listed>) {
        self.next_id = list
            .iter()
            .map(|l| l.id)
            .max()
            .unwrap_or(0)
            .wrapping_add(1)
            .max(1);
        self.list = list;
        self.listed = true;
    }

    /// Sets an entity's state, quantised already by the caller's types.
    /// Returns the new version when anything changed, `None` when it is the
    /// state the entity already has (nothing to send).
    pub fn set(&mut self, id: u32, state: EntState) -> Option<u32> {
        match self.ents.get_mut(&id) {
            Some(e) if e.state == state => None,
            Some(e) => {
                e.ver = e.ver.wrapping_add(1);
                e.state = state;
                let (ver, gone) = (e.ver, gone(&e.state));
                if gone {
                    // HM-35: a removed or broken entity's last sample would
                    // bring a newcomer's copy back to life.
                    self.motion.remove(&id);
                }
                Some(ver)
            }
            None => {
                if state == EntState::default() {
                    return None; // the state every listed entity starts in
                }
                if gone(&state) {
                    self.motion.remove(&id);
                }
                self.ents.insert(id, Entry { ver: 1, state });
                Some(1)
            }
        }
    }

    /// The state an entity has now (the default for a listed one never
    /// changed).
    pub fn state_of(&self, id: u32) -> EntState {
        self.ents
            .get(&id)
            .map(|e| e.state.clone())
            .unwrap_or_default()
    }

    /// An entity's class, if it is in this generation (listed at load or
    /// made since).
    pub fn class_of(&self, id: u32) -> Option<&str> {
        if let Some(sp) = self.ents.get(&id).and_then(|e| e.state.spawn.as_ref()) {
            return Some(&sp.class);
        }
        self.list
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.class.as_str())
    }

    /// Where an entity is as far as this world knows, in game units: its
    /// newest motion, else where it came to rest, else where it was made or
    /// listed.
    pub fn place_of(&self, id: u32) -> Option<[f32; 3]> {
        let unq = |p: [i32; 3]| p.map(|v| v as f32 / POS_SCALE);
        if let Some((_, m)) = self.motion.get(&id) {
            return Some(unq(m.at.pos));
        }
        if let Some(e) = self.ents.get(&id) {
            if let Some(r) = &e.state.rest {
                return Some(unq(r.pos));
            }
            if let Some(sp) = &e.state.spawn {
                return Some(unq(sp.at.pos));
            }
        }
        self.list.iter().find(|l| l.id == id).map(|l| unq(l.pos))
    }

    /// Gives an entity the host's game made later the next id. Returns the
    /// id and the version of its first state.
    pub fn spawn(&mut self, mut state: EntState, spawn: Spawn) -> (u32, u32) {
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        state.spawn = Some(spawn);
        self.ents.insert(id, Entry { ver: 1, state });
        (id, 1)
    }

    /// Records the host's newest motion for an entity.
    pub fn set_motion(&mut self, tick: u32, m: Moving) {
        self.motion.insert(m.id, (tick, m));
    }

    /// Forgets an entity's motion (it came to rest: the rest is the truth).
    pub fn clear_motion(&mut self, id: u32) {
        self.motion.remove(&id);
    }

    /// Sets the checkpoint; returns its new version.
    pub fn set_checkpoint(&mut self, name: &str, at: QTransform) -> u32 {
        let ver = self
            .checkpoint
            .as_ref()
            .map_or(1, |c| c.ver.wrapping_add(1));
        self.checkpoint = Some(Checkpoint {
            ver,
            name: name.to_string(),
            at,
        });
        ver
    }

    // ---- a client's side ----

    /// The host moved to `gen`: forget the old one.
    pub fn enter(&mut self, gen: u32, map: &str) {
        self.gen = gen;
        self.map = map.to_string();
        self.list.clear();
        self.listed = false;
        self.ents.clear();
        self.motion.clear();
        self.next_id = 1;
        self.checkpoint = None;
    }

    /// One part of the host's load-time list. Parts arrive in order on the
    /// reliable channel; the list is complete after the last one.
    pub fn take_list_part(
        &mut self,
        gen: u32,
        part: u16,
        parts: u16,
        ents: Vec<Listed>,
    ) -> Applied {
        if gen != self.gen {
            return Applied::WrongGen;
        }
        if part == 0 {
            self.list.clear();
            self.listed = false;
        }
        self.list.extend(ents);
        if part + 1 >= parts {
            self.listed = true;
        }
        Applied::New
    }

    /// A STATE from the host: taken only when it is for this `gen` and newer
    /// than what we have.
    pub fn apply(&mut self, gen: u32, id: u32, ver: u32, state: EntState) -> Applied {
        if gen != self.gen {
            return Applied::WrongGen;
        }
        match self.ents.get_mut(&id) {
            Some(e) if !newer(ver, e.ver) => Applied::Stale,
            Some(e) => {
                e.ver = ver;
                e.state = state;
                Applied::New
            }
            None => {
                self.ents.insert(id, Entry { ver, state });
                Applied::New
            }
        }
    }

    /// A MOTION sample: taken only when it is for this `gen` and newer (by
    /// tick) than the last one for that entity.
    /// A sample under another ownership epoch than the entity's state has
    /// is dropped too (HM-31: motion from an old owner, or sent before a
    /// rest, never moves anything).
    pub fn apply_motion(&mut self, gen: u32, tick: u32, m: Moving) -> Applied {
        if gen != self.gen {
            return Applied::WrongGen;
        }
        if let Some((old, _)) = self.motion.get(&m.id) {
            if !newer(tick, *old) {
                return Applied::Stale;
            }
        }
        if m.epoch != self.state_of(m.id).epoch {
            return Applied::Stale;
        }
        self.motion.insert(m.id, (tick, m));
        Applied::New
    }

    /// A checkpoint from the host, taken when newer.
    pub fn apply_checkpoint(&mut self, gen: u32, cp: Checkpoint) -> Applied {
        if gen != self.gen {
            return Applied::WrongGen;
        }
        if let Some(old) = &self.checkpoint {
            if !newer(cp.ver, old.ver) {
                return Applied::Stale;
            }
        }
        self.checkpoint = Some(cp);
        Applied::New
    }

    // ---- snapshots (HM-35) ----

    /// The host's world as a snapshot: everything a game that joins or
    /// comes back late needs, read from this same structure. With `only`,
    /// just those entities (the desync repair, HM-40): their states and
    /// motion, without the list or the checkpoint.
    ///
    /// The motion of an entity that is removed or broken is left out: its
    /// last sample would bring a newcomer's copy back.
    pub fn snapshot(&self, only: Option<&BTreeSet<u32>>) -> Snapshot {
        let wanted = |id: &u32| only.map_or(true, |o| o.contains(id));
        let full = only.is_none();
        Snapshot {
            gen: self.gen,
            map: self.map.clone(),
            list: (full && self.listed).then(|| self.list.clone()),
            states: self
                .ents
                .iter()
                .filter(|(id, _)| wanted(id))
                .map(|(id, e)| (*id, e.ver, e.state.clone()))
                .collect(),
            checkpoint: if full { self.checkpoint.clone() } else { None },
            resin: if full { self.resin } else { None },
            motion: self
                .motion
                .iter()
                .filter(|(id, _)| wanted(id) && !gone(&self.state_of(**id)))
                .map(|(_, (tick, m))| (*tick, *m))
                .collect(),
        }
    }

    /// Takes a snapshot the way live messages are taken: each part through
    /// the same versioned apply ([`World::apply`], [`World::apply_motion`],
    /// [`World::apply_checkpoint`]), so a snapshot that crosses live
    /// messages can't take anything back to an older state. A snapshot of
    /// another map generation is dropped whole. Returns how many states
    /// were new and how many were stale.
    pub fn apply_snapshot(&mut self, s: &Snapshot) -> (usize, usize) {
        if let Some(r) = s.resin {
            // HM-43: the campaign's resin is not part of a generation.
            self.apply_resin(r);
        }
        if s.gen != self.gen {
            return (0, 0);
        }
        if let Some(list) = &s.list {
            if !self.listed {
                self.take_list_part(s.gen, 0, 1, list.clone());
            }
        }
        let (mut new, mut stale) = (0, 0);
        for (id, ver, state) in &s.states {
            match self.apply(s.gen, *id, *ver, state.clone()) {
                Applied::New => new += 1,
                _ => stale += 1,
            }
        }
        if let Some(cp) = &s.checkpoint {
            self.apply_checkpoint(s.gen, cp.clone());
        }
        for (tick, m) in &s.motion {
            self.apply_motion(s.gen, *tick, *m);
        }
        (new, stale)
    }
}

/// Removed or broken: gone from the host's game for good.
fn gone(state: &EntState) -> bool {
    state.has(flags::REMOVED) || state.has(flags::BROKEN)
}

/// The host's world for one map generation, as a game joining or coming
/// back late gets it (HM-35): the load-time list, every entity's (id, ver,
/// whole state) (doors, fired one-shot logic, solved puzzles, removed and
/// broken entities, props' rests, enemies' health, what the host spawned),
/// the checkpoint and the newest motion (moving props, living enemies).
/// Built by [`World::snapshot`] and taken by [`World::apply_snapshot`];
/// the session sends it as ordinary world messages, in this order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub gen: u32,
    pub map: String,
    /// The load-time list (a full snapshot of a listed generation only).
    pub list: Option<Vec<Listed>>,
    /// (id, ver, state), by id.
    pub states: Vec<(u32, u32, EntState)>,
    pub checkpoint: Option<Checkpoint>,
    /// The resin found this campaign (a full snapshot only, HM-43).
    pub resin: Option<Resin>,
    /// (host tick, sample), by id.
    pub motion: Vec<(u32, Moving)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(flags: u16, hp: Option<i32>) -> EntState {
        EntState {
            flags,
            health: hp,
            ..EntState::default()
        }
    }

    #[test]
    fn quantising_is_idempotent_and_close() {
        let t = Transform {
            pos: [123.456, -7.01, 0.015],
            ang: [-90.004, 179.999, -180.0],
        };
        let q = QTransform::from_transform(&t);
        let back = q.to_transform();
        assert_eq!(QTransform::from_transform(&back), q);
        for k in 0..3 {
            assert!((back.pos[k] - t.pos[k]).abs() <= 0.5 / POS_SCALE + 1e-4);
        }
        // -180 is written as 180: one number for one direction.
        assert_eq!(q.ang[2], 18000);
        assert_eq!(q.ang[1], 18000);
        assert_eq!(q_ang(540.0), 18000);
        assert_eq!(q_ang(-190.0), 17000);
        assert_eq!(q_ang(f32::NAN), 0);
        assert_eq!(q_pos(f32::INFINITY), 0);
    }

    #[test]
    fn the_host_bumps_the_version_only_on_a_change() {
        let mut w = World::new();
        w.new_gen("m");
        assert_eq!(w.set(5, EntState::default()), None);
        assert_eq!(w.set(5, st(flags::OPEN, None)), Some(1));
        assert_eq!(w.set(5, st(flags::OPEN, None)), None);
        assert_eq!(w.set(5, st(0, None)), Some(2));
        assert_eq!(w.get(5).unwrap().ver, 2);
    }

    #[test]
    fn a_state_applied_twice_is_applied_once() {
        let mut w = World::new();
        w.enter(3, "m");
        assert_eq!(w.apply(3, 9, 4, st(flags::REMOVED, None)), Applied::New);
        let once = w.clone();
        assert_eq!(w.apply(3, 9, 4, st(flags::REMOVED, None)), Applied::Stale);
        assert_eq!(w, once);
    }

    #[test]
    fn a_stale_version_is_dropped() {
        let mut w = World::new();
        w.enter(1, "m");
        w.apply(1, 2, 7, st(flags::OPEN, None));
        assert_eq!(w.apply(1, 2, 6, st(0, None)), Applied::Stale);
        assert_eq!(w.get(2).unwrap().state.flags, flags::OPEN);
        // Versions wrap around.
        w.apply(1, 3, u32::MAX, st(0, Some(5)));
        assert_eq!(w.apply(1, 3, 0, st(0, Some(4))), Applied::New);
    }

    #[test]
    fn another_generation_is_dropped() {
        let mut w = World::new();
        w.enter(2, "m");
        assert_eq!(w.apply(1, 2, 7, st(flags::OPEN, None)), Applied::WrongGen);
        assert_eq!(w.apply(3, 2, 7, st(flags::OPEN, None)), Applied::WrongGen);
        assert_eq!(
            w.apply_motion(
                1,
                5,
                Moving {
                    id: 2,
                    ..Moving::default()
                }
            ),
            Applied::WrongGen
        );
        assert!(w.entries().is_empty());
        assert!(w.motion().is_empty());
    }

    #[test]
    fn newer_first_then_older_ends_on_the_newer() {
        let mut w = World::new();
        w.enter(1, "m");
        assert_eq!(w.apply(1, 4, 2, st(0, Some(10))), Applied::New);
        assert_eq!(w.apply(1, 4, 1, st(0, Some(50))), Applied::Stale);
        assert_eq!(w.get(4).unwrap().state.health, Some(10));
        let a = QTransform {
            pos: [1, 2, 3],
            ang: [0, 0, 0],
        };
        let b = QTransform {
            pos: [9, 9, 9],
            ang: [0, 0, 0],
        };
        let mv = |at| Moving {
            id: 4,
            at,
            ..Moving::default()
        };
        assert_eq!(w.apply_motion(1, 11, mv(b)), Applied::New);
        assert_eq!(w.apply_motion(1, 10, mv(a)), Applied::Stale);
        assert_eq!(w.motion()[&4], (11, mv(b)));
        // Another epoch than the state's: dropped.
        w.apply(
            1,
            4,
            3,
            EntState {
                epoch: 2,
                ..EntState::default()
            },
        );
        assert_eq!(w.apply_motion(1, 12, mv(a)), Applied::Stale);
        let mut m = mv(a);
        m.epoch = 2;
        assert_eq!(w.apply_motion(1, 12, m), Applied::New);
    }

    #[test]
    fn a_new_generation_forgets_the_old_one() {
        let mut w = World::new();
        let g1 = w.new_gen("a");
        w.set_list(vec![Listed {
            id: 7,
            class: "prop_physics".into(),
            name: String::new(),
            pos: [0; 3],
        }]);
        w.set(7, st(flags::REMOVED, None));
        let g2 = w.new_gen("b");
        assert_ne!(g1, g2);
        assert!(w.entries().is_empty() && w.list().is_empty());
        assert_eq!(w.map(), "b");
    }

    #[test]
    fn spawned_entities_get_ids_after_the_list() {
        let mut w = World::new();
        w.new_gen("a");
        w.set_list(
            (1..=3)
                .map(|id| Listed {
                    id,
                    class: "c".into(),
                    name: String::new(),
                    pos: [0; 3],
                })
                .collect(),
        );
        let (a, _) = w.spawn(EntState::default(), Spawn::default());
        let (b, _) = w.spawn(EntState::default(), Spawn::default());
        assert_eq!((a, b), (4, 5));
        assert!(w.get(4).unwrap().state.spawn.is_some());
    }

    #[test]
    fn list_parts_complete_in_order() {
        let mut w = World::new();
        w.enter(4, "m");
        let one = |id| Listed {
            id,
            class: "c".into(),
            name: "n".into(),
            pos: [0; 3],
        };
        assert_eq!(w.take_list_part(3, 0, 2, vec![one(1)]), Applied::WrongGen);
        w.take_list_part(4, 0, 2, vec![one(1)]);
        assert!(!w.is_listed());
        w.take_list_part(4, 1, 2, vec![one(2)]);
        assert!(w.is_listed());
        assert_eq!(w.list().len(), 2);
    }
}
