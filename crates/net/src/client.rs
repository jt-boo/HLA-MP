//! The joining side of a session.
//!
//! A client says hello once its transport is connected, then keeps the list
//! of players (by slot) and each one's latest pose, as the host reports them.
//!
//! It also keeps the host's [`World`] as last received: a world message from
//! another map generation, or a state or motion no newer than what it has,
//! is dropped, so duplicates and late copies change nothing. Only what is
//! new comes out as an event.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::msg::{Message, Pose, MAX_MOTION, PROTOCOL};
use crate::transport::{Reliability, Transport, TransportEvent, HOST_PEER};
use crate::world::{
    Action, Applied, Checkpoint, EntState, MatchReport, Moving, QTransform, Resin, World,
};

/// Another player as this client knows them.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub name: String,
    pub pose: Option<Pose>,
}

/// What the client's app needs to know about.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientEvent {
    /// The host accepted us: our slot and the host's map. `Joined` events
    /// for everyone already there follow at once.
    Welcomed {
        slot: u8,
        map: String,
    },
    Joined {
        slot: u8,
        name: String,
    },
    Left {
        slot: u8,
    },
    Pose {
        slot: u8,
        pose: Pose,
    },
    /// The host's game moved to this map (a new map generation: the world
    /// was emptied).
    Map(String),
    /// The host's load-time entity list for the current generation is
    /// complete ([`Client::world`] has it).
    WorldListed,
    /// An entity's state is newer than what we had.
    State {
        id: u32,
        ver: u32,
        state: EntState,
    },
    /// The host refused our request for this entity (HM-41): put it back to
    /// this state (the host's newest), even if it is not newer.
    Restate {
        id: u32,
        state: EntState,
    },
    /// Newer positions for these entities, taken at `tick` on the host's
    /// clock (ms).
    Motion {
        tick: u32,
        list: Vec<Moving>,
    },
    /// A newer checkpoint.
    Checkpoint(Checkpoint),
    /// The host's enemy `id` hit our player for `amount` (HM-32): our game
    /// owns our player's health and applies it.
    Hurt {
        id: u32,
        amount: i32,
    },
    /// The host's game fired a trigger for our player, and one of its
    /// outputs is aimed at !activator (HM-110): our game applies it to our
    /// player (`param` percent-encoded, `-` for none).
    Act {
        input: String,
        param: String,
        delay_ms: u32,
    },
    /// The host's game is changing level (HM-34): to `map` at `landmark`,
    /// its player's feet at `at`. [`Client::map`] is `map` from now on.
    /// `from` and `gen` are the map and map generation it leaves, as they
    /// were when the message came (HM-136): by the time the event is read,
    /// a `Map` message that came in the same pump may already have moved
    /// [`Client::world`] on to the new map.
    LevelChange {
        map: String,
        landmark: String,
        at: QTransform,
        from: String,
        gen: u32,
    },
    /// After the host's level change to map generation `gen` (HM-46): the
    /// host's game is held until the players in `waiting` (slots) have
    /// loaded; empty lets everyone go. Not dropped for another generation:
    /// a game still loading needs to hear that it may go.
    LevelWait {
        gen: u32,
        waiting: Vec<u8>,
    },
    /// The host's digest of its world for our map generation (HM-40),
    /// once its list is complete here.
    Digest(Vec<u64>),
    /// The resin found this campaign is newer (HM-43): give our player
    /// what they haven't had of it ([`crate::resin::Ledger`]).
    Resin(Resin),
    /// The host turned us away; it closes the connection next.
    Refused(String),
    /// The connection to the host is gone.
    Disconnected,
    /// The host broke the protocol rules (for example gave a slot that is
    /// still taken). Reported so tests and logs can catch it.
    ProtocolError(String),
}

