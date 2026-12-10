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

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use crate::msg::{clip_name, hello_protocol, Message, Pose, MAX_PLAYERS, PROTOCOL};
use crate::transport::{PeerId, Reliability, Transport, TransportEvent};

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
        }
    }

    pub fn transport(&mut self) -> &mut T {
        &mut self.transport
    }

    pub fn map(&self) -> &str {
        &self.map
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

    /// The host's game changed map: tell everyone.
    pub fn set_map(&mut self, map: &str) {
        self.map = map.to_string();
        self.broadcast(
            None,
            &Message::Map {
                name: self.map.clone(),
            },
            Reliability::Reliable,
        );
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
        self.ping_round(Instant::now());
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
            // send poses and bye.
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
            players: others,
        };
        self.send(peer, &welcome, Reliability::Reliable);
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
        self.ping_sent.remove(&peer);
        self.transport.disconnect(peer);
        out.push(HostEvent::Left { slot });
    }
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
