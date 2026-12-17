//! The app's half of the shared world (HM-29): between the addon's world
//! lines and the session's world messages.
//!
//! - **Host.** After each map load the app asks its addon for the list of
//!   shared entities (`hlamp_wlist host`; the addon gives the ids) and makes
//!   it the session's list for the new map generation. Every change the
//!   addon reports becomes the entity's new state in the host's world, which
//!   goes to everyone once; moving props go as motion; new entities get the
//!   next id. A client's request is applied to the host's own game
//!   (`hlamp_wdo`), and its result comes back as a report like any other.
//! - **Client.** The app asks its addon for its list too, matches it to the
//!   host's (class and name, nearest place, then walk order), gives the
//!   addon the host's ids and sends the host a match summary. Then it writes
//!   every state the host has into the game (`hlamp_wset`, `hlamp_wspawn`)
//!   and keeps writing new ones and motion. What the client's game reports
//!   is compared with the host's state first (rule 5): a report that only
//!   repeats what the host said is an echo and stops here.
//! - **Who caused it (HM-41).** A client's report becomes a request only
//!   when its own player caused it (`by=player`: the activator or attacker
//!   was the player, a hand or weapon, or an object they hold or threw) and
//!   the action fits the entity's class. Anything else that differs from the
//!   host's state (map logic still running in the client's game, its own AI,
//!   physics knocks, cleanup) is **local drift**: counted, logged, and put
//!   back to the host's state (`hlamp_wset ... force`); a removal can't be
//!   put back and waits for the desync repair (HM-40). Otherwise the client
//!   would drive the host, the reverse of host authority.
//! - **The host checks each request** ([`check_request`]) before its game
//!   does it: the entity is in this map generation and not gone, the action
//!   fits its class, it isn't already in that state, and the asking player
//!   is within reach. A refused request is logged with the reason, and the
//!   asking client is sent the host's state for that entity again.
//! - **The desync repair (HM-40).** When the host's digest comes, a client
//!   asks its addon how every shared entity looks in its game
//!   (`hlamp_wobs`), compares the looks with the host's state
//!   ([`crate::desync`]) and answers with the buckets that differ and the
//!   entities to put back; the host's answer (a restate each) puts its game
//!   back, making a lost prop or enemy again. What its game made by itself
//!   is removed when it is an enemy or a physics object (`WUNKNOWN`).
//! - **Enemies (HM-32).** The host's addon reports where its enemies are and
//!   what they are doing (`WNPC`); they go out in the motion batches. A
//!   client plays them back 100 ms behind (`hlamp_wnpc`) for its puppets. A
//!   hit on a client's copy (`WHIT`) is a damage request when its player did
//!   it; the host's game applies it and the new health (or the death) comes
//!   back as state. A hit by the host's enemy on another player's avatar
//!   (`WNPCHIT`) goes to that player's game only (`hlamp_whurt`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use hlamp_check::protocol::Tagged;
use hlamp_check::world::{self as wl, Cause, Mode, NpcSample, Report, Sample, Went};

use crate::desync::{self, Obs};
use hlamp_net::cues;
use hlamp_net::digest::{self, REPAIR_TRIES};
use hlamp_net::enemies;
use hlamp_net::matching::{match_entities, Local};
use hlamp_net::props::{self, frame, Budget, Clock, Playback, Trail, DELAY_MS, PER_BEAT};
use hlamp_net::world::{
    flags, quantise_pos, EntState, Hold, Listed, MatchReport, Moving, QTransform, Shot, Spawn,
    NO_ENTITY, NO_OWNER,
};
use hlamp_net::{Action, Client, Host, Pose, Transform, Transport, World};

/// Most console commands written in one packet (well under the game's
/// 1,024-command queue; `docs/research/hla-modding.md`).
pub const COMMANDS_PER_PACKET: usize = 100;

/// What the world link has done, for checks and the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldStats {
    /// Entities our addon listed in the current map.
    pub listed: usize,
    /// The addon said it has its ids and is reporting.
    pub ready: bool,
    /// Client: how matching against the host's list went.
    pub matched: Option<MatchReport>,
    /// Reports from our addon (gone, health, events, moves, spawns).
    pub reports: u64,
    /// Host: changes that went into the world (and to everyone).
    pub changes: u64,
    /// Host: entities our game made that stay its own and aren't shared:
    /// break pieces and ragdolls (HM-45).
    pub local_spawns: u64,
    /// Client: requests sent to the host.
    pub requests: u64,
    /// Client: of those, how many went for each entity in this map, and
    /// what the newest asked (HM-59: a check counts only its own entity's).
    pub asked: BTreeMap<u32, (u64, String)>,
    /// Client: reports that only repeated the host's state (stopped here).
    pub echoes: u64,
    /// Client: host states written into the game.
    pub written: u64,
    /// Host: clients' requests applied to the host's game.
    pub applied: u64,
    /// Client: changes in our game that our player didn't cause (map logic,
    /// our own AI, physics, cleanup): not requests, put back to the host's
    /// state where possible (HM-41).
    pub drift: u64,
    /// Client: entities our game lost by itself in this map (local drift
    /// that can't be put back; HM-35's late-join check lists them apart).
    pub lost: BTreeSet<u32>,
    /// Client: entities put back to the host's state (after drift, or when
    /// the host refused our request).
    pub restored: u64,
    /// Host: clients' requests refused by the checks.
    pub refused: u64,
    /// Props our player took (picked up, pulled, pushed) and asked for
    /// (HM-31), and claims the host refused (another player was first).
    pub claims: u64,
    pub lost_claims: u64,
    /// Client (HM-377): claims our game made again right after the host
    /// refused one on the same prop and epoch, not sent (its copy went back
    /// to following the host's).
    pub quiet_claims: u64,
    /// Rests of props our game simulated, sent (HM-31).
    pub rests: u64,
    /// Client: tied props our player swung, asked of the host (HM-74).
    pub swings: u64,
    /// Host: props given their load-time place as a first rest in the
    /// current map (HM-73).
    pub first_rests: usize,
    /// Prop samples sent from our game, and other games' props written
    /// into ours (HM-31).
    pub prop_sent: u64,
    pub prop_written: u64,
    /// Enemy samples sent (host) or written into our game for the puppets
    /// (client) (HM-32).
    pub npc_sent: u64,
    pub npc_written: u64,
    /// Client: hits on our puppets of enemies that became damage requests.
    pub hits: u64,
    /// Client: of those, our player's shots with the part they hit
    /// (HM-53).
    pub shots: u64,
    /// Client: our player's own grenades that exploded in our game, each
    /// asked of the host as a blast (HM-339).
    pub blasts: u64,
    /// Host: hits by our enemies on other players, sent to their games;
    /// client: hits on our player from the host's enemies, applied.
    pub hurts: u64,
    /// Scripted animations of enemies (HM-55): host, changes that went into
    /// an enemy's state; client, ones written to our game.
    pub scripts: u64,
    /// Story cues (HM-51): host, cues our game started that went into an
    /// entity's state; client, the host's cues played in our game.
    pub cues: u64,
    /// Client: the host's cues too old to play when they reached us (a
    /// late joiner's), counted as played.
    pub cues_skipped: u64,
    // ---- the desync repair (HM-40) ----
    /// Client: the host's digests checked against our game.
    pub digests: u64,
    /// Client: entities our game showed otherwise than the host's state,
    /// each time it was found (field and both values are logged).
    pub desyncs: u64,
    /// Client: buckets our digest differed in (a missed state counts here
    /// even when our game shows what our copy of the world says).
    pub desync_buckets: u64,
    /// Client: entities put back to the host's state by the repair, and
    /// how often each one was (for HM-36's chapter run).
    pub repaired: u64,
    pub repairs: BTreeMap<u32, u32>,
    /// Client: entities stuck in this map (HM-119): lost and can't be made
    /// again, still different after the most repairs, or our game could
    /// not make them again. By id, the ERROR line that named it. They are
    /// still looked at and reported in the digest, at a slower rate.
    pub stuck: BTreeMap<u32, String>,
    /// Client: every stuck entity's ERROR line, in order, kept across maps
    /// (HM-119): the chapter run and `pair --world` count each as a
    /// difference at the step it first appears in.
    pub stuck_log: Vec<String>,
    /// Client: entities our game had lost that it made again (HM-44's kind).
    pub revived: u64,
    /// Client: entities found different that can't be put back here (a
    /// lost door or logic can't be made again, or tried too often).
    pub unrepaired: u64,
    /// Client: entities our game made that the host's world doesn't have:
    /// removed (enemies, physics objects), and kept (pieces, ragdolls,
    /// items, our player's own), by `class name`.
    pub unknown_removed: u64,
    pub unknown_kept: u64,
    pub unknown: BTreeMap<String, u32>,
    /// Host: clients' digest replies answered, and states sent again.
    pub repair_asks: u64,
    pub repair_sent: u64,
}

impl WorldStats {
    /// Requests sent for entity `id` in this map.
    pub fn asked_for(&self, id: u32) -> u64 {
        self.asked.get(&id).map_or(0, |a| a.0)
    }

    fn ask(&mut self, id: u32, what: &str) {
        let a = self.asked.entry(id).or_default();
        a.0 += 1;
        a.1 = what.to_string();
    }
}

/// Local drift lines logged in full per map; after that one line in
/// [`DRIFT_EVERY`].
pub const DRIFT_LOGGED: u64 = 20;
pub const DRIFT_EVERY: u64 = 100;

/// How far (game units) the asking player may be from the entity, by kind
/// of request. A press, use or touch is at arm's length (with room for a
/// big door or button); a removal can be an object thrown or broken from a
/// distance; damage can come from a gun across a room.
pub const REACH_USE: f32 = 256.0;
pub const REACH_THROW: f32 = 1024.0;
pub const REACH_SHOT: f32 = 4096.0;
/// A touch on a trigger (HM-30): triggers can be big (a trigger 1,024 units
/// long has its middle far from where a player walks in), so the app's
/// check is loose; the host's addon checks that the asking player's avatar
/// is inside the trigger before it fires anything.
pub const REACH_TOUCH: f32 = 4096.0;
/// A wire puzzle's path (HM-33): its origin can be far from the junction
/// the player turned (path 5 of `a2_quarantine_entrance` is about 1,270
/// units from its port).
pub const REACH_PATH: f32 = 2048.0;

/// A client's turn of a wheel or handle within this many thousandths of the
/// host's is the host's own turn replayed (HM-33): the addon reports a turn
/// only once it moved 10.
pub const PROGRESS_SAME: u32 = 5;

/// Classes a player can make go away (break, pick up for good).
const REMOVABLE: &[&str] = &[
    "prop_physics",
    "func_breakable",
    "func_shatterglass",
    "func_physbox",
    "item_",
];

/// Classes a player can hurt.
const DAMAGEABLE: &[&str] = &[
    "npc_",
    "prop_physics",
    "func_breakable",
    "func_shatterglass",
    "func_physbox",
];

fn prefixed(class: &str, list: &[&str]) -> bool {
    list.iter().any(|p| class.starts_with(p))
}

/// Whether a player could ask for `action` on an entity of `class` at all.
/// Logic (`logic_`, `math_`) only ever fires as a result of something else,
/// and the host's own game runs it when it does what the player did.
pub fn action_fits(class: &str, action: &Action) -> Result<(), String> {
    match action {
        Action::Remove if !prefixed(class, REMOVABLE) => {
            Err(format!("a {class} is never removed by a player"))
        }
        Action::Damage(_) if !prefixed(class, DAMAGEABLE) => {
            Err(format!("a {class} is never hurt by a player"))
        }
        Action::Shot(_) if !hlamp_net::enemies::is_enemy(class) => {
            Err(format!("a {class} is not an enemy a shot is placed on"))
        }
        // HM-93: but a hands-up listener's output is the player's own doing.
        Action::Event(_)
            if (class.starts_with("logic_") || class.starts_with("math_"))
                && class != "logic_handsup_listener" =>
        {
            Err(format!(
                "a {class} runs only in the host's game, as a result of what the player did"
            ))
        }
        // HM-361: an aim (the tripod camera's grab point) turns as a handle.
        Action::Progress(_) if !matches!(wl::puzzle_kind(class), Some("handle" | "aim")) => {
            Err(format!("a {class} is never turned by a player"))
        }
        Action::Resin(_) if !hlamp_net::resin::is_resin(class) => {
            Err(format!("a {class} is not resin"))
        }
        Action::Swing(_) | Action::Loose(_) if !props::is_prop(class) => {
            Err(format!("a {class} is not a physics prop"))
        }
        Action::Blast(_) if !class.starts_with(FRAG) => {
            Err(format!("a {class} is not a frag grenade"))
        }
        _ => Ok(()),
    }
}

/// The reach for a kind of request (see [`REACH_USE`]).
pub fn reach(action: &Action) -> f32 {
    match action {
        Action::Event(out) if out == "OnStartTouch" || out == "OnEndTouch" => REACH_TOUCH,
        // HM-48: a client's player looked into a trigger_look (or stood in
        // it until its timeout); as big as touch triggers, and the host's
        // addon checks the avatar is inside.
        Action::Event(out) if out == "OnTrigger" || out == "OnTimeout" => REACH_TOUCH,
        // A wire puzzle's path can run far from the junction the player
        // turned (HM-33).
        Action::Event(out) if out == "OnPowerOn" || out == "OnPowerOff" => REACH_PATH,
        // A hit that makes the host's map logic pick at random (HM-63: a
        // nailed board shot from across a room).
        Action::Event(out) if out == "OnTakeDamage" => REACH_SHOT,
        // HM-70: a window broken by a shot or a thrown object, from across
        // a room (the host's addon only shatters a window for it).
        Action::Event(out) if out == "OnBreak" => REACH_SHOT,
        Action::Event(_) | Action::Progress(_) => REACH_USE,
        // Resin (HM-43): stored from where the player could have caught it.
        // HM-74: a tied prop swung by the player's hands or body.
        Action::Remove | Action::Resin(_) | Action::Swing(_) => REACH_THROW,
        Action::Damage(_) | Action::Shot(_) => REACH_SHOT,
        // A claim can be a glove pull from across a room; rests and holds
        // come from the owner, wherever it is (HM-31).
        Action::Claim(_) => REACH_THROW,
        Action::Rest(..) | Action::Hold(..) | Action::Loose(_) => f32::INFINITY,
        // HM-339: a grenade the player threw, from where it exploded.
        Action::Blast(_) => REACH_THROW,
    }
}

/// HM-339: a frag grenade's class.
const FRAG: &str = "item_hlvr_grenade_frag";

/// HM-339: the host's checks on a client's grenade blast. Named by its id,
/// the entity is a frag grenade of this generation that hasn't exploded
/// yet (gone is fine: a removal may come first); either way the blast is
/// within a throw ([`REACH_THROW`]) of where the asking player is.
pub fn check_blast(
    world: &World,
    id: u32,
    at: &[i32; 3],
    player: Option<[f32; 3]>,
) -> Result<(), String> {
    if id != NO_ENTITY {
        let class = world
            .class_of(id)
            .ok_or_else(|| format!("no entity {id} in this map generation"))?;
        action_fits(class, &Action::Blast(*at))?;
        if world.state_of(id).has(flags::BROKEN) {
            return Err(format!("the {class} already exploded"));
        }
    }
    let head = player.ok_or("the asking player's place is not known yet")?;
    let p = QTransform {
        pos: *at,
        ang: [0; 3],
    }
    .to_transform()
    .pos;
    let d = ((p[0] - head[0]).powi(2) + (p[1] - head[1]).powi(2) + (p[2] - head[2]).powi(2)).sqrt();
    if d > REACH_THROW {
        return Err(format!(
            "the blast is {d:.0} units from the player (reach {REACH_THROW:.0})"
        ));
    }
    Ok(())
}

/// The host's checks on a client's request (HM-41), against the host's
/// world. `player` is where the asking player's head is (from its newest
/// pose). Requests from another map generation never get here (the session
/// drops them). Returns why it is refused.
pub fn check_request(
    world: &World,
    id: u32,
    action: &Action,
    player: Option<[f32; 3]>,
) -> Result<(), String> {
    if let Action::Blast(at) = action {
        return check_blast(world, id, at, player);
    }
    let class = world
        .class_of(id)
        .ok_or_else(|| format!("no entity {id} in this map generation"))?;
    let state = world.state_of(id);
    if state.has(flags::REMOVED) {
        return Err(format!("the {class} is already gone"));
    }
    action_fits(class, action)?;
    match action {
        Action::Remove if state.has(flags::BROKEN) => {
            return Err(format!("the {class} is already broken"));
        }
        Action::Damage(n) if *n <= 0 => return Err(format!("no damage ({n})")),
        Action::Damage(_) if state.health.is_some_and(|h| h <= 0) => {
            return Err(format!("the {class} is already dead"));
        }
        Action::Shot(s) if s.dmg <= 0 => return Err(format!("no damage ({})", s.dmg)),
        Action::Shot(_) if state.health.is_some_and(|h| h <= 0) => {
            return Err(format!("the {class} is already dead"));
        }
        Action::Shot(s) if s.group > hlamp_net::enemies::group::CHEST => {
            return Err(format!("no part {} on a {class}", s.group));
        }
        // HM-74: a player holds or throws it (it came loose): its own rest
        // follows, a swing on top of it would undo the move.
        Action::Swing(_) if state.owner != NO_OWNER => {
            return Err(format!("slot {} holds the {class}", state.owner));
        }
        Action::Event(out) => {
            // One-shot FIRED is left out: whether a repeat counts is the
            // entity's own business (a trigger_multiple fires again).
            let (set, clear) = wl::output_flags(out);
            let set = set & !flags::FIRED;
            if set | clear != 0 && (state.flags | set) & !clear == state.flags {
                return Err(format!(
                    "the {class} is already in the state {out} leads to"
                ));
            }
        }
        _ => {}
    }
    let at = player.ok_or("the asking player's place is not known yet")?;
    if let Some(p) = world.place_of(id) {
        let d = ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2)).sqrt();
        let r = reach(action);
        if d > r {
            return Err(format!(
                "the player is {d:.0} units from the {class} (reach {r:.0})"
            ));
        }
        // HM-53: a shot goes from the player towards the enemy. Up close the
        // gun can be beside or past the head, so only a shot from further
        // than SHOT_NEAR must point the enemy's way (within 90 degrees).
        if let Action::Shot(s) = action {
            let to = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
            let along =
                (to[0] * s.dir[0] as f32 + to[1] * s.dir[1] as f32 + to[2] * s.dir[2] as f32)
                    / 1000.0;
            if d > SHOT_NEAR && along <= 0.0 {
                return Err(format!(
                    "the shot went away from the {class} ({d:.0} units from the player)"
                ));
            }
        }
    }
    Ok(())
}