/// A session client over any [`Transport`].
pub struct Client<T: Transport> {
    transport: T,
    name: String,
    addon: String,
    slot: Option<u8>,
    map: Option<String>,
    players: BTreeMap<u8, Player>,
    seq: u32,
    connected: bool,
    pings: BTreeMap<u8, u16>,
    world: World,
    /// World messages dropped as stale or from another generation.
    dropped_world: u64,
    /// The sequence number of our last owner-motion message.
    owner_seq: u32,
}

impl<T: Transport> Client<T> {
    /// A client that will introduce itself as `name` with addon version
    /// `addon` once the transport reports the host connected.
    pub fn new(transport: T, name: &str, addon: &str) -> Client<T> {
        Client {
            transport,
            name: name.to_string(),
            addon: addon.to_string(),
            slot: None,
            map: None,
            players: BTreeMap::new(),
            seq: 0,
            connected: false,
            pings: BTreeMap::new(),
            world: World::new(),
            dropped_world: 0,
            owner_seq: 0,
        }
    }

    /// The host's world as last received.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// World messages dropped so far: duplicates, late copies and ones from
    /// another map generation.
    pub fn dropped_world(&self) -> u64 {
        self.dropped_world
    }

    /// Asks the host to do something to an entity (for this map
    /// generation). Nothing changes here until the host's result comes.
    /// The request names the version of the host's state we have for the
    /// entity, so the host can tell an action made against a state it has
    /// since changed.
    pub fn request(&mut self, id: u32, action: Action) {
        let msg = Message::Request {
            gen: self.world.gen(),
            id,
            ver: self.world.get(id).map_or(0, |e| e.ver),
            action,
        };
        let _ = self
            .transport
            .send(HOST_PEER, &msg.encode(), Reliability::Reliable);
    }

    /// Where the props our game simulates are (HM-31), unreliable: the
    /// host takes each only while we own it under that epoch.
    pub fn send_owner_motion(&mut self, list: &[Moving]) {
        for chunk in list.chunks(MAX_MOTION) {
            self.owner_seq = self.owner_seq.wrapping_add(1);
            let msg = Message::OwnerMotion {
                gen: self.world.gen(),
                seq: self.owner_seq,
                list: chunk.to_vec(),
            };
            let _ = self
                .transport
                .send(HOST_PEER, &msg.encode(), Reliability::Unreliable);
        }
    }

    /// Tells the host how matching its list went.
    pub fn send_match(&mut self, report: MatchReport) {
        let msg = Message::Match {
            gen: self.world.gen(),
            report,
        };
        let _ = self
            .transport
            .send(HOST_PEER, &msg.encode(), Reliability::Reliable);
    }

    /// Tells the host our game has its map generation loaded, matched and
    /// written (HM-46): the host holds a level change until every player's
    /// game has.
    pub fn send_loaded(&mut self) {
        let msg = Message::Loaded {
            gen: self.world.gen(),
        };
        let _ = self
            .transport
            .send(HOST_PEER, &msg.encode(), Reliability::Reliable);
    }

    /// Answers the host's digest (HM-40): the buckets where ours differs,
    /// and the entities our game shows otherwise than their state.
    pub fn send_digest_reply(&mut self, buckets: Vec<u8>, ids: Vec<u32>) {
        let msg = Message::DigestReply {
            gen: self.world.gen(),
            buckets,
            ids,
        };
        let _ = self
            .transport
            .send(HOST_PEER, &msg.encode(), Reliability::Reliable);
    }

    fn counted(&mut self, a: Applied) -> bool {
        if a == Applied::New {
            true
        } else {
            self.dropped_world += 1;
            false
        }
    }

