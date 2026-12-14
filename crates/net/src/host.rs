//! The host side of a session.
//!
//! The host's own player is always slot 0. Each client that says hello with
//! the same protocol and addon version gets the lowest free slot; the host
//! keeps everyone's latest pose and relays each pose to everyone else.
//!
//! **Slots are freed only after the leave is sent.** When a player goes, the
//! host sends `Left` to every remaining player first and only then marks the
//! slot free. Reliable packets to one peer arrive in order, so any later
//! `Joined` for that slot reaches each player after its `Left`, and no
//! player ever sees two people in one slot (KCOM could give two players one
//! body).
//!
//! **Pings.** About once a second ([`PING_EVERY`]) the host sends each
//! client a `Ping`, times its `Pong`, and sends everyone the list of round
//! trips (`Pings`), so every player's window can show everyone's ping.
//!
//! **The world (protocol 3).** The host keeps the one [`World`]: the map
//! generation, its load-time entity list and every entity's versioned state.
//! Its own game's changes go in through [`Host::set_state`] and friends, and
//! each change goes to everyone once (reliable); motion goes unreliable in
//! batches. Clients only send requests ([`HostEvent::Request`]), which the
//! host's app applies to its own game; the result comes back through
//! `set_state` like any other change. A newcomer gets the map, the list and
//! every state right after its welcome.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

use crate::digest::{self, DIGEST_EVERY};
use crate::msg::{
    clip_name, hello_protocol, Message, Pose, LIST_PART, MAX_MOTION, MAX_PLAYERS, PROTOCOL,
};
use crate::props;
use crate::transport::{PeerId, Reliability, Transport, TransportEvent};
use crate::world::{
    Action, EntState, Listed, MatchReport, Moving, QTransform, Resin, Snapshot, Spawn, World,
};

/// A new campaign's id (HM-43): random, so two sessions never share one.
fn campaign_id() -> u64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.finish().max(1)
}

/// How often the host times each client's round trip.
pub const PING_EVERY: Duration = Duration::from_secs(1);

/// What the host's app needs to know about.
#[derive(Clone, Debug, PartialEq)]
pub enum HostEvent {
    Joined {
        slot: u8,
        name: String,
    },
    Left {
        slot: u8,
    },
    /// A client's newest pose (already relayed to everyone else).
    Pose {
        slot: u8,
        pose: Pose,
    },
    /// A peer was turned away, and why (also sent to it).
    Refused {
        peer: PeerId,
        reason: String,
    },
    /// A client asks for something to be done to an entity (this map
    /// generation only; requests for another are dropped).
    Request {
        slot: u8,
        id: u32,
        /// The version of our state the client had when its player acted.
        ver: u32,
        action: Action,
    },
    /// A client's game has the current map generation loaded, matched and
    /// written (HM-46).
    Loaded {
        slot: u8,
    },
    /// A client matched its entities to the host's list.
    Match {
        slot: u8,
        report: MatchReport,
    },
    /// Where the props a client's game simulates are (HM-31): only samples
    /// from each prop's owner under its current epoch, already passed on to
    /// everyone else as motion. `tick` is the host's clock (ms) when they
    /// came.
    OwnerMotion {
        slot: u8,
        tick: u32,
        list: Vec<Moving>,
    },
    /// A client's game differs from the host's world (HM-40): its digest
    /// differs in `buckets`, and its game shows `ids` otherwise than their
    /// state. Answered by [`Host::repair_to`].
    Desync {
        slot: u8,
        buckets: Vec<u8>,
        ids: Vec<u32>,
    },
}

struct Slot {
    name: String,
    /// Latest pose, with `seq` as the host relays it (see `relay_seq`).
    pose: Option<Pose>,
    /// The sender's own sequence number of the latest pose taken.
    their_seq: Option<u32>,
}

