//! A host and many clients in one process over the local transport.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use hlamp_net::local::{LocalClient, LocalHost};
use hlamp_net::{
    Client, ClientEvent, Host, HostEvent, Message, Pose, Reliability, Transform, Transport,
    TransportEvent, HOST_PEER, MAX_PLAYERS, PROTOCOL,
};

const ADDON: &str = "0.1.0";
const MAP: &str = "a1_intro_world";

struct Bot {
    name: String,
    c: Client<LocalClient>,
    events: Vec<ClientEvent>,
}

struct Sim {
    host: Host<LocalHost>,
    host_events: Vec<HostEvent>,
    bots: Vec<Bot>,
}

fn pose(x: f32, round: f32) -> Pose {
    let t = |dx: f32| Transform {
        pos: [x + dx, round, 64.0],
        ang: [0.0, x, 0.0],
    };
    Pose {
        seq: 0,
        head: t(0.0),
        left: Some(t(-10.0)),
        right: Some(t(10.0)),
        ..Default::default()
    }
}

impl Sim {
    fn new() -> Sim {
        let t = LocalHost::bind("127.0.0.1:0").unwrap();
        Sim {
            host: Host::new(t, "host", ADDON, MAP),
            host_events: Vec::new(),
            bots: Vec::new(),
        }
    }

    fn join(&mut self, name: &str, addon: &str) -> usize {
        let t = LocalClient::connect(self.host.transport().local_addr()).unwrap();
        self.bots.push(Bot {
            name: name.into(),
            c: Client::new(t, name, addon),
            events: Vec::new(),
        });
        self.bots.len() - 1
    }

    fn pump(&mut self) {
        let ev = self.host.pump(Duration::from_millis(2));
        self.host_events.extend(ev);
        for b in &mut self.bots {
            let ev = b.c.pump(Duration::ZERO);
            b.events.extend(ev);
        }
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&Sim) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "timed out waiting for: {what}");
            self.pump();
        }
    }

    fn live(&self) -> impl Iterator<Item = &Bot> {
        self.bots
            .iter()
            .filter(|b| b.c.is_connected() && b.c.slot().is_some())
    }

    /// Everyone agrees on who is in which slot, and no two share one.
    fn settled(&self) -> bool {
        let host: BTreeMap<u8, String> = self
            .host
            .players()
            .into_iter()
            .map(|(s, n, _)| (s, n.to_string()))
            .collect();
        if host.len() != 1 + self.live().count() {
            return false;
        }
        self.live().all(|b| {
            let me = b.c.slot().unwrap();
            let seen: BTreeMap<u8, String> =
                b.c.players()
                    .iter()
                    .map(|(s, p)| (*s, p.name.clone()))
                    .collect();
            let mut want = host.clone();
            want.remove(&me);
            host.get(&me) == Some(&b.name) && seen == want
        })
    }

    fn assert_no_protocol_errors(&self) {
        for b in &self.bots {
            for e in &b.events {
                assert!(
                    !matches!(e, ClientEvent::ProtocolError(_)),
                    "{}: {e:?}",
                    b.name
                );
            }
        }
    }

    fn assert_unique_slots(&self) {
        let slots: Vec<u8> = self.live().map(|b| b.c.slot().unwrap()).collect();
        let set: BTreeSet<u8> = slots.iter().copied().collect();
        assert_eq!(
            slots.len(),
            set.len(),
            "two clients share a slot: {slots:?}"
        );
        assert!(!set.contains(&0), "a client got the host's slot");
    }

    /// Everyone sends a pose for `round`; waits until everyone has everyone
    /// else's.
    ///
    /// Poses are unreliable and a game sends one every frame, so like a game
    /// everyone sends theirs again now and then until all have arrived,
    /// rather than counting on the first one (HM-371).
    fn exchange_poses(&mut self, round: f32) {
        let end = Instant::now() + Duration::from_secs(30);
        let mut next_send = Instant::now();
        loop {
            if Instant::now() >= next_send {
                self.send_poses(round);
                next_send = Instant::now() + Duration::from_millis(250);
            }
            if self.poses_arrived(round) {
                return;
            }
            assert!(
                Instant::now() < end,
                "timed out waiting for: every pose to arrive"
            );
            self.pump();
        }
    }

    fn send_poses(&mut self, round: f32) {
        self.host.set_pose(pose(0.0, round));
        for b in &mut self.bots {
            if let Some(s) = b.c.slot() {
                if b.c.is_connected() {
                    b.c.send_pose(pose(s as f32 * 100.0, round));
                }
            }
        }
    }

    fn poses_arrived(&self, round: f32) -> bool {
        let sim = self;
        let host_ok = sim
            .host
            .players()
            .iter()
            .all(|(s, _, p)| p.is_some_and(|p| p.head.pos == [*s as f32 * 100.0, round, 64.0]));
        host_ok
            && sim.live().all(|b| {
                b.c.players().iter().all(|(s, p)| {
                    p.pose.is_some_and(|p| {
                        p.head.pos == [*s as f32 * 100.0, round, 64.0]
                            && p.right.unwrap().pos[0] == *s as f32 * 100.0 + 10.0
                    })
                })
            })
    }
}

