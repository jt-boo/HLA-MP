//! Physics props (HM-31): who simulates each one, what is sent, and how
//! other games play it back. The rules are in `docs/systems/shared-world.md`
//! ("Physics props") and the measurements behind them in
//! `docs/research/puzzles-and-physics.md`.
//!
//! - **Ownership with an epoch.** Every prop's state has an owner (the
//!   host's game by default, [`NO_OWNER`]) and an epoch. A player's game
//!   takes a prop at once when its player picks it up, pulls or pushes it,
//!   and asks the host with the epoch it had ([`claim`]); the host grants
//!   the first claim for that epoch and bumps the epoch, so a second claim
//!   made against the same epoch is refused and its game drops the prop.
//!   A rest ([`rest`], [`host_rest`]) bumps the epoch too. Motion from a
//!   game that isn't the owner, or under an older epoch, is ignored
//!   everywhere ([`takes_motion`]).
//! - **Rest is the truth.** The owner keeps a thrown prop until it
//!   settles, then sends where it came to rest; ownership goes back to the
//!   host and every game sets exactly that transform.
//! - **Budget.** Only props that moved are sent; held and thrown ones 30
//!   times a second, others 10, chosen each beat by a priority that grows
//!   with the time since a prop was last sent and how far it moved
//!   ([`Budget`]).
//! - **Playback.** Games that don't simulate a prop play its samples back
//!   [`DELAY_MS`] behind, interpolated; past the newest sample they carry it
//!   on with its velocity for at most [`EXTRAPOLATE_MS`], then hold it.
//!   Small corrections blend in, jumps over [`SNAP_UNITS`] are taken at once
//!   ([`Playback`]).

use std::collections::{BTreeMap, VecDeque};

use crate::msg::Transform;
use crate::world::{EntState, Hold, Moving, QTransform, World, NO_OWNER, POS_SCALE};

/// How far behind the newest sample other games play a prop back: about
/// three samples at 30 a second, room for a late packet.
pub const DELAY_MS: f64 = 100.0;
/// How long a prop is carried on with its velocity past the newest sample.
pub const EXTRAPOLATE_MS: f64 = 200.0;
/// A correction larger than this (game units) is taken at once.
pub const SNAP_UNITS: f32 = 32.0;
/// The share of a small correction taken each beat.
pub const BLEND: f32 = 0.5;
/// The fastest a prop is ever handed over or carried on (units a second):
/// a late or duplicated sample can't fling one.
pub const MAX_SPEED: f32 = 2000.0;
/// How often a held or thrown prop is sent, and any other moving prop.
pub const FAST_EVERY_MS: f64 = 1000.0 / 30.0;
pub const SLOW_EVERY_MS: f64 = 100.0;
/// Most props sent in one beat (one motion message).
pub const PER_BEAT: usize = crate::msg::MAX_MOTION;
/// A playback with no new sample for this long past its newest is done.
pub const PLAYBACK_DONE_MS: f64 = 1500.0;

/// Classes shared as physics props (the addon's `MOVING`).
pub fn is_prop(class: &str) -> bool {
    [
        "prop_physics",
        "func_physbox",
        "item_",
        "prop_dry_erase_marker",
    ]
    .iter()
    .any(|p| class.starts_with(p))
}

fn prop_state(world: &World, id: u32) -> Result<(String, EntState), String> {
    let class = world
        .class_of(id)
        .ok_or_else(|| format!("no entity {id} in this map generation"))?
        .to_string();
    if !is_prop(&class) {
        return Err(format!("a {class} is not a physics prop"));
    }
    let s = world.state_of(id);
    if s.has(crate::world::flags::REMOVED) {
        return Err(format!("the {class} is already gone"));
    }
    Ok((class, s))
}

/// The host's answer to a claim from `slot` (the host's own player is slot
/// 0) made against `epoch`: the prop's new state, or why not. Granted only
/// for the prop's current epoch and when nobody else owns it; the epoch
/// goes up, so any other claim made against the same epoch loses.
pub fn claim(world: &World, id: u32, slot: u8, epoch: u16) -> Result<EntState, String> {
    let (class, s) = prop_state(world, id)?;
    if s.owner == slot {
        return Err(format!("slot {slot} already owns the {class}"));
    }
    if s.owner != NO_OWNER {
        return Err(format!(
            "slot {} holds the {class} (until it settles)",
            s.owner
        ));
    }
    if epoch != s.epoch {
        return Err(format!(
            "claimed under epoch {epoch}, the {class} is at epoch {}: another claim or a rest came first",
            s.epoch
        ));
    }
    let mut new = s;
    new.owner = slot;
    new.epoch = new.epoch.wrapping_add(1);
    new.hold = None;
    Ok(new)
}

/// The owner's prop came to rest at `at`: ownership goes back to the host
/// and the rest is the truth. Only from the owner, under its epoch.
pub fn rest(
    world: &World,
    id: u32,
    slot: u8,
    epoch: u16,
    at: QTransform,
) -> Result<EntState, String> {
    let (class, s) = prop_state(world, id)?;
    if s.owner != slot {
        return Err(format!("slot {slot} doesn't own the {class}"));
    }
    if epoch != s.epoch {
        return Err(format!(
            "a rest under epoch {epoch}, the {class} is at epoch {}",
            s.epoch
        ));
    }
    Ok(rested(s, at))
}

fn rested(mut s: EntState, at: QTransform) -> EntState {
    s.owner = NO_OWNER;
    s.epoch = s.epoch.wrapping_add(1);
    s.rest = Some(at);
    s.hold = None;
    // A rest after a claim or a fall: the prop moved freely (HM-74).
    s.flags &= !crate::world::flags::TIED;
    s
}

/// The host's own game settled a prop it simulates (nobody's, or the host
/// player's): the new rest. `tied`: it still hangs on its constraints there
/// (HM-74, a lid swung open), so clients set their tied copies there rather
/// than breaking them loose. `None` when a client owns it (its game says
/// where it rests).
pub fn host_rest(world: &World, id: u32, at: QTransform, tied: bool) -> Option<EntState> {
    let (_, s) = prop_state(world, id).ok()?;
    if s.owner != NO_OWNER && s.owner != 0 {
        return None;
    }
    if s.owner == NO_OWNER && s.rest == Some(at) && s.has(crate::world::flags::TIED) == tied {
        return None; // already there
    }
    let mut new = rested(s, at);
    if tied {
        new.flags |= crate::world::flags::TIED;
    }
    Some(new)
}

/// The host's own game saw prop `id` come loose (HM-79: none of its
/// constraints is left): it is [`LOOSE`](crate::world::flags::LOOSE) from
/// now on, and no longer [`TIED`](crate::world::flags::TIED), whoever
/// simulates it. Owner, epoch and rest stay. `None` when it already is.
pub fn host_loose(world: &World, id: u32) -> Option<EntState> {
    use crate::world::flags::{LOOSE, TIED};
    let (_, s) = prop_state(world, id).ok()?;
    if s.has(LOOSE) {
        return None;
    }
    let mut new = s;
    new.flags = (new.flags | LOOSE) & !TIED;
    Some(new)
}

/// The owner's game saw its prop come loose (HM-79: its player pulled it
/// off its constraints). Only from the owner, under its epoch.
pub fn loose(world: &World, id: u32, slot: u8, epoch: u16) -> Result<EntState, String> {
    let (class, s) = prop_state(world, id)?;
    if s.owner != slot || epoch != s.epoch {
        return Err(format!(
            "slot {slot} doesn't own the {class} under epoch {epoch}"
        ));
    }
    host_loose(world, id).ok_or_else(|| format!("the {class} is loose already"))
}