/// A session host over any [`Transport`].
pub struct Host<T: Transport> {
    transport: T,
    addon: String,
    map: String,
    slots: Vec<Option<Slot>>,
    peers: HashMap<PeerId, u8>,
    /// Per slot, the sequence number of the last relayed pose. Never reset,
    /// so a stale pose from a slot's previous player is always older than
    /// any pose from its new one.
    relay_seq: [u32; MAX_PLAYERS],
    /// Per slot, the last measured round trip in milliseconds.
    pings: [Option<u16>; MAX_PLAYERS],
    /// The ping each peer has not answered yet: its id and when it went.
    ping_sent: HashMap<PeerId, (u32, Instant)>,
    ping_id: u32,
    next_ping: Instant,
    world: World,
    /// The newest motion tick: the host's clock in milliseconds since
    /// `started`, always going up.
    tick: u32,
    started: Instant,
    /// Per slot, the newest owner-motion sequence number taken.
    owner_seq: [Option<u32>; MAX_PLAYERS],
    /// Owner samples dropped: not the owner, or an old epoch (HM-31).
    stale_motion: u64,
    /// Requests dropped because they were for another map generation.
    stale_requests: u64,
    /// When the next digest goes out (HM-40).
    next_digest: Instant,
    /// How often the digest goes out: [`DIGEST_EVERY`] unless set shorter
    /// for tests (HM-224).
    digest_every: Duration,
    /// Digests sent (HM-40).
    digests: u64,
}

/// Whether `new` comes after `old`, allowing for wrap-around.
fn newer(new: u32, old: u32) -> bool {
    (new.wrapping_sub(old) as i32) > 0
}

impl<T: Transport> Host<T> {
    /// A host whose own player (slot 0) is `name`, running addon version
    /// `addon` on `map`.
    pub fn new(transport: T, name: &str, addon: &str, map: &str) -> Host<T> {
        let mut slots: Vec<Option<Slot>> = (0..MAX_PLAYERS).map(|_| None).collect();
        slots[0] = Some(Slot {
            name: clip_name(name),
            pose: None,
            their_seq: None,
        });
        Host {
            transport,
            addon: addon.to_string(),
            map: map.to_string(),
            slots,
            peers: HashMap::new(),
            relay_seq: [0; MAX_PLAYERS],
            pings: [None; MAX_PLAYERS],
            ping_sent: HashMap::new(),
            ping_id: 0,
            next_ping: Instant::now(),
            world: {
                let mut w = World::new();
                w.new_gen(map);
                // HM-43: this session is a campaign of its own.
                w.start_resin(campaign_id());
                w
            },
            tick: 0,
            started: Instant::now(),
            owner_seq: [None; MAX_PLAYERS],
            stale_motion: 0,
            stale_requests: 0,
            next_digest: Instant::now() + DIGEST_EVERY,
            digest_every: DIGEST_EVERY,
            digests: 0,
        }
    }

    /// HM-224: sends the digest every `every` instead of [`DIGEST_EVERY`]
    /// (for tests that wait on look passes).
    pub fn set_digest_every(&mut self, every: Duration) {
        self.digest_every = every;
        self.next_digest = Instant::now() + every;
    }

    /// Digests sent so far (HM-40).
    pub fn digests_sent(&self) -> u64 {
        self.digests
    }

    pub fn transport(&mut self) -> &mut T {
        &mut self.transport
    }

    pub fn map(&self) -> &str {
        &self.map
    }

    /// The shared world as the host owns it.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Requests dropped so far because they named another map generation.
    pub fn stale_requests(&self) -> u64 {
        self.stale_requests
    }

    /// Owner samples dropped so far: from a game that doesn't own the prop,
    /// or under an older epoch (HM-31).
    pub fn stale_motion(&self) -> u64 {
        self.stale_motion
    }

    /// The host's clock (ms since the host started), as motion ticks have
    /// it, without taking a tick (HM-55: when an enemy's script began).
    pub fn clock_ms(&self) -> u32 {
        self.started.elapsed().as_millis().min(u32::MAX as u128) as u32
    }

    /// The host's clock for motion: milliseconds since the host started,
    /// always newer than the last tick.
    fn next_tick(&mut self) -> u32 {
        let ms = self.started.elapsed().as_millis().min(u32::MAX as u128) as u32;
        self.tick = if newer(ms, self.tick) {
            ms
        } else {
            self.tick.wrapping_add(1)
        };
        self.tick
    }

    /// The host's game loaded a map (a new one, a level change or a reload
    /// of the same one): a new map generation starts and everyone is told.
    /// Its entity list follows with [`Host::set_list`].
    pub fn new_map(&mut self, map: &str) -> u32 {
        self.map = map.to_string();
        let gen = self.world.new_gen(map);
        self.broadcast(
            None,
            &Message::Map {
                gen,
                name: self.map.clone(),
            },
            Reliability::Reliable,
        );
        gen
    }

