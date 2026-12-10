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
//!   repeats what the host said is an echo and stops here; anything else
//!   goes to the host as a request, and the game changes only when the
//!   host's result comes.

use std::collections::{BTreeMap, BTreeSet};

use hlamp_check::protocol::Tagged;
use hlamp_check::world::{self as wl, Report, Went};
use hlamp_net::matching::{match_entities, Local};
use hlamp_net::world::{flags, quantise_pos, EntState, Listed, MatchReport, QTransform, Spawn};
use hlamp_net::{Action, Client, Transport};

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
        cmds.push(wl::set_command(id, state.flags, state.health));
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
            Report::Gone(id) => {
                let mut s = world_state(id);
                s.flags |= flags::REMOVED;
                changed(self, id, s);
            }
            Report::Health(id, hp) => {
                let mut s = world_state(id);
                s.health = Some(hp);
                changed(self, id, s);
            }
            Report::Event(id, out) => {
                let (set, clear) = wl::output_flags(&out);
                let mut s = world_state(id);
                s.flags = (s.flags | set) & !clear;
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

    /// Client: a report from our own game. An echo of the host's state is
    /// stopped here (rule 5); anything else becomes a request to the host.
    pub fn client_report<T: Transport>(&mut self, report: Report, c: &mut Client<T>) {
        self.stats.reports += 1;
        let host_state = |id: u32| c.world().get(id).map(|e| e.state.clone());
        let action = match report {
            Report::Gone(id) => {
                let s = host_state(id).unwrap_or_default();
                if s.has(flags::REMOVED) || s.has(flags::BROKEN) {
                    None
                } else {
                    Some((id, Action::Remove))
                }
            }
            Report::Health(id, hp) => match host_state(id).and_then(|s| s.health) {
                Some(h) if h == hp => None,
                Some(h) if hp < h => Some((id, Action::Damage(h - hp))),
                // Healing, or health the host never shared: the host's
                // game decides health, so nothing to ask.
                _ => None,
            },
            Report::Event(id, out) => Some((id, Action::Event(out))),
            // Clients don't report motion or spawns.
            Report::Move(_) | Report::Spawn { .. } => None,
        };
        match action {
            Some((id, a)) => {
                c.request(id, a);
                self.stats.requests += 1;
            }
            None => self.stats.echoes += 1,
        }
    }

    /// Host: a client's request, as a command for our game.
    pub fn host_request(&mut self, id: u32, action: &Action) -> String {
        self.stats.applied += 1;
        wl::do_command(id, action)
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
            Report::Gone(3),
            Report::Gone(3),
            Report::Health(4, 50),
            Report::Event(5, "OnOpen".into()),
            Report::Event(5, "OnClose".into()),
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
}