/// The owner's player holds the prop in a hand, or let go of it.
pub fn hold(
    world: &World,
    id: u32,
    slot: u8,
    epoch: u16,
    h: Option<Hold>,
) -> Result<EntState, String> {
    let (class, mut s) = prop_state(world, id)?;
    if s.owner != slot || epoch != s.epoch {
        return Err(format!(
            "slot {slot} doesn't own the {class} under epoch {epoch}"
        ));
    }
    s.hold = h;
    Ok(s)
}

/// The props `slot` owned when it left (HM-31): each goes back to the host
/// where it was last seen (its newest motion, else its rest), under a new
/// epoch, so the host's game simulates it again.
pub fn orphaned(world: &World, slot: u8) -> Vec<(u32, EntState)> {
    world
        .entries()
        .iter()
        .filter(|(_, e)| e.state.owner == slot && slot != 0)
        .map(|(id, e)| {
            let at = world
                .motion()
                .get(id)
                .map(|(_, m)| m.at)
                .or(e.state.rest)
                .unwrap_or_default();
            (*id, rested(e.state.clone(), at))
        })
        .collect()
}

/// Whether a sample of a prop from `from` (a slot; the host's game is 0)
/// under `epoch` may move it. A prop nobody owns is the host's game's.
pub fn takes_motion(state: &EntState, from: u8, epoch: u16) -> bool {
    let owner = if state.owner == NO_OWNER {
        0
    } else {
        state.owner
    };
    owner == from && epoch == state.epoch
}

/// A velocity no faster than [`MAX_SPEED`], in whole units a second.
pub fn quantise_vel(v: [f32; 3]) -> [i16; 3] {
    let v = clamp_speed(v);
    v.map(|x| x.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16)
}

/// `v` scaled down to [`MAX_SPEED`] when faster (and 0 when not a number).
pub fn clamp_speed(v: [f32; 3]) -> [f32; 3] {
    if v.iter().any(|x| !x.is_finite()) {
        return [0.0; 3];
    }
    let s = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if s > MAX_SPEED {
        v.map(|x| x * MAX_SPEED / s)
    } else {
        v
    }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn unq(p: [i32; 3]) -> [f32; 3] {
    p.map(|v| v as f32 / POS_SCALE)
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

// ---- what to send ----

#[derive(Clone, Debug)]
struct Pending {
    m: Moving,
    fast: bool,
    fresh: bool,
    sent_ms: Option<f64>,
    sent_at: Option<[f32; 3]>,
}

/// Which moving props to send each beat (rule 6): the newest sample of each
/// prop that moved waits here; each beat the ones whose priority reached 1
/// go, highest first, at most `max`. Priority is the time since the prop
/// was last sent over its interval (fast or slow) plus the distance it
/// moved since in units of [`SNAP_UNITS`], so a prop that moves a lot, or
/// waited long, goes first and none waits for ever.
#[derive(Clone, Debug, Default)]
pub struct Budget {
    props: BTreeMap<u32, Pending>,
}

impl Budget {
    pub fn new() -> Budget {
        Budget::default()
    }

    /// The newest sample of a prop; `fast` for held and thrown ones.
    pub fn push(&mut self, m: Moving, fast: bool) {
        let p = self.props.entry(m.id).or_insert(Pending {
            m,
            fast,
            fresh: true,
            sent_ms: None,
            sent_at: None,
        });
        p.m = m;
        p.fast = fast;
        p.fresh = true;
    }

    /// Stops sending a prop (it came to rest, or is no longer ours).
    pub fn forget(&mut self, id: u32) {
        self.props.remove(&id);
    }

    pub fn clear(&mut self) {
        self.props.clear();
    }

    /// Whether any sample waits to be sent.
    pub fn has_waiting(&self) -> bool {
        self.props.values().any(|p| p.fresh)
    }

    fn priority(p: &Pending, now_ms: f64) -> f32 {
        let every = if p.fast { FAST_EVERY_MS } else { SLOW_EVERY_MS };
        let Some(sent) = p.sent_ms else {
            return f32::INFINITY;
        };
        // A little early is fine: beats are not exactly on time.
        let waited = ((now_ms - sent) / (every * 0.9)) as f32;
        let moved = p
            .sent_at
            .map_or(0.0, |a| dist(a, unq(p.m.at.pos)) / SNAP_UNITS);
        waited + moved
    }

    /// The samples to send now.
    pub fn take(&mut self, now_ms: f64, max: usize) -> Vec<Moving> {
        let mut due: Vec<(f32, u32)> = self
            .props
            .iter()
            .filter(|(_, p)| p.fresh)
            .map(|(id, p)| (Budget::priority(p, now_ms), *id))
            .filter(|(pr, _)| *pr >= 1.0)
            .collect();
        due.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        due.truncate(max);
        due.into_iter()
            .map(|(_, id)| {
                let p = self.props.get_mut(&id).expect("listed above");
                p.fresh = false;
                p.sent_ms = Some(now_ms);
                p.sent_at = Some(unq(p.m.at.pos));
                p.m
            })
            .collect()
    }
}

// ---- playing other games' props back ----

/// The host's clock as seen from here: samples carry the host's time in
/// milliseconds, and the smallest gap seen between our clock and theirs is
/// the fastest a packet came. Playback runs [`DELAY_MS`] behind that, which
/// leaves room for packets slower than the fastest.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    offset: Option<f64>,
    last_local: f64,
}

impl Clock {
    pub fn new() -> Clock {
        Clock::default()
    }

    /// A sample stamped `tick` (host ms) arrived at `local_ms`.
    pub fn observe(&mut self, local_ms: f64, tick: u32) {
        let o = local_ms - tick as f64;
        // The gap may grow slowly (clock drift): let it creep up by 1 ms a
        // second, and drop at once to any smaller gap.
        let crept = self
            .offset
            .map(|old| old + (local_ms - self.last_local).max(0.0) * 0.001);
        self.offset = Some(crept.map_or(o, |c| c.min(o)));
        self.last_local = local_ms;
    }

    /// The host's time now, once a sample came.
    pub fn host_now(&self, local_ms: f64) -> Option<f64> {
        self.offset.map(|o| local_ms - o)
    }

    pub fn reset(&mut self) {
        *self = Clock::default();
    }
}

/// What a playback shows at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: Transform,
    /// Its velocity (units a second), for a hand-over: a game that takes the
    /// prop over lets it go on with this.
    pub vel: [f32; 3],
    /// What an enemy is doing (HM-32): the newest sample's at or before
    /// that moment, never a blend.
    pub anim: u16,
}

/// One prop played back from another game's samples (rule 3).
#[derive(Clone, Debug, Default)]
pub struct Playback {
    samples: VecDeque<(f64, Moving)>,
    shown: Option<(f64, Shown)>,
    /// HM-100: how the last [`Playback::sample`] placed the prop (see
    /// [`Playback::mode`]).
    mode: Mode,
}

