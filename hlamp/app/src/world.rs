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

use std::collections::{BTreeMap, BTreeSet};

use hlamp_check::protocol::Tagged;
use hlamp_check::world::{self as wl, Cause, Report, Went};
use hlamp_net::matching::{match_entities, Local};
use hlamp_net::world::{flags, quantise_pos, EntState, Listed, MatchReport, QTransform, Spawn};
use hlamp_net::{Action, Client, Transport, World};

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
    /// Client: requests sent to the host.
    pub requests: u64,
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
    /// Client: entities put back to the host's state (after drift, or when
    /// the host refused our request).
    pub restored: u64,
    /// Host: clients' requests refused by the checks.
    pub refused: u64,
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
        Action::Event(_) if class.starts_with("logic_") || class.starts_with("math_") => Err(
            format!("a {class} runs only in the host's game, as a result of what the player did"),
        ),
        _ => Ok(()),
    }
}

/// The reach for a kind of request (see [`REACH_USE`]).
pub fn reach(action: &Action) -> f32 {
    match action {
        Action::Event(out) if out == "OnStartTouch" || out == "OnEndTouch" => REACH_TOUCH,
        Action::Event(_) => REACH_USE,
        Action::Remove => REACH_THROW,
        Action::Damage(_) => REACH_SHOT,
    }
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
        Action::Event(out) => {
            // One-shot FIRED is left out: whether a repeat counts is the
            // entity's own business (a trigger_multiple fires again).
            let (set, clear) = wl::output_flags(out);
            let set = set & !flags::FIRED;
            if set | clear != 0 && (state.flags | set) & !clear == state.flags {
                return Err(format!("the {class} is already in the state {out} leads to"));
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
    }
    Ok(())
}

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
    /// Client: motion not written to our game yet (newest per entity).
    motion: BTreeMap<u32, QTransform>,
    stats: WorldStats,
}

impl WorldLink {
    pub fn new(host: bool) -> WorldLink {
        WorldLink {
            host,
            ..WorldLink::default()
        }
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
        *self = WorldLink::new(self.host);
        self.stats.reports = keep.reports;
        self.stats.changes = keep.changes;
        self.stats.requests = keep.requests;
        self.stats.echoes = keep.echoes;
        self.stats.written = keep.written;
        self.stats.applied = keep.applied;
        self.stats.drift = keep.drift;
        self.stats.restored = keep.restored;
        self.stats.refused = keep.refused;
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
        self.motion.clear();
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
        self.ids_given = true;
        self.stats.matched = Some(report.clone());
        Some((wl::ids_commands(&pairs), report))
    }

    /// `WREADY`: our addon has its ids. On a client, returns the commands
    /// that bring our game to the host's state.
    pub fn ready<T: Transport>(&mut self, client: Option<&Client<T>>) -> Vec<String> {
        self.stats.ready = true;
        let Some(c) = client else {
            return Vec::new();
        };
        let mut cmds = Vec::new();
        let entries: Vec<(u32, u32, EntState)> = c
            .world()
            .entries()
            .iter()
            .map(|(id, e)| (*id, e.ver, e.state.clone()))
            .collect();
        for (id, ver, state) in entries {
            cmds.extend(self.write_state(id, ver, &state));
        }
        for (id, (_, at)) in c.world().motion() {
            self.motion.insert(*id, *at);
        }
        cmds
    }

    /// Client: the host's newer state for an entity. Returns the commands
    /// for our game (none until our addon is ready; it is written then).
    pub fn state(&mut self, id: u32, ver: u32, state: &EntState) -> Vec<String> {
        if !self.stats.ready {
            return Vec::new();
        }
        self.write_state(id, ver, state)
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
        cmds.push(wl::set_command(id, state));
        self.written.insert(id, ver);
        self.stats.written += 1;
        cmds
    }

    /// Client: newer motion from the host, written at the next beat.
    pub fn motion(&mut self, list: &[(u32, QTransform)]) {
        for (id, at) in list {
            self.motion.insert(*id, *at);
        }
    }

    /// Client: whether motion waits to be written.
    pub fn has_motion(&self) -> bool {
        self.stats.ready && !self.motion.is_empty()
    }

    /// Client: the motion commands due (only once ready, and only for
    /// entities our game has).
    pub fn take_motion(&mut self) -> Vec<String> {
        if !self.stats.ready || self.motion.is_empty() {
            return Vec::new();
        }
        let list: Vec<(u32, QTransform)> = std::mem::take(&mut self.motion)
            .into_iter()
            .filter(|(id, _)| self.ids.contains(id))
            .collect();
        wl::move_commands(&list)
    }