    /// The host game's load-time list of shared entities for this map
    /// generation (ids as the host's addon gave them). Sent to everyone.
    pub fn set_list(&mut self, list: Vec<Listed>) {
        self.world.set_list(list);
        for m in self.list_messages() {
            self.broadcast(None, &m, Reliability::Reliable);
        }
    }

    fn list_messages(&self) -> Vec<Message> {
        list_messages(self.world.gen(), self.world.list())
    }

    /// An entity's state in the host's game. When it differs from what the
    /// world has, its version goes up and everyone gets the whole state
    /// once. Returns the new version, or `None` when nothing changed.
    pub fn set_state(&mut self, id: u32, state: EntState) -> Option<u32> {
        let ver = self.world.set(id, state)?;
        let state = self.world.state_of(id);
        self.broadcast(
            None,
            &Message::WorldState {
                gen: self.world.gen(),
                id,
                ver,
                state,
            },
            Reliability::Reliable,
        );
        Some(ver)
    }

    /// The host's game made an entity after the map loaded: it gets the
    /// next id, and everyone is told how to make it. Returns the id.
    pub fn spawn(&mut self, state: EntState, spawn: Spawn) -> u32 {
        let (id, ver) = self.world.spawn(state, spawn);
        let state = self.world.state_of(id);
        self.broadcast(
            None,
            &Message::WorldState {
                gen: self.world.gen(),
                id,
                ver,
                state,
            },
            Reliability::Reliable,
        );
        id
    }

    /// Where moving entities are now in the host's game: one host tick (the
    /// host's clock), sent unreliable in batches (newest wins on every
    /// client). Returns the tick they went out with.
    pub fn send_motion(&mut self, list: &[Moving]) -> u32 {
        self.motion_to(None, list)
    }

    /// Sends motion to everyone but `except` (the owner a sample came from).
    fn motion_to(&mut self, except: Option<PeerId>, list: &[Moving]) -> u32 {
        let tick = self.next_tick();
        if list.is_empty() {
            return tick;
        }
        for m in list {
            self.world.set_motion(tick, *m);
        }
        for chunk in list.chunks(MAX_MOTION) {
            let m = Message::Motion {
                gen: self.world.gen(),
                tick,
                list: chunk.to_vec(),
            };
            self.broadcast(except, &m, Reliability::Unreliable);
        }
        tick
    }

    /// A prop came to rest (HM-31): its motion is forgotten, so a newcomer
    /// gets the rest, not an old sample.
    pub fn clear_motion(&mut self, id: u32) {
        self.world.clear_motion(id);
    }

    /// The host's game began a level change (HM-34): everyone is told at
    /// once (the map to be in, and the place and landmark their games
    /// follow from once the host's has loaded). The map generation stays until the
    /// host's game has loaded the new map ([`Host::new_map`]). Clients take
    /// [`Host::map`] as the map to be in from now on.
    pub fn level_change(&mut self, map: &str, landmark: &str, at: QTransform) {
        let gen = self.world.gen();
        self.map = map.to_string();
        self.broadcast(
            None,
            &Message::LevelChange {
                gen,
                map: map.to_string(),
                landmark: landmark.to_string(),
                at,
            },
            Reliability::Reliable,
        );
    }

    /// After a level change (HM-46): tells everyone that the host's game is
    /// held until the players in `waiting` have loaded the current map
    /// generation; an empty list lets everyone go (reliable).
    pub fn level_wait(&mut self, waiting: &[u8]) {
        let msg = Message::LevelWait {
            gen: self.world.gen(),
            waiting: waiting.to_vec(),
        };
        self.broadcast(None, &msg, Reliability::Reliable);
    }

    /// The host reached a checkpoint: everyone is told (reliable).
    pub fn set_checkpoint(&mut self, name: &str, at: QTransform) {
        self.world.set_checkpoint(name, at);
        if let Some(cp) = self.world.checkpoint().cloned() {
            self.broadcast(
                None,
                &Message::Checkpoint {
                    gen: self.world.gen(),
                    cp,
                },
                Reliability::Reliable,
            );
        }
    }