/// HM-100: how a playback placed a prop at a moment, decided by the branch
/// it took (never by comparing places afterwards).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    /// Exactly the samples' place: a sample at or after that time had come,
    /// and no correction was still being blended in.
    #[default]
    OnPath,
    /// Past the newest sample (the next one late or lost): carried on from
    /// the newest sample, taken at `from` (host ms), at `speed` (units a
    /// second, already clamped) for at most [`EXTRAPOLATE_MS`], then held.
    Carried { from: f64, speed: f32 },
    /// The samples had come, but a correction (after a carry, or a path the
    /// newest samples changed) was still being blended in.
    Easing,
}

impl Playback {
    pub fn new() -> Playback {
        Playback::default()
    }

    /// A sample taken at `tick_ms` (the host's clock). Older samples than
    /// the newest are put in order; repeats are dropped.
    pub fn push(&mut self, tick_ms: f64, m: Moving) {
        if self.samples.iter().any(|(t, _)| *t == tick_ms) {
            return;
        }
        let i = self.samples.partition_point(|(t, _)| *t < tick_ms);
        self.samples.insert(i, (tick_ms, m));
        while self.samples.len() > 16 {
            self.samples.pop_front();
        }
    }

    /// The newest sample's time.
    pub fn newest(&self) -> Option<f64> {
        self.samples.back().map(|(t, _)| *t)
    }

    /// Whether the playback has nothing more to show at `t` (host ms).
    pub fn done(&self, t: f64) -> bool {
        self.newest()
            .map_or(true, |n| t - DELAY_MS > n + PLAYBACK_DONE_MS)
    }

    /// Where the samples put the prop at `t` (host ms), before smoothing.
    fn target(&self, t: f64) -> Option<Shown> {
        let (t0, first) = self.samples.front()?;
        if t <= *t0 {
            return Some(Shown {
                at: first.at.to_transform(),
                vel: [0.0; 3],
                anim: first.anim,
            });
        }
        for w in self.samples.iter().collect::<Vec<_>>().windows(2) {
            let (ta, a) = w[0];
            let (tb, b) = w[1];
            if t <= *tb {
                let k = ((t - ta) / (tb - ta)) as f32;
                let (pa, pb) = (a.at.to_transform(), b.at.to_transform());
                let mut at = pa;
                for i in 0..3 {
                    at.pos[i] = pa.pos[i] + (pb.pos[i] - pa.pos[i]) * k;
                    at.ang[i] = wrap(pa.ang[i] + wrap(pb.ang[i] - pa.ang[i]) * k);
                }
                let span = ((tb - ta) / 1000.0) as f32;
                let vel = clamp_speed([0, 1, 2].map(|i| (pb.pos[i] - pa.pos[i]) / span));
                let anim = if t >= *tb { b.anim } else { a.anim };
                return Some(Shown { at, vel, anim });
            }
        }
        let (tn, last) = self.samples.back()?;
        let ahead = ((t - tn).min(EXTRAPOLATE_MS) / 1000.0) as f32;
        let vel = clamp_speed(last.vel.map(|v| v as f32));
        let mut at = last.at.to_transform();
        for i in 0..3 {
            at.pos[i] += vel[i] * ahead;
        }
        // Held still after the extrapolation runs out: no velocity to hand
        // over from a guess.
        let vel = if t - tn > EXTRAPOLATE_MS {
            [0.0; 3]
        } else {
            vel
        };
        Some(Shown {
            at,
            vel,
            anim: last.anim,
        })
    }

    /// What to show at `t` (host ms, already [`DELAY_MS`] behind): the
    /// samples' place, with a small correction blended in over a few beats
    /// and a large one taken at once.
    pub fn sample(&mut self, t: f64) -> Option<Shown> {
        let target = self.target(t)?;
        // Whether the place given is the target itself, by the branch taken.
        let mut exact = true;
        let out = match self.shown {
            Some((tp, prev)) if t > tp => {
                // HM-99: carry the last shown place along the samples' own
                // path from `tp` to `t` (not on at the newest segment's
                // velocity), so a beat that spans a change of speed (a
                // slow or busy machine steps seldom) still lands on the
                // path. Only what the newest samples changed about the
                // path is a correction to blend in.
                let then = self.target(tp).map_or(prev.at.pos, |s| s.at.pos);
                let predicted: [f32; 3] =
                    [0, 1, 2].map(|i| prev.at.pos[i] + (target.at.pos[i] - then[i]));
                if dist(predicted, target.at.pos) > SNAP_UNITS {
                    target
                } else {
                    let mut at = target.at;
                    for i in 0..3 {
                        at.pos[i] = predicted[i] + (target.at.pos[i] - predicted[i]) * BLEND;
                        // Within one quantum: take the target exactly.
                        if (at.pos[i] - target.at.pos[i]).abs() < 0.5 / POS_SCALE {
                            at.pos[i] = target.at.pos[i];
                        } else {
                            exact = false;
                        }
                    }
                    Shown {
                        at,
                        vel: target.vel,
                        anim: target.anim,
                    }
                }
            }
            _ => target,
        };
        self.mode = match self.samples.back() {
            Some((n, last)) if t > *n => Mode::Carried {
                from: *n,
                speed: {
                    let v = clamp_speed(last.vel.map(|v| v as f32));
                    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
                },
            },
            _ if exact => Mode::OnPath,
            _ => Mode::Easing,
        };
        self.shown = Some((t, out));
        Some(out)
    }

    /// HM-100: how the last place [`Playback::sample`] gave was placed.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// HM-99: whether the last place [`Playback::sample`] gave is exactly
    /// the samples' place at its time ([`Mode::OnPath`]). Not on the path:
    /// carried on past the newest sample (the next one late or lost), or
    /// easing back onto the path after that.
    pub fn on_path(&self) -> bool {
        self.mode == Mode::OnPath
    }
}

/// How long a [`Trail`] keeps its places (ms).
pub const TRAIL_MS: f64 = 3000.0;

/// HM-76: the last few seconds of where a prop was, by the host's clock:
/// on the host the samples it sent, on a client the places it wrote to its
/// game. A check compares a moving prop in a client's game with the host's
/// place at the client's playback time (the host's sample from
/// [`DELAY_MS`] earlier), not with the host's newest.
#[derive(Clone, Debug, Default)]
pub struct Trail {
    places: VecDeque<(f64, Transform)>,
    /// HM-99: the times of places a playback showed off the samples' path,
    /// and how ([`Playback::mode`]), oldest first.
    off_path: VecDeque<(f64, Mode)>,
}

impl Trail {
    /// A place at `t` (host ms); places older than [`TRAIL_MS`] before the
    /// newest are dropped. Out-of-order places are put in order.
    pub fn push(&mut self, t: f64, at: Transform) {
        self.push_shown(t, at, Mode::OnPath);
    }

    /// A place a playback showed at `t`, and how it placed it
    /// ([`Playback::mode`]).
    pub fn push_shown(&mut self, t: f64, at: Transform, mode: Mode) {
        let i = self.places.partition_point(|(u, _)| *u <= t);
        self.places.insert(i, (t, at));
        if mode != Mode::OnPath {
            let i = self.off_path.partition_point(|(u, _)| *u <= t);
            self.off_path.insert(i, (t, mode));
        }
        let newest = self.places.back().map_or(t, |(u, _)| *u);
        let old = |u: f64| u < newest - TRAIL_MS;
        while self.places.front().is_some_and(|(u, _)| old(*u)) {
            self.places.pop_front();
        }
        while self.off_path.front().is_some_and(|(u, _)| old(*u)) {
            self.off_path.pop_front();
        }
    }