    pub fn transport(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Our slot, once welcomed.
    pub fn slot(&self) -> Option<u8> {
        self.slot
    }

    /// The host's map, once welcomed.
    pub fn map(&self) -> Option<&str> {
        self.map.as_deref()
    }

    /// Everyone else in the session, by slot (the host is slot 0).
    pub fn players(&self) -> &BTreeMap<u8, Player> {
        &self.players
    }

    /// Everyone's round trip to the host in milliseconds, by slot, as the
    /// host last reported it (about once a second; the host's slot 0 is 0).
    pub fn pings(&self) -> &BTreeMap<u8, u16> {
        &self.pings
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Sends our head and hands (`pose.seq` is filled in here).
    pub fn send_pose(&mut self, mut pose: Pose) {
        self.seq = self.seq.wrapping_add(1);
        pose.seq = self.seq;
        let msg = Message::Pose {
            slot: self.slot.unwrap_or(0),
            pose,
        };
        let _ = self
            .transport
            .send(HOST_PEER, &msg.encode(), Reliability::Unreliable);
    }

    /// Leaves on purpose: says bye and closes.
    pub fn leave(&mut self) {
        let _ = self
            .transport
            .send(HOST_PEER, &Message::Bye.encode(), Reliability::Reliable);
        self.transport.disconnect(HOST_PEER);
    }

    /// Handles what the transport has: waits up to `timeout` for the first
    /// event, then takes every event already waiting.
    pub fn pump(&mut self, timeout: Duration) -> Vec<ClientEvent> {
        let mut out = Vec::new();
        let mut wait = timeout;
        while let Some(ev) = self.transport.poll(wait) {
            wait = Duration::ZERO;
            match ev {
                TransportEvent::Connected(_) => {
                    self.connected = true;
                    let hello = Message::Hello {
                        protocol: PROTOCOL,
                        addon: self.addon.clone(),
                        name: self.name.clone(),
                    };
                    let _ = self
                        .transport
                        .send(HOST_PEER, &hello.encode(), Reliability::Reliable);
                }
                TransportEvent::Packet(_, bytes) => self.on_packet(&bytes, &mut out),
                TransportEvent::Disconnected(_) => {
                    self.connected = false;
                    out.push(ClientEvent::Disconnected);
                }
            }
        }
        out
    }

    fn on_packet(&mut self, bytes: &[u8], out: &mut Vec<ClientEvent>) {
        let msg = match Message::decode(bytes) {
            Ok(m) => m,
            Err(e) => {
                return out.push(ClientEvent::ProtocolError(format!(
                    "unreadable message: {e}"
                )))
            }
        };
        match msg {
            Message::Welcome {
                slot,
                map,
                gen,
                players,
            } => {
                self.slot = Some(slot);
                self.map = Some(map.clone());
                self.world.enter(gen, &map);
                out.push(ClientEvent::Welcomed { slot, map });
                for (s, name) in players {
                    self.joined(s, name, out);
                }
            }
            Message::Refused { reason } => out.push(ClientEvent::Refused(reason)),
            Message::Joined { slot, name } => self.joined(slot, name, out),
            Message::Left { slot } => {
                if self.players.remove(&slot).is_some() {
                    out.push(ClientEvent::Left { slot });
                } else {
                    out.push(ClientEvent::ProtocolError(format!(
                        "left from empty slot {slot}"
                    )));
                }
            }
            Message::Pose { slot, pose } => {
                if Some(slot) == self.slot {
                    return;
                }
                // A pose for a slot we don't know is a late one: ignore it.
                if let Some(p) = self.players.get_mut(&slot) {
                    if let Some(old) = p.pose {
                        if (pose.seq.wrapping_sub(old.seq) as i32) <= 0 {
                            return;
                        }
                    }
                    p.pose = Some(pose);
                    out.push(ClientEvent::Pose { slot, pose });
                }
            }
            Message::Map { gen, name } => {
                self.map = Some(name.clone());
                self.world.enter(gen, &name);
                out.push(ClientEvent::Map(name));
            }
            Message::WorldList {
                gen,
                part,
                parts,
                ents,
            } => {
                let was = self.world.is_listed();
                let a = self.world.take_list_part(gen, part, parts, ents);
                if self.counted(a) && !was && self.world.is_listed() {
                    out.push(ClientEvent::WorldListed);
                }
            }
            Message::WorldState {
                gen,
                id,
                ver,
                state,
            } => {
                let a = self.world.apply(gen, id, ver, state.clone());
                if self.counted(a) {
                    out.push(ClientEvent::State { id, ver, state });
                }
            }
            Message::Motion { gen, tick, list } => {
                let mut new = Vec::new();
                for m in list {
                    let a = self.world.apply_motion(gen, tick, m);
                    if self.counted(a) {
                        new.push(m);
                    }
                }
                if !new.is_empty() {
                    out.push(ClientEvent::Motion { tick, list: new });
                }
            }
            Message::Restate {
                gen,
                id,
                ver,
                state,
            } => {
                // Taken like any state when newer; either way the entity is
                // put back to the newest state we have. Version 0 is an
                // entity the host never changed: nothing to take (HM-40: an
                // entry here that the host lacks would make our digest
                // differ for ever).
                let a = if ver == 0 && gen == self.world.gen() {
                    Applied::Stale
                } else {
                    self.world.apply(gen, id, ver, state)
                };
                if a == Applied::WrongGen {
                    self.counted(Applied::WrongGen);
                } else {
                    out.push(ClientEvent::Restate {
                        id,
                        state: self.world.state_of(id),
                    });
                }
            }
            Message::Hurt { gen, id, amount } => {
                if gen == self.world.gen() {
                    out.push(ClientEvent::Hurt { id, amount });
                } else {
                    self.counted(Applied::WrongGen);
                }
            }
            Message::Act {
                gen,
                input,
                param,
                delay_ms,
            } => {
                if gen == self.world.gen() {
                    out.push(ClientEvent::Act {
                        input,
                        param,
                        delay_ms,
                    });
                } else {
                    self.counted(Applied::WrongGen);
                }
            }
            Message::LevelWait { gen, waiting } => {
                out.push(ClientEvent::LevelWait { gen, waiting });
            }
            Message::Resin(r) => {
                if self.world.apply_resin(r) == Applied::New {
                    out.push(ClientEvent::Resin(r));
                } else {
                    self.dropped_world += 1;
                }
            }
            Message::Checkpoint { gen, cp } => {
                let a = self.world.apply_checkpoint(gen, cp.clone());
                if self.counted(a) {
                    out.push(ClientEvent::Checkpoint(cp));
                }
            }
            Message::LevelChange {
                gen,
                map,
                landmark,
                at,
            } => {
                if gen == self.world.gen() {
                    self.map = Some(map.clone());
                    out.push(ClientEvent::LevelChange {
                        map,
                        landmark,
                        at,
                        from: self.world.map().to_string(),
                        gen,
                    });
                } else {
                    self.counted(Applied::WrongGen);
                }
            }
            Message::Ping { id } => {
                let _ = self.transport.send(
                    HOST_PEER,
                    &Message::Pong { id }.encode(),
                    Reliability::Unreliable,
                );
            }
            Message::Pings { list } => self.pings = list.into_iter().collect(),
            Message::Digest { gen, buckets } => {
                if gen == self.world.gen() && self.world.is_listed() {
                    out.push(ClientEvent::Digest(buckets));
                }
            }
            Message::Hello { .. }
            | Message::DigestReply { .. }
            | Message::Bye
            | Message::Pong { .. }
            | Message::Request { .. }
            | Message::OwnerMotion { .. }
            | Message::Match { .. }
            | Message::Loaded { .. } => {}
        }
    }

    fn joined(&mut self, slot: u8, name: String, out: &mut Vec<ClientEvent>) {
        if Some(slot) == self.slot {
            out.push(ClientEvent::ProtocolError(format!(
                "{name} given our own slot {slot}"
            )));
            return;
        }
        if let Some(old) = self.players.get(&slot) {
            out.push(ClientEvent::ProtocolError(format!(
                "slot {slot} given to {name} while {} still has it",
                old.name
            )));
        }
        self.players.insert(
            slot,
            Player {
                name: name.clone(),
                pose: None,
            },
        );
        out.push(ClientEvent::Joined { slot, name });
    }
}