    /// A request from `slot` was refused (HM-41): send that client the
    /// entity's state again, so its game puts the entity back. Returns
    /// false when no client has that slot.
    pub fn restate(&mut self, slot: u8, id: u32) -> bool {
        let Some(peer) = self
            .peers
            .iter()
            .find(|(_, s)| **s == slot)
            .map(|(p, _)| *p)
        else {
            return false;
        };
        let ver = self.world.get(id).map_or(0, |e| e.ver);
        let msg = Message::Restate {
            gen: self.world.gen(),
            id,
            ver,
            state: self.world.state_of(id),
        };
        self.send(peer, &msg, Reliability::Reliable);
        true
    }

    /// The host's enemy `id` hit the player in `slot` for `amount` (HM-32):
    /// that player's game alone is told (reliable), since each game owns
    /// its own player's health. Returns false when no client has that slot
    /// (the host's own player is hurt by its own game).
    pub fn hurt(&mut self, slot: u8, id: u32, amount: i32) -> bool {
        let Some(peer) = self
            .peers
            .iter()
            .find(|(_, s)| **s == slot)
            .map(|(p, _)| *p)
        else {
            return false;
        };
        let msg = Message::Hurt {
            gen: self.world.gen(),
            id,
            amount,
        };
        self.send(peer, &msg, Reliability::Reliable);
        true
    }

    /// The host's game fired a trigger for the player in `slot`, and one of
    /// its outputs is aimed at !activator (HM-110): that player's game alone
    /// is told (reliable), to apply it to its own player. Returns false when
    /// no client has that slot.
    pub fn act(&mut self, slot: u8, input: &str, param: &str, delay_ms: u32) -> bool {
        let Some(peer) = self
            .peers
            .iter()
            .find(|(_, s)| **s == slot)
            .map(|(p, _)| *p)
        else {
            return false;
        };
        let msg = Message::Act {
            gen: self.world.gen(),
            input: input.to_string(),
            param: param.to_string(),
            delay_ms,
        };
        self.send(peer, &msg, Reliability::Reliable);
        true
    }

    /// Everything a newcomer needs to know about the world (HM-35): the
    /// host's [`Snapshot`] as ordinary world messages, in order: the list,
    /// every state, the checkpoint and the newest motion. With `only`, just
    /// those entities (the desync repair, HM-40).
    fn world_messages(&self, only: Option<&BTreeSet<u32>>) -> Vec<Message> {
        snapshot_messages(&self.world.snapshot(only))
    }

    /// Sends the player in `slot` the host's world again (HM-35): all of
    /// it, or with `only` just those entities, through the same messages
    /// and the same versioned apply as live changes, so nothing it already
    /// has newer is taken back. Returns false when no client has that slot.
    pub fn snapshot_to(&mut self, slot: u8, only: Option<&BTreeSet<u32>>) -> bool {
        let Some(peer) = self
            .peers
            .iter()
            .find(|(_, s)| **s == slot)
            .map(|(p, _)| *p)
        else {
            return false;
        };
        for m in self.world_messages(only) {
            self.send(peer, &m, Reliability::Reliable);
        }
        true
    }

    /// A client's game differs from the host's world (HM-40): sends it the
    /// state of every entity in `buckets` again (through the snapshot path,
    /// so a state it missed is made good and nothing it has newer is taken
    /// back) and each of `ids` as a restate, which its game is put back to
    /// even when the version isn't newer. Returns how many states went, or
    /// `None` when no client has that slot.
    pub fn repair_to(&mut self, slot: u8, buckets: &[u8], ids: &[u32]) -> Option<usize> {
        let only = digest::ids_in(&self.world, buckets);
        let ok = only.is_empty() || self.snapshot_to(slot, Some(&only));
        if !ok {
            return None;
        }
        for id in ids {
            if !self.restate(slot, *id) {
                return None;
            }
        }
        Some(only.len() + ids.len())
    }

    /// Counts `amount` units of resin from item `id` once (HM-43) and tells
    /// everyone the new total. Returns it, or why it doesn't count (an item
    /// already counted).
    pub fn count_resin(&mut self, id: u32, amount: u32) -> Result<Resin, String> {
        let r = self.world.count_resin(id, amount)?;
        self.broadcast(None, &Message::Resin(r), Reliability::Reliable);
        Ok(r)
    }

    /// Sends everyone the digest of the host's world (HM-40), reliable so
    /// it comes after every state it covers. Done by [`Host::pump`] every
    /// [`DIGEST_EVERY`]; public for tests.
    pub fn send_digest(&mut self) {
        let msg = Message::Digest {
            gen: self.world.gen(),
            buckets: digest::digest(&self.world),
        };
        self.broadcast(None, &msg, Reliability::Reliable);
        self.digests += 1;
    }