    /// HM-99: whether the place at `t` was shown on the samples' path: not
    /// carried on past a late sample, nor easing back after one.
    pub fn on_path(&self, t: f64) -> bool {
        self.mode(t) == Mode::OnPath
    }

    /// HM-100: how the place at `t` was shown ([`Mode::OnPath`] for a place
    /// pushed with [`Trail::push`]).
    pub fn mode(&self, t: f64) -> Mode {
        self.off_path
            .iter()
            .find(|(u, _)| *u == t)
            .map_or(Mode::OnPath, |(_, m)| *m)
    }

    /// The newest place at or before `t`, with its time.
    pub fn last_at(&self, t: f64) -> Option<(f64, Transform)> {
        self.places.iter().rev().find(|(u, _)| *u <= t).copied()
    }

    /// Where the trail puts the prop at `t`: interpolated between the places
    /// around it as a playback does (angles the short way round), the
    /// newest one held after it. None before the oldest place.
    pub fn at(&self, t: f64) -> Option<Transform> {
        let (t0, _) = self.places.front()?;
        if t < *t0 {
            return None;
        }
        for (i, (tb, b)) in self.places.iter().enumerate() {
            if t <= *tb {
                if i == 0 || t == *tb {
                    return Some(*b);
                }
                let (ta, a) = self.places[i - 1];
                let k = ((t - ta) / (tb - ta)) as f32;
                let mut at = a;
                for j in 0..3 {
                    at.pos[j] = a.pos[j] + (b.pos[j] - a.pos[j]) * k;
                    at.ang[j] = wrap(a.ang[j] + wrap(b.ang[j] - a.ang[j]) * k);
                }
                return Some(at);
            }
        }
        self.places.back().map(|(_, b)| *b)
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// Its places, oldest first.
    pub fn places(&self) -> impl Iterator<Item = &(f64, Transform)> {
        self.places.iter()
    }
}

/// HM-100: how far (units, on any axis) and how much turned (degrees) a
/// place shown on the samples' path may be from the host's at that time.
/// Never widen it.
pub const SHOWN_LIMIT: f32 = 0.5;
/// The least share of compared places that must be on the samples' path.
pub const MIN_ON_PATH: f32 = 0.8;
/// After a correction, the place shown this many beats into easing back
/// (counted from 0), and every one after, is within [`SHOWN_LIMIT`] of the
/// host's. Beats, not time: a busy machine steps seldom, and the playback
/// takes [`BLEND`] of the correction each beat, so 7 beats leave at most
/// 1/256 of a correction under [`SNAP_UNITS`].
pub const EASE_BEATS: usize = 7;

/// What [`check_shown`] compared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checked {
    /// Places compared with the host's.
    pub compared: usize,
    /// Of those, the ones shown on the samples' path.
    pub on_path: usize,
}

impl Checked {
    /// The share of compared places on the samples' path.
    pub fn share(&self) -> f32 {
        self.on_path as f32 / self.compared.max(1) as f32
    }
}