/// The host's checks on a client's resin found (HM-43): the item is resin
/// of this map generation, the amount is one an item can be worth, and the
/// asking player was within reach of where the item last was. Unlike other
/// requests, the item may already be gone: the same player's removal of it
/// comes as its own request, often first. Counting it once is
/// [`World::count_resin`]'s.
pub fn check_resin(
    world: &World,
    id: u32,
    amount: u16,
    player: Option<[f32; 3]>,
) -> Result<(), String> {
    let class = world
        .class_of(id)
        .ok_or_else(|| format!("no entity {id} in this map generation"))?;
    action_fits(class, &Action::Resin(amount))?;
    if amount == 0 || amount > hlamp_net::resin::MAX_ITEM {
        return Err(format!("{amount} resin is not what one item is worth"));
    }
    let at = player.ok_or("the asking player's place is not known yet")?;
    if let Some(p) = world.place_of(id) {
        let d = ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2)).sqrt();
        if d > REACH_THROW {
            return Err(format!(
                "the player is {d:.0} units from the {class} (reach {REACH_THROW:.0})"
            ));
        }
    }
    Ok(())
}

/// Nearer than this, a shot's direction isn't checked against where the
/// player's head is (HM-53): the gun is in a hand.
pub const SHOT_NEAR: f32 = 64.0;

/// Whether a request was made against a state the host has since changed
/// (HM-30), for presses and door pushes: the asking client had version
/// `ver` of the entity's state, the host has a newer one. Two players
/// pressing the same button, or pushing the same door, at about the same
/// time is then one action: the host keeps the first and the second client
/// gets the host's state. Touches, removals and damage are not checked this
/// way: two players can each touch a trigger, and damage adds up.
pub fn check_stale(world: &World, id: u32, ver: u32, action: &Action) -> Result<(), String> {
    let Action::Event(out) = action else {
        return Ok(());
    };
    let Some(class) = world.class_of(id) else {
        return Ok(());
    };
    let pushed = wl::is_door(class) || wl::press_output(class) == Some(out.as_str());
    let have = world.get(id).map_or(0, |e| e.ver);
    if pushed && have > ver {
        return Err(format!(
            "the {class} changed since the player acted (they had version {ver}, the host has {have}): one action, done once"
        ));
    }
    Ok(())
}

/// HM-243: whether a played-back prop's place and velocity are what was
/// last written to our game, so need not be written again. The place must
/// be within 0.01 units (and degrees), the speed within 1 unit a second,
/// and a stop always counts as a change: a last place that lands next to
/// the one before still writes the speed 0, or our game keeps the prop
/// moving at the last segment's speed.
fn same_shown(old: &(Transform, [f32; 3]), at: &Transform, vel: [f32; 3]) -> bool {
    let still = |v: &[f32; 3]| v.iter().all(|x| x.abs() < 1e-3);
    let dv =
        ((old.1[0] - vel[0]).powi(2) + (old.1[1] - vel[1]).powi(2) + (old.1[2] - vel[2]).powi(2))
            .sqrt();
    apart(&old.0, at) < 0.01 && dv < 1.0 && still(&old.1) == still(&vel)
}

/// How far apart two transforms are: the larger of the distance and the
/// biggest angle difference.
fn apart(a: &Transform, b: &Transform) -> f32 {
    let d = ((a.pos[0] - b.pos[0]).powi(2)
        + (a.pos[1] - b.pos[1]).powi(2)
        + (a.pos[2] - b.pos[2]).powi(2))
    .sqrt();
    (0..3).fold(d, |m, i| {
        let mut x = (a.ang[i] - b.ang[i]) % 360.0;
        if x > 180.0 {
            x -= 360.0;
        } else if x < -180.0 {
            x += 360.0;
        }
        m.max(x.abs())
    })
}

/// Who simulates a prop with this state, seen from the game of `me`.
pub fn mode_for(state: &EntState, me: u8) -> Mode {
    match state.owner {
        o if o == me => Mode::Mine,
        NO_OWNER if me == 0 => Mode::Mine,
        NO_OWNER => Mode::Host,
        _ => Mode::Player,
    }
}

/// What a client report leads to: commands for our game (an entity put
/// back) and a line for the log.
#[derive(Debug, Default, PartialEq)]
pub struct ClientOutcome {
    pub cmds: Vec<String>,
    pub say: Option<String>,
}

/// Groups commands into packets of at most [`COMMANDS_PER_PACKET`].
pub fn packets(cmds: &[String]) -> Vec<String> {
    cmds.chunks(COMMANDS_PER_PACKET)
        .map(|c| c.join(";"))
        .collect()
}

/// The app's world state for one game.
#[derive(Debug, Default)]
pub struct WorldLink {
    host: bool,
    /// The map our addon is listing or has listed.
    map: Option<String>,
    /// `WENT` lines of the listing in progress or done.
    went: Vec<Went>,
    /// Our addon finished its list for `map`.
    listed: bool,
    /// Client: ids were given to our addon.
    ids_given: bool,
    /// Client: the ids our game has (matched or spawned).
    ids: BTreeSet<u32>,
    /// Client: the version of each entity's state written to our game.
    written: BTreeMap<u32, u32>,
    stats: WorldStats,
    // ---- physics props (HM-31) ----
    /// Our slot (the host's is 0), once known.
    me: Option<u8>,
    /// The props our game simulates: their newest samples, waiting to be
    /// sent by priority.
    budget: Budget,
    /// Other games' props, played back into ours.
    follow: BTreeMap<u32, Playback>,
    clock: Clock,
    /// What was last written to our game per followed prop.
    /// Its place and its velocity (HM-243: a stop is written even when the
    /// place hardly moved).
    shown: BTreeMap<u32, (Transform, [f32; 3])>,
    /// HM-76: the last seconds of each followed prop's places written to
    /// our game, by playback time (host ms); on the host, of the samples it
    /// sent, by tick. For checks: a moving prop is compared at the
    /// client's playback time.
    trails: BTreeMap<u32, Trail>,
    /// Client: claims sent and not answered yet, with the epoch the host
    /// will give if it grants them.
    claims: BTreeMap<u32, u16>,
    /// Client (HM-377): props whose claim the host refused, with the epoch
    /// it was refused on and when (ms). Our game asking again on that epoch
    /// within `CLAIM_QUIET_MS` is not sent: its copy follows the host's.
    refused_claims: BTreeMap<u32, (u16, f64)>,
    /// Who simulates each prop and where it rests, as last told to our game.
    modes: BTreeMap<u32, (Mode, Option<QTransform>)>,
    /// The hold last told to our game per prop riding another's hand.
    rides: BTreeMap<u32, (u8, Hold)>,
    /// Client: props the host said came loose (HM-79) and our game was told
    /// to break loose, once each.
    loosed: BTreeSet<u32>,
    /// Props our player holds in a hand (their moves aren't sent: others
    /// draw them in that hand).
    holding: BTreeSet<u32>,
    /// Our player's newest hands (left, right), for a hold.
    hands: [Option<Transform>; 2],
    /// Where the clock of this link started.
    t0: Option<Instant>,
    // ---- enemies (HM-32) ----
    /// Host: the newest sample of each enemy, waiting for the next beat.
    npc_out: BTreeMap<u32, Moving>,
    /// Client: the host's enemies, played back into our game.
    npc_follow: BTreeMap<u32, Playback>,
    /// Client: what was last written per enemy (place and animation).
    npc_shown: BTreeMap<u32, (Transform, u16)>,
    /// Client: the scripted animation last written per enemy (HM-55).
    scripts: BTreeMap<u32, Option<String>>,
    /// Client: the number of the host's last cue played (or skipped) per
    /// entity (HM-51), so each cue plays once.
    cues_played: BTreeMap<u32, u32>,
    /// Client: the states being written are what a joining game catches up
    /// on (HM-51: a cue whose age can't be told is then not played).
    joining: bool,
    // ---- the desync repair (HM-40) ----
    /// Client: when (our clock, ms) each entity's state was last written to
    /// our game: a look within `grace_ms` may be mid-change.
    written_ms: BTreeMap<u32, f64>,
    /// Client: how long after a write a look isn't compared (HM-224:
    /// [`REPAIR_GRACE_MS`] unless set shorter for tests).
    grace_ms: f64,
    /// Client (HM-376): when (our clock, ms) a look first found an entity
    /// that can't be made again (logic, a door) gone from our game while the
    /// host's state still has it. It is named stuck only when a look
    /// `grace_ms` or more after that still finds it so: our game's own
    /// wiring that follows the host's (a board's constraints broken on the
    /// host's word fire its fire-once `relay_removed_board`) can remove it a
    /// moment before the host's removal of its own reaches us.
    lost_since: BTreeMap<u32, f64>,
    /// Client: how each entity looked in our game at the last `WOBS`.
    obs: BTreeMap<u32, Obs>,
    /// Client: a look pass asked of our addon and not finished: when.
    obs_asked: Option<f64>,
    obs_passes: u64,
    /// Client: the buckets where the host's digest differs from our copy
    /// of its world (states we missed), waiting for the look pass.
    ver_diff: Vec<u8>,
    /// Client: entities we asked the host to repair, and what differed.
    repairing: BTreeMap<u32, String>,
    /// Client: when to look again before the next digest (a door was on
    /// its way at the last look).
    again_at: Option<f64>,
    /// Client (HM-82): ids the host's world has that our game has no entity
    /// for: what our game lost before its id came (`WLOST`), and the host's
    /// leftovers of the matching that can be made again. Our addon may
    /// never look at them, so a look pass without them counts them gone and
    /// the repair binds or makes them; the first look that finds one there
    /// takes it off.
    unbound: BTreeSet<u32>,
}

/// How soon a look is taken again when a door was still on its way.
pub const RECHECK_MS: f64 = 800.0;

/// HM-377: after the host refused our claim on a prop, how long a claim our
/// game makes again on the same epoch is not sent (a player out of reach
/// can't come within reach in that time; one that did claims after it).
pub const CLAIM_QUIET_MS: f64 = 1000.0;

/// After a state is written to our game, its look isn't compared for this
/// long (a door still swinging, a prop being placed).
pub const REPAIR_GRACE_MS: f64 = 3000.0;
/// A look pass with no `WOBSEND` after this long is given up.
pub const OBS_TIMEOUT_MS: f64 = 6000.0;
/// Every this many look passes the addon prints every entity, not only the
/// ones that changed (a lost line can't leave a stale look for long).
pub const OBS_ALL_EVERY: u64 = 15;
/// Repair lines logged in full per map; after that one in [`DRIFT_EVERY`].
pub const REPAIR_LOGGED: u64 = 40;
/// HM-119: a stuck entity that still differs is reported in the digest
/// reply (its bucket, and asked for again when it can be put back) once in
/// this many look passes (about 30 s), not every pass.
pub const STUCK_EVERY: u64 = 15;

/// What a look pass found (HM-40): the reply for the host, if anything
/// differs, and lines for the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub reply: Option<(Vec<u8>, Vec<u32>)>,
    pub say: Vec<String>,
}

impl WorldLink {
    pub fn new(host: bool) -> WorldLink {
        WorldLink {
            host,
            me: host.then_some(0),
            grace_ms: REPAIR_GRACE_MS,
            ..WorldLink::default()
        }
    }

    /// HM-224: how long after a write a look isn't compared
    /// ([`REPAIR_GRACE_MS`] by default; tests set it shorter). Kept across
    /// [`WorldLink::start`].
    pub fn set_repair_grace(&mut self, grace: Duration) {
        self.grace_ms = grace.as_secs_f64() * 1000.0;
    }

    pub fn stats(&self) -> &WorldStats {
        &self.stats
    }

    pub fn is_ready(&self) -> bool {
        self.stats.ready
    }

    /// Whether our addon has its world for `map` (so a console reconnect
    /// doesn't need a new list).
    pub fn is_ready_in(&self, map: &str) -> bool {
        self.stats.ready && self.map.as_deref() == Some(map)
    }

    /// Our game loaded `map` (or must list again): forget the old list and
    /// return the command that lists the new one.
    pub fn start(&mut self, map: &str) -> String {
        let keep = std::mem::take(&mut self.stats);
        let (me, t0, grace_ms) = (self.me, self.t0, self.grace_ms);
        *self = WorldLink::new(self.host);
        self.me = me;
        self.t0 = t0;
        self.grace_ms = grace_ms;
        self.stats.reports = keep.reports;
        self.stats.changes = keep.changes;
        self.stats.requests = keep.requests;
        self.stats.echoes = keep.echoes;
        self.stats.written = keep.written;
        self.stats.applied = keep.applied;
        self.stats.drift = keep.drift;
        self.stats.restored = keep.restored;
        self.stats.refused = keep.refused;
        self.stats.claims = keep.claims;
        self.stats.lost_claims = keep.lost_claims;
        self.stats.quiet_claims = keep.quiet_claims;
        self.stats.rests = keep.rests;
        self.stats.prop_sent = keep.prop_sent;
        self.stats.prop_written = keep.prop_written;
        self.stats.npc_sent = keep.npc_sent;
        self.stats.npc_written = keep.npc_written;
        self.stats.hits = keep.hits;
        self.stats.hurts = keep.hurts;
        self.stats.digests = keep.digests;
        self.stats.desyncs = keep.desyncs;
        self.stats.desync_buckets = keep.desync_buckets;
        self.stats.repaired = keep.repaired;
        self.stats.revived = keep.revived;
        self.stats.unrepaired = keep.unrepaired;
        self.stats.stuck_log = keep.stuck_log;
        self.stats.unknown_removed = keep.unknown_removed;
        self.stats.unknown_kept = keep.unknown_kept;
        self.stats.unknown = keep.unknown;
        self.stats.repair_asks = keep.repair_asks;
        self.stats.repair_sent = keep.repair_sent;
        self.map = Some(map.to_string());
        wl::list_command(self.host)
    }

    /// The host moved to another map generation: stop writing into our game
    /// until it has listed and matched again.
    pub fn host_moved(&mut self) {
        self.stats.ready = false;
        self.ids_given = false;
        self.ids.clear();
        self.written.clear();
        self.forget_props();
        self.forget_desync();
    }

    fn forget_desync(&mut self) {
        self.written_ms.clear();
        self.lost_since.clear();
        self.obs.clear();
        self.obs_asked = None;
        self.obs_passes = 0;
        self.ver_diff.clear();
        self.repairing.clear();
        self.again_at = None;
        // Per map: what was repaired in the old one is HM-36's to read
        // before the level change; ids of the new map start afresh.
        self.stats.repairs.clear();
        self.stats.stuck.clear();
    }

    fn forget_props(&mut self) {
        self.budget.clear();
        self.follow.clear();
        self.clock.reset();
        self.shown.clear();
        self.claims.clear();
        self.refused_claims.clear();
        self.modes.clear();
        self.rides.clear();
        self.loosed.clear();
        self.holding.clear();
        self.npc_out.clear();
        self.npc_follow.clear();
        self.npc_shown.clear();
        self.scripts.clear();
        self.cues_played.clear();
    }

    /// A `WENT` line.
    pub fn went(&mut self, t: &Tagged) -> Result<(), String> {
        if self.listed {
            self.went.clear();
            self.listed = false;
        }
        self.went.push(Went::from_tagged(t)?);
        Ok(())
    }

    /// `WLIST`: our addon's list is complete. On the host, returns the list
    /// to make the session's.
    pub fn list_done(&mut self, t: &Tagged) -> Option<Vec<Listed>> {
        if let Some(m) = t.get("map") {
            self.map = Some(m.to_string());
        }
        self.listed = true;
        self.stats.listed = self.went.len();
        if !self.host {
            return None;
        }
        Some(
            self.went
                .iter()
                .map(|w| Listed {
                    id: w.id.unwrap_or(w.n),
                    class: w.class.clone(),
                    name: w.name.clone(),
                    pos: quantise_pos(w.pos),
                })
                .collect(),
        )
    }

    /// Host, right after the list (HM-73): every physics prop our game
    /// listed rests where it is now. Its exact place and angles become its
    /// first rest, a state like any other, so each client's copy is set
    /// there when its game is ready (or joins late), and the desync digest
    /// compares where it is from the first look on: a prop nobody moved had
    /// no rest, so a client's copy that settled elsewhere as the map loaded
    /// (or was nudged before its addon was ready) was never compared or put
    /// back. The epoch stays: nothing was claimed or rested. Returns how
    /// many props got one.
    pub fn host_first_rests<T: Transport>(&mut self, h: &mut Host<T>) -> usize {
        let mut n = 0;
        let firsts: Vec<(u32, QTransform, bool)> = self
            .went
            .iter()
            .filter(|w| w.class.starts_with("prop_physics"))
            .filter_map(|w| Some((w.id?, QTransform::from_transform(w.at.as_ref()?), w.tied)))
            .collect();
        for (id, at, tied) in firsts {
            let mut s = h.world().state_of(id);
            if s.rest.is_some() || s.owner != NO_OWNER {
                continue;
            }
            s.rest = Some(at);
            // HM-79: held by constraints at load: a tied rest, like every
            // later rest the host's game gives a prop that still hangs.
            if tied {
                s.flags |= flags::TIED;
            }
            if h.set_state(id, s).is_some() {
                // Our game has it there already: told nothing, and a later
                // claim by our player doesn't take it back there.
                self.modes.insert(id, (Mode::Mine, Some(at)));
                n += 1;
            }
        }
        self.stats.first_rests = n;
        n
    }