#[test]
fn ten_clients_exchange_poses_leave_and_rejoin_without_sharing_slots() {
    let mut sim = Sim::new();
    for i in 1..=10 {
        sim.join(&format!("p{i}"), ADDON);
    }
    sim.until("10 clients welcomed and in agreement", |s| {
        s.live().count() == 10 && s.settled()
    });
    sim.assert_unique_slots();
    let slots: BTreeSet<u8> = sim.live().map(|b| b.c.slot().unwrap()).collect();
    assert_eq!(slots, (1..=10).collect());
    for b in sim.live() {
        assert_eq!(b.c.map(), Some(MAP));
        assert_eq!(b.c.players().len(), 10);
    }
    sim.exchange_poses(1.0);

    // Two leave on purpose, one just drops its connection.
    let p3 = sim.bots[2].c.slot().unwrap();
    sim.bots[2].c.leave();
    sim.bots[5].c.leave();
    let dropped = sim.bots.remove(7);
    let dropped_slot = dropped.c.slot().unwrap();
    drop(dropped);
    sim.until("3 leaves seen by everyone", |s| {
        s.live().count() == 7 && s.settled()
    });
    assert!(sim
        .host
        .players()
        .iter()
        .all(|(s, _, _)| *s != dropped_slot && *s != p3));

    // Three new players and p3 again: the three freed slots are reused and
    // one more is taken.
    for name in ["p11", "p12", "p13"] {
        sim.join(name, ADDON);
    }
    sim.join("p3", ADDON);
    sim.until("rejoins settled", |s| s.live().count() == 11 && s.settled());
    sim.assert_unique_slots();
    sim.exchange_poses(2.0);

    // Churn: a player leaves and another joins in the same moment, many
    // times. The freed slot is reused at once, so the Left for it must reach
    // everyone before the Joined.
    for round in 0..8 {
        let idx = sim
            .bots
            .iter()
            .position(|b| b.c.is_connected() && b.c.slot().is_some())
            .unwrap();
        sim.bots[idx].c.leave();
        sim.join(&format!("churn{round}"), ADDON);
        sim.until("churn settled", |s| s.live().count() == 11 && s.settled());
        sim.assert_unique_slots();
    }
    sim.exchange_poses(3.0);
    sim.assert_no_protocol_errors();

    // Each slot freed by a leave shows a Left before any Joined for it, in
    // every client's own order of events.
    for b in &sim.bots {
        let mut taken: BTreeSet<u8> = BTreeSet::new();
        for e in &b.events {
            match e {
                ClientEvent::Joined { slot, .. } => {
                    assert!(taken.insert(*slot), "{}: {e:?}", b.name)
                }
                ClientEvent::Left { slot } => assert!(taken.remove(slot), "{}: {e:?}", b.name),
                _ => {}
            }
        }
    }
}

/// Sends a raw hello with `protocol` (and `tail` after it) and returns once the
/// host has refused it, naming that protocol, and closed the connection.
fn refused_hello(sim: &mut Sim, protocol: u16, tail: &[u8]) {
    let mut raw = LocalClient::connect(sim.host.transport().local_addr()).unwrap();
    let mut hello = Message::Hello {
        protocol,
        addon: ADDON.into(),
        name: "new".into(),
    }
    .encode();
    hello.extend_from_slice(tail);
    let end = Instant::now() + Duration::from_secs(10);
    let mut reason = None;
    let mut gone = false;
    while !gone {
        assert!(
            Instant::now() < end,
            "timed out waiting for the protocol refusal"
        );
        sim.pump();
        match raw.poll(Duration::from_millis(2)) {
            Some(TransportEvent::Connected(_)) => {
                raw.send(HOST_PEER, &hello, Reliability::Reliable).unwrap();
            }
            Some(TransportEvent::Packet(_, b)) => match Message::decode(&b).unwrap() {
                Message::Refused { reason: r } => reason = Some(r),
                m => panic!("expected a refusal, got {m:?}"),
            },
            Some(TransportEvent::Disconnected(_)) => gone = true,
            None => {}
        }
    }
    let reason = reason.expect("a refusal before the close");
    assert!(reason.contains(&format!("protocol {protocol}")), "{reason}");
}