/// The host's path length over `t0..t1` (its trail's places in between).
fn travel(sent: &Trail, t0: f64, t1: f64) -> f32 {
    let mut pts: Vec<[f32; 3]> = sent.at(t0).into_iter().map(|a| a.pos).collect();
    pts.extend(
        sent.places()
            .filter(|(u, _)| *u > t0 && *u < t1)
            .map(|(_, a)| a.pos),
    );
    pts.extend(sent.at(t1).map(|a| a.pos));
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// HM-100: every place a client showed for a moving prop (`shown`, with
/// how its playback placed each one) against the host's samples (`sent`),
/// up to `upto` (host ms). Every place is bounded, none left out:
/// - **on the path:** within [`SHOWN_LIMIT`] of the host's place then, on
///   every axis and angle;
/// - **carried on** past the newest sample: no further from that sample's
///   place than its speed times how long it was carried (at most
///   [`EXTRAPOLATE_MS`]), plus the share of a correction still being
///   blended in when the carry began, plus [`SHOWN_LIMIT`];
/// - **easing back:** within [`SHOWN_LIMIT`] of the host's place from the
///   [`EASE_BEATS`]th beat of easing on;
/// - **every beat:** it moved no more than the host's path did in that
///   time, plus the carry's own step, plus [`BLEND`] of how far off it was
///   (a snap takes all of it at once), plus [`SHOWN_LIMIT`];
/// - at least [`MIN_ON_PATH`] of the places compared are on the path.
pub fn check_shown(sent: &Trail, shown: &Trail, upto: f64) -> Result<Checked, String> {
    let secs = |ms: f64| (ms.clamp(0.0, EXTRAPOLATE_MS) / 1000.0) as f32;
    let off = |t: f64, at: &Transform| sent.at(t).map_or(0.0, |w| dist(at.pos, w.pos));
    let mut c = Checked {
        compared: 0,
        on_path: 0,
    };
    let mut prev: Option<(f64, Transform)> = None;
    // The carry under way: the newest sample's time, and how far off the
    // place before it was.
    let mut carry: Option<(f64, f32)> = None;
    let mut easing = 0usize;
    for (t, at) in shown.places().filter(|(t, _)| *t <= upto) {
        let (t, at) = (*t, *at);
        let Some(want) = sent.at(t) else { continue };
        c.compared += 1;
        let mode = shown.mode(t);
        let fail = |what: String| Err(format!("at {t} ({mode:?}): {what}"));
        match mode {
            Mode::OnPath => {
                c.on_path += 1;
                let d = (0..3)
                    .map(|i| (at.pos[i] - want.pos[i]).abs())
                    .fold(0.0, f32::max);
                let turn = (0..3)
                    .map(|i| wrap(at.ang[i] - want.ang[i]).abs())
                    .fold(0.0, f32::max);
                if !(d < SHOWN_LIMIT && turn < SHOWN_LIMIT) {
                    return fail(format!("shown {at:?}, the host's then {want:?}"));
                }
            }
            Mode::Carried { from, speed } => {
                if carry.map_or(true, |(f, _)| f != from) {
                    carry = Some((from, prev.map_or(0.0, |(u, p)| off(u, &p))));
                }
                let entry = carry.map_or(0.0, |(_, e)| e);
                let Some(newest) = sent.at(from) else {
                    return fail(format!("the host sent nothing by {from}"));
                };
                let d = dist(at.pos, newest.pos);
                let most = speed * secs(t - from) + BLEND * entry + SHOWN_LIMIT;
                if !(d <= most) {
                    return fail(format!(
                        "carried {d} from the sample at {from} ({:?}), at most {most}",
                        newest.pos
                    ));
                }
            }
            Mode::Easing => {
                let d = dist(at.pos, want.pos);
                if easing >= EASE_BEATS && !(d < SHOWN_LIMIT) {
                    return fail(format!(
                        "still {d} off the host's place {:?} after {easing} beats easing back",
                        want.pos
                    ));
                }
            }
        }
        if !matches!(mode, Mode::Carried { .. }) {
            carry = None;
        }
        easing = if mode == Mode::Easing { easing + 1 } else { 0 };
        if let Some((t0, p0)) = prev {
            let (step, ahead) = match mode {
                Mode::Carried { from, speed } => (
                    speed * (secs(t - from) - secs(t0 - from)),
                    speed * secs(t0 - from),
                ),
                _ => (0.0, 0.0),
            };
            let jump = dist(at.pos, p0.pos);
            let most = travel(sent, t0, t) + step + BLEND * (off(t0, &p0) + ahead) + SHOWN_LIMIT;
            if !(jump <= most) {
                return fail(format!(
                    "jumped {jump} in one beat from {t0}, at most {most}"
                ));
            }
        }
        prev = Some((t, at));
    }
    if c.compared == 0 {
        return Err("no places compared".into());
    }
    if c.share() < MIN_ON_PATH {
        return Err(format!(
            "only {} of {} places ({:.0}%) on the samples' path, at least {:.0}% wanted",
            c.on_path,
            c.compared,
            c.share() * 100.0,
            MIN_ON_PATH * 100.0
        ));
    }
    Ok(c)
}

/// A transform composed with another (`parent` then `local`), and the
/// inverse: where `child` sits in `parent`'s frame. Angles are the game's
/// (pitch, yaw, roll) in degrees. Used to put a held prop in its holder's
/// hand (rule 5).
pub mod frame {
    use crate::msg::Transform;

    type M = [[f64; 3]; 3];

    fn rot(ang: [f32; 3]) -> M {
        let (p, y, r) = (
            (ang[0] as f64).to_radians(),
            (ang[1] as f64).to_radians(),
            (ang[2] as f64).to_radians(),
        );
        let (sp, cp) = p.sin_cos();
        let (sy, cy) = y.sin_cos();
        let (sr, cr) = r.sin_cos();
        // Columns: forward, left, up (the game's AngleMatrix).
        [
            [cp * cy, sr * sp * cy - cr * sy, cr * sp * cy + sr * sy],
            [cp * sy, sr * sp * sy + cr * cy, cr * sp * sy - sr * cy],
            [-sp, sr * cp, cr * cp],
        ]
    }

    fn angles(m: &M) -> [f32; 3] {
        let fwd = [m[0][0], m[1][0], m[2][0]];
        let left = [m[0][1], m[1][1], m[2][1]];
        let up_z = m[2][2];
        let xy = (fwd[0] * fwd[0] + fwd[1] * fwd[1]).sqrt();
        let (p, y, r) = if xy > 0.001 {
            (
                (-fwd[2]).atan2(xy),
                fwd[1].atan2(fwd[0]),
                left[2].atan2(up_z),
            )
        } else {
            ((-fwd[2]).atan2(xy), (-left[0]).atan2(left[1]), 0.0)
        };
        [
            p.to_degrees() as f32,
            y.to_degrees() as f32,
            r.to_degrees() as f32,
        ]
    }

    fn mul(a: &M, b: &M) -> M {
        let mut o = [[0.0; 3]; 3];
        for (i, row) in o.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        o
    }

    fn tr(a: &M) -> M {
        let mut o = [[0.0; 3]; 3];
        for (i, row) in o.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = a[j][i];
            }
        }
        o
    }

    fn apply(m: &M, v: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|i| (0..3).map(|k| m[i][k] * v[k]).sum())
    }

    /// `local` in `parent`'s frame, in the world.
    pub fn compose(parent: &Transform, local: &Transform) -> Transform {
        let rp = rot(parent.ang);
        let p = apply(&rp, local.pos.map(|v| v as f64));
        Transform {
            pos: [0, 1, 2].map(|i| parent.pos[i] + p[i] as f32),
            ang: angles(&mul(&rp, &rot(local.ang))),
        }
    }

    /// Where `child` (in the world) sits in `parent`'s frame.
    pub fn relative(parent: &Transform, child: &Transform) -> Transform {
        let rt = tr(&rot(parent.ang));
        let d = [0, 1, 2].map(|i| (child.pos[i] - parent.pos[i]) as f64);
        let p = apply(&rt, d);
        Transform {
            pos: p.map(|v| v as f32),
            ang: angles(&mul(&rt, &rot(child.ang))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{flags, Listed};

    fn tr(x: f32, yaw: f32) -> Transform {
        Transform {
            pos: [x, 0.0, 0.0],
            ang: [0.0, yaw, 0.0],
        }
    }

    #[test]
    fn a_trail_gives_the_place_at_a_time_and_forgets_old_ones() {
        let mut t = Trail::default();
        assert!(t.at(0.0).is_none());
        t.push(1000.0, tr(0.0, 170.0));
        t.push(1200.0, tr(20.0, -170.0)); // across +-180: the short way
        t.push(1100.0, tr(5.0, 180.0)); // late: put in order
        assert!(t.at(999.0).is_none());
        assert_eq!(t.at(1000.0), Some(tr(0.0, 170.0)));
        let mid = t.at(1150.0).unwrap();
        assert!((mid.pos[0] - 12.5).abs() < 1e-4, "{mid:?}");
        assert!((wrap(mid.ang[1] - -175.0)).abs() < 1e-3, "{mid:?}");
        assert_eq!(
            t.at(5000.0),
            Some(tr(20.0, -170.0)),
            "held after the newest"
        );
        assert_eq!(t.last_at(1199.0), Some((1100.0, tr(5.0, 180.0))));
        assert_eq!(t.last_at(999.0), None);
        t.push(1000.0 + TRAIL_MS + 150.0, tr(30.0, 0.0));
        assert!(
            t.at(1150.0).is_none(),
            "older than TRAIL_MS before the newest"
        );
        assert_eq!(t.at(1200.0), Some(tr(20.0, -170.0)));
    }

    fn world() -> World {
        let mut w = World::new();
        w.new_gen("m");
        w.set_list(vec![
            Listed {
                id: 1,
                class: "prop_physics".into(),
                name: String::new(),
                pos: [0, 0, 0],
            },
            Listed {
                id: 2,
                class: "prop_door_rotating".into(),
                name: String::new(),
                pos: [0, 0, 0],
            },
        ]);
        w
    }

    fn q(x: f32) -> QTransform {
        QTransform::from_transform(&Transform {
            pos: [x, 0.0, 0.0],
            ang: [0.0; 3],
        })
    }

    #[test]
    fn whiteboard_markers_are_props() {
        // HM-358: held and drawn with, so shared as any physics prop.
        assert!(is_prop("prop_dry_erase_marker"));
        assert!(is_prop("prop_physics_override"));
        assert!(!is_prop("func_dry_erase_board"));
    }

    #[test]
    fn the_first_claim_for_an_epoch_wins() {
        let mut w = world();
        // Two players claim the same prop under epoch 0 at once.
        let first = claim(&w, 1, 2, 0).unwrap();
        assert_eq!((first.owner, first.epoch), (2, 1));
        w.set(1, first);
        let second = claim(&w, 1, 3, 0).unwrap_err();
        assert!(second.contains("holds"), "{second}");
        // Even once it is free again, a claim from an old epoch loses.
        let r = rest(&w, 1, 2, 1, q(10.0)).unwrap();
        assert_eq!((r.owner, r.epoch, r.rest), (NO_OWNER, 2, Some(q(10.0))));
        w.set(1, r);
        assert!(claim(&w, 1, 3, 0).unwrap_err().contains("epoch"));
        assert_eq!(claim(&w, 1, 3, 2).unwrap().owner, 3);
    }

    #[test]
    fn only_the_owner_rests_or_holds_and_only_under_its_epoch() {
        let mut w = world();
        w.set(1, claim(&w, 1, 2, 0).unwrap());
        assert!(rest(&w, 1, 3, 1, q(1.0)).is_err());
        assert!(rest(&w, 1, 2, 0, q(1.0)).is_err());
        let h = Some(Hold {
            hand: 1,
            off: q(2.0),
        });
        assert!(hold(&w, 1, 3, 1, h).is_err());
        let held = hold(&w, 1, 2, 1, h).unwrap();
        assert_eq!((held.hold, held.epoch), (h, 1));
        w.set(1, held);
        // A rest lets go of it too.
        assert_eq!(rest(&w, 1, 2, 1, q(1.0)).unwrap().hold, None);
    }

    #[test]
    fn only_props_that_are_there_are_claimed() {
        let mut w = world();
        assert!(claim(&w, 2, 1, 0)
            .unwrap_err()
            .contains("not a physics prop"));
        assert!(claim(&w, 9, 1, 0).is_err());
        w.set(
            1,
            EntState {
                flags: flags::REMOVED,
                ..EntState::default()
            },
        );
        assert!(claim(&w, 1, 1, 0).unwrap_err().contains("gone"));
        assert!(claim(&w, 1, 1, 0).is_err());
    }

    #[test]
    fn the_host_rests_its_own_props_but_not_a_client_s() {
        let mut w = world();
        let r = host_rest(&w, 1, q(5.0), false).unwrap();
        assert_eq!((r.owner, r.epoch, r.rest), (NO_OWNER, 1, Some(q(5.0))));
        w.set(1, r);
        assert_eq!(host_rest(&w, 1, q(5.0), false), None, "the same rest twice");
        // The host's player holds it (slot 0): its rest is the host's.
        w.set(1, claim(&w, 1, 0, 1).unwrap());
        assert_eq!(host_rest(&w, 1, q(6.0), false).unwrap().owner, NO_OWNER);
        // A client holds it: the host's game follows, its settle isn't news.
        let mut w = world();
        w.set(1, claim(&w, 1, 4, 0).unwrap());
        assert_eq!(host_rest(&w, 1, q(6.0), false), None);
    }

    #[test]
    fn a_tied_prop_s_swing_is_a_rest_marked_tied() {
        use crate::world::flags::TIED;
        // HM-74: the host's lid swung open on its hinge.
        let mut w = world();
        let r = host_rest(&w, 1, q(5.0), true).unwrap();
        assert!(r.has(TIED));
        assert_eq!((r.owner, r.rest), (NO_OWNER, Some(q(5.0))));
        w.set(1, r);
        assert_eq!(host_rest(&w, 1, q(5.0), true), None, "the same swing twice");
        // The same place, but it came loose there: news.
        let loose = host_rest(&w, 1, q(5.0), false).unwrap();
        assert!(!loose.has(TIED));
        // A claim and its rest: it moved freely, so it isn't tied.
        w.set(1, host_rest(&w, 1, q(7.0), true).unwrap());
        let s = w.state_of(1);
        w.set(1, claim(&w, 1, 2, s.epoch).unwrap());
        let s = w.state_of(1);
        assert!(!rest(&w, 1, 2, s.epoch, q(8.0)).unwrap().has(TIED));
    }

    #[test]
    fn only_a_break_makes_a_tied_prop_loose_and_it_stays_loose() {
        use crate::world::flags::{LOOSE, TIED};
        // HM-79: a rest without TIED says nothing about coming loose.
        let mut w = world();
        w.set(1, host_rest(&w, 1, q(5.0), true).unwrap());
        let moved = host_rest(&w, 1, q(9.0), false).unwrap();
        assert!(!moved.has(LOOSE) && !moved.has(TIED));
        // The host's game saw its constraints break.
        let l = host_loose(&w, 1).unwrap();
        assert!(l.has(LOOSE) && !l.has(TIED));
        let before = w.state_of(1);
        assert_eq!(
            (l.owner, l.epoch, l.rest),
            (NO_OWNER, before.epoch, Some(q(5.0)))
        );
        w.set(1, l);
        assert_eq!(host_loose(&w, 1), None, "loose twice is no news");
        // Its later rests, claims and a leaving owner keep it loose.
        w.set(1, host_rest(&w, 1, q(6.0), false).unwrap());
        assert!(w.state_of(1).has(LOOSE));
        let s = w.state_of(1);
        w.set(1, claim(&w, 1, 2, s.epoch).unwrap());
        let s = w.state_of(1);
        assert!(rest(&w, 1, 2, s.epoch, q(8.0)).unwrap().has(LOOSE));
    }

    #[test]
    fn the_owner_s_game_may_say_its_prop_came_loose() {
        use crate::world::flags::LOOSE;
        let mut w = world();
        w.set(1, host_rest(&w, 1, q(5.0), true).unwrap());
        let s = w.state_of(1);
        assert!(loose(&w, 1, 2, s.epoch).is_err(), "not the owner");
        w.set(1, claim(&w, 1, 2, s.epoch).unwrap());
        let s = w.state_of(1);
        assert!(loose(&w, 1, 3, s.epoch).is_err(), "another player");
        assert!(
            loose(&w, 1, 2, s.epoch.wrapping_sub(1)).is_err(),
            "an old epoch"
        );
        let l = loose(&w, 1, 2, s.epoch).unwrap();
        assert!(l.has(LOOSE));
        assert_eq!((l.owner, l.epoch), (2, s.epoch), "still the owner's");
        w.set(1, l);
        assert!(loose(&w, 1, 2, s.epoch).is_err(), "loose already");
    }

    #[test]
    fn a_leaving_player_s_props_go_back_to_the_host() {
        let mut w = world();
        w.set(1, claim(&w, 1, 3, 0).unwrap());
        w.set_motion(
            5,
            Moving {
                id: 1,
                epoch: 1,
                at: q(42.0),
                vel: [0; 3],
                anim: 0,
            },
        );
        let back = orphaned(&w, 3);
        assert_eq!(back.len(), 1);
        let (id, s) = &back[0];
        assert_eq!(
            (*id, s.owner, s.epoch, s.rest),
            (1, NO_OWNER, 2, Some(q(42.0)))
        );
        assert!(orphaned(&w, 2).is_empty());
    }

    #[test]
    fn motion_counts_only_from_the_owner_under_its_epoch() {
        let mut s = EntState::default();
        assert!(takes_motion(&s, 0, 0), "nobody's: the host's game");
        assert!(!takes_motion(&s, 2, 0));
        s.owner = 2;
        s.epoch = 7;
        assert!(takes_motion(&s, 2, 7));
        assert!(!takes_motion(&s, 2, 6), "an old epoch");
        assert!(!takes_motion(&s, 0, 7), "the host while a client owns it");
    }

    #[test]
    fn speeds_are_clamped() {
        assert_eq!(quantise_vel([3000.0, 4000.0, 0.0]), [1200, 1600, 0]);
        assert_eq!(quantise_vel([f32::NAN, 1.0, 1.0]), [0, 0, 0]);
        assert_eq!(quantise_vel([10.4, -20.6, 0.0]), [10, -21, 0]);
    }

    fn mv(id: u32, x: f32) -> Moving {
        Moving {
            id,
            at: q(x),
            ..Moving::default()
        }
    }

    #[test]
    fn the_budget_sends_fast_props_more_often_and_never_starves_one() {
        let mut b = Budget::new();
        b.push(mv(1, 0.0), true);
        b.push(mv(2, 0.0), false);
        assert_eq!(b.take(0.0, 10).len(), 2, "never sent: both go");
        let mut sent = [0; 3];
        for beat in 1..=30 {
            let now = beat as f64 * FAST_EVERY_MS;
            // Both move a little every beat.
            b.push(mv(1, beat as f32 * 0.1), true);
            b.push(mv(2, beat as f32 * 0.1), false);
            for m in b.take(now, 10) {
                sent[m.id as usize] += 1;
            }
        }
        assert_eq!(sent[1], 30, "held: every beat");
        assert!(
            (9..=11).contains(&sent[2]),
            "slow: 10 a second, got {}",
            sent[2]
        );
        // With room for one a beat, the one waiting longest (or moved most)
        // goes; nobody waits for ever.
        let mut b = Budget::new();
        for id in 1..=5 {
            b.push(mv(id, 0.0), true);
        }
        let mut got = std::collections::BTreeSet::new();
        for beat in 0..5 {
            for id in 1..=5 {
                b.push(mv(id, beat as f32), true);
            }
            got.extend(b.take(beat as f64 * FAST_EVERY_MS, 1).iter().map(|m| m.id));
        }
        assert_eq!(got.len(), 5);
        // A prop that moved far jumps the queue.
        let mut b = Budget::new();
        b.push(mv(1, 0.0), false);
        b.push(mv(2, 0.0), false);
        b.take(0.0, 2);
        b.push(mv(1, 1.0), false);
        b.push(mv(2, 100.0), false);
        assert_eq!(b.take(10.0, 1)[0].id, 2);
        assert!(b.take(20.0, 1).is_empty(), "1 waits for its interval");
    }

    #[test]
    fn the_clock_follows_the_fastest_packet() {
        let mut c = Clock::new();
        assert_eq!(c.host_now(5.0), None);
        c.observe(1000.0, 100); // 900 ms apart
        c.observe(1050.0, 130); // a slower packet (920): the gap only creeps
        let now = c.host_now(2000.0).unwrap();
        assert!((now - 1099.95).abs() < 1e-6, "{now}");
        c.observe(1100.0, 300); // 800: a faster one, taken at once
        assert_eq!(c.host_now(2000.0), Some(1200.0));
    }

    fn x_of(s: &Shown) -> f32 {
        s.at.pos[0]
    }

    #[test]
    fn playback_interpolates_then_carries_on_then_holds() {
        let mut p = Playback::new();
        for i in 0..4 {
            let mut m = mv(1, i as f32 * 10.0);
            m.vel = [300, 0, 0];
            p.push(i as f64 * 33.0, m);
        }
        let s = p.target(49.5).unwrap();
        assert!((x_of(&s) - 15.0).abs() < 0.01, "{s:?}");
        assert!((s.vel[0] - 303.0).abs() < 1.0);
        // Past the newest (99 ms) it carries on at the sent velocity...
        let s = p.target(199.0).unwrap();
        assert!((x_of(&s) - 60.0).abs() < 0.01, "{s:?}");
        // ...for at most 200 ms, then holds with no velocity to hand over.
        let s = p.target(999.0).unwrap();
        assert!((x_of(&s) - 90.0).abs() < 0.01, "{s:?}");
        assert_eq!(s.vel, [0.0; 3]);
        assert!(!p.done(999.0));
        assert!(p.done(99.0 + DELAY_MS + PLAYBACK_DONE_MS + 1.0));
    }

    #[test]
    fn late_and_repeated_samples_go_in_order() {
        let mut p = Playback::new();
        p.push(66.0, mv(1, 20.0));
        p.push(0.0, mv(1, 0.0));
        p.push(33.0, mv(1, 10.0));
        p.push(33.0, mv(1, 999.0));
        assert!((x_of(&p.target(49.5).unwrap()) - 15.0).abs() < 0.01);
    }

    #[test]
    fn small_corrections_blend_and_big_ones_snap() {
        let mut p = Playback::new();
        p.push(0.0, mv(1, 0.0));
        assert_eq!(x_of(&p.sample(10.0).unwrap()), 0.0);
        // A small jump (an extrapolation that was off): blended in.
        let mut p2 = p.clone();
        p2.push(20.0, mv(1, 8.0));
        p2.push(40.0, mv(1, 8.0));
        let a = x_of(&p2.sample(40.0).unwrap());
        assert!(a > 0.0 && a < 8.0, "{a}");
        let mut last = a;
        for k in 1..10 {
            last = x_of(&p2.sample(40.0 + k as f64 * 33.0).unwrap());
        }
        assert!((last - 8.0).abs() < 0.05, "{last}");
        // A big one: taken at once.
        p.push(20.0, mv(1, 100.0));
        p.push(40.0, mv(1, 100.0));
        assert_eq!(x_of(&p.sample(40.0).unwrap()), 100.0);
    }

    #[test]
    fn steady_motion_is_shown_where_the_samples_are() {
        let mut p = Playback::new();
        for i in 0..20 {
            p.push(i as f64 * 33.0, mv(1, i as f32 * 5.0));
        }
        // (The newest 16 samples are kept: from 4 on.)
        for k in 5..18 {
            let t = k as f64 * 33.0 + 7.0;
            let want = (t / 33.0 * 5.0) as f32;
            let got = x_of(&p.sample(t).unwrap());
            assert!((got - want).abs() < 0.3, "at {t}: {got} vs {want}");
        }
    }

    /// HM-99: beats far apart (a busy machine) that span a change of speed
    /// still show exactly the samples' place: the playback carries its last
    /// place along the path, not on at the newest segment's velocity.
    #[test]
    fn seldom_beats_across_a_change_of_speed_stay_on_the_path() {
        let mut p = Playback::new();
        // Still, then 4 units in 40 ms, then 4 units in 120 ms.
        p.push(0.0, mv(1, 100.0));
        p.push(100.0, mv(1, 100.0));
        p.push(140.0, mv(1, 104.0));
        p.push(260.0, mv(1, 108.0));
        for (t, want) in [
            (50.0, 100.0),
            (130.0, 103.0),
            (230.0, 107.0),
            (260.0, 108.0),
        ] {
            let got = x_of(&p.sample(t).unwrap());
            assert!((got - want).abs() < 0.01, "at {t}: {got} vs {want}");
        }
    }

    /// HM-99: a playback says when its place was off the samples' path:
    /// carried on past a late sample, then easing back once it came; and a
    /// trail keeps which of its places were.
    #[test]
    fn a_playback_says_when_it_is_off_the_samples_path() {
        let mut p = Playback::new();
        p.push(0.0, mv(1, 100.0));
        p.push(40.0, mv(1, 104.0));
        let mut trail = Trail::default();
        let mut show = |p: &mut Playback, t: f64| {
            let s = p.sample(t).unwrap();
            trail.push_shown(t, s.at, p.mode());
            p.on_path()
        };
        assert!(show(&mut p, 20.0), "between two samples");
        assert!(!show(&mut p, 60.0), "past the newest: carried on");
        p.push(80.0, mv(1, 112.0));
        assert!(!show(&mut p, 70.0), "the late one came: easing back");
        let back = (1..20).map(|k| 70.0 + k as f64).find(|t| show(&mut p, *t));
        assert!(back.is_some(), "back on the path within a few beats");
        assert!(trail.on_path(20.0) && !trail.on_path(60.0) && !trail.on_path(70.0));
        assert!(trail.on_path(back.unwrap()));
    }

    /// HM-100: a scripted late sample. The host's prop moves at 100 units a
    /// second until 900 ms, then stays; samples go 30 a second. The ones
    /// from 880 ms on reach the client only at 1350 ms (a stall), so its
    /// playback carries the prop on past the sample at 867 ms, then eases
    /// back. The host's trail, and every sample with when it arrives.
    fn late_sample_script() -> (Trail, Vec<(f64, f64, Moving)>) {
        let mut sent = Trail::default();
        let mut samples = Vec::new();
        for i in 0..88 {
            let tick = i as f64 * 1000.0 / 30.0;
            let mut m = mv(1, (tick.min(900.0) / 10.0) as f32);
            m.vel = [if tick < 900.0 { 100 } else { 0 }, 0, 0];
            let arrives = if tick < 880.0 {
                tick + 10.0
            } else {
                (tick + 10.0).max(1350.0)
            };
            sent.push(tick, m.at.to_transform());
            samples.push((arrives, tick, m));
        }
        (sent, samples)
    }

    /// The client's beats (90 a second) and its playback time at each, with
    /// the samples that had arrived by then.
    fn late_sample_beats() -> impl Iterator<Item = (f64, f64)> {
        (0..270)
            .map(|k| k as f64 * 1000.0 / 90.0)
            .map(|tau| (tau, tau - DELAY_MS))
    }

    /// A made-up playback for the checker to catch: carried on for at most
    /// `carry_ms`, taking `blend` of a correction each beat; `drift` added
    /// to every place on the path; `mark` marks those places as easing.
    fn faulty(carry_ms: f64, blend: f32, drift: f32, mark: bool) -> (Trail, Trail) {
        let (sent, samples) = late_sample_script();
        let mut shown = Trail::default();
        // The last place shown, by how far off the host's it was.
        let mut off: Option<f32> = None;
        for (tau, t) in late_sample_beats() {
            let Some(&(_, from, newest)) = samples
                .iter()
                .filter(|(a, _, _)| *a <= tau)
                .max_by(|a, b| a.1.total_cmp(&b.1))
            else {
                continue;
            };
            if t < 0.0 {
                continue;
            }
            let host = sent.at(t).unwrap().pos[0];
            let (nx, mode) = if t > from {
                let v = newest.vel[0] as f32;
                let ahead = ((t - from).min(carry_ms) / 1000.0) as f32;
                let nx = newest.at.to_transform().pos[0] + v * ahead;
                (nx, Mode::Carried { from, speed: v })
            } else {
                match off {
                    Some(e) if (e * (1.0 - blend)).abs() > 0.5 / POS_SCALE => {
                        (host + e * (1.0 - blend), Mode::Easing)
                    }
                    _ if mark => (host, Mode::Easing),
                    _ => (host + drift, Mode::OnPath),
                }
            };
            off = Some(nx - host);
            shown.push_shown(t, tr(nx, 0.0), mode);
        }
        (sent, shown)
    }

    /// HM-100: the moving-prop check bounds every place a playback shows,
    /// the ones off the samples' path too: the real playback passes a late
    /// sample, and a playback that carries on 1 s, snaps back, eases back
    /// slowly, drifts off the path, or marks almost every place is caught.
    #[test]
    fn every_shown_place_is_bounded_through_a_late_sample() {
        let (sent, samples) = late_sample_script();
        let upto = sent.places().last().unwrap().0;
        let mut p = Playback::new();
        let mut shown = Trail::default();
        let mut modes = Vec::new();
        for (tau, t) in late_sample_beats() {
            // (Repeats are dropped, so every sample come by now is pushed.)
            for (_, tick, m) in samples.iter().filter(|(a, _, _)| *a <= tau) {
                p.push(*tick, *m);
            }
            if t < 0.0 {
                continue;
            }
            let Some(s) = p.sample(t) else { continue };
            shown.push_shown(t, s.at, p.mode());
            modes.push(p.mode());
        }
        let c = check_shown(&sent, &shown, upto).unwrap_or_else(|e| panic!("{e}"));
        assert!(c.share() >= MIN_ON_PATH && c.compared > 200, "{c:?}");
        // The script does make it carry on, then ease back.
        assert!(modes.iter().any(|m| matches!(m, Mode::Carried { .. })));
        assert!(modes.contains(&Mode::Easing));

        // The made-up playback, done right, passes too...
        let (sent, ok) = faulty(EXTRAPOLATE_MS, BLEND, 0.0, false);
        check_shown(&sent, &ok, upto).unwrap();
        // ...and each fault is caught, for the reason it is wrong.
        for (what, (carry, blend, drift, mark), want) in [
            ("carries on 1 s", (1000.0, BLEND, 0.0, false), "carried"),
            ("snaps back", (EXTRAPOLATE_MS, 1.0, 0.0, false), "jumped"),
            (
                "eases back slowly",
                (EXTRAPOLATE_MS, 0.1, 0.0, false),
                "easing back",
            ),
            (
                "drifts off the path",
                (EXTRAPOLATE_MS, BLEND, 0.6, false),
                "the host's then",
            ),
            (
                "marks almost every place",
                (EXTRAPOLATE_MS, BLEND, 0.0, true),
                "on the samples' path",
            ),
        ] {
            let (sent, bad) = faulty(carry, blend, drift, mark);
            let e = check_shown(&sent, &bad, upto).expect_err(what);
            assert!(e.contains(want), "{what}: {e}");
        }
    }

    fn close(a: &Transform, b: &Transform) -> bool {
        (0..3).all(|i| (a.pos[i] - b.pos[i]).abs() < 0.01)
            && (0..3).all(|i| wrap(a.ang[i] - b.ang[i]).abs() < 0.01)
    }

    #[test]
    fn a_held_prop_in_the_hand_frame_comes_back_where_it_was() {
        let hand = Transform {
            pos: [100.0, -20.0, 40.0],
            ang: [30.0, 120.0, -15.0],
        };
        let prop = Transform {
            pos: [104.0, -12.0, 37.0],
            ang: [-10.0, 45.0, 80.0],
        };
        let local = frame::relative(&hand, &prop);
        assert!(close(&frame::compose(&hand, &local), &prop));
        // Straight ahead of a hand turned 90 degrees left is +y.
        let h = Transform {
            pos: [0.0; 3],
            ang: [0.0, 90.0, 0.0],
        };
        let ahead = Transform {
            pos: [10.0, 0.0, 0.0],
            ang: [0.0; 3],
        };
        let w = frame::compose(&h, &ahead);
        assert!(close(
            &w,
            &Transform {
                pos: [0.0, 10.0, 0.0],
                ang: [0.0, 90.0, 0.0]
            }
        ));
    }

    #[test]
    fn playback_shows_the_animation_of_the_sample_it_is_at() {
        let mut p = Playback::new();
        p.push(
            0.0,
            Moving {
                anim: 1,
                ..mv(5, 0.0)
            },
        );
        p.push(
            100.0,
            Moving {
                anim: 3,
                ..mv(5, 10.0)
            },
        );
        assert_eq!(p.sample(50.0).unwrap().anim, 1);
        assert_eq!(p.sample(100.0).unwrap().anim, 3);
        // Past the newest sample: still its animation (state, not a blend).
        assert_eq!(p.sample(250.0).unwrap().anim, 3);
        // An older sample arriving late changes nothing after it.
        p.push(
            60.0,
            Moving {
                anim: 6,
                ..mv(5, 6.0)
            },
        );
        assert_eq!(p.sample(300.0).unwrap().anim, 3);
    }
}