    fn digest_round(&mut self, now: Instant) {
        if now < self.next_digest {
            return;
        }
        self.next_digest = now + self.digest_every;
        if !self.peers.is_empty() && self.world.is_listed() {
            self.send_digest();
        }
    }

    /// Everyone in the session, the host included: (slot, name, latest pose).
    pub fn players(&self) -> Vec<(u8, &str, Option<Pose>)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|s| (i as u8, s.name.as_str(), s.pose)))
            .collect()
    }

    /// Each client's last measured round trip to the host, in milliseconds,
    /// by slot (the host's own slot 0 is 0). Clients not timed yet are left
    /// out.
    pub fn pings(&self) -> BTreeMap<u8, u16> {
        let mut out: BTreeMap<u8, u16> = self
            .pings
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.map(|p| (i as u8, p)))
            .collect();
        out.insert(0, 0);
        out
    }

    /// The slot a connected peer has, if it was accepted.
    pub fn slot_of(&self, peer: PeerId) -> Option<u8> {
        self.peers.get(&peer).copied()
    }

    /// Sets the host's own pose and sends it to everyone.
    pub fn set_pose(&mut self, mut pose: Pose) {
        self.relay_seq[0] = self.relay_seq[0].wrapping_add(1);
        pose.seq = self.relay_seq[0];
        if let Some(s) = self.slots[0].as_mut() {
            s.pose = Some(pose);
        }
        self.broadcast(
            None,
            &Message::Pose { slot: 0, pose },
            Reliability::Unreliable,
        );
    }

    /// The host's game changed map: tell everyone. The same as
    /// [`Host::new_map`] (a new map generation).
    pub fn set_map(&mut self, map: &str) {
        self.new_map(map);
    }

    /// Handles what the transport has: waits up to `timeout` for the first
    /// event, then takes every event already waiting.
    pub fn pump(&mut self, timeout: Duration) -> Vec<HostEvent> {
        let mut out = Vec::new();
        let mut wait = timeout;
        while let Some(ev) = self.transport.poll(wait) {
            wait = Duration::ZERO;
            match ev {
                TransportEvent::Connected(_) => {}
                TransportEvent::Packet(peer, bytes) => self.on_packet(peer, &bytes, &mut out),
                TransportEvent::Disconnected(peer) => self.leave(peer, &mut out),
            }
        }
        let now = Instant::now();
        self.ping_round(now);
        self.digest_round(now);
        out
    }

    /// Once every [`PING_EVERY`]: tells everyone the round trips measured so
    /// far and pings every client again.
    fn ping_round(&mut self, now: Instant) {
        if now < self.next_ping {
            return;
        }
        self.next_ping = now + PING_EVERY;
        if self.peers.is_empty() {
            return;
        }
        let list: Vec<(u8, u16)> = self.pings().into_iter().collect();
        self.broadcast(None, &Message::Pings { list }, Reliability::Unreliable);
        self.ping_id = self.ping_id.wrapping_add(1);
        let ping = Message::Ping { id: self.ping_id }.encode();
        let peers: Vec<PeerId> = self.peers.keys().copied().collect();
        for p in peers {
            // An unanswered older ping is dropped: its pong no longer counts.
            self.ping_sent.insert(p, (self.ping_id, now));
            let _ = self.transport.send(p, &ping, Reliability::Unreliable);
        }
    }

    fn send(&mut self, peer: PeerId, msg: &Message, how: Reliability) {
        // A failed send means the peer is gone; its Disconnected follows.
        let _ = self.transport.send(peer, &msg.encode(), how);
    }

    fn broadcast(&mut self, except: Option<PeerId>, msg: &Message, how: Reliability) {
        let bytes = msg.encode();
        let peers: Vec<PeerId> = self
            .peers
            .keys()
            .copied()
            .filter(|p| Some(*p) != except)
            .collect();
        for p in peers {
            let _ = self.transport.send(p, &bytes, how);
        }
    }

    fn refuse(&mut self, peer: PeerId, reason: String, out: &mut Vec<HostEvent>) {
        self.send(
            peer,
            &Message::Refused {
                reason: reason.clone(),
            },
            Reliability::Reliable,
        );
        self.transport.disconnect(peer);
        out.push(HostEvent::Refused { peer, reason });
    }

    fn on_packet(&mut self, peer: PeerId, bytes: &[u8], out: &mut Vec<HostEvent>) {
        let Some(&slot) = self.peers.get(&peer) else {
            return self.on_hello(peer, bytes, out);
        };
        match Message::decode(bytes) {
            Ok(Message::Pose { pose, .. }) => {
                let s = self.slots[slot as usize]
                    .as_mut()
                    .expect("a peer's slot is taken");
                if let Some(old) = s.their_seq {
                    if !newer(pose.seq, old) {
                        return; // late or repeated
                    }
                }
                s.their_seq = Some(pose.seq);
                let i = slot as usize;
                self.relay_seq[i] = self.relay_seq[i].wrapping_add(1);
                let relayed = Pose {
                    seq: self.relay_seq[i],
                    ..pose
                };
                s.pose = Some(relayed);
                self.broadcast(
                    Some(peer),
                    &Message::Pose {
                        slot,
                        pose: relayed,
                    },
                    Reliability::Unreliable,
                );
                out.push(HostEvent::Pose {
                    slot,
                    pose: relayed,
                });
            }
            Ok(Message::Bye) => self.leave(peer, out),
            Ok(Message::Request {
                gen,
                id,
                ver,
                action,
            }) => {
                if gen == self.world.gen() {
                    out.push(HostEvent::Request {
                        slot,
                        id,
                        ver,
                        action,
                    });
                } else {
                    self.stale_requests += 1;
                }
            }
            Ok(Message::Match { gen, report }) => {
                if gen == self.world.gen() {
                    out.push(HostEvent::Match { slot, report });
                }
            }
            Ok(Message::Loaded { gen }) => {
                if gen == self.world.gen() {
                    out.push(HostEvent::Loaded { slot });
                }
            }
            Ok(Message::DigestReply { gen, buckets, ids }) => {
                if gen == self.world.gen() {
                    out.push(HostEvent::Desync { slot, buckets, ids });
                }
            }
            Ok(Message::OwnerMotion { gen, seq, list }) => {
                if gen != self.world.gen() {
                    return;
                }
                let i = slot as usize;
                if self.owner_seq[i].is_some_and(|old| !newer(seq, old)) {
                    return; // late or repeated
                }
                self.owner_seq[i] = Some(seq);
                let mut ok = Vec::with_capacity(list.len());
                for m in list {
                    if props::takes_motion(&self.world.state_of(m.id), slot, m.epoch) {
                        ok.push(m);
                    } else {
                        self.stale_motion += 1;
                    }
                }
                if !ok.is_empty() {
                    let tick = self.motion_to(Some(peer), &ok);
                    out.push(HostEvent::OwnerMotion {
                        slot,
                        tick,
                        list: ok,
                    });
                }
            }
            Ok(Message::Pong { id }) => {
                if let Some((want, sent)) = self.ping_sent.get(&peer).copied() {
                    if want == id {
                        let ms = sent.elapsed().as_millis().min(u16::MAX as u128) as u16;
                        self.pings[slot as usize] = Some(ms);
                        self.ping_sent.remove(&peer);
                    }
                }
            }
            // Anything else from an accepted client is ignored: clients only
            // send poses, requests, match summaries, pongs and bye.
            Ok(_) | Err(_) => {}
        }
    }

    fn on_hello(&mut self, peer: PeerId, bytes: &[u8], out: &mut Vec<HostEvent>) {
        if let Some(p) = hello_protocol(bytes) {
            if p != PROTOCOL {
                return self.refuse(
                    peer,
                    format!(
                        "HLA-MP version mismatch: you have session protocol {p}, the host has \
                         {PROTOCOL}. Both players need the same HLA-MP version."
                    ),
                    out,
                );
            }
        }
        let (addon, name) = match Message::decode(bytes) {
            Ok(Message::Hello { addon, name, .. }) => (addon, name),
            Ok(_) => return self.refuse(peer, "expected a hello first".into(), out),
            Err(e) => return self.refuse(peer, format!("unreadable hello: {e}"), out),
        };
        if addon != self.addon {
            let reason = format!(
                "addon version mismatch: you have {addon}, the host has {}. Both players \
                 need the same HLA-MP version.",
                self.addon
            );
            return self.refuse(peer, reason, out);
        }
        let Some(slot) = self.slots.iter().position(|s| s.is_none()) else {
            return self.refuse(
                peer,
                format!("the session is full ({MAX_PLAYERS} players)"),
                out,
            );
        };
        let slot = slot as u8;
        let mut name = clip_name(name.trim());
        if name.is_empty() {
            name = format!("Player {slot}");
        }
        let others: Vec<(u8, String)> = self
            .players()
            .into_iter()
            .map(|(s, n, _)| (s, n.to_string()))
            .collect();
        let poses: Vec<(u8, Pose)> = self
            .players()
            .into_iter()
            .filter_map(|(s, _, p)| p.map(|p| (s, p)))
            .collect();

        // Tell everyone already here first, then take the slot.
        self.broadcast(
            None,
            &Message::Joined {
                slot,
                name: name.clone(),
            },
            Reliability::Reliable,
        );
        self.slots[slot as usize] = Some(Slot {
            name: name.clone(),
            pose: None,
            their_seq: None,
        });
        self.peers.insert(peer, slot);

        let welcome = Message::Welcome {
            slot,
            map: self.map.clone(),
            gen: self.world.gen(),
            players: others,
        };
        self.send(peer, &welcome, Reliability::Reliable);
        for m in self.world_messages(None) {
            self.send(peer, &m, Reliability::Reliable);
        }
        for (s, pose) in poses {
            self.send(
                peer,
                &Message::Pose { slot: s, pose },
                Reliability::Reliable,
            );
        }
        out.push(HostEvent::Joined { slot, name });
    }

    fn leave(&mut self, peer: PeerId, out: &mut Vec<HostEvent>) {
        let Some(slot) = self.peers.remove(&peer) else {
            return; // never accepted, or already gone
        };
        // The leave goes to every remaining player before the slot is free.
        self.broadcast(None, &Message::Left { slot }, Reliability::Reliable);
        self.slots[slot as usize] = None;
        self.pings[slot as usize] = None;
        self.owner_seq[slot as usize] = None;
        self.ping_sent.remove(&peer);
        self.transport.disconnect(peer);
        out.push(HostEvent::Left { slot });
    }
}