    /// Host: a report from our own game. Changes the world through `apply`
    /// (the session host's `set_state`, `send_motion`, `spawn`); returns
    /// commands for our game (ids for spawned entities).
    pub fn host_report(
        &mut self,
        report: Report,
        world_state: impl Fn(u32) -> EntState,
        mut set_state: impl FnMut(u32, EntState) -> Option<u32>,
        mut send_motion: impl FnMut(&[(u32, QTransform)]),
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
            Report::Door {
                id, flags: f, at, ..
            } => {
                // The host's game is the truth: its open, moving and locked
                // bits replace ours, and where it stopped once settled.
                let mask = flags::OPEN | flags::MOVING | flags::LOCKED;
                let mut s = world_state(id);
                s.flags = (s.flags & !mask) | (f & mask);
                s.rest = if f & flags::MOVING == 0 {
                    at.as_ref().map(QTransform::from_transform)
                } else {
                    None
                };
                changed(self, id, s);
            }
            Report::Move(list) => {
                let q: Vec<(u32, QTransform)> = list
                    .iter()
                    .map(|(id, t)| (*id, QTransform::from_transform(t)))
                    .collect();
                send_motion(&q);
            }
            Report::Spawn {
                n,
                class,
                name,
                model,
                at,
            } => {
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
                Some(h) if hp < h => {
                    Some((id, Some(Action::Damage(h - hp)), format!("health {h} -> {hp}"), by))
                }
                // Healing is never asked for: the host's game decides it.
                Some(h) => Some((id, None, format!("health {h} -> {hp}"), by)),
                // Health the host never shared: nothing to compare or ask.
                None => None,
            },
            Report::Door { id, flags: f, by, .. } => {
                // A door our player pushed, or our game moved by itself:
                // only open or closed is asked for (the host's game decides
                // the rest).
                let open = f & flags::OPEN != 0;
                if open == host(id).has(flags::OPEN) {
                    None
                } else {
                    let out = if open { "OnOpen" } else { "OnClose" };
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
            // Clients don't report motion or spawns.
            Report::Move(_) | Report::Spawn { .. } => None,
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
            Vec::new()
        } else {
            self.restore(id, &state)
        };
        let n = self.stats.drift;
        let say = if n <= DRIFT_LOGGED || n % DRIFT_EVERY == 0 {
            let back = if cmds.is_empty() {
                "can't be put back here (the desync repair, HM-40, will)"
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
            w.host_report(r, |id| snapshot.state_of(id), &mut set, |_| {}, |_, _| 0);
        }
        assert_eq!(sent, vec![3, 4, 5, 5]);
        assert_eq!(w.stats().changes, 4);
        assert!(world.get(3).unwrap().state.has(flags::REMOVED));
        assert_eq!(world.get(5).unwrap().state.flags, 0);
        assert_eq!(world.get(5).unwrap().ver, 2);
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
            |_| {},
            |_, sp| {
                assert_eq!(sp.class, "npc_headcrab");
                77
            },
        );
        assert_eq!(cmds, vec!["hlamp_wid 1000001 77".to_string()]);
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

    #[test]
    fn the_host_checks_requests() {
        let mut w = host_world();
        let near = |x: f32| Some([x, 0.0, 64.0]);
        let ev = |o: &str| Action::Event(o.into());
        // Fine: a press next to the door, damage from across a room.
        assert_eq!(check_request(&w, 1, &ev("OnOpen"), near(0.0)), Ok(()));
        assert_eq!(check_request(&w, 4, &Action::Damage(10), near(3000.0)), Ok(()));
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
        w.set_motion(2, 1, QTransform::from_transform(&hlamp_net::Transform {
            pos: [2000.0, 0.0, 0.0],
            ang: [0.0; 3],
        }));
        assert_eq!(check_request(&w, 2, &Action::Remove, near(2100.0)), Ok(()));
        assert!(check_request(&w, 2, &Action::Remove, near(100.0)).is_err());
        // Already in that state: an open door opened again, a dead NPC, a
        // removed prop.
        w.set(1, EntState { flags: flags::OPEN, ..EntState::default() });
        let e = check_request(&w, 1, &ev("OnOpen"), near(0.0)).unwrap_err();
        assert!(e.contains("already"), "{e}");
        assert_eq!(check_request(&w, 1, &ev("OnClose"), near(0.0)), Ok(()));
        w.set(4, EntState { health: Some(0), ..EntState::default() });
        assert!(check_request(&w, 4, &Action::Damage(10), near(300.0)).is_err());
        w.set(2, EntState { flags: flags::REMOVED, ..EntState::default() });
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
        assert!(link.host_request(&w, 1, 9, &Action::Remove, Some([0.0; 3]), 2).is_err());
        assert_eq!((link.stats().applied, link.stats().refused), (1, 1));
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
        w.set(5, EntState { count: 1, ..EntState::default() });
        let e = check_stale(&w, 5, 0, &ev("OnIn")).unwrap_err();
        assert!(e.contains("done once"), "{e}");
        assert_eq!(check_stale(&w, 5, 1, &ev("OnIn")), Ok(()));
        // The same for a door.
        w.set(1, EntState { flags: flags::OPEN | flags::MOVING, ..EntState::default() });
        assert!(check_stale(&w, 1, 0, &ev("OnClose")).is_err());
        // Touches and damage are never merged.
        w.set(6, EntState { flags: flags::FIRED, ..EntState::default() });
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
                |_| {},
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
        };
        report(&mut link, door(flags::OPEN | flags::MOVING, None), &mut states);
        assert_eq!(states[&1].flags, flags::OPEN | flags::MOVING);
        assert_eq!(states[&1].rest, None);
        report(&mut link, door(flags::OPEN, Some(at)), &mut states);
        assert_eq!(states[&1].flags, flags::OPEN);
        assert_eq!(states[&1].rest, Some(QTransform::from_transform(&at)));
        // The same again changes nothing.
        report(&mut link, door(flags::OPEN, Some(at)), &mut states);
        assert_eq!(link.stats().changes, 2);
        // Each press is counted.
        for _ in 0..2 {
            report(&mut link, Report::Event(5, "OnIn".into(), Cause::Player), &mut states);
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
    }
}
