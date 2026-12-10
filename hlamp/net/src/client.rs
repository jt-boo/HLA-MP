//! The joining side of a session.
//!
//! A client says hello once its transport is connected, then keeps the list
//! of players (by slot) and each one's latest pose, as the host reports them.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::msg::{Message, Pose, PROTOCOL};
use crate::transport::{Reliability, Transport, TransportEvent, HOST_PEER};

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
    /// The host's game moved to this map.
    Map(String),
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
            Message::Welcome { slot, map, players } => {
                self.slot = Some(slot);
                self.map = Some(map.clone());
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
            Message::Map { name } => {
                self.map = Some(name.clone());
                out.push(ClientEvent::Map(name));
            }
            Message::Ping { id } => {
                let _ = self.transport.send(
                    HOST_PEER,
                    &Message::Pong { id }.encode(),
                    Reliability::Unreliable,
                );
            }
            Message::Pings { list } => self.pings = list.into_iter().collect(),
            Message::Hello { .. } | Message::Bye | Message::Pong { .. } => {}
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