    /// Client: when both our list and the host's are there for the same
    /// map, match them. Returns the commands for our game (ids, then ready)
    /// and the summary for the host.
    pub fn try_match<T: Transport>(&mut self, c: &Client<T>) -> Option<(Vec<String>, MatchReport)> {
        let w = c.world();
        if self.host
            || self.ids_given
            || !self.listed
            || !w.is_listed()
            || self.map.as_deref() != Some(w.map())
        {
            return None;
        }
        let local: Vec<Local> = self.went.iter().map(Went::local).collect();
        let m = match_entities(w.list(), &local);
        let report = m.report(&local, w.list());
        let pairs: Vec<(u32, u32)> = m.ids.iter().map(|(n, id)| (*n, *id)).collect();
        self.ids = m.ids.values().copied().collect();
        self.take_leftovers(w, &m.host_left);
        self.ids_given = true;
        self.stats.matched = Some(report.clone());
        Some((wl::ids_commands(&pairs), report))
    }

    /// Client (HM-82): the host's leftovers of the matching that can be made
    /// again (props, items, enemies) are ids our game lacks: the desync
    /// repair binds our own copy if one comes, or makes it.
    fn take_leftovers(&mut self, world: &World, host_left: &[u32]) {
        for id in host_left {
            if world.class_of(*id).is_some_and(desync::revivable) {
                self.ids.insert(*id);
                self.unbound.insert(*id);
            }
        }
    }

    /// `WREADY`: our addon has its ids. On a client, returns the commands
    /// that bring our game to the host's state.
    pub fn ready<T: Transport>(&mut self, client: Option<&Client<T>>) -> Vec<String> {
        self.stats.ready = true;
        let Some(c) = client else {
            return Vec::new();
        };
        let mut cmds = Vec::new();
        // The host's clock first: a scripted animation begun before we
        // joined starts as far into it as the host's is (HM-55).
        let now = self.now_ms();
        for (tick, _) in c.world().motion().values() {
            self.clock.observe(now, *tick);
        }
        let entries: Vec<(u32, u32, EntState)> = c
            .world()
            .entries()
            .iter()
            .map(|(id, e)| (*id, e.ver, e.state.clone()))
            .collect();
        self.joining = true;
        for (id, ver, state) in entries {
            cmds.extend(self.write_state_of(c.world(), id, ver, &state));
            if self.is_prop(c.world(), id) && self.ids.contains(&id) {
                cmds.extend(self.prop_state(id, &state));
            }
        }
        self.joining = false;
        let now = self.now_ms();
        let motion: Vec<(u32, Moving)> = c.world().motion().values().copied().collect();
        for (tick, m) in motion {
            self.follow_sample(c.world(), now, tick, m);
        }
        cmds
    }

    /// Client: the host's newer state for an entity. Returns the commands
    /// for our game (none until our addon is ready; it is written then).
    pub fn state(&mut self, world: &World, id: u32, ver: u32, state: &EntState) -> Vec<String> {
        if !self.stats.ready {
            return Vec::new();
        }
        let mut cmds = self.write_state_of(world, id, ver, state);
        if self.is_prop(world, id) && self.ids.contains(&id) {
            cmds.extend(self.prop_state(id, state));
        }
        cmds
    }

    /// [`Self::write_state`], except for a physics prop in our game whose
    /// state is only where it rests (HM-73: every listed prop has one from
    /// the start). Its `hlamp_wset` would change nothing in our game (the
    /// rest is set by `hlamp_wown`), and a map's worth of them at once,
    /// two commands a prop, overran the game's console ("Command buffer
    /// full") as a client's game became ready: it is noted as written and
    /// not sent.
    fn write_state_of(
        &mut self,
        world: &World,
        id: u32,
        ver: u32,
        state: &EntState,
    ) -> Vec<String> {
        // HM-79: TIED and LOOSE are the prop's own business (`hlamp_wown`,
        // `hlamp_wpark`, `hlamp_wloose`).
        let only_rest = state.flags & !(flags::TIED | flags::LOOSE) == 0
            && state.health.is_none()
            && state.count == 0
            && state.spawn.is_none()
            && state.look.is_none()
            && state.script.is_none()
            && state.cue.is_none()
            && self.ids.contains(&id)
            && world
                .class_of(id)
                .is_some_and(|c| c.starts_with("prop_physics"));
        if !only_rest {
            return self.write_state(id, ver, state);
        }
        if self.written.insert(id, ver) != Some(ver) {
            let now = self.now_ms();
            self.written_ms.insert(id, now);
            self.stats.written += 1;
        }
        Vec::new()
    }

    fn write_state(&mut self, id: u32, ver: u32, state: &EntState) -> Vec<String> {
        if self.written.get(&id) == Some(&ver) {
            return Vec::new();
        }
        let mut cmds = Vec::new();
        if !self.ids.contains(&id) {
            match &state.spawn {
                // An entity the host made: make it here too, unless it is
                // already gone.
                Some(sp) if !state.has(flags::REMOVED) => {
                    cmds.push(wl::spawn_command(
                        id, &sp.class, &sp.model, &sp.at, &sp.name,
                    ));
                    self.ids.insert(id);
                }
                // Not in our game (a leftover of matching): nothing to do.
                _ => return Vec::new(),
            }
        }
        // HM-51: an entity whose state is only a story cue (a sound, a
        // scene) has nothing else to set.
        let only_cue = state.cue.is_some()
            && state.flags == 0
            && state.health.is_none()
            && state.count == 0
            && state.spawn.is_none();
        if !only_cue {
            cmds.push(wl::set_command(id, state));
        }
        if let Some(cmd) = self.cue_command(id, state) {
            cmds.push(cmd);
        }
        // The host's look for an enemy (HM-52): the addon sets it on the
        // puppet and copy once, and again only when it differs.
        if let Some(cmd) = state.look.as_deref().and_then(|l| wl::look_command(id, l)) {
            cmds.push(cmd);
        }
        if let Some(cmd) = self.script_command(id, state) {
            cmds.push(cmd);
        }
        self.written.insert(id, ver);
        let now = self.now_ms();
        self.written_ms.insert(id, now);
        self.stats.written += 1;
        cmds
    }

    /// Client: the host's scripted animation for an enemy (HM-55), when it
    /// differs from what our game was last told: the puppet plays it from
    /// as far in as the host's enemy is now (by the host's clock), or goes
    /// back to the animation codes when it ended.
    fn script_command(&mut self, id: u32, state: &EntState) -> Option<String> {
        let want = state.script.as_deref().and_then(enemies::Script::parse);
        let text = want.as_ref().map(|s| s.text());
        let had = self.scripts.get(&id).cloned().flatten();
        if text == had {
            return None;
        }
        if text.is_none() && !self.scripts.contains_key(&id) {
            return None; // never had one
        }
        self.scripts.insert(id, text);
        let now = self.now_ms();
        let age = match (&want, self.clock.host_now(now)) {
            (Some(s), Some(host_now)) => (host_now - s.started as f64).clamp(0.0, 3.6e6) as u32,
            _ => 0,
        };
        self.stats.scripts += 1;
        Some(wl::script_command(id, want.as_ref(), age))
    }

    /// Client: the host's story cue on this entity (HM-51), played once:
    /// after the wiring's delay still to come, or not at all when it is
    /// too old ([`cues::decide`]: a late joiner's lines and scenes).
    fn cue_command(&mut self, id: u32, state: &EntState) -> Option<String> {
        let cue = state.cue.as_deref().and_then(cues::Cue::parse)?;
        let now = self.now_ms();
        let played = self.cues_played.get(&id).copied();
        match cues::decide(played, &cue, self.clock.host_now(now), self.joining) {
            cues::Decision::Done => None,
            cues::Decision::Skip { .. } => {
                self.cues_played.insert(id, cue.n);
                self.stats.cues_skipped += 1;
                None
            }
            cues::Decision::Play { delay_ms } => {
                self.cues_played.insert(id, cue.n);
                self.stats.cues += 1;
                Some(wl::cue_command(id, &cue, delay_ms))
            }
        }
    }

    /// Host: our game's story started a cue on entity `id` (the addon's
    /// `WCUE`), taking effect `delay_ms` from now. State, counted, so each
    /// plays once in every other game (HM-51).
    pub fn host_cue<T: Transport>(
        &mut self,
        h: &mut Host<T>,
        id: u32,
        input: &str,
        param: &str,
        delay_ms: u32,
        kind: cues::Kind,
    ) -> Option<String> {
        h.world().class_of(id)?;
        let mut s = h.world().state_of(id);
        let old = s.cue.as_deref().and_then(cues::Cue::parse);
        let cue = cues::Cue::next(old.as_ref(), input, param, h.clock_ms(), delay_ms, kind);
        s.cue = Some(cue.text());
        if h.set_state(id, s).is_some() {
            self.stats.changes += 1;
            self.stats.cues += 1;
        }
        Some(format!(
            "story cue {} on {id} ({}{})",
            cue.n,
            input,
            if delay_ms > 0 {
                format!(", in {:.1}s", delay_ms as f64 / 1000.0)
            } else {
                String::new()
            }
        ))
    }