/// The load-time list in parts that fit a message (an empty list is one
/// empty part, so a client still learns it is complete).
fn list_messages(gen: u32, list: &[Listed]) -> Vec<Message> {
    let chunks: Vec<&[Listed]> = list.chunks(LIST_PART).collect();
    let parts = chunks.len().max(1) as u16;
    if chunks.is_empty() {
        return vec![Message::WorldList {
            gen,
            part: 0,
            parts,
            ents: Vec::new(),
        }];
    }
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, c)| Message::WorldList {
            gen,
            part: i as u16,
            parts,
            ents: c.to_vec(),
        })
        .collect()
}

/// A [`Snapshot`] as the world messages a client takes like live ones
/// (HM-35): the list, every state, the checkpoint, then the motion, each
/// entity's own tick kept.
pub fn snapshot_messages(s: &Snapshot) -> Vec<Message> {
    let gen = s.gen;
    let mut out = Vec::new();
    if let Some(list) = &s.list {
        out.extend(list_messages(gen, list));
    }
    for (id, ver, state) in &s.states {
        out.push(Message::WorldState {
            gen,
            id: *id,
            ver: *ver,
            state: state.clone(),
        });
    }
    if let Some(cp) = &s.checkpoint {
        out.push(Message::Checkpoint {
            gen,
            cp: cp.clone(),
        });
    }
    // HM-43: nothing found yet needs no message (a client's own finds
    // wait for the first total that has them).
    if let Some(r) = s.resin.filter(|r| r.total > 0) {
        out.push(Message::Resin(r));
    }
    for chunk in s.motion.chunks(MAX_MOTION) {
        let mut by_tick: BTreeMap<u32, Vec<Moving>> = BTreeMap::new();
        for (tick, m) in chunk {
            by_tick.entry(*tick).or_default().push(*m);
        }
        for (tick, list) in by_tick {
            out.push(Message::Motion { gen, tick, list });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn sequence_numbers_wrap() {
        assert!(newer(2, 1));
        assert!(!newer(1, 1));
        assert!(!newer(1, 2));
        assert!(newer(0, u32::MAX));
    }
}