#[test]
fn version_mismatches_are_refused_with_a_reason() {
    let mut sim = Sim::new();
    let ok = sim.join("ok", ADDON);
    let bad = sim.join("old", "0.0.9");
    sim.until("refusal", |s| {
        s.bots[bad]
            .events
            .iter()
            .any(|e| matches!(e, ClientEvent::Refused(_)))
            && s.bots[bad].events.contains(&ClientEvent::Disconnected)
            && s.bots[ok].c.slot().is_some()
    });
    let reason = sim.bots[bad]
        .events
        .iter()
        .find_map(|e| {
            if let ClientEvent::Refused(r) = e {
                Some(r.clone())
            } else {
                None
            }
        })
        .unwrap();
    assert!(
        reason.contains("addon version mismatch") && reason.contains("0.0.9"),
        "{reason}"
    );
    assert_eq!(sim.bots[bad].c.slot(), None);
    assert!(sim
        .host_events
        .iter()
        .any(|e| matches!(e, HostEvent::Refused { .. })));
    assert_eq!(sim.host.players().len(), 2);

    // Another protocol, whose hello this version can't fully read.
    refused_hello(&mut sim, PROTOCOL + 1, b"fields from the future");
    assert_eq!(sim.host.players().len(), 2);
    // An older build: 17 is the protocol from before the `Act` message (HM-110).
    assert_eq!(PROTOCOL, 20);
    refused_hello(&mut sim, 17, b"");
    assert_eq!(sim.host.players().len(), 2);
    sim.assert_no_protocol_errors();
}

#[test]
fn a_full_session_refuses_the_next_player() {
    let mut sim = Sim::new();
    for i in 1..MAX_PLAYERS {
        sim.join(&format!("p{i}"), ADDON);
    }
    sim.until("15 clients in", |s| {
        s.live().count() == MAX_PLAYERS - 1 && s.settled()
    });
    let extra = sim.join("one too many", ADDON);
    sim.until("refusal", |s| {
        s.bots[extra].events.contains(&ClientEvent::Disconnected)
    });
    assert!(sim.bots[extra]
        .events
        .iter()
        .any(|e| matches!(e, ClientEvent::Refused(r) if r.contains("full"))));
    sim.assert_unique_slots();

    // A leave frees a slot for the next one.
    sim.bots[0].c.leave();
    sim.join("next", ADDON);
    sim.until("the next one in", |s| {
        s.live().count() == MAX_PLAYERS - 1 && s.settled()
    });
    sim.assert_unique_slots();
    sim.assert_no_protocol_errors();
}

#[test]
fn map_changes_reach_everyone_and_newcomers() {
    let mut sim = Sim::new();
    sim.join("a", ADDON);
    sim.join("b", ADDON);
    sim.until("both in", |s| s.live().count() == 2 && s.settled());
    sim.host.set_map("a2_quarantine_entrance");
    sim.until("map change", |s| {
        s.bots.iter().all(|b| {
            b.events
                .contains(&ClientEvent::Map("a2_quarantine_entrance".into()))
        })
    });
    let c = sim.join("c", ADDON);
    sim.until("c in", |s| s.live().count() == 3 && s.settled());
    assert_eq!(sim.bots[c].c.map(), Some("a2_quarantine_entrance"));
}

#[test]
fn a_newcomer_gets_the_latest_poses_at_once() {
    let mut sim = Sim::new();
    sim.join("a", ADDON);
    sim.until("a in", |s| s.live().count() == 1 && s.settled());
    sim.exchange_poses(5.0);
    // No one moves after this; the newcomer still sees where everyone is.
    let c = sim.join("c", ADDON);
    sim.until("c has both poses", |s| {
        let p = s.bots[c].c.players();
        p.len() == 2
            && p.values()
                .all(|pl| pl.pose.is_some_and(|p| p.head.pos[1] == 5.0))
    });
}

#[test]
fn every_player_learns_everyone_s_ping() {
    let mut sim = Sim::new();
    sim.join("a", ADDON);
    sim.join("b", ADDON);
    sim.until("both in", |s| s.live().count() == 2 && s.settled());
    // The first ping round goes out at once; its answers are reported in the
    // next round, about a second later.
    sim.until("pings measured and shared", |s| {
        let slots: BTreeSet<u8> = s.live().filter_map(|b| b.c.slot()).collect();
        let host_has = slots.iter().all(|x| s.host.pings().contains_key(x));
        let all_told = s.live().all(|b| {
            slots
                .iter()
                .chain([&0])
                .all(|x| b.c.pings().contains_key(x))
        });
        host_has && all_told
    });
    for (slot, ms) in sim.host.pings() {
        assert!(ms < 1000, "slot {slot}: {ms} ms on loopback");
    }
    assert_eq!(sim.host.pings()[&0], 0);
    // A player who leaves drops out of the host's list.
    let gone = sim.bots[0].c.slot().unwrap();
    sim.bots[0].c.leave();
    sim.until("a gone", |s| !s.host.pings().contains_key(&gone));
}