    /// Host: our enemy plays a scripted animation, begun `started` ms ago
    /// (the addon's `WSCRIPT`), or none now. State, so a late joiner gets
    /// it too; the same script reported again changes nothing (HM-55).
    pub fn host_script<T: Transport>(
        &mut self,
        h: &mut Host<T>,
        id: u32,
        script: Option<enemies::Script>,
    ) -> Option<String> {
        let mut s = h.world().state_of(id);
        let old = s.script.as_deref().and_then(enemies::Script::parse);
        let new = script.map(|mut sc| {
            sc.started = h.clock_ms().wrapping_sub(sc.started);
            sc
        });
        let same = match (&old, &new) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_as(b),
            _ => false,
        };
        if same || h.world().class_of(id).is_none() {
            return None;
        }
        let line = match &new {
            Some(sc) => format!(
                "enemy {id} {} {}",
                if sc.act {
                    "begins its scripted action"
                } else {
                    "waits in its scripted pose"
                },
                sc.anims
                    .iter()
                    .filter(|a| !a.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" then ")
            ),
            None => format!("enemy {id} is back to its own animation"),
        };
        s.script = new.map(|sc| sc.text());
        if h.set_state(id, s).is_some() {
            self.stats.changes += 1;
            self.stats.scripts += 1;
        }
        Some(line)
    }

    // ---- physics props (HM-31) ----

    /// Our slot in the session (the host's is 0).
    pub fn set_slot(&mut self, slot: u8) {
        self.me = Some(slot);
    }

    /// Our player's newest pose: its hands, for a hold.
    pub fn set_hands(&mut self, pose: &Pose) {
        self.hands = [pose.left, pose.right];
    }

    fn now_ms(&mut self) -> f64 {
        let t0 = *self.t0.get_or_insert_with(Instant::now);
        t0.elapsed().as_secs_f64() * 1000.0
    }

    fn is_prop(&self, world: &World, id: u32) -> bool {
        world.class_of(id).is_some_and(props::is_prop)
    }

    /// A prop's state as the host has it: who simulates it and where it
    /// rests, told to our game when that changed, and whether it rides
    /// another player's hand. Returns the commands for our game.
    pub fn prop_state(&mut self, id: u32, state: &EntState) -> Vec<String> {
        self.prop_state_as(id, state, false)
    }

    /// `prop_state`; `refused`: the host refused our claim (HM-377), so our
    /// game lets go of its copy for good (`refused` on `hlamp_wown`) rather
    /// than claiming it again from where it is.
    fn prop_state_as(&mut self, id: u32, state: &EntState, refused: bool) -> Vec<String> {
        let Some(me) = self.me else {
            return Vec::new();
        };
        let mut cmds = Vec::new();
        let mut mode = mode_for(state, me);
        if let Some(want) = self.claims.get(&id).copied() {
            if state.owner == me {
                self.claims.remove(&id); // granted
            } else if state.owner == NO_OWNER && state.epoch == want.wrapping_sub(1) {
                // Not answered yet: our game keeps simulating it.
                mode = Mode::Mine;
            } else {
                self.claims.remove(&id); // someone else was first
                self.stats.lost_claims += 1;
            }
        }
        if mode == Mode::Mine {
            self.follow.remove(&id);
            self.shown.remove(&id);
        } else {
            self.budget.forget(id);
            self.holding.remove(&id);
        }
        // HM-79: the host's came loose: ours is broken loose (only this
        // unties a copy), before it is set anywhere.
        if !self.host && state.has(flags::LOOSE) && self.loosed.insert(id) {
            cmds.push(wl::loose_command(id));
        }
        let rest = state.rest;
        if self.modes.get(&id) != Some(&(mode, rest)) {
            let had = self.modes.insert(id, (mode, rest));
            // A rest is set exactly; a new one ends any playback (the rest
            // is the truth, and late samples are of an older epoch).
            let new_rest = rest.is_some() && had.map(|h| h.1) != Some(rest);
            if new_rest {
                self.follow.remove(&id);
                self.shown.remove(&id);
            }
            let tied = state.has(flags::TIED);
            // Back to the host (a claim refused): at its rest. Taking a
            // prop over (granted) keeps it where our game has it, and
            // another player's follows their samples: setting the old
            // rest would undo a throw.
            let at = if new_rest || (had.map(|h| h.0) != Some(mode) && mode == Mode::Host) {
                rest.as_ref()
            } else {
                None
            };
            cmds.push(if refused && mode != Mode::Mine {
                wl::refused_own_command(id, mode, at, tied)
            } else {
                wl::own_command(id, mode, at, tied)
            });
        }
        let ride = match (&state.hold, mode) {
            (Some(h), Mode::Player) => Some((state.owner, *h)),
            _ => None,
        };
        if self.rides.get(&id) != ride.as_ref() {
            match ride {
                Some((slot, h)) => {
                    cmds.push(wl::ride_command(id, Some((slot, h.hand, &h.off))));
                    self.rides.insert(id, (slot, h));
                }
                None => {
                    cmds.push(wl::ride_command(id, None));
                    self.rides.remove(&id);
                }
            }
        }
        cmds
    }

    fn follow_sample(&mut self, world: &World, now: f64, tick: u32, m: Moving) {
        if world.class_of(m.id).is_some_and(enemies::is_enemy) {
            // The host's enemy (HM-32): only clients draw copies.
            if !self.host {
                self.clock.observe(now, tick);
                self.npc_follow
                    .entry(m.id)
                    .or_default()
                    .push(tick as f64, m);
            }
            return;
        }
        let mine = self
            .modes
            .get(&m.id)
            .is_some_and(|(md, _)| *md == Mode::Mine)
            || self.claims.contains_key(&m.id);
        if mine || self.rides.contains_key(&m.id) {
            return;
        }
        self.clock.observe(now, tick);
        self.follow.entry(m.id).or_default().push(tick as f64, m);
    }

    /// Other games' samples of props (the host's motion on a client; a
    /// client owner's samples on the host), played back at the next beats;
    /// on a client also the host's enemies (HM-32).
    pub fn motion(&mut self, world: &World, tick: u32, list: &[Moving]) {
        let now = self.now_ms();
        for m in list {
            self.follow_sample(world, now, tick, *m);
        }
    }

    /// Host: our samples went out at `tick` (HM-76: kept in each prop's
    /// trail, the host's place at a client's playback time).
    pub fn sent(&mut self, tick: u32, list: &[Moving]) {
        for m in list {
            self.trails
                .entry(m.id)
                .or_default()
                .push(tick as f64, m.at.to_transform());
        }
    }

    /// HM-76: a prop's trail: on the host the samples it sent (by tick), on
    /// a client the places written to its game (by playback time).
    pub fn trail(&self, id: u32) -> Option<&Trail> {
        self.trails.get(&id)
    }

    /// HM-76: the playback time now (host ms, [`DELAY_MS`] behind the
    /// host's clock as seen here), once a sample came.
    pub fn playback_now(&self) -> Option<f64> {
        let t0 = self.t0?;
        let now = t0.elapsed().as_secs_f64() * 1000.0;
        self.clock.host_now(now).map(|h| h - DELAY_MS)
    }

    /// Whether a beat has prop or enemy work: samples to send, or props and
    /// enemies to play back.
    pub fn has_props(&self) -> bool {
        self.stats.ready
            && (self.budget.has_waiting()
                || !self.follow.is_empty()
                || !self.npc_out.is_empty()
                || !self.npc_follow.is_empty())
    }

    /// One beat of props: the commands that place other games' props in
    /// ours, and the samples of ours to send.
    pub fn prop_beat(&mut self) -> (Vec<String>, Vec<Moving>) {
        if !self.stats.ready {
            return (Vec::new(), Vec::new());
        }
        let now = self.now_ms();
        let mut send = self.budget.take(now, PER_BEAT);
        self.stats.prop_sent += send.len() as u64;
        // The host's enemies go in the same batches (HM-32).
        let npcs = std::mem::take(&mut self.npc_out);
        self.stats.npc_sent += npcs.len() as u64;
        send.extend(npcs.into_values());
        let mut moves = Vec::new();
        let mut npc_moves = Vec::new();
        if let Some(host_now) = self.clock.host_now(now) {
            let t = host_now - DELAY_MS;
            let ids: Vec<u32> = self.npc_follow.keys().copied().collect();
            for id in ids {
                let p = self.npc_follow.get_mut(&id).expect("listed");
                if p.done(t) {
                    // No samples for a while: it stays where it was shown.
                    self.npc_follow.remove(&id);
                    continue;
                }
                let Some(sh) = p.sample(t) else { continue };
                if !self.ids.contains(&id) {
                    continue;
                }
                let anim = enemies::shown_anim(sh.anim);
                let same = self
                    .npc_shown
                    .get(&id)
                    .is_some_and(|(old, a)| *a == anim && apart(old, &sh.at) < 0.01);
                if !same {
                    self.npc_shown.insert(id, (sh.at, anim));
                    npc_moves.push((id, sh.at, anim));
                }
            }
            let ids: Vec<u32> = self.follow.keys().copied().collect();
            for id in ids {
                let p = self.follow.get_mut(&id).expect("listed");
                if p.done(t) {
                    self.follow.remove(&id);
                    continue;
                }
                let Some(sh) = p.sample(t) else { continue };
                if !self.host && !self.ids.contains(&id) {
                    continue;
                }
                let same = self
                    .shown
                    .get(&id)
                    .is_some_and(|old| same_shown(old, &sh.at, sh.vel));
                if !same {
                    self.shown.insert(id, (sh.at, sh.vel));
                    self.trails
                        .entry(id)
                        .or_default()
                        .push_shown(t, sh.at, p.mode());
                    moves.push((id, sh.at, sh.vel));
                }
            }
        }
        self.stats.prop_written += moves.len() as u64;
        self.stats.npc_written += npc_moves.len() as u64;
        let mut cmds = wl::move_commands(&moves);
        cmds.extend(wl::npc_commands(&npc_moves));
        (cmds, send)
    }

    // ---- enemies (HM-32) ----

    /// Host: our addon's enemy samples, kept (newest per enemy) for the
    /// next beat.
    pub fn host_npcs(&mut self, world: &World, list: Vec<NpcSample>) {
        for smp in list {
            if !world.class_of(smp.id).is_some_and(enemies::is_enemy) {
                continue;
            }
            self.npc_out.insert(
                smp.id,
                Moving {
                    id: smp.id,
                    epoch: world.state_of(smp.id).epoch,
                    at: QTransform::from_transform(&smp.at),
                    vel: [0; 3],
                    anim: smp.anim,
                },
            );
        }
    }

    /// Host: our enemy hit the avatar of the player in `slot`: that
    /// player's game is told (it owns its player's health). Returns whether
    /// a client has that slot.
    pub fn host_attack<T: Transport>(
        &mut self,
        h: &mut Host<T>,
        slot: u8,
        id: u32,
        dmg: i32,
    ) -> bool {
        if dmg <= 0 || slot == 0 {
            return false;
        }
        let sent = h.hurt(slot, id, dmg);
        if sent {
            self.stats.hurts += 1;
        }
        sent
    }

    /// Client: our puppet of an enemy was hit. A hit our own player made is
    /// a request: a shot (HM-53: the part, the point and the direction it
    /// went) or plain damage; anything else (a hit by the map, a barrel no
    /// player threw) is local drift and goes nowhere.
    pub fn client_hit<T: Transport>(
        &mut self,
        id: u32,
        dmg: i32,
        by: Cause,
        shot: Option<Shot>,
        c: &mut Client<T>,
    ) -> ClientOutcome {
        self.stats.reports += 1;
        let class = c.world().class_of(id).unwrap_or("?").to_string();
        let action = match shot {
            Some(s) => {
                self.stats.shots += 1;
                Action::Shot(s)
            }
            None => Action::Damage(dmg),
        };
        let why = match by {
            Cause::Player if dmg > 0 => match action_fits(&class, &action) {
                Ok(()) => {
                    c.request(id, action);
                    self.stats.requests += 1;
                    self.stats.ask(id, "hit");
                    self.stats.hits += 1;
                    return ClientOutcome::default();
                }
                Err(e) => e,
            },
            Cause::Player => format!("no damage ({dmg})"),
            Cause::World => "not caused by this player".to_string(),
        };
        self.stats.drift += 1;
        let n = self.stats.drift;
        let say = (n <= DRIFT_LOGGED || n % DRIFT_EVERY == 0).then(|| {
            format!(
                "local drift #{n}: enemy {id} ({class}) hit for {dmg}, {why}; not sent to the host"
            )
        });
        ClientOutcome {
            cmds: Vec::new(),
            say,
        }
    }

    /// Client: our player's own frag grenade exploded at `at` in our game
    /// (HM-339): the host's game makes the blast, so it is asked for, under
    /// the grenade's id when the grenade is shared and [`NO_ENTITY`] when
    /// only our game has it (taken from the backpack).
    pub fn client_blast<T: Transport>(
        &mut self,
        id: Option<u32>,
        at: [f32; 3],
        c: &mut Client<T>,
    ) -> ClientOutcome {
        self.stats.reports += 1;
        let action = Action::Blast(quantise_pos(at));
        let id = id.unwrap_or(NO_ENTITY);
        if id != NO_ENTITY {
            let class = c.world().class_of(id).unwrap_or("?").to_string();
            if let Err(why) = action_fits(&class, &action) {
                self.stats.drift += 1;
                return ClientOutcome {
                    cmds: Vec::new(),
                    say: Some(format!(
                        "local drift: entity {id} ({class}) exploded, {why}; not sent to the host"
                    )),
                };
            }
        }
        c.request(id, action);
        self.stats.requests += 1;
        self.stats.blasts += 1;
        ClientOutcome {
            cmds: Vec::new(),
            say: Some(format!(
                "our player's grenade {} exploded at {:.0},{:.0},{:.0}: asked the host for its blast",
                if id == NO_ENTITY {
                    "(our game's own)".to_string()
                } else {
                    id.to_string()
                },
                at[0],
                at[1],
                at[2]
            )),
        }
    }

    /// Client: the host's enemy `id` hit our player. Returns the command
    /// for our game.
    pub fn hurt(&mut self, id: u32, amount: i32) -> Option<String> {
        if !self.stats.ready || amount <= 0 {
            return None;
        }
        self.stats.hurts += 1;
        Some(wl::hurt_command(id, amount))
    }

    /// Our game's samples of props it simulates: kept for the next beat,
    /// under the epoch we simulate them under (owned, or claimed and not
    /// answered yet). Held props ride the hand elsewhere and aren't sent.
    fn our_samples(&mut self, world: &World, list: Vec<Sample>) {
        let Some(me) = self.me else { return };
        for smp in list {
            let s = world.state_of(smp.id);
            let epoch = if props::takes_motion(&s, me, s.epoch) {
                s.epoch
            } else if let Some(e) = self.claims.get(&smp.id) {
                *e
            } else {
                continue; // not ours (a late line after we lost it)
            };
            if self.holding.contains(&smp.id) {
                continue;
            }
            self.budget.push(
                Moving {
                    id: smp.id,
                    epoch,
                    at: QTransform::from_transform(&smp.at),
                    vel: props::quantise_vel(smp.vel),
                    anim: 0,
                },
                smp.fast,
            );
        }
    }

    /// The epoch we simulate a prop under: owned, or claimed.
    fn our_epoch(&self, world: &World, id: u32) -> Option<u16> {
        let me = self.me?;
        let s = world.state_of(id);
        if s.owner == me || (me == 0 && s.owner == NO_OWNER) {
            Some(s.epoch)
        } else {
            self.claims.get(&id).copied()
        }
    }

    /// Where a prop sits in our player's hand, from its place and the hand's:
    /// HM-358: the hand as our game read it with the prop (`hat`), else our
    /// player's newest pose.
    fn hold_of(&self, hand: u8, at: &Transform, hat: Option<Transform>) -> Option<Hold> {
        let h = hat.or(self.hands[hand.min(1) as usize])?;
        Some(Hold {
            hand: hand.min(1),
            off: QTransform::from_transform(&frame::relative(&h, at)),
        })
    }

    /// Client: a prop report from our game (moves, a claim, a rest, a
    /// hold). Requests go to the host; returns commands for our game.
    pub fn client_prop<T: Transport>(&mut self, report: Report, c: &mut Client<T>) -> Vec<String> {
        match report {
            Report::Move(list) => self.our_samples(c.world(), list),
            Report::Claim(id) => {
                let s = c.world().state_of(id);
                if self.our_epoch(c.world(), id).is_some() || !self.is_prop(c.world(), id) {
                    return Vec::new();
                }
                // HM-377: the host refused our claim on this epoch a moment
                // ago (our player is out of reach: a board it shot fell, and
                // our game counted the fall as its doing). Asked again, the
                // host refuses again, 30 times a second, while our copy fell
                // by its own physics. Not sent: our game lets go again and
                // follows the host's; a claim after the quiet time (our
                // player came and took it) goes out as usual.
                let now = self.now_ms();
                if let Some(&(e, at)) = self.refused_claims.get(&id) {
                    if e == s.epoch && now - at < CLAIM_QUIET_MS {
                        self.stats.quiet_claims += 1;
                        self.modes.remove(&id);
                        return self.prop_state_as(id, &s, true);
                    }
                    self.refused_claims.remove(&id);
                }
                self.claims.insert(id, s.epoch.wrapping_add(1));
                self.follow.remove(&id);
                self.shown.remove(&id);
                c.request(id, Action::Claim(s.epoch));
                self.stats.claims += 1;
            }
            Report::Rest(id, at, _) => {
                if let Some(e) = self.our_epoch(c.world(), id) {
                    self.budget.forget(id);
                    self.holding.remove(&id);
                    c.request(id, Action::Rest(e, QTransform::from_transform(&at)));
                    self.stats.rests += 1;
                }
            }
            // HM-74: our player swung a tied prop (never claimed): the host
            // sets its own there, and its rest comes back to every game.
            Report::Swing(id, at) => {
                if self.our_epoch(c.world(), id).is_none() && self.is_prop(c.world(), id) {
                    c.request(id, Action::Swing(QTransform::from_transform(&at)));
                    self.stats.swings += 1;
                }
            }
            // HM-79: our player pulled a prop off its constraints.
            Report::Loose(id) => {
                if let Some(e) = self.our_epoch(c.world(), id) {
                    c.request(id, Action::Loose(e));
                }
            }
            Report::Hold(id, h) => {
                if let Some(e) = self.our_epoch(c.world(), id) {
                    let hold = h.and_then(|(hand, at, hat)| self.hold_of(hand, &at, hat));
                    if hold.is_some() {
                        self.holding.insert(id);
                        self.budget.forget(id);
                    } else {
                        self.holding.remove(&id);
                    }
                    c.request(id, Action::Hold(e, hold));
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// Host: a prop report from our own game. Its own player's claims,
    /// holds and rests go through the same rules as a client's.
    pub fn host_prop<T: Transport>(&mut self, report: Report, h: &mut Host<T>) -> Vec<String> {
        let mut cmds = Vec::new();
        match report {
            Report::Move(list) => self.our_samples(h.world(), list),
            Report::Claim(id) => {
                let epoch = h.world().state_of(id).epoch;
                if h.world().state_of(id).owner == 0 {
                    return cmds; // our player has it already
                }
                match props::claim(h.world(), id, 0, epoch) {
                    Ok(s) => {
                        self.stats.claims += 1;
                        h.set_state(id, s.clone());
                        cmds.extend(self.prop_state(id, &s));
                    }
                    Err(_) => {
                        // Another player holds it: our game drops it.
                        self.stats.lost_claims += 1;
                        let s = h.world().state_of(id);
                        self.modes.remove(&id);
                        cmds.extend(self.prop_state(id, &s));
                    }
                }
            }
            Report::Rest(id, at, tied) => {
                if let Some(s) =
                    props::host_rest(h.world(), id, QTransform::from_transform(&at), tied)
                {
                    self.stats.rests += 1;
                    self.budget.forget(id);
                    self.holding.remove(&id);
                    h.set_state(id, s.clone());
                    h.clear_motion(id);
                    cmds.extend(self.prop_state(id, &s));
                } else if h.world().state_of(id).owner == NO_OWNER
                    && h.world().state_of(id).rest == Some(QTransform::from_transform(&at))
                {
                    // HM-75: back at the rest it already had (it fell out of
                    // the world and our game put it back; its last sample,
                    // still in the budget, is that rest): its samples on the
                    // way down are forgotten, or a late joiner's copy would
                    // be put where the last one was.
                    h.clear_motion(id);
                }
            }
            // HM-79: our game saw a prop's constraints break, whoever
            // simulates it: loose for good, and every client's copy is
            // broken loose too.
            Report::Loose(id) => {
                if let Some(s) = props::host_loose(h.world(), id) {
                    h.set_state(id, s.clone());
                    cmds.extend(self.prop_state(id, &s));
                }
            }
            Report::Hold(id, hd) => {
                let s = h.world().state_of(id);
                let hold = hd.and_then(|(hand, at, hat)| self.hold_of(hand, &at, hat));
                if let Ok(new) = props::hold(h.world(), id, 0, s.epoch, hold) {
                    if hold.is_some() {
                        self.holding.insert(id);
                        self.budget.forget(id);
                    } else {
                        self.holding.remove(&id);
                    }
                    h.set_state(id, new);
                }
            }
            _ => {}
        }
        cmds
    }

    /// Host: a client's prop request (claim, rest, hold), checked by the
    /// ownership rules (and a claim by reach). Returns the commands for our
    /// game, or why it was refused.
    pub fn host_prop_request<T: Transport>(
        &mut self,
        h: &mut Host<T>,
        slot: u8,
        id: u32,
        action: &Action,
        player: Option<[f32; 3]>,
    ) -> Result<Vec<String>, String> {
        let w = h.world();
        let new = match action {
            Action::Claim(e) => {
                let at = player.ok_or("the asking player's place is not known yet")?;
                if let Some(p) = w.place_of(id) {
                    let d =
                        ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2))
                            .sqrt();
                    if d > REACH_THROW {
                        self.stats.refused += 1;
                        return Err(format!(
                            "the player is {d:.0} units from the prop (reach {REACH_THROW:.0})"
                        ));
                    }
                }
                props::claim(w, id, slot, *e)
            }
            Action::Rest(e, at) => props::rest(w, id, slot, *e, *at),
            Action::Hold(e, hd) => props::hold(w, id, slot, *e, *hd),
            Action::Loose(e) => props::loose(w, id, slot, *e),
            _ => return Err("not a prop request".into()),
        };
        match new {
            Ok(s) => {
                self.stats.applied += 1;
                let rest = matches!(action, Action::Rest(..));
                h.set_state(id, s.clone());
                if rest {
                    h.clear_motion(id);
                }
                Ok(self.prop_state(id, &s))
            }
            Err(why) => {
                self.stats.refused += 1;
                Err(why)
            }
        }
    }

    /// Host: a client left; the props it owned go back to our game.
    pub fn host_orphans<T: Transport>(&mut self, h: &mut Host<T>, slot: u8) -> Vec<String> {
        let mut cmds = Vec::new();
        for (id, s) in props::orphaned(h.world(), slot) {
            h.set_state(id, s.clone());
            h.clear_motion(id);
            cmds.extend(self.prop_state(id, &s));
        }
        cmds
    }

    /// Host: a report from our own game. Changes the world through `apply`
    /// (the session host's `set_state`, `spawn`); returns
    /// commands for our game (ids for spawned entities).
    pub fn host_report(
        &mut self,
        report: Report,
        world_state: impl Fn(u32) -> EntState,
        mut set_state: impl FnMut(u32, EntState) -> Option<u32>,
        mut spawn: impl FnMut(EntState, Spawn) -> u32,
    ) -> Vec<String> {
        self.stats.reports += 1;
        let mut changed = |link: &mut WorldLink, id: u32, s: EntState| {
            if set_state(id, s).is_some() {
                link.stats.changes += 1;
            }
        };
        match report {
            Report::Gone(id, _) => {
                let mut s = world_state(id);
                s.flags |= flags::REMOVED;
                changed(self, id, s);
            }
            Report::Health(id, hp, _) => {
                let mut s = world_state(id);
                s.health = Some(hp);
                changed(self, id, s);
            }
            Report::Look(id, look) => {
                // How our enemy looks (HM-52): state, so a late joiner and
                // a restate get it too.
                let mut s = world_state(id);
                s.look = Some(look);
                changed(self, id, s);
            }
            Report::Event(id, out, _) => {
                let (set, clear) = wl::output_flags(&out);
                let mut s = world_state(id);
                s.flags = (s.flags | set) & !clear;
                if out == "OnIn" || out == "OnPressed" {
                    // A press: counted, so every game replays it once.
                    s.count = s.count.wrapping_add(1);
                }
                changed(self, id, s);
            }
            Report::Progress(id, v, _) => {
                // A wheel or handle turned in the host's game (HM-33).
                let mut s = world_state(id);
                s.count = v.min(1000);
                changed(self, id, s);
            }
            Report::Door {
                id,
                flags: f,
                at,
                side,
                ..
            } => {
                // The host's game is the truth: its open, moving and locked
                // bits replace ours, and where it stopped once settled.
                // HM-360: which way it turned rides in `count`, unused by a
                // door, so a client's opens the same way.
                let mask = flags::OPEN | flags::MOVING | flags::LOCKED;
                let mut s = world_state(id);
                s.flags = (s.flags & !mask) | (f & mask);
                s.count = u32::from(side);
                s.rest = if f & flags::MOVING == 0 {
                    at.as_ref().map(QTransform::from_transform)
                } else {
                    None
                };
                changed(self, id, s);
            }
            // Props go through `host_prop` (HM-31), enemies through
            // `host_npcs` and `host_attack` (HM-32), scripts through
            // `host_script` (HM-55).
            Report::Move(_)
            | Report::Claim(_)
            | Report::Rest(..)
            | Report::Swing(..)
            | Report::Loose(_)
            | Report::Hold(..)
            | Report::Npc(_)
            | Report::Hit(..)
            | Report::Blast(..)
            | Report::Script(..)
            | Report::Cue { .. }
            | Report::Act { .. }
            | Report::Attack { .. } => {}
            Report::Spawn {
                n,
                class,
                name,
                model,
                at,
            } => {
                if !digest::spawn_shared(&class, &model) {
                    // Break pieces and ragdolls are each game's own (HM-45):
                    // no id, so our addon never reports them.
                    self.stats.local_spawns += 1;
                    return Vec::new();
                }
                let id = spawn(
                    EntState::default(),
                    Spawn {
                        class,
                        name,
                        model,
                        at: QTransform::from_transform(&at),
                        template: String::new(),
                    },
                );
                self.stats.changes += 1;
                return vec![wl::spawned_id_command(n, id)];
            }
        }
        Vec::new()
    }

    // ---- the desync repair (HM-40) ----

    /// Client: the host's digest of its world came. Notes the buckets where
    /// it differs from our copy of the host's world (states we missed: the
    /// digest is reliable and ordered, so every state it covers is here)
    /// and returns the command that asks our addon how every shared entity
    /// looks now, unless a look pass is still going.
    pub fn host_digest(&mut self, world: &World, host: &[u64]) -> Option<String> {
        if self.host || !self.stats.ready {
            return None;
        }
        let now = self.now_ms();
        if self.obs_asked.is_some_and(|t| now - t < OBS_TIMEOUT_MS) {
            return None;
        }
        self.stats.digests += 1;
        self.ver_diff = digest::differing(host, &digest::digest(world));
        self.again_at = None;
        Some(self.start_look(now))
    }

    fn start_look(&mut self, now: f64) -> String {
        self.obs_asked = Some(now);
        self.obs_passes += 1;
        wl::obs_command(self.obs_passes % OBS_ALL_EVERY == 1)
    }

    /// Client: the command for a look taken again before the next digest
    /// (a door was on its way at the last one), once it is due.
    pub fn recheck(&mut self) -> Option<String> {
        let now = self.now_ms();
        if self.host || !self.stats.ready || self.obs_asked.is_some() {
            return None;
        }
        match self.again_at {
            Some(t) if now >= t => {
                self.again_at = None;
                self.ver_diff.clear();
                Some(self.start_look(now))
            }
            _ => None,
        }
    }

    /// Client: a `WOBS` line, how one entity looks in our game now.
    pub fn obs_line(&mut self, t: &Tagged) -> Result<(), String> {
        let (id, o) = Obs::from_tagged(t)?;
        if o.there {
            self.unbound.remove(&id);
        }
        self.obs.insert(id, o);
        Ok(())
    }

    /// Client (HM-82): a `WLOST` line: our game's listed entity went before
    /// its id came (its own map logic removed it), or our own copy of it was
    /// bound instead (`bound=1`). An unbound one is gone from our game while
    /// the host's world has it: the next look pass counts it gone and the
    /// repair makes it again. Returns the line to log.
    pub fn lost_at_list(&mut self, t: &Tagged) -> Option<String> {
        let id: u32 = t.get("id")?.parse().ok()?;
        let class = t.get("class").unwrap_or("?");
        let name = t.get("name").unwrap_or("-");
        if t.get("bound") == Some("1") {
            return Some(format!(
                "our game's {class} {name} went before it had its id; our own copy of it nearby took id {id}"
            ));
        }
        self.ids.insert(id);
        self.unbound.insert(id);
        Some(format!(
            "our game's {class} {name} (id {id}) went before it had its id; the desync repair makes it again from the host's state"
        ))
    }

    fn name_of(world: &World, id: u32) -> String {
        world
            .list()
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.name.clone())
            .or_else(|| {
                world
                    .get(id)
                    .and_then(|e| e.state.spawn.as_ref())
                    .map(|s| s.name.clone())
            })
            .filter(|n| !n.is_empty() && n != "-")
            .unwrap_or_else(|| "-".to_string())
    }

    /// Client: `WOBSEND`, the look pass is done. Every entity our game
    /// shows otherwise than its state in our copy of the host's world
    /// (outside [`REPAIR_GRACE_MS`] of a write, and not tried
    /// [`REPAIR_TRIES`] times already) is logged with the field and both
    /// values, and makes its bucket differ; the reply names those buckets,
    /// the ones with states we missed, and the entities to put back.
    pub fn obs_done(&mut self, world: &World) -> Found {
        let mut found = Found::default();
        if self.host || !self.stats.ready || self.obs_asked.take().is_none() {
            return found;
        }
        let now = self.now_ms();
        let mut bad = BTreeSet::new();
        let mut stuck_buckets: BTreeSet<u8> = BTreeSet::new();
        let ids: Vec<u32> = self.ids.iter().copied().collect();
        for id in ids {
            if !self.obs.contains_key(&id) && self.unbound.contains(&id) {
                // HM-82: our addon has nothing to look at for it: gone here.
                self.obs.insert(id, Obs::default());
            }
            let Some(o) = self.obs.get(&id) else {
                continue;
            };
            if self
                .written_ms
                .get(&id)
                .is_some_and(|t| now - t < self.grace_ms)
            {
                continue;
            }
            let class = world.class_of(id).unwrap_or("?").to_string();
            let state = world.state_of(id);
            // Moving: a sample under the state's epoch (a rest bumps the
            // epoch, so samples from before it don't count).
            let moving = world
                .motion()
                .get(&id)
                .is_some_and(|(_, m)| m.epoch == state.epoch);
            let diffs = desync::compare(&class, &state, moving, o);
            if diffs.is_empty() {
                self.lost_since.remove(&id);
                if desync::unsettled(&class, &state, o) {
                    self.again_at = Some(now + RECHECK_MS);
                }
                continue;
            }
            // Lost here and can't be made again (logic, a door): the host
            // is asked nothing, only its bucket reported.
            let lost = !o.there && !desync::revivable(&class);
            if !lost {
                self.lost_since.remove(&id);
            } else if !self.stats.stuck.contains_key(&id) {
                // HM-376: the host's removal may be on its way; looked at
                // again once the grace is over, and stuck if still so.
                let since = *self.lost_since.entry(id).or_insert(now);
                if now - since < self.grace_ms {
                    let at = since + self.grace_ms;
                    self.again_at = Some(self.again_at.map_or(at, |t| t.min(at)));
                    continue;
                }
            }
            if self.stats.stuck.contains_key(&id) {
                // HM-119: never given up silently. Still reported in the
                // digest reply, at a slower rate, and asked for again
                // when it can be put back.
                if self.obs_passes % STUCK_EVERY == 0 {
                    found.say.push(format!(
                        "desync: entity {id} ({class} {}) is still stuck: {}",
                        Self::name_of(world, id),
                        desync::describe(&diffs)
                    ));
                    if lost {
                        stuck_buckets.insert(digest::bucket_of(id) as u8);
                    } else {
                        self.repairing.insert(id, desync::describe(&diffs));
                        bad.insert(id);
                    }
                }
                continue;
            }
            let tries = self.stats.repairs.get(&id).copied().unwrap_or(0);
            if lost || tries >= REPAIR_TRIES {
                self.stats.unrepaired += 1;
                let tried = if tries < REPAIR_TRIES {
                    format!("nothing ({tries} repair(s)): gone from our game, and a {class} can't be made again here")
                } else {
                    format!("still differs after {REPAIR_TRIES} repairs")
                };
                let line = format!(
                    "ERROR desync: entity {id} ({class} {}) is stuck: {}; tried: {tried}; still reported every {STUCK_EVERY} looks",
                    Self::name_of(world, id),
                    desync::describe(&diffs)
                );
                self.stuck(id, line.clone());
                found.say.push(line);
                if lost {
                    stuck_buckets.insert(digest::bucket_of(id) as u8);
                }
                continue;
            }
            let what = desync::describe(&diffs);
            self.stats.desyncs += 1;
            if self.stats.desyncs <= REPAIR_LOGGED || self.stats.desyncs % DRIFT_EVERY == 0 {
                found.say.push(format!(
                    "desync #{}: entity {id} ({class} {}) differs from the host's state: {what}; asking the host for it",
                    self.stats.desyncs,
                    Self::name_of(world, id)
                ));
            }
            self.repairing.insert(id, what);
            bad.insert(id);
        }
        let mut buckets: BTreeSet<u8> = std::mem::take(&mut self.ver_diff).into_iter().collect();
        let missed = buckets.len();
        buckets.extend(bad.iter().map(|id| digest::bucket_of(*id) as u8));
        buckets.extend(stuck_buckets);
        if buckets.is_empty() {
            return found;
        }
        if missed > 0 {
            found.say.push(format!(
                "desync: our copy of the host's world differs from its digest in {missed} bucket(s) (a state we missed); asking for them again"
            ));
        }
        self.stats.desync_buckets += buckets.len() as u64;
        let mut ids: Vec<u32> = bad.into_iter().collect();
        ids.truncate(hlamp_net::msg::MAX_REPAIR_IDS);
        found.reply = Some((buckets.into_iter().collect(), ids));
        found
    }

    /// HM-119: entity `id` is stuck in this map, named by its ERROR line.
    fn stuck(&mut self, id: u32, line: String) {
        if self.stats.stuck.insert(id, line.clone()).is_none() {
            self.stats.stuck_log.push(line);
        }
    }

    /// Client, HM-119: our game could not make entity `id` again
    /// (`WREVIVED ok=0`). The first time in a map it becomes stuck and
    /// gives its ERROR line (with what the host's state has and what was
    /// tried); after that nothing, as it is still reported by the look
    /// passes at [`STUCK_EVERY`]. HM-114: `why` is the addon's reason
    /// (`why=` on `WREVIVED`), said in the line.
    pub fn revive_failed(&mut self, world: &World, id: u32, why: Option<&str>) -> Option<String> {
        if self.host || self.stats.stuck.contains_key(&id) {
            return None;
        }
        let class = world.class_of(id).unwrap_or("?").to_string();
        let state = world.state_of(id);
        let removed = state.has(flags::REMOVED) || state.has(flags::BROKEN);
        let tries = self.stats.repairs.get(&id).copied().unwrap_or(0);
        let why = match why {
            Some("unknown") => {
                "; why: our game knows nothing to make it from (no class, model or place; a prop needs its model)".to_string()
            }
            Some(w) if !w.is_empty() => format!("; why: {w}"),
            _ => String::new(),
        };
        let line = format!(
            "ERROR desync: entity {id} ({class} {}) is stuck: could not make it again in our game (host's state: {}, ours: gone{why}); tried: made again {tries} time(s) by the repair",
            Self::name_of(world, id),
            if removed { "removed" } else { "there" }
        );
        self.stuck(id, line.clone());
        Some(line)
    }

    /// Host: a client's digest reply was answered with `n` states.
    pub fn host_repaired(&mut self, n: usize) {
        self.stats.repair_asks += 1;
        self.stats.repair_sent += n as u64;
    }

    /// Client: whether we asked the host to repair this entity.
    pub fn is_repairing(&self, id: u32) -> bool {
        self.repairing.contains_key(&id)
    }

    /// Client: the host's answer to our repair request for an entity: its
    /// newest state. Our game is put back to it whatever it shows: a door
    /// opened or shut again, a prop placed at its rest, an entity the host
    /// has gone removed (`force`), and one our game lost made again from
    /// what the addon knew of it at load (class, model, name) at the host's
    /// rest, then given the state. Returns the commands and a log line.
    pub fn repair(&mut self, world: &World, id: u32, state: &EntState) -> (Vec<String>, String) {
        let what = self.repairing.remove(&id).unwrap_or_default();
        let class = world.class_of(id).unwrap_or("?").to_string();
        let name = Self::name_of(world, id);
        if !self.stats.ready || !self.ids.contains(&id) {
            return (
                Vec::new(),
                format!("repair of entity {id} ({class} {name}) dropped: not in our game"),
            );
        }
        *self.stats.repairs.entry(id).or_insert(0) += 1;
        let now = self.now_ms();
        self.written_ms.insert(id, now);
        let gone_here = self.obs.get(&id).is_some_and(|o| !o.there);
        let mut cmds = Vec::new();
        let mut how = "put back";
        if !state.has(flags::REMOVED) && !state.has(flags::BROKEN) && gone_here {
            if !desync::revivable(&class) {
                self.stats.unrepaired += 1;
                return (
                    cmds,
                    format!("desync: entity {id} ({class} {name}) is gone from our game and can't be made again here ({what})"),
                );
            }
            let at = state
                .rest
                .or_else(|| world.motion().get(&id).map(|(_, m)| m.at))
                .or_else(|| state.spawn.as_ref().map(|s| s.at));
            if self.unbound.contains(&id) {
                // HM-82: our addon may know nothing of it: what the host's
                // world knows (a spawn's model; a listed one's class and name).
                let model = state.spawn.as_ref().map_or("", |s| s.model.as_str());
                let name = if name == "-" { "" } else { name.as_str() };
                cmds.push(wl::revive_as_command(id, at.as_ref(), &class, model, name));
            } else {
                cmds.push(wl::revive_command(id, at.as_ref()));
            }
            self.stats.revived += 1;
            self.stats.lost.remove(&id);
            how = "made again";
        }
        cmds.push(wl::restore_command(id, state));
        if self.is_prop(world, id) && !state.has(flags::REMOVED) {
            match (&state.rest, state.owner, self.me) {
                // Resting where the host's game has it: kept there frozen
                // (our game's physics may not hold it there: a nailed board).
                (Some(rest), NO_OWNER, Some(me)) => {
                    self.modes.insert(id, (mode_for(state, me), Some(*rest)));
                    // HM-79: broken loose only when the host's came loose
                    // (again: a copy made again is tied anew); otherwise a
                    // tied copy is put back on its constraints.
                    if state.has(flags::LOOSE) {
                        self.loosed.insert(id);
                        cmds.push(wl::loose_command(id));
                    }
                    cmds.push(wl::park_command(id, rest, state.has(flags::TIED)));
                }
                _ => {
                    self.modes.remove(&id);
                    cmds.extend(self.prop_state(id, state));
                }
            }
        }
        self.stats.repaired += 1;
        self.stats.restored += 1;
        let n = self.stats.repaired;
        let say = if n <= REPAIR_LOGGED || n % DRIFT_EVERY == 0 {
            format!("repaired entity {id} ({class} {name}): {how} to the host's state ({what})")
        } else {
            String::new()
        };
        (cmds, say)
    }

    /// Client: a `WUNKNOWN` line: our game made an entity of a shared class
    /// that has no id (nothing the host's world has). Enemies and physics
    /// objects are removed (only the host's game makes shared ones); pieces,
    /// ragdolls, items, our player's own things and other classes stay.
    /// Returns the command, if any, and a log line.
    pub fn unknown(&mut self, t: &Tagged) -> (Option<String>, Option<String>) {
        let class = t.get("class").unwrap_or("?").to_string();
        let name = t.get("name").unwrap_or("-").to_string();
        let model = t.get("model").unwrap_or("-").to_string();
        let index: Option<u32> = t.get("i").and_then(|i| i.parse().ok());
        let ours = t.get("by") == Some("player");
        *self
            .stats
            .unknown
            .entry(format!("{class} {name}"))
            .or_insert(0) += 1;
        if ours || !digest::unknown_goes(&class, &model) {
            self.stats.unknown_kept += 1;
            let n = self.stats.unknown_kept;
            let say = (n <= DRIFT_LOGGED).then(|| {
                format!(
                    "our game made {class} {name} ({model}) that the host's world doesn't have; kept: {}",
                    if ours { "our player's own" } else { "each game's own" }
                )
            });
            return (None, say);
        }
        let Some(i) = index else {
            return (None, None);
        };
        self.stats.unknown_removed += 1;
        (
            Some(wl::kill_command(i)),
            Some(format!(
                "desync: our game made {class} {name} ({model}) by itself, which the host's world doesn't have; removed (only the host's game makes shared things)"
            )),
        )
    }

    /// Client: puts an entity back to the host's `state` in our game (after
    /// local drift, or when the host refused our request). Every part is
    /// re-applied, since our game may differ from what it last recorded.
    pub fn restore(&mut self, id: u32, state: &EntState) -> Vec<String> {
        if !self.stats.ready || !self.ids.contains(&id) || state.has(flags::REMOVED) {
            return Vec::new();
        }
        self.stats.restored += 1;
        vec![wl::restore_command(id, state)]
    }

    /// Client: the host refused our request for this entity and sent its
    /// state again: put it back. For a prop we claimed, the claim is lost
    /// and our game drops it (HM-31).
    pub fn restated(&mut self, world: &World, id: u32, state: &EntState) -> Vec<String> {
        let mut cmds = self.restore(id, state);
        if self.is_prop(world, id) && self.stats.ready && self.ids.contains(&id) {
            let refused = self.claims.remove(&id).is_some();
            if refused {
                self.stats.lost_claims += 1;
                // HM-377: our game is told the claim was refused, so it
                // follows the host's copy instead of claiming it again, and
                // a claim it still makes on this epoch soon is not sent.
                let now = self.now_ms();
                self.refused_claims.insert(id, (state.epoch, now));
            }
            self.modes.remove(&id);
            cmds.extend(self.prop_state_as(id, state, refused));
        }
        cmds
    }

    /// Client: a report from our own game. An echo of the host's state is
    /// stopped here (rule 5). What differs becomes a request to the host
    /// only when our own player caused it and the action fits the entity;
    /// anything else is local drift, put back to the host's state (HM-41).
    pub fn client_report<T: Transport>(
        &mut self,
        report: Report,
        c: &mut Client<T>,
    ) -> ClientOutcome {
        self.stats.reports += 1;
        let world = c.world();
        let host = |id: u32| world.get(id).map(|e| e.state.clone()).unwrap_or_default();
        // (id, the request it would be, what differed, who caused it); None
        // for an echo.
        let differs: Option<(u32, Option<Action>, String, Cause)> = match report {
            Report::Gone(id, by) => {
                let s = host(id);
                if s.has(flags::REMOVED) || s.has(flags::BROKEN) {
                    None
                } else {
                    Some((id, Some(Action::Remove), "gone".into(), by))
                }
            }
            Report::Health(id, hp, by) => match host(id).health {
                Some(h) if h == hp => None,
                Some(h) if hp < h => Some((
                    id,
                    Some(Action::Damage(h - hp)),
                    format!("health {h} -> {hp}"),
                    by,
                )),
                // Healing is never asked for: the host's game decides it.
                Some(h) => Some((id, None, format!("health {h} -> {hp}"), by)),
                // Health the host never shared: nothing to compare or ask.
                None => None,
            },
            Report::Door {
                id,
                flags: f,
                by,
                side,
                ..
            } => {
                // A door our player pushed, or our game moved by itself:
                // only open or closed is asked for (the host's game decides
                // the rest), and HM-360: an opening the way ours turned.
                let open = f & flags::OPEN != 0;
                if open == host(id).has(flags::OPEN) {
                    None
                } else {
                    let out = if open {
                        wl::door_open_output(side)
                    } else {
                        "OnClose"
                    };
                    let what = format!("door {}", if open { "opened" } else { "closed" });
                    Some((id, Some(Action::Event(out.into())), what, by))
                }
            }
            Report::Event(id, out, by) => {
                let s = host(id);
                let (set, clear) = wl::output_flags(&out);
                if wl::is_action(&out) {
                    // A press or a touch is something the player did now,
                    // never an echo of a state.
                    Some((id, Some(Action::Event(out.clone())), out, by))
                } else if set | clear != 0 && (s.flags | set) & !clear == s.flags {
                    None // what the host's state already says
                } else {
                    Some((id, Some(Action::Event(out.clone())), out, by))
                }
            }
            Report::Progress(id, v, by) => {
                // A wheel or handle (HM-33): within a step of the host's
                // turn is the host's own, replayed.
                if host(id).count.abs_diff(v) <= PROGRESS_SAME {
                    None
                } else {
                    Some((
                        id,
                        Some(Action::Progress(v.min(1000))),
                        format!("turned to {v}"),
                        by,
                    ))
                }
            }
            // Clients don't report spawns; props go through `client_prop`,
            // hits on enemies through `client_hit`. Looks come only from
            // the host (HM-52).
            Report::Move(_)
            | Report::Spawn { .. }
            | Report::Look(..)
            | Report::Script(..)
            | Report::Cue { .. }
            | Report::Claim(_)
            | Report::Rest(..)
            | Report::Swing(..)
            | Report::Loose(_)
            | Report::Hold(..)
            | Report::Npc(_)
            | Report::Hit(..)
            | Report::Blast(..)
            | Report::Act { .. }
            | Report::Attack { .. } => None,
        };
        let Some((id, action, what, by)) = differs else {
            self.stats.echoes += 1;
            return ClientOutcome::default();
        };
        let class = world.class_of(id).unwrap_or("?").to_string();
        let why = match (&action, by) {
            (Some(a), Cause::Player) => match action_fits(&class, a) {
                Ok(()) => {
                    c.request(id, a.clone());
                    self.stats.requests += 1;
                    self.stats.ask(id, &what);
                    return ClientOutcome::default();
                }
                Err(e) => e,
            },
            (Some(_), Cause::World) => "not caused by this player".to_string(),
            (None, _) => "only the host's game changes it".to_string(),
        };
        // Local drift: leave it to the host's state.
        self.stats.drift += 1;
        let state = host(id);
        let cmds = if action == Some(Action::Remove) {
            self.stats.lost.insert(id);
            Vec::new()
        } else {
            self.restore(id, &state)
        };
        let n = self.stats.drift;
        let say = if n <= DRIFT_LOGGED || n % DRIFT_EVERY == 0 {
            let back = if cmds.is_empty() {
                "can't be put back here (the desync repair, HM-40, makes it again if it can)"
            } else {
                "put back to the host's state"
            };
            Some(format!(
                "local drift #{n}: entity {id} ({class}) {what}, {why}; not sent to the host, {back}"
            ))
        } else {
            None
        };
        ClientOutcome { cmds, say }
    }

    /// Host: a client's request, checked ([`check_request`]) against the
    /// host's `world`, with `player` where the asking player's head is.
    /// Returns the command for our game, or why it was refused.
    #[allow(clippy::too_many_arguments)]
    pub fn host_request(
        &mut self,
        world: &World,
        id: u32,
        ver: u32,
        action: &Action,
        player: Option<[f32; 3]>,
        slot: u8,
    ) -> Result<String, String> {
        // A prop this client owns (HM-31) is simulated in its game, wherever
        // its player is now: a prop it threw that broke on landing far away
        // is still its own doing.
        let player = if world.state_of(id).owner == slot {
            world.place_of(id).or(player)
        } else {
            player
        };
        match check_request(world, id, action, player)
            .and_then(|()| check_stale(world, id, ver, action))
        {
            Ok(()) => {
                self.stats.applied += 1;
                Ok(wl::do_command(id, action, Some(slot)))
            }
            Err(why) => {
                self.stats.refused += 1;
                Err(why)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlamp_check::protocol::parse;
    use hlamp_net::Transform;

    fn tagged(line: &str) -> Tagged {
        parse(line).unwrap()
    }

    #[test]
    fn a_stop_next_to_the_last_place_is_still_written() {
        // HM-243: the last segment moved at 92 units a second, and the
        // playback's final place lands within 0.01 units of the one before.
        let at = |x: f32| Transform {
            pos: [x, 0.0, 0.0],
            ang: [0.0; 3],
        };
        let moving = (at(10.0), [92.0, 0.0, 0.0]);
        assert!(
            !same_shown(&moving, &at(10.005), [0.0; 3]),
            "the stop is written although the place hardly moved"
        );
        // Once still, the same place and speed 0 need no write again.
        let still = (at(10.005), [0.0; 3]);
        assert!(same_shown(&still, &at(10.005), [0.0; 3]));
        assert!(same_shown(&still, &at(10.009), [0.0; 3]));
        // Moving on at about the same speed and place: nothing new to write.
        assert!(same_shown(&moving, &at(10.002), [92.4, 0.0, 0.0]));
        // A big change of speed is written; so is a move of 0.01 or more.
        assert!(!same_shown(&moving, &at(10.002), [40.0, 0.0, 0.0]));
        assert!(!same_shown(&moving, &at(10.02), [92.0, 0.0, 0.0]));
        // A start from still is written too.
        assert!(!same_shown(&still, &at(10.005), [0.5, 0.0, 0.0]));
    }

    #[test]
    fn a_hold_is_measured_against_the_hand_read_with_it() {
        // HM-358: the hand our game read with the prop wins over the newest
        // pose (up to a pose old); without either there is no hold.
        let t = |x: f32, yaw: f32| Transform {
            pos: [x, 0.0, 0.0],
            ang: [0.0, yaw, 0.0],
        };
        let mut w = WorldLink::new(true);
        assert!(w.hold_of(1, &t(10.0, 0.0), None).is_none());
        let h = w.hold_of(1, &t(10.0, 0.0), Some(t(4.0, 0.0))).unwrap();
        assert_eq!(h.hand, 1);
        assert_eq!(h.off.to_transform().pos, [6.0, 0.0, 0.0]);
        w.hands = [None, Some(t(0.0, 0.0))];
        let newest = w.hold_of(1, &t(10.0, 0.0), None).unwrap();
        assert_eq!(newest.off.to_transform().pos, [10.0, 0.0, 0.0]);
        let read = w.hold_of(1, &t(10.0, 0.0), Some(t(4.0, 0.0))).unwrap();
        assert_eq!(read.off.to_transform().pos, [6.0, 0.0, 0.0]);
    }

    #[test]
    fn the_host_list_uses_the_addon_s_ids() {
        let mut w = WorldLink::new(true);
        assert_eq!(w.start("m"), "hlamp_wlist host");
        w.went(&tagged(
            "HLAMP 3 WENT n=5 id=5 i=9 class=prop_physics name=- pos=1,2,3",
        ))
        .unwrap();
        let list = w
            .list_done(&tagged("HLAMP 3 WLIST count=1 map=m role=host"))
            .unwrap();
        assert_eq!(
            list,
            vec![Listed {
                id: 5,
                class: "prop_physics".into(),
                name: String::new(),
                pos: [32, 64, 96],
            }]
        );
    }

    #[test]
    fn host_reports_change_the_state_once() {
        let mut w = WorldLink::new(true);
        let mut world = hlamp_net::World::new();
        world.new_gen("m");
        let mut sent = Vec::new();
        for r in [
            Report::Gone(3, Cause::World),
            Report::Gone(3, Cause::World),
            Report::Health(4, 50, Cause::World),
            Report::Event(5, "OnOpen".into(), Cause::World),
            Report::Event(5, "OnClose".into(), Cause::World),
        ] {
            let snapshot = world.clone();
            let mut set = |id, s| {
                let v = world.set(id, s);
                if v.is_some() {
                    sent.push(id);
                }
                v
            };
            w.host_report(r, |id| snapshot.state_of(id), &mut set, |_, _| 0);
        }
        assert_eq!(sent, vec![3, 4, 5, 5]);
        assert_eq!(w.stats().changes, 4);
        assert!(world.get(3).unwrap().state.has(flags::REMOVED));
        assert_eq!(world.get(5).unwrap().state.flags, 0);
        assert_eq!(world.get(5).unwrap().ver, 2);
    }

    #[test]
    fn an_enemys_look_is_state_and_written_to_clients() {
        // HM-52: the host's report becomes the enemy's state, once.
        let look = "1790905671,6478392321118212,100,255,255,255,models/z/jacket.vmdl".to_string();
        let mut w = WorldLink::new(true);
        let mut world = hlamp_net::World::new();
        world.new_gen("m");
        let mut sent = 0;
        for _ in 0..2 {
            let snapshot = world.clone();
            let mut set = |id, s| {
                let v = world.set(id, s);
                if v.is_some() {
                    sent += 1;
                }
                v
            };
            w.host_report(
                Report::Look(9, look.clone()),
                |id| snapshot.state_of(id),
                &mut set,
                |_, _| 0,
            );
        }
        assert_eq!(sent, 1);
        let state = world.get(9).unwrap().state.clone();
        assert_eq!(state.look.as_deref(), Some(look.as_str()));
        // A client writes it after the state, for an entity in its game.
        let mut c = WorldLink::new(false);
        c.ids.insert(9);
        let cmds = c.write_state(9, 1, &state);
        assert_eq!(cmds.last(), Some(&format!("hlamp_wlook 9 {look}")));
        // A look that doesn't read as one is never written.
        let mut bad = state.clone();
        bad.look = Some("1;quit".into());
        assert!(!c
            .write_state(9, 2, &bad)
            .iter()
            .any(|c| c.starts_with("hlamp_wlook")));
    }

    #[test]
    fn a_spawn_gets_its_id_back_in_the_game() {
        let mut w = WorldLink::new(true);
        let cmds = w.host_report(
            Report::Spawn {
                n: 1000001,
                class: "npc_headcrab".into(),
                name: String::new(),
                model: String::new(),
                at: Transform::default(),
            },
            |_| EntState::default(),
            |_, _| None,
            |_, sp| {
                assert_eq!(sp.class, "npc_headcrab");
                77
            },
        );
        assert_eq!(cmds, vec!["hlamp_wid 1000001 77".to_string()]);
    }

    /// HM-50: a trigger_once the host's game made and removed before its
    /// id came back. The addon reports it gone on `hlamp_wid`; the host's
    /// state is then removed (still saying how it was made), and a client
    /// removes its copy, or never makes one when the removal comes first.
    #[test]
    fn a_spawn_gone_before_its_id_is_removed_in_every_game() {
        use hlamp_net::world::Applied;
        use std::cell::RefCell;
        let mut host = WorldLink::new(true);
        let world = RefCell::new(hlamp_net::World::new());
        let gen = world.borrow_mut().new_gen("a2_pistol");
        let sent = RefCell::new(Vec::new());
        let report = |host: &mut WorldLink, r: Report| {
            let snap = world.borrow().clone();
            host.host_report(
                r,
                |id| snap.state_of(id),
                |id, s| {
                    let mut w = world.borrow_mut();
                    let v = w.set(id, s);
                    if let Some(v) = v {
                        sent.borrow_mut().push((id, v, w.state_of(id)));
                    }
                    v
                },
                |s, sp| {
                    let mut w = world.borrow_mut();
                    let (id, v) = w.spawn(s, sp);
                    sent.borrow_mut().push((id, v, w.state_of(id)));
                    id
                },
            )
        };
        let spawn = Report::Spawn {
            n: 1000001,
            class: "trigger_once".into(),
            name: "t".into(),
            model: String::new(),
            at: Transform::default(),
        };
        let cmds = report(&mut host, spawn);
        let id = sent.borrow()[0].0;
        assert_eq!(cmds, vec![format!("hlamp_wid 1000001 {id}")]);
        // The addon's answer to that hlamp_wid when the entity went first.
        report(&mut host, Report::Gone(id, Cause::World));
        let sent = sent.into_inner();
        assert_eq!(sent.len(), 2, "{sent:?}");
        let (id, _, gone) = sent[1].clone();
        assert!(gone.has(flags::REMOVED));
        assert_eq!(
            gone.spawn.as_ref().map(|s| s.class.as_str()),
            Some("trigger_once")
        );

        // A client given them in order makes it, then removes it.
        let client = |order: &[usize]| {
            let mut c = WorldLink::new(false);
            c.stats.ready = true;
            c.set_slot(1);
            let mut cw = hlamp_net::World::new();
            cw.enter(gen, "a2_pistol");
            let mut cmds = Vec::new();
            for &i in order {
                let (id, ver, s) = sent[i].clone();
                if cw.apply(gen, id, ver, s.clone()) == Applied::New {
                    cmds.extend(c.state(&cw, id, ver, &s));
                }
            }
            cmds
        };
        let cmds = client(&[0, 1]);
        assert!(
            cmds[0].starts_with(&format!("hlamp_wspawn {id} trigger_once")),
            "{cmds:?}"
        );
        assert!(
            cmds.last()
                .unwrap()
                .starts_with(&format!("hlamp_wset {id} 1 ")),
            "{cmds:?}"
        );
        // Crossed (a snapshot or repair behind a live removal): never made.
        assert!(client(&[1, 0]).is_empty());
    }

    #[test]
    fn break_pieces_and_ragdolls_are_not_shared() {
        // HM-45: what the HM-35 run saw the host share as spawns.
        let mut w = WorldLink::new(true);
        let mut spawned = Vec::new();
        for (n, class, model) in [
            (
                1,
                "prop_physics",
                "models/props/industrial_board_01/piece_01.vmdl",
            ),
            (2, "prop_ragdoll", "models/creatures/zombie/zombie.vmdl"),
            (
                3,
                "npc_headcrab",
                "models/creatures/headcrab_classic/headcrab_classic.vmdl",
            ),
        ] {
            let cmds = w.host_report(
                Report::Spawn {
                    n,
                    class: class.into(),
                    name: String::new(),
                    model: model.into(),
                    at: Transform::default(),
                },
                |_| EntState::default(),
                |_, _| None,
                |_, sp| {
                    spawned.push(sp.class.clone());
                    50
                },
            );
            assert_eq!(cmds.len(), usize::from(n == 3), "{class}");
        }
        assert_eq!(spawned, vec!["npc_headcrab".to_string()]);
        assert_eq!(w.stats().local_spawns, 2);
        assert_eq!(w.stats().changes, 1);
    }

    #[test]
    fn packets_keep_commands_whole() {
        let cmds: Vec<String> = (0..250).map(|i| format!("c{i}")).collect();
        let p = packets(&cmds);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].split(';').count(), COMMANDS_PER_PACKET);
        assert_eq!(p[2].split(';').count(), 50);
    }

    /// A host world: a door (1), a prop (2), a relay (3), an NPC (4) at
    /// x = 0, 100, 200, 300; the prop has since moved to x = 2000.
    fn host_world() -> World {
        let mut w = World::new();
        w.new_gen("m");
        let l = |id: u32, class: &str| hlamp_net::Listed {
            id,
            class: class.into(),
            name: String::new(),
            pos: quantise_pos([(id - 1) as f32 * 100.0, 0.0, 0.0]),
        };
        w.set_list(vec![
            l(1, "prop_door_rotating"),
            l(2, "prop_physics"),
            l(3, "logic_relay"),
            l(4, "npc_zombie"),
        ]);
        w
    }

    /// A client link that is ready, with ids 1 to 4 in its game and
    /// nothing written lately.
    fn ready_client() -> WorldLink {
        let mut link = WorldLink::new(false);
        link.stats.ready = true;
        link.ids = (1..=4).collect();
        link.set_slot(1);
        link
    }

    fn look(link: &mut WorldLink, line: &str) {
        link.obs_line(&tagged(&format!("HLAMP 3 WOBS {line}")))
            .unwrap();
    }

    /// HM-224: the repair grace is the real one unless set, and a set one
    /// stays when our game loads a map.
    #[test]
    fn the_repair_grace_is_settable_and_kept_across_maps() {
        let mut link = WorldLink::new(false);
        assert_eq!(link.grace_ms, REPAIR_GRACE_MS);
        link.set_repair_grace(std::time::Duration::from_millis(300));
        link.start("a1_intro_world");
        assert_eq!(link.grace_ms, 300.0);
    }

    #[test]
    fn a_changed_field_is_found_and_repaired() {
        let mut host = host_world();
        // The host's door 1 is shut; prop 2 rests at 100,0,0.
        host.set(
            2,
            EntState {
                rest: Some(QTransform {
                    pos: quantise_pos([100.0, 0.0, 0.0]),
                    ang: [0, 0, 0],
                }),
                ..EntState::default()
            },
        );
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        for (id, e) in host.entries() {
            client.apply(host.gen(), *id, e.ver, e.state.clone());
        }
        let mut link = ready_client();
        let host_digest = digest::digest(&host);
        // Our game agrees: nothing to ask.
        assert_eq!(
            link.host_digest(&client, &host_digest).as_deref(),
            Some("hlamp_wobs all")
        );
        look(&mut link, "id=1 ok=1 door=0");
        look(&mut link, "id=2 ok=1 at=100.00,0.00,0.00,0.00,0.00,0.00");
        look(&mut link, "id=3 ok=1");
        let found = link.obs_done(&client);
        assert_eq!(found.reply, None, "{:?}", found.say);
        // Behind the sync's back our door opened and the prop moved.
        assert!(link.host_digest(&client, &host_digest).is_some());
        look(&mut link, "id=1 ok=1 door=1");
        look(&mut link, "id=2 ok=1 at=130.00,0.00,0.00,0.00,0.00,0.00");
        let found = link.obs_done(&client);
        let (buckets, ids) = found.reply.expect("a reply");
        assert_eq!(ids, vec![1, 2]);
        assert_eq!(
            buckets,
            vec![digest::bucket_of(1) as u8, digest::bucket_of(2) as u8]
        );
        assert!(
            found
                .say
                .iter()
                .any(|l| l.contains("door host's shut, ours open")),
            "{:?}",
            found.say
        );
        assert!(found
            .say
            .iter()
            .any(|l| l.contains("entity 2 (prop_physics") && l.contains("place")));
        assert_eq!(link.stats().desyncs, 2);
        // The host's answer puts them back.
        assert!(link.is_repairing(1));
        let (cmds, say) = link.repair(&client, 1, &client.state_of(1));
        assert_eq!(cmds, vec!["hlamp_wset 1 0 - 0 - force".to_string()]);
        assert!(say.contains("repaired entity 1"), "{say}");
        let (cmds, _) = link.repair(&client, 2, &client.state_of(2));
        assert!(cmds[0].ends_with("force"), "{cmds:?}");
        assert_eq!(cmds[1], "hlamp_wpark 2 100 0 0 0 0 0", "{cmds:?}");
        assert_eq!(link.stats().repaired, 2);
        assert!(!link.is_repairing(1));
        // Just repaired: not compared again at once (the door is swinging).
        assert!(link.host_digest(&client, &host_digest).is_some());
        look(&mut link, "id=1 ok=1 door=m");
        assert_eq!(link.obs_done(&client).reply, None);
    }

    /// HM-79: the repair of a tied copy far from the host's rest, and the
    /// host's later states, never break it loose unless the host's state is
    /// LOOSE; then exactly once, before it is set anywhere.
    #[test]
    fn a_tied_copy_is_broken_loose_only_when_the_host_s_came_loose() {
        let host = host_world();
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        let rest = QTransform {
            pos: quantise_pos([100.0, 0.0, 0.0]),
            ang: [0, 0, 0],
        };
        let state = |flags: u16| EntState {
            rest: Some(rest),
            flags,
            ..EntState::default()
        };
        let untied = |cmds: &[String]| cmds.iter().any(|c| c.starts_with("hlamp_wloose"));
        let mut link = ready_client();
        // Our copy is 300 units off; the host's rest says nothing of its
        // constraints (an old first rest), or that it still hangs.
        for (flags, park) in [
            (0, "hlamp_wpark 2 100 0 0 0 0 0"),
            (flags::TIED, "hlamp_wpark 2 100 0 0 0 0 0 tied"),
        ] {
            let (cmds, _) = link.repair(&client, 2, &state(flags));
            assert!(!untied(&cmds), "{cmds:?}");
            assert!(cmds.iter().any(|c| c == park), "{cmds:?}");
            let cmds = link.state(&client, 2, 2, &state(flags));
            assert!(!untied(&cmds), "{cmds:?}");
        }
        // The host's came loose: ours is broken loose first, once.
        let cmds = link.state(&client, 2, 3, &state(flags::LOOSE));
        assert_eq!(
            cmds.first().map(String::as_str),
            Some("hlamp_wloose 2"),
            "{cmds:?}"
        );
        let (cmds, _) = link.repair(&client, 2, &state(flags::LOOSE));
        let at = |p: &str| cmds.iter().position(|c| c.starts_with(p));
        assert!(at("hlamp_wloose 2") < at("hlamp_wpark 2"), "{cmds:?}");
        assert!(at("hlamp_wloose 2").is_some(), "{cmds:?}");
        let cmds = link.state(&client, 2, 4, &state(flags::LOOSE));
        assert!(!untied(&cmds), "{cmds:?}");
        // A late joiner's first look at a loose prop breaks it loose too.
        let mut late = ready_client();
        let cmds = late.state(&client, 2, 1, &state(flags::LOOSE));
        assert!(untied(&cmds), "{cmds:?}");
    }

    #[test]
    fn a_door_on_its_way_is_looked_at_again_soon() {
        let host = host_world();
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        let mut link = ready_client();
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        look(&mut link, "id=1 ok=1 door=m");
        assert_eq!(link.obs_done(&client).reply, None);
        assert!(link.again_at.is_some());
        assert_eq!(link.recheck(), None, "not due yet");
        link.again_at = Some(0.0);
        assert_eq!(link.recheck().as_deref(), Some("hlamp_wobs"));
        assert_eq!(link.recheck(), None, "one look at a time");
        look(&mut link, "id=1 ok=1 door=1");
        let found = link.obs_done(&client);
        assert_eq!(
            found.reply,
            Some((vec![digest::bucket_of(1) as u8], vec![1]))
        );
    }

    #[test]
    fn a_state_we_missed_is_asked_for_again() {
        let mut host = host_world();
        host.set(
            3,
            EntState {
                flags: flags::FIRED,
                ..EntState::default()
            },
        );
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        let mut link = ready_client();
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        let found = link.obs_done(&client);
        assert_eq!(
            found.reply,
            Some((vec![digest::bucket_of(3) as u8], vec![]))
        );
    }

    #[test]
    fn a_lost_entity_is_made_again_and_one_the_host_lost_is_removed() {
        let mut host = host_world();
        host.set(
            4,
            EntState {
                flags: flags::REMOVED,
                ..EntState::default()
            },
        );
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        for (id, e) in host.entries() {
            client.apply(host.gen(), *id, e.ver, e.state.clone());
        }
        let mut link = ready_client();
        link.stats.lost.insert(2);
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        look(&mut link, "id=2 ok=0");
        look(&mut link, "id=4 ok=1");
        look(&mut link, "id=1 ok=0");
        // HM-376: as if a look a grace ago had found the door gone already.
        link.lost_since.insert(1, -REPAIR_GRACE_MS);
        let found = link.obs_done(&client);
        // The lost door can't be made again: not asked for, logged once.
        assert_eq!(found.reply.unwrap().1, vec![2, 4]);
        assert!(
            found.say.iter().any(|l| l
                .starts_with("ERROR desync: entity 1 (prop_door_rotating -) is stuck")
                && l.contains("can't be made again here")),
            "{:?}",
            found.say
        );
        let (cmds, say) = link.repair(&client, 2, &client.state_of(2));
        assert_eq!(cmds[0], "hlamp_wrevive 2");
        assert!(say.contains("made again"), "{say}");
        assert!(!link.stats().lost.contains(&2));
        assert_eq!(link.stats().revived, 1);
        let (cmds, _) = link.repair(&client, 4, &client.state_of(4));
        assert_eq!(cmds, vec!["hlamp_wset 4 1 - 0 - force".to_string()]);
        // Had the host answered for it anyway: logged, nothing sent.
        link.repairing.insert(1, String::new());
        let (cmds, say) = link.repair(&client, 1, &client.state_of(1));
        assert!(
            cmds.is_empty() && say.contains("can't be made again"),
            "{say}"
        );
        // And not looked at again.
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        let found = link.obs_done(&client);
        assert!(found.say.is_empty(), "{:?}", found.say);
    }

    /// HM-376: a fire-once relay our game's own wiring used up (a board's
    /// constraints broken on the host's word) a moment before the host's
    /// removal of its relay reached us is not stuck: looked at again after
    /// the grace. One the host still has then is stuck as before.
    #[test]
    fn a_logic_entity_gone_here_waits_a_grace_for_the_host_s_removal() {
        let host = host_world();
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        for (id, e) in host.entries() {
            client.apply(host.gen(), *id, e.ver, e.state.clone());
        }
        let mut link = ready_client();
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        look(&mut link, "id=3 ok=0");
        let found = link.obs_done(&client);
        assert!(found.say.is_empty(), "{:?}", found.say);
        assert!(link.stats().stuck.is_empty());
        assert!(link.again_at.is_some(), "looked at again after the grace");
        // The host's removal arrives: nothing differs, nothing stuck.
        let ver = client.get(3).map_or(1, |e| e.ver + 1);
        let mut gone = client.clone();
        gone.apply(
            host.gen(),
            3,
            ver,
            EntState {
                flags: flags::REMOVED,
                ..EntState::default()
            },
        );
        assert!(link.host_digest(&gone, &digest::digest(&gone)).is_some());
        look(&mut link, "id=3 ok=0");
        let found = link.obs_done(&gone);
        assert!(found.say.is_empty(), "{:?}", found.say);
        assert!(!link.lost_since.contains_key(&3));
        // The host's still has it a grace after our first look: stuck.
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        look(&mut link, "id=3 ok=0");
        assert!(link.obs_done(&client).say.is_empty());
        link.lost_since.insert(3, -REPAIR_GRACE_MS); // as if the grace had passed
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        look(&mut link, "id=3 ok=0");
        let found = link.obs_done(&client);
        assert!(
            found.say.iter().any(|l| l
                .starts_with("ERROR desync: entity 3 (logic_relay -) is stuck")
                && l.contains("can't be made again here")),
            "{:?}",
            found.say
        );
        assert!(link.stats().stuck.contains_key(&3));
    }

    /// HM-82: a host id our game has no entity for (its own logic removed
    /// the entity before the id came, so our addon never looks at it) is
    /// counted gone by the next look pass and made again in that one round.
    #[test]
    fn a_host_id_with_no_binding_here_is_repaired_within_one_digest_round() {
        let mut host = host_world();
        let rest = QTransform {
            pos: quantise_pos([100.0, 0.0, 0.0]),
            ang: [0, 12000, 0],
        };
        host.set(
            2,
            EntState {
                rest: Some(rest),
                ..EntState::default()
            },
        );
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        for (id, e) in host.entries() {
            client.apply(host.gen(), *id, e.ver, e.state.clone());
        }
        let host_digest = digest::digest(&host);
        // Before HM-82: no look for id 2 at all, so nothing differed.
        let mut link = ready_client();
        assert!(link.host_digest(&client, &host_digest).is_some());
        look(&mut link, "id=1 ok=1 door=0");
        look(&mut link, "id=3 ok=1");
        assert_eq!(link.obs_done(&client).reply, None);
        // Our addon says it lost id 2 before the id came.
        let mut link = ready_client();
        link.ids.remove(&2);
        let say = link
            .lost_at_list(&tagged(
                "HLAMP 3 WLOST id=2 class=prop_physics name=bar bound=0",
            ))
            .unwrap();
        assert!(say.contains("makes it again"), "{say}");
        assert!(link.host_digest(&client, &host_digest).is_some());
        look(&mut link, "id=1 ok=1 door=0");
        look(&mut link, "id=3 ok=1");
        let found = link.obs_done(&client);
        let (buckets, ids) = found.reply.expect("a reply");
        assert_eq!(ids, vec![2]);
        assert_eq!(buckets, vec![digest::bucket_of(2) as u8]);
        assert!(
            found
                .say
                .iter()
                .any(|l| l.contains("entity 2 (prop_physics")
                    && l.contains("there host's there, ours gone")),
            "{:?}",
            found.say
        );
        // The host's answer makes it again at its rest, with what the
        // host's world knows of it, then parks it there.
        let (cmds, say) = link.repair(&client, 2, &client.state_of(2));
        assert_eq!(cmds[0], "hlamp_wrevive 2 100 0 0 0 120 0 prop_physics - -");
        assert!(
            cmds.iter().any(|c| c == "hlamp_wpark 2 100 0 0 0 120 0"),
            "{cmds:?}"
        );
        assert!(say.contains("made again"), "{say}");
        // Once our game shows it, it is an id like any other.
        look(&mut link, "id=2 ok=1 at=100.00,0.00,0.00,0.00,120.00,0.00");
        assert!(!link.unbound.contains(&2));
        // Our own copy bound instead: nothing to make.
        let mut link = ready_client();
        link.lost_at_list(&tagged(
            "HLAMP 3 WLOST id=2 class=prop_physics name=bar bound=1",
        ));
        assert!(link.unbound.is_empty());
    }

    /// HM-82: the host's leftovers of the matching that can be made again
    /// are ids our game lacks, repaired like a lost one; logic isn't.
    #[test]
    fn the_host_s_leftovers_that_can_be_made_again_are_repaired() {
        let host = host_world();
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        let mut link = ready_client();
        link.ids = [1].into_iter().collect();
        link.take_leftovers(&client, &[2, 3, 4]);
        assert_eq!(link.ids, [1, 2, 4].into_iter().collect());
        assert_eq!(link.unbound, [2, 4].into_iter().collect());
        assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
        look(&mut link, "id=1 ok=1 door=0");
        let (_, ids) = link.obs_done(&client).reply.expect("a reply");
        assert_eq!(ids, vec![2, 4]);
        // Nothing of it in our game: made from what the host's world knows.
        let (cmds, _) = link.repair(&client, 4, &client.state_of(4));
        assert_eq!(cmds[0], "hlamp_wrevive 4 - - - - - - npc_zombie - -");
    }

    #[test]
    fn an_entity_that_wont_stay_is_left_after_three_repairs() {
        let host = host_world();
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        let mut link = ready_client();
        for round in 0..5 {
            assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
            look(&mut link, "id=1 ok=1 door=1");
            link.written_ms.clear(); // as if the grace had passed
            let found = link.obs_done(&client);
            if round < 3 {
                assert_eq!(found.reply.unwrap().1, vec![1]);
                link.repair(&client, 1, &EntState::default());
            } else {
                assert_eq!(found.reply, None);
                assert_eq!(found.say.len(), usize::from(round == 3), "{:?}", found.say);
            }
        }
        assert_eq!(link.stats().unrepaired, 1);
    }

    /// HM-119: an entity stuck after the most repairs is never given up
    /// silently: one ERROR line names it with both values and what was
    /// tried, `stuck_log` keeps it across maps, and it is still reported
    /// (its bucket, and asked for again) once in [`STUCK_EVERY`] passes.
    #[test]
    fn a_stuck_entity_is_named_once_and_still_reported_slowly() {
        let host = host_world();
        let mut client = World::new();
        client.enter(host.gen(), "m");
        client.take_list_part(host.gen(), 0, 1, host.list().to_vec());
        let mut link = ready_client();
        let mut asked = Vec::new();
        let mut errors = Vec::new();
        for _ in 0..40 {
            assert!(link.host_digest(&client, &digest::digest(&host)).is_some());
            look(&mut link, "id=1 ok=1 door=1");
            link.written_ms.clear(); // as if the grace had passed
            let pass = link.obs_passes;
            let found = link.obs_done(&client);
            errors.extend(found.say.iter().filter(|l| l.starts_with("ERROR")).cloned());
            if let Some((buckets, ids)) = found.reply {
                assert_eq!(ids, vec![1]);
                assert!(buckets.contains(&(digest::bucket_of(1) as u8)));
                asked.push(pass);
                link.repair(&client, 1, &EntState::default());
            }
        }
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("ERROR desync: entity 1 (prop_door_rotating -) is stuck: door host's shut, ours open; tried: still differs after 3 repairs"),
            "{}",
            errors[0]
        );
        // Three repairs, then only at the slower rate.
        assert_eq!(asked.len(), 3 + 2, "{asked:?}");
        assert!(asked[3..].iter().all(|p| p % STUCK_EVERY == 0), "{asked:?}");
        assert_eq!(link.stats().stuck.len(), 1);
        // A new map: stuck again from the start, the log kept.
        link.start("m2");
        assert!(link.stats().stuck.is_empty());
        assert_eq!(link.stats().stuck_log.len(), 1);
    }

    /// HM-119: our game could not make an entity again: stuck once, with an
    /// ERROR line; the same answer again says nothing more.
    #[test]
    fn an_entity_that_cant_be_made_again_is_stuck_once() {
        let host = host_world();
        let mut link = ready_client();
        let line = link
            .revive_failed(&host, 2, Some("unknown"))
            .expect("an ERROR line");
        assert!(
            line.starts_with(
                "ERROR desync: entity 2 (prop_physics -) is stuck: could not make it again"
            ),
            "{line}"
        );
        // HM-114: and why, as the addon said.
        assert!(
            line.contains("why: our game knows nothing to make it from"),
            "{line}"
        );
        assert_eq!(link.revive_failed(&host, 2, None), None);
        assert_eq!(link.stats().stuck_log, vec![line]);
        assert_eq!(WorldLink::new(true).revive_failed(&host, 2, None), None);
        // No reason given: none said.
        let line = ready_client()
            .revive_failed(&host, 2, None)
            .expect("a line");
        assert!(!line.contains("why:"), "{line}");
    }

    #[test]
    fn unknown_enemies_and_props_go_pieces_and_ours_stay() {
        let mut link = ready_client();
        let line = |rest: &str| tagged(&format!("HLAMP 3 WUNKNOWN {rest}"));
        let (cmd, say) = link.unknown(&line(
            "i=345 class=npc_zombie name=- model=models/zombie.vmdl by=world",
        ));
        assert_eq!(cmd.as_deref(), Some("hlamp_wkill 345"));
        assert!(say.unwrap().contains("removed"));
        let (cmd, _) = link.unknown(&line(
            "i=346 class=prop_physics name=- model=models/props/board/piece_01.vmdl by=world",
        ));
        assert_eq!(cmd, None);
        let (cmd, _) = link.unknown(&line(
            "i=347 class=prop_physics name=- model=models/props/bucket.vmdl by=player",
        ));
        assert_eq!(cmd, None);
        let (cmd, _) = link.unknown(&line(
            "i=348 class=prop_dynamic name=hack model=models/holo.vmdl by=world",
        ));
        assert_eq!(cmd, None);
        assert_eq!(
            (link.stats().unknown_removed, link.stats().unknown_kept),
            (1, 3)
        );
        assert_eq!(link.stats().unknown["npc_zombie -"], 1);
    }

    #[test]
    fn the_host_and_a_link_not_ready_never_look() {
        let host = host_world();
        let mut h = WorldLink::new(true);
        h.stats.ready = true;
        assert_eq!(h.host_digest(&host, &digest::digest(&host)), None);
        let mut c = WorldLink::new(false);
        assert_eq!(c.host_digest(&host, &digest::digest(&host)), None);
        // One pass at a time.
        let mut c = ready_client();
        assert!(c.host_digest(&host, &digest::digest(&host)).is_some());
        assert_eq!(c.host_digest(&host, &digest::digest(&host)), None);
        c.obs_done(&host);
        assert_eq!(
            c.host_digest(&host, &digest::digest(&host)).as_deref(),
            Some("hlamp_wobs")
        );
    }

    /// HM-339: a client's grenade blast, of a shared grenade or of one
    /// only its game has.
    #[test]
    fn the_host_checks_a_clients_grenade_blast() {
        let w = host_world();
        let at = quantise_pos([500.0, 0.0, 0.0]);
        let head = |x: f32| Some([x, 0.0, 64.0]);
        // Its game's own grenade: only the reach is checked.
        assert_eq!(
            check_request(&w, NO_ENTITY, &Action::Blast(at), head(0.0)),
            Ok(())
        );
        let far = check_request(&w, NO_ENTITY, &Action::Blast(at), head(-1000.0)).unwrap_err();
        assert!(far.contains("reach"), "{far}");
        assert!(check_request(&w, NO_ENTITY, &Action::Blast(at), None).is_err());
        // A shared entity must be a frag grenade that hasn't exploded.
        let e = check_request(&w, 2, &Action::Blast(at), head(0.0)).unwrap_err();
        assert!(e.contains("not a frag grenade"), "{e}");
        assert!(action_fits("item_hlvr_grenade_frag", &Action::Blast(at)).is_ok());
        assert_eq!(reach(&Action::Blast(at)), REACH_THROW);
        assert_eq!(
            wl::do_command(NO_ENTITY, &Action::Blast(at), Some(1)),
            "hlamp_wblast 1 500 0 0 -"
        );
    }

    #[test]
    fn the_host_checks_requests() {
        let mut w = host_world();
        let near = |x: f32| Some([x, 0.0, 64.0]);
        let ev = |o: &str| Action::Event(o.into());
        // Fine: a press next to the door, damage from across a room.
        assert_eq!(check_request(&w, 1, &ev("OnOpen"), near(0.0)), Ok(()));
        assert_eq!(
            check_request(&w, 4, &Action::Damage(10), near(3000.0)),
            Ok(())
        );
        assert_eq!(check_request(&w, 2, &Action::Remove, near(500.0)), Ok(()));
        // Not in this generation.
        let e = check_request(&w, 99, &Action::Remove, near(0.0)).unwrap_err();
        assert!(e.contains("no entity 99"), "{e}");
        // The wrong class: no removing a door, no pressing a relay.
        let e = check_request(&w, 1, &Action::Remove, near(0.0)).unwrap_err();
        assert!(e.contains("never removed"), "{e}");
        let e = check_request(&w, 3, &ev("OnTrigger"), near(200.0)).unwrap_err();
        assert!(e.contains("only in the host's game"), "{e}");
        let e = check_request(&w, 1, &Action::Damage(5), near(0.0)).unwrap_err();
        assert!(e.contains("never hurt"), "{e}");
        // Too far: a press from 400 units, a throw from 1500.
        let e = check_request(&w, 1, &ev("OnOpen"), near(400.0)).unwrap_err();
        assert!(e.contains("reach 256"), "{e}");
        let e = check_request(&w, 2, &Action::Remove, near(-1500.0)).unwrap_err();
        assert!(e.contains("reach 1024"), "{e}");
        // Nowhere known yet.
        assert!(check_request(&w, 1, &ev("OnOpen"), None).is_err());
        // Reach is measured from where the prop is now (its newest motion).
        w.set_motion(
            1,
            Moving {
                id: 2,
                at: QTransform::from_transform(&hlamp_net::Transform {
                    pos: [2000.0, 0.0, 0.0],
                    ang: [0.0; 3],
                }),
                ..Moving::default()
            },
        );
        assert_eq!(check_request(&w, 2, &Action::Remove, near(2100.0)), Ok(()));
        assert!(check_request(&w, 2, &Action::Remove, near(100.0)).is_err());
        // Already in that state: an open door opened again, a dead NPC, a
        // removed prop.
        w.set(
            1,
            EntState {
                flags: flags::OPEN,
                ..EntState::default()
            },
        );
        let e = check_request(&w, 1, &ev("OnOpen"), near(0.0)).unwrap_err();
        assert!(e.contains("already"), "{e}");
        assert_eq!(check_request(&w, 1, &ev("OnClose"), near(0.0)), Ok(()));
        w.set(
            4,
            EntState {
                health: Some(0),
                ..EntState::default()
            },
        );
        assert!(check_request(&w, 4, &Action::Damage(10), near(300.0)).is_err());
        w.set(
            2,
            EntState {
                flags: flags::REMOVED,
                ..EntState::default()
            },
        );
        let e = check_request(&w, 2, &Action::Remove, near(2000.0)).unwrap_err();
        assert!(e.contains("already gone"), "{e}");
        // An old map's ids mean nothing in the new generation.
        w.new_gen("m2");
        assert!(check_request(&w, 1, &ev("OnClose"), near(0.0)).is_err());
    }

    #[test]
    fn host_request_counts_applied_and_refused() {
        let w = host_world();
        let mut link = WorldLink::new(true);
        let ok = link.host_request(&w, 1, 9, &Action::Event("OnOpen".into()), Some([0.0; 3]), 2);
        assert_eq!(ok, Ok("hlamp_wdo 1 fire OnOpen 2".to_string()));
        assert!(link
            .host_request(&w, 1, 9, &Action::Remove, Some([0.0; 3]), 2)
            .is_err());
        assert_eq!((link.stats().applied, link.stats().refused), (1, 1));
    }

    /// HM-31: a prop a client owns broke in its game far from its player
    /// (thrown across a room): the owner's request stands, anyone else's
    /// from there is out of reach.
    #[test]
    fn the_owner_of_a_prop_is_never_out_of_its_reach() {
        let mut w = host_world();
        w.set(
            2,
            EntState {
                owner: 1,
                epoch: 1,
                ..EntState::default()
            },
        );
        let far = Some([9000.0, 0.0, 64.0]);
        let mut link = WorldLink::new(true);
        assert!(link.host_request(&w, 2, 1, &Action::Remove, far, 1).is_ok());
        assert!(link
            .host_request(&w, 2, 1, &Action::Remove, far, 2)
            .is_err());
    }

    /// HM-30: a press or a door push made against an older state than the
    /// host's is the same action done twice; the host keeps the first.
    #[test]
    fn a_press_against_an_older_state_is_refused() {
        let mut w = host_world();
        w.set_list(vec![
            hlamp_net::Listed {
                id: 1,
                class: "prop_door_rotating_physics".into(),
                name: String::new(),
                pos: [0; 3],
            },
            hlamp_net::Listed {
                id: 5,
                class: "func_physical_button".into(),
                name: String::new(),
                pos: [0; 3],
            },
            hlamp_net::Listed {
                id: 6,
                class: "trigger_multiple".into(),
                name: String::new(),
                pos: [0; 3],
            },
        ]);
        let ev = |o: &str| Action::Event(o.into());
        // Nothing pressed yet: version 0 on both sides is fine.
        assert_eq!(check_stale(&w, 5, 0, &ev("OnIn")), Ok(()));
        // The host's own player pressed it (version 1); a client's press
        // made while it still had version 0 is the same press.
        w.set(
            5,
            EntState {
                count: 1,
                ..EntState::default()
            },
        );
        let e = check_stale(&w, 5, 0, &ev("OnIn")).unwrap_err();
        assert!(e.contains("done once"), "{e}");
        assert_eq!(check_stale(&w, 5, 1, &ev("OnIn")), Ok(()));
        // The same for a door.
        w.set(
            1,
            EntState {
                flags: flags::OPEN | flags::MOVING,
                ..EntState::default()
            },
        );
        assert!(check_stale(&w, 1, 0, &ev("OnClose")).is_err());
        // Touches and damage are never merged.
        w.set(
            6,
            EntState {
                flags: flags::FIRED,
                ..EntState::default()
            },
        );
        assert_eq!(check_stale(&w, 6, 0, &ev("OnStartTouch")), Ok(()));
        assert_eq!(check_stale(&w, 5, 0, &Action::Damage(3)), Ok(()));
        // Through host_request: refused, counted, nothing for the game.
        let mut link = WorldLink::new(true);
        assert!(link
            .host_request(&w, 5, 0, &ev("OnIn"), Some([0.0; 3]), 1)
            .is_err());
        assert_eq!(
            link.host_request(&w, 5, 1, &ev("OnIn"), Some([0.0; 3]), 1),
            Ok("hlamp_wdo 5 fire OnIn 1".to_string())
        );
        // A touch is checked loosely here (the addon checks the avatar is
        // inside the trigger).
        assert!(check_request(&w, 6, &ev("OnStartTouch"), Some([3000.0, 0.0, 0.0])).is_ok());
    }

    /// HM-30: the host's game reports doors as state and presses as counts.
    #[test]
    fn host_doors_and_presses_become_state() {
        let mut link = WorldLink::new(true);
        let mut states: BTreeMap<u32, EntState> = BTreeMap::new();
        let report = |link: &mut WorldLink, r: Report, states: &mut BTreeMap<u32, EntState>| {
            let snapshot = states.clone();
            link.host_report(
                r,
                |id| snapshot.get(&id).cloned().unwrap_or_default(),
                |id, s| {
                    if states.get(&id) == Some(&s) {
                        None
                    } else {
                        states.insert(id, s);
                        Some(1)
                    }
                },
                |_, _| 0,
            );
        };
        let at = hlamp_net::Transform {
            pos: [1.0, 2.0, 3.0],
            ang: [0.0, -20.0, 0.0],
        };
        let door = |flags: u16, at: Option<hlamp_net::Transform>| Report::Door {
            id: 1,
            flags,
            at,
            by: Cause::Player,
            side: wl::DOOR_CW,
        };
        report(
            &mut link,
            door(flags::OPEN | flags::MOVING, None),
            &mut states,
        );
        assert_eq!(states[&1].flags, flags::OPEN | flags::MOVING);
        assert_eq!(states[&1].rest, None);
        // HM-360: which way it turns goes with it, so a client's opens so.
        assert_eq!(states[&1].count, u32::from(wl::DOOR_CW));
        report(&mut link, door(flags::OPEN, Some(at)), &mut states);
        assert_eq!(states[&1].flags, flags::OPEN);
        assert_eq!(states[&1].rest, Some(QTransform::from_transform(&at)));
        // The same again changes nothing.
        report(&mut link, door(flags::OPEN, Some(at)), &mut states);
        assert_eq!(link.stats().changes, 2);
        // Each press is counted.
        for _ in 0..2 {
            report(
                &mut link,
                Report::Event(5, "OnIn".into(), Cause::Player),
                &mut states,
            );
        }
        assert_eq!(states[&5].count, 2);
        assert_eq!(states[&5].flags, 0);
    }

    #[test]
    fn what_a_player_may_ask_for() {
        assert!(action_fits("prop_physics_override", &Action::Remove).is_ok());
        assert!(action_fits("item_hlvr_clip_energygun", &Action::Remove).is_ok());
        assert!(action_fits("func_door", &Action::Remove).is_err());
        assert!(action_fits("npc_headcrab", &Action::Damage(3)).is_ok());
        assert!(action_fits("func_button", &Action::Event("OnPressed".into())).is_ok());
        assert!(action_fits("math_counter", &Action::Event("OnHitMax".into())).is_err());
        // HM-93: hands up is the player's doing; a training's end too.
        assert!(action_fits("logic_handsup_listener", &Action::Event("OnHandsUp".into())).is_ok());
        assert!(action_fits(
            "point_training_gravity_gloves",
            &Action::Event("OnComplete".into())
        )
        .is_ok());
        // HM-33: only a wheel or handle is turned.
        assert!(action_fits("prop_animinteractable", &Action::Progress(500)).is_ok());
        assert!(action_fits("func_door", &Action::Progress(500)).is_err());
        assert!(action_fits("point_grabbable", &Action::Progress(722)).is_ok()); // HM-361
        assert_eq!(reach(&Action::Event("OnPowerOn".into())), REACH_PATH);
        assert_eq!(reach(&Action::Event("OnHackSuccess".into())), REACH_USE);
        // HM-63: a nailed board's hit, from a gun across a room.
        assert!(action_fits("prop_physics", &Action::Event("OnTakeDamage".into())).is_ok());
        assert_eq!(reach(&Action::Event("OnTakeDamage".into())), REACH_SHOT);
        assert!(action_fits("func_shatterglass", &Action::Event("OnBreak".into())).is_ok());
        assert_eq!(reach(&Action::Event("OnBreak".into())), REACH_SHOT);
        // HM-48: a client's look into a trigger_look.
        assert!(action_fits("trigger_look", &Action::Event("OnTrigger".into())).is_ok());
        assert_eq!(reach(&Action::Event("OnTrigger".into())), REACH_TOUCH);
        assert_eq!(reach(&Action::Event("OnTimeout".into())), REACH_TOUCH);
    }

    #[test]
    fn host_puzzles_become_state() {
        let mut link = WorldLink::new(true);
        let mut states: BTreeMap<u32, EntState> = BTreeMap::new();
        let report = |link: &mut WorldLink, r: Report, states: &mut BTreeMap<u32, EntState>| {
            let snapshot = states.clone();
            link.host_report(
                r,
                |id| snapshot.get(&id).cloned().unwrap_or_default(),
                |id, s| {
                    if states.get(&id) == Some(&s) {
                        None
                    } else {
                        states.insert(id, s);
                        Some(1)
                    }
                },
                |_, _| 0,
            );
        };
        // A hack solved, twice: one change.
        for _ in 0..2 {
            report(
                &mut link,
                Report::Event(1, "OnHackSuccess".into(), Cause::Player),
                &mut states,
            );
        }
        assert_eq!(states[&1].flags, flags::SOLVED);
        assert_eq!(link.stats().changes, 1);
        // A wire path's power comes and goes.
        report(
            &mut link,
            Report::Event(2, "OnPowerOn".into(), Cause::World),
            &mut states,
        );
        assert_eq!(states[&2].flags, flags::ON);
        report(
            &mut link,
            Report::Event(2, "OnPowerOff".into(), Cause::World),
            &mut states,
        );
        assert_eq!(states[&2].flags, 0);
        // HM-92: a Combine fence goes off and on again, as the host's map
        // logic turns it.
        report(
            &mut link,
            Report::Event(5, "OnFenceOff".into(), Cause::World),
            &mut states,
        );
        assert_eq!(states.get(&5).map(|s| s.flags).unwrap_or(0), 0);
        report(
            &mut link,
            Report::Event(5, "OnFenceOn".into(), Cause::World),
            &mut states,
        );
        assert_eq!(states[&5].flags, flags::ON);
        report(
            &mut link,
            Report::Event(5, "OnFenceOff".into(), Cause::World),
            &mut states,
        );
        assert_eq!(states[&5].flags, 0);
        // A wheel's turn is its count, at most the whole turn; done is solved.
        report(
            &mut link,
            Report::Progress(3, 500, Cause::Player),
            &mut states,
        );
        assert_eq!(states[&3].count, 500);
        report(
            &mut link,
            Report::Progress(3, 4000, Cause::Player),
            &mut states,
        );
        assert_eq!(states[&3].count, 1000);
        report(
            &mut link,
            Report::Event(3, "OnCompletionA".into(), Cause::Player),
            &mut states,
        );
        assert_eq!(states[&3].flags, flags::SOLVED);
        assert_eq!(states[&3].count, 1000);
    }

    /// HM-53: a shot is checked like damage, and also: only on an enemy, a
    /// known part, and (from further than SHOT_NEAR) going its way.
    #[test]
    fn the_host_checks_shots() {
        let mut w = host_world();
        // The zombie (id 4) stands at x=300; the player's head at z=64.
        let from = |x: f32| Some([x, 0.0, 64.0]);
        let shot = |group: u8, dir: [i16; 3]| {
            Action::Shot(Shot {
                dmg: 8,
                group,
                at: [0, 0, 0],
                dir,
            })
        };
        let head = enemies::group::HEAD;
        assert_eq!(
            check_request(&w, 4, &shot(head, [1000, 0, 0]), from(0.0)),
            Ok(())
        );
        assert_eq!(
            check_request(&w, 4, &shot(head, [-1000, 0, 0]), from(600.0)),
            Ok(())
        );
        // Going away from it, from across the room.
        let e = check_request(&w, 4, &shot(head, [-1000, 0, 0]), from(0.0)).unwrap_err();
        assert!(e.contains("went away"), "{e}");
        // Up close the gun can be past the head: not checked.
        assert_eq!(
            check_request(&w, 4, &shot(head, [-1000, 0, 0]), from(300.0)),
            Ok(())
        );
        // An unknown part, no damage, too far, not an enemy.
        assert!(check_request(&w, 4, &shot(9, [1000, 0, 0]), from(0.0)).is_err());
        let none = Action::Shot(Shot {
            dmg: 0,
            group: head,
            at: [0; 3],
            dir: [1000, 0, 0],
        });
        assert!(check_request(&w, 4, &none, from(0.0)).is_err());
        assert!(check_request(&w, 4, &shot(head, [1000, 0, 0]), from(-5000.0)).is_err());
        let e = check_request(&w, 2, &shot(head, [1000, 0, 0]), from(0.0)).unwrap_err();
        assert!(e.contains("not an enemy"), "{e}");
        // Dead already.
        w.set(
            4,
            EntState {
                health: Some(0),
                ..EntState::default()
            },
        );
        assert!(check_request(&w, 4, &shot(head, [1000, 0, 0]), from(0.0)).is_err());
    }
}
